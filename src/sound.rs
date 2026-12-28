//! Decoding sound files, to play them and to check one before it goes into a mod: "An .ogg, .wav or .mp3 up to 4 MB works as
//! it is" (`mods/MODDING_KIT/README.txt` section 4d). The whole file is decoded, so a renamed or
//! broken one is refused here and not silently in the game.

use crate::bounded;
use crate::text;
use std::fs;
use std::io::Cursor;
use std::path::Path;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

pub const EXTENSIONS: [&str; 3] = ["ogg", "wav", "mp3"];

/// The kit's documented sound size when its README has not been read yet (section 4d).
pub const DEFAULT_SOUND_MEGABYTES: u64 = 4;
/// The most decoded audio a sound may hold before it is refused.
pub const MAX_PCM_BYTES: u64 = 128 * 1024 * 1024;

/// The most bytes a sound may take, from the kit's limit or the documented default.
pub fn max_bytes(max_megabytes: Option<u64>) -> u64 {
    max_megabytes
        .unwrap_or(DEFAULT_SOUND_MEGABYTES)
        .saturating_mul(1024 * 1024)
}

/// The clean message for a sound larger than its cap.
pub fn too_big_message(size: u64, max_megabytes: Option<u64>) -> String {
    let max = max_megabytes.unwrap_or(DEFAULT_SOUND_MEGABYTES);
    text::sound_too_big(size as f64 / (1024.0 * 1024.0), max)
}

/// A file that passed the check.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    pub bytes: Vec<u8>,
    pub seconds: f64,
}

/// Reads and checks a file the user picked. The error says what is wrong with it.
pub fn load(path: &Path, max_megabytes: Option<u64>) -> Result<Sound, String> {
    let size = fs::metadata(path).map_err(|e| e.to_string())?.len();
    let limit = max_bytes(max_megabytes);
    if size > limit {
        return Err(too_big_message(size, max_megabytes));
    }
    let bytes = bounded::read_file(path, limit).map_err(|e| {
        if bounded::is_too_large(&e) {
            too_big_message(limit.saturating_add(1), max_megabytes)
        } else {
            e.to_string()
        }
    })?;
    let name = path.file_name().map_or_else(Default::default, |n| {
        n.to_string_lossy().to_ascii_lowercase()
    });
    let seconds = check(&name, &bytes, max_megabytes)?;
    Ok(Sound { bytes, seconds })
}

/// A decoded sound.
#[derive(Debug, Clone, PartialEq)]
pub struct Pcm {
    pub channels: u16,
    pub rate: u32,
    /// One sample for each channel in turn.
    pub samples: Vec<f32>,
}

impl Pcm {
    fn seconds(&self) -> f64 {
        (self.samples.len() / usize::from(self.channels)) as f64 / f64::from(self.rate)
    }
}

/// How long the sound in `bytes` plays, if it is what its `name` says it is.
pub fn check(name: &str, bytes: &[u8], max_megabytes: Option<u64>) -> Result<f64, String> {
    read(name, bytes, max_megabytes).map(|pcm| pcm.seconds())
}

/// The first bytes that tell whether `bytes` start like `extension` audio, or `None` when the
/// game does not take that extension.
fn signature_ok(extension: &str, bytes: &[u8]) -> Option<bool> {
    Some(match extension {
        "ogg" => bytes.starts_with(b"OggS"),
        "wav" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE"),
        "mp3" => {
            bytes.starts_with(b"ID3")
                || matches!(bytes, [0xff, second, ..] if second & 0xe0 == 0xe0)
        }
        _ => return None,
    })
}

/// The samples of the sound in `bytes`, if it is what its `name` says it is.
pub fn read(name: &str, bytes: &[u8], max_megabytes: Option<u64>) -> Result<Pcm, String> {
    let size = bytes.len() as u64;
    if size > max_bytes(max_megabytes) {
        return Err(too_big_message(size, max_megabytes));
    }
    let extension = name.rsplit_once('.').map_or("", |(_, e)| e);
    // The game picks its loader by the extension, so the contents must agree with it.
    let Some(matches) = signature_ok(extension, bytes) else {
        return Err(text::not_sound_type().into());
    };
    if !matches {
        return Err(text::wrong_contents(extension));
    }
    decode(extension, bytes, MAX_PCM_BYTES).map_err(|e| text::cant_play(&e))
}

