//! Checking a sound file before it goes into a mod: "An .ogg, .wav or .mp3 up to 4 MB works as
//! it is" (`mods/MODDING_KIT/README.txt` section 4d). The whole file is decoded, so a renamed or
//! broken one is refused here and not silently in the game.

use std::fs;
use std::io::Cursor;
use std::path::Path;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

pub const EXTENSIONS: [&str; 3] = ["ogg", "wav", "mp3"];
pub const MAX_BYTES: u64 = 4 * 1024 * 1024;

/// A file that passed the check.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    pub bytes: Vec<u8>,
    pub seconds: f64,
}

/// Reads and checks a file the user picked. The error says what is wrong with it.
pub fn load(path: &Path) -> Result<Sound, String> {
    let size = fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MAX_BYTES {
        return Err(format!(
            "it is {:.1} MB, and the game takes up to 4 MB",
            size as f64 / (1024.0 * 1024.0)
        ));
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let name = path.file_name().map_or_else(Default::default, |n| {
        n.to_string_lossy().to_ascii_lowercase()
    });
    let seconds = check(&name, &bytes)?;
    Ok(Sound { bytes, seconds })
}

/// How long the sound in `bytes` plays, if it is what its `name` says it is.
pub fn check(name: &str, bytes: &[u8]) -> Result<f64, String> {
    let extension = name.rsplit_once('.').map_or("", |(_, e)| e);
    // The game picks its loader by the extension, so the contents must agree with it.
    let matches = match extension {
        "ogg" => bytes.starts_with(b"OggS"),
        "wav" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE"),
        "mp3" => {
            bytes.starts_with(b"ID3")
                || matches!(bytes, [0xff, second, ..] if second & 0xe0 == 0xe0)
        }
        _ => return Err("it is not an .ogg, .wav or .mp3 file".into()),
    };
    if !matches {
        return Err(format!("its contents are not {extension} audio"));
    }
    decode(extension, bytes).map_err(|e| format!("it can't be played: {e}"))
}

fn decode(extension: &str, bytes: &[u8]) -> Result<f64, String> {
    let text = |e: symphonia::core::errors::Error| format!("it is damaged ({e})");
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
        .map_err(|_| "it is damaged, or not audio at all")?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or("no audio in it")?;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or("no audio in it")?;
    // For .ogg this is what turns Opus and FLAC down: the game plays Vorbis only.
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|_| "the game can't play its codec (an .ogg must be Vorbis, not Opus)")?;
    let id = track.id;
    let (mut frames, mut rate) = (0usize, 1);
    while let Some(packet) = format.next_packet().map_err(text)? {
        if packet.track_id != id {
            continue;
        }
        let audio = decoder.decode(&packet).map_err(text)?;
        frames += audio.frames();
        rate = audio.spec().rate().max(1);
    }
    if frames > 0 {
        Ok(frames as f64 / f64::from(rate))
    } else {
        Err("no audio in it".into())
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
        assert_eq!(check("a.wav", &wav(4000)), Ok(0.5));
    }

    #[test]
    fn anything_else_is_refused() {
        let real = wav(4000);
        for (name, bytes) in [
            ("a.wav", &b"not audio at all"[..]),
            ("a.wav", &real[..20]),
            ("a.wav", &wav(0)),
            ("a.ogg", &real),
            ("a.mp3", &real),
            ("a.flac", &real),
            ("a.ogg", b"OggS but nothing after it"),
            ("a.mp3", b"ID3 but nothing after it"),
        ] {
            assert!(check(name, bytes).is_err(), "{name}, {} bytes", bytes.len());
        }
    }

    #[test]
    fn names_are_made_safe() {
        assert_eq!(safe_name("My Big Boom (1).OGG", 1), "my_big_boom__1_.ogg");
        assert_eq!(safe_name("boom.ogg", 2), "boom_2.ogg");
    }
}