/// Checks a music file for the game's `user-dropbox` folder without decoding the whole song. The
/// extension must be one the game takes, the size must fit `max_megabytes`, the header must match
/// the extension, the container must open and the codec must be one the game plays (Vorbis for
/// `.ogg`, not Opus or FLAC). The first audio packet is decoded, so an empty or cut file fails.
pub fn check_music(path: &Path, max_megabytes: u64) -> Result<(), String> {
    let size = fs::metadata(path).map_err(|e| e.to_string())?.len();
    let limit = max_megabytes.saturating_mul(1024 * 1024);
    let too_big = |size: u64| text::sound_too_big(size as f64 / (1024.0 * 1024.0), max_megabytes);
    if size > limit {
        return Err(too_big(size));
    }
    let name = path.file_name().map_or_else(Default::default, |n| {
        n.to_string_lossy().to_ascii_lowercase()
    });
    let extension = name.rsplit_once('.').map_or("", |(_, e)| e);
    let bytes = bounded::read_file(path, limit).map_err(|e| {
        if bounded::is_too_large(&e) {
            too_big(limit.saturating_add(1))
        } else {
            e.to_string()
        }
    })?;
    let Some(ok) = signature_ok(extension, &bytes) else {
        return Err(text::not_sound_type().into());
    };
    if !ok {
        return Err(text::wrong_contents(extension));
    }
    if wav_fmt_overflows(&bytes) {
        return Err(text::damaged_audio().into());
    }
    // A damaged file can trip an assertion inside the decoder.
    std::panic::catch_unwind(|| decode_first_packet(extension, bytes))
        .unwrap_or_else(|_| Err(text::damaged_audio().into()))
}

fn decode_first_packet(extension: &str, bytes: Vec<u8>) -> Result<(), String> {
    let stream = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(extension);
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|_| text::damaged_audio().to_owned())?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| text::no_audio().to_owned())?;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or_else(|| text::no_audio().to_owned())?;
    // For .ogg this is what turns Opus and FLAC down: the game plays Vorbis only.
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|_| text::bad_codec().to_owned())?;
    let id = track.id;
    while let Some(packet) = format.next_packet().map_err(|e| text::damaged_with(&e))? {
        if packet.track_id != id {
            continue;
        }
        decoder
            .decode(&packet)
            .map_err(|e| text::damaged_with(&e))?;
        return Ok(());
    }
    Err(text::no_audio().into())
}

fn decode(extension: &str, bytes: &[u8], max_pcm_bytes: u64) -> Result<Pcm, String> {
    // A damaged file can trip an assertion inside the decoder.
    std::panic::catch_unwind(|| decode_bytes(extension, bytes, max_pcm_bytes))
        .unwrap_or_else(|_| Err(text::damaged_audio().into()))
}

/// Whether any WAV `fmt ` chunk in the bytes has a channel count whose block alignment overflows
/// the 16-bit field the decoder computes it in. The probe scans for RIFF anchors anywhere in the
/// input, so this checks every anchor, not only the start of the file.
pub(crate) fn wav_fmt_overflows(bytes: &[u8]) -> bool {
    for start in 0..bytes.len().saturating_sub(12) {
        let head = &bytes[start..start + 12];
        if &head[..4] != b"RIFF" || &head[8..] != b"WAVE" {
            continue;
        }
        let mut rest = &bytes[start + 12..];
        while let Some((id, after_id)) = rest.split_at_checked(4)
            && let Some((size, after_size)) = after_id.split_at_checked(4)
        {
            let size = u32::from_le_bytes([size[0], size[1], size[2], size[3]]) as usize;
            if id == b"fmt " {
                let Some(data) = after_size.get(..16) else {
                    break;
                };
                let channels = u16::from_le_bytes([data[2], data[3]]);
                let bits = u16::from_le_bytes([data[14], data[15]]);
                if matches!(bits, 8 | 16 | 24 | 32) && channels.checked_mul(bits / 8).is_none() {
                    return true;
                }
            }
            match after_size.get(size.saturating_add(size & 1)..) {
                Some(next) => rest = next,
                None => break,
            }
        }
    }
    false
}

fn decode_bytes(extension: &str, bytes: &[u8], max_pcm_bytes: u64) -> Result<Pcm, String> {
    if wav_fmt_overflows(bytes) {
        return Err(text::damaged_audio().into());
    }
    let text = |e: symphonia::core::errors::Error| text::damaged_with(&e);
    let max_samples = usize::try_from(max_pcm_bytes / 4).unwrap_or(usize::MAX);
    let stream = MediaSourceStream::new(Box::new(Cursor::new(bytes.to_vec())), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(extension);
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|_| text::damaged_audio())?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or(text::no_audio())?;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or(text::no_audio())?;
    // For .ogg this is what turns Opus and FLAC down: the game plays Vorbis only.
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|_| text::bad_codec())?;
    let id = track.id;
    let (mut channels, mut rate) = (1, 1);
    let (mut samples, mut packet_samples) = (Vec::new(), Vec::<f32>::new());
    while let Some(packet) = format.next_packet().map_err(text)? {
        if packet.track_id != id {
            continue;
        }
        let audio = decoder.decode(&packet).map_err(text)?;
        rate = audio.spec().rate().max(1);
        channels = u16::try_from(audio.spec().channels().count())
            .unwrap_or(1)
            .max(1);
        audio.copy_to_vec_interleaved(&mut packet_samples);
        if packet_samples.len() > max_samples.saturating_sub(samples.len()) {
            return Err(text::sound_too_long().to_owned());
        }
        samples.extend_from_slice(&packet_samples);
    }
    if !samples.is_empty() {
        Ok(Pcm {
            channels,
            rate,
            samples,
        })
    } else {
        Err(text::no_audio().into())
    }
}

/// `name` made safe for a path inside a mod: lower case letters, digits, - and _, with `n` added
/// from 2 on to tell it from another file of the same name.
pub fn safe_name(name: &str, n: u32) -> String {
    let lower = name.to_ascii_lowercase();
    let (stem, extension) = lower.rsplit_once('.').unwrap_or((&lower, ""));
    let stem: String = stem
        .chars()
        .map(|c| match c {
            'a'..='z' | '0'..='9' | '-' | '_' => c,
            _ => '_',
        })
        .collect();
    let stem = if stem.is_empty() { "sound" } else { &stem };
    let number = if n > 1 {
        format!("_{n}")
    } else {
        String::new()
    };
    format!("{stem}{number}.{extension}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mono 16 bit WAV holding `frames` samples of silence at 8 kHz.
    fn wav(frames: u32) -> Vec<u8> {
        let data = frames * 2;
        let mut out = b"RIFF".to_vec();
        out.extend((36 + data).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(8000u32.to_le_bytes());
        out.extend(16000u32.to_le_bytes());
        out.extend(2u16.to_le_bytes());
        out.extend(16u16.to_le_bytes());
        out.extend(b"data");
        out.extend(data.to_le_bytes());
        out.resize(out.len() + data as usize, 0);
        out
    }

    #[test]
    fn a_real_wav_passes_and_gives_its_length() {
        assert_eq!(check("a.wav", &wav(4000), None), Ok(0.5));
        let pcm = read("a.wav", &wav(4000), None).unwrap();
        assert_eq!((pcm.channels, pcm.rate, pcm.samples.len()), (1, 8000, 4000));
    }

    #[test]
    fn anything_else_is_refused() {
        let real = wav(4000);
        for (name, bytes) in [
            ("a.wav", &b"not audio at all"[..]),
            ("a.wav", &real[..20]),
            ("a.wav", &real[..real.len() - 3]),
            ("a.wav", &wav(0)),
            ("a.ogg", &real),
            ("a.mp3", &real),
            ("a.flac", &real),
            ("a.ogg", b"OggS but nothing after it"),
            ("a.mp3", b"ID3 but nothing after it"),
        ] {
            assert!(
                check(name, bytes, None).is_err(),
                "{name}, {} bytes",
                bytes.len()
            );
        }
    }

    #[test]
    fn a_sound_over_its_cap_is_refused_before_decoding() {
        let real = wav(4000);
        let size = real.len() as u64;
        assert_eq!(
            read("a.wav", &real, Some(0)).unwrap_err(),
            too_big_message(size, Some(0))
        );
        assert_eq!(
            check("a.wav", &real, Some(0)).unwrap_err(),
            too_big_message(size, Some(0))
        );

        let t = tempfile::tempdir().unwrap();
        let big = t.path().join("big.wav");
        let file = fs::File::create(&big).unwrap();
        let over = DEFAULT_SOUND_MEGABYTES * 1024 * 1024 + 1;
        file.set_len(over).unwrap();
        drop(file);
        assert_eq!(load(&big, None).unwrap_err(), too_big_message(over, None));
    }

    #[test]
    fn an_over_long_decode_stops_with_sound_too_long() {
        assert_eq!(
            decode("wav", &wav(4000), 1024),
            Err(text::sound_too_long().to_owned())
        );
        assert!(decode("wav", &wav(4000), MAX_PCM_BYTES).is_ok());
    }

    #[test]
    fn a_wav_with_an_overflowing_channel_count_is_refused() {
        // Minimized fuzz crash: 32777 channels with 16-bit samples overflowed the u16 block align.
        let bytes: [u8; 39] = [
            0x52, 0x49, 0x46, 0x46, 0x64, 0x06, 0x00, 0x00, 0x57, 0x41, 0x56, 0x45, 0x66, 0x6d,
            0x74, 0x20, 0x10, 0x00, 0x00, 0x00, 0x01, 0x00, 0x09, 0x80, 0x40, 0x00, 0x10, 0x00,
            0x64, 0x61, 0x74, 0x00, 0x00, 0x00, 0x10, 0x00, 0x64, 0x61, 0x00,
        ];
        assert!(check("fuzz.wav", &bytes, None).is_err());

        // The probe scans for RIFF anchors anywhere, so an mp3-labelled input with this WAV
        // inside it reached the same decoder path.
        let mut prefixed = vec![0xff, 0xff];
        prefixed.extend_from_slice(&bytes);
        assert!(check("fuzz.mp3", &prefixed, None).is_err());

        // Minimized second crash: a valid first fmt chunk followed by an overflowing one.
        let two_fmt: [u8; 67] = [
            82, 73, 70, 70, 100, 6, 0, 0, 87, 65, 86, 69, 102, 109, 116, 32, 16, 0, 0, 0, 1, 0, 1,
            0, 64, 31, 0, 0, 128, 62, 0, 0, 2, 0, 16, 0, 102, 109, 116, 32, 16, 0, 0, 0, 1, 0, 0,
            255, 255, 83, 0, 0, 0, 0, 0, 0, 2, 126, 16, 0, 100, 97, 116, 97, 64, 0, 69,
        ];
        assert!(check("fuzz.wav", &two_fmt, None).is_err());
    }

    #[test]
    fn a_dropped_wav_with_too_many_channels_is_refused_without_a_panic() {
        let t = tempfile::tempdir().unwrap();
        for channels in [32777_u16, u16::MAX] {
            let mut bytes = wav(4);
            bytes[22..24].copy_from_slice(&channels.to_le_bytes());
            let path = t.path().join("loud.wav");
            fs::write(&path, bytes).unwrap();
            assert_eq!(
                check_music(&path, 100),
                Err(text::damaged_audio().to_owned())
            );
        }
    }

    #[test]
    fn names_are_made_safe() {
        assert_eq!(safe_name("My Big Boom (1).OGG", 1), "my_big_boom__1_.ogg");
        assert_eq!(safe_name("boom.ogg", 2), "boom_2.ogg");
    }

    #[test]
    fn music_check_takes_real_audio_within_the_cap_and_refuses_the_rest() {
        let t = tempfile::tempdir().unwrap();
        let good = t.path().join("song.wav");
        fs::write(&good, wav(4000)).unwrap();
        assert_eq!(check_music(&good, 100), Ok(()));
        assert_eq!(
            check_music(&good, 0),
            Err(text::sound_too_big(
                wav(4000).len() as f64 / (1024.0 * 1024.0),
                0
            ))
        );

        let fake = t.path().join("fake.ogg");
        fs::write(&fake, wav(4000)).unwrap();
        assert_eq!(check_music(&fake, 100), Err(text::wrong_contents("ogg")));

        let cut = t.path().join("cut.wav");
        fs::write(&cut, &wav(4000)[..20]).unwrap();
        assert_eq!(
            check_music(&cut, 100),
            Err(text::damaged_audio().to_owned())
        );

        let empty = t.path().join("empty.wav");
        fs::write(&empty, wav(0)).unwrap();
        assert_eq!(check_music(&empty, 100), Err(text::no_audio().to_owned()));

        let junk = t.path().join("junk.mp3");
        fs::write(&junk, b"ID3 but nothing after it").unwrap();
        assert!(check_music(&junk, 100).is_err());

        let other = t.path().join("notes.txt");
        fs::write(&other, "x").unwrap();
        assert_eq!(check_music(&other, 100), Err(text::not_sound_type().into()));
    }
}
