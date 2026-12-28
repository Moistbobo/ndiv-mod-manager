//! Plain pictures and sounds that replace one of the game's (MODDING.txt "Replacing a texture or a
//! sound"): which paths can be replaced, and the check of a file before it goes into a mod.

use std::collections::BTreeSet;
use std::path::Path;

use image::ImageFormat;

use crate::bounded;
use crate::game;
use crate::link;
use crate::picture::{self, PictureError};
use crate::sound;
use crate::text;

/// The manager's own bound; the game states none.
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// The game loads a plain picture up to this many pixels a side.
pub const MAX_PICTURE_SIDE: u32 = 8192;
/// Room for a 16-bit RGBA picture of `MAX_PICTURE_SIDE` on both sides.
pub const MAX_PICTURE_ALLOC: u64 = 512 * 1024 * 1024;

const MEGABYTE: u64 = 1024 * 1024;
const MAX_LIST_BYTES: u64 = 16 * MEGABYTE;
/// Radio call clips the game skips unless they are in this exact format.
const RADIO_CLIPS: [&str; 3] = ["audio/radio/cs/", "audio/radio/body/", "audio/radio/glue/"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Media {
    Picture,
    Sound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    Png,
    Jpg,
    Webp,
    Wav,
    Ogg,
    Mp3,
}

impl Ending {
    fn of(path: &str) -> Option<Self> {
        let (_, extension) = path.rsplit_once('.')?;
        Some(match extension.to_ascii_lowercase().as_str() {
            "png" => Self::Png,
            "jpg" | "jpeg" => Self::Jpg,
            "webp" => Self::Webp,
            "wav" => Self::Wav,
            "ogg" => Self::Ogg,
            "mp3" => Self::Mp3,
            _ => return None,
        })
    }

    fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Png => &["png"],
            Self::Jpg => &["jpg", "jpeg"],
            Self::Webp => &["webp"],
            Self::Wav => &["wav"],
            Self::Ogg => &["ogg"],
            Self::Mp3 => &["mp3"],
        }
    }

    fn picture(self) -> Option<ImageFormat> {
        match self {
            Self::Png => Some(ImageFormat::Png),
            Self::Jpg => Some(ImageFormat::Jpeg),
            Self::Webp => Some(ImageFormat::WebP),
            Self::Wav | Self::Ogg | Self::Mp3 => None,
        }
    }
}

/// What a path holds, from its ending.
pub fn media(path: &str) -> Option<Media> {
    Ending::of(path).map(|ending| match ending.picture() {
        Some(_) => Media::Picture,
        None => Media::Sound,
    })
}

/// The file name endings a replacement for `target` may have.
pub fn extensions(target: &str) -> &'static [&'static str] {
    Ending::of(target).map_or(&[], Ending::extensions)
}

/// The paths that can be replaced, from the text of `mods/game_files.txt`.
pub fn parse_game_files(list: &str) -> BTreeSet<String> {
    list.lines()
        .map(|line| {
            let path = line.trim_start_matches('\u{feff}').trim();
            let path = path.strip_prefix("res://").unwrap_or(path);
            path.strip_suffix(".import")
                .or_else(|| path.strip_suffix(".remap"))
                .unwrap_or(path)
        })
        .filter(|path| media(path).is_some() && link::is_safe_rel(path))
        .map(str::to_owned)
        .collect()
}

/// How the game is made to write the list of files a mod can replace.
pub const LIST_COMMAND: &str = "NDIV.exe -- --mods-list-files";

/// The paths a mod can replace; `None` when the game has not written its list.
pub fn read_game_files(game_dir: &Path) -> Option<BTreeSet<String>> {
    let path = game::game_files_list(game_dir);
    match bounded::read_file(&path, MAX_LIST_BYTES) {
        Ok(bytes) => Some(parse_game_files(&String::from_utf8_lossy(&bytes))),
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                log::warn!("{}: {e}", path.display());
            }
            None
        }
    }
}

/// Reads and checks the file picked to replace `target`. The error says what is wrong with it.
pub fn load(path: &Path, target: &str) -> Result<Vec<u8>, String> {
    let wanted = Ending::of(target).ok_or_else(|| text::not_replaceable().to_owned())?;
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    let too_big = || text::replacement_too_big(size.div_ceil(MEGABYTE), MAX_FILE_BYTES / MEGABYTE);
    if size > MAX_FILE_BYTES {
        return Err(too_big());
    }
    if Ending::of(&path.to_string_lossy()) != Some(wanted) {
        return Err(text::replacement_wrong_ending(wanted.extensions()[0]));
    }
    let bytes = bounded::read_file(path, MAX_FILE_BYTES).map_err(|e| {
        if bounded::is_too_large(&e) {
            too_big()
        } else {
            e.to_string()
        }
    })?;
    match wanted.picture() {
        Some(format) => check_picture(&bytes, format, wanted)?,
        None => {
            if wanted == Ending::Wav {
                check_wav(&bytes, target)?;
            }
            // A damaged file can trip an assertion inside the decoder.
            std::panic::catch_unwind(|| sound::check_music(path, MAX_FILE_BYTES / MEGABYTE))
                .unwrap_or_else(|_| Err(text::damaged_audio().into()))?;
        }
    }
    Ok(bytes)
}

fn check_picture(bytes: &[u8], format: ImageFormat, wanted: Ending) -> Result<(), String> {
    if image::guess_format(bytes).ok() != Some(format) {
        return Err(text::not_that_picture(wanted.extensions()[0]));
    }
    picture::decode_within(bytes, format, MAX_PICTURE_SIDE, MAX_PICTURE_ALLOC)
        .map(drop)
        .map_err(|e| match e {
            PictureError::TooLarge => text::too_many_pixels(MAX_PICTURE_SIDE),
            PictureError::Invalid => text::damaged_picture().into(),
        })
}

struct WavFormat {
    pcm: bool,
    channels: u16,
    rate: u32,
    bits: u16,
}

/// The `fmt ` chunk of a WAV file.
fn wav_format(bytes: &[u8]) -> Option<WavFormat> {
    const PCM: u16 = 1;
    const EXTENSIBLE: u16 = 0xfffe;
    if !bytes.starts_with(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return None;
    }
    let mut rest = bytes.get(12..)?;
    loop {
        let (head, after) = rest.split_first_chunk::<8>()?;
        let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        if head.starts_with(b"fmt ") {
            let data = after.get(..size)?;
            let at = |i: usize| Some(u16::from_le_bytes([*data.get(i)?, *data.get(i + 1)?]));
            let tag = at(0)?;
            return Some(WavFormat {
                // An extensible header names the real format at the start of its subformat.
                pcm: tag == PCM || (tag == EXTENSIBLE && at(24)? == PCM),
                channels: at(2)?,
                rate: u32::from(at(4)?) | u32::from(at(6)?) << 16,
                bits: at(14)?,
            });
        }
        rest = after.get(size.checked_add(size & 1)?..)?;
    }
}

fn check_wav(bytes: &[u8], target: &str) -> Result<(), String> {
    if sound::wav_fmt_overflows(bytes) {
        return Err(text::damaged_audio().into());
    }
    let Some(format) = wav_format(bytes) else {
        return Err(text::wrong_contents("wav"));
    };
    if !format.pcm {
        return Err(text::wav_not_pcm().into());
    }
    let radio = RADIO_CLIPS.iter().any(|folder| target.starts_with(folder));
    if radio && (format.channels, format.rate, format.bits) != (1, 24_000, 16) {
        return Err(text::wav_not_radio().into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn picture(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
        let mut out = Vec::new();
        image::DynamicImage::ImageRgb8(image::RgbImage::new(width, height))
            .write_to(&mut Cursor::new(&mut out), format)
            .unwrap();
        out
    }

    fn wav(tag: u16, channels: u16, rate: u32, bits: u16) -> Vec<u8> {
        let block = channels * (bits / 8);
        let data = vec![0; usize::from(block) * 8];
        let mut out = b"RIFF".to_vec();
        out.extend((36 + data.len() as u32).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(tag.to_le_bytes());
        out.extend(channels.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * u32::from(block)).to_le_bytes());
        out.extend(block.to_le_bytes());
        out.extend(bits.to_le_bytes());
        out.extend(b"data");
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    fn load_as(name: &str, bytes: &[u8], target: &str) -> Result<Vec<u8>, String> {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        load(&path, target)
    }

    #[test]
    fn each_picture_format_is_accepted_under_its_ending() {
        for (name, format) in [
            ("a.png", ImageFormat::Png),
            ("a.JPEG", ImageFormat::Jpeg),
            ("a.webp", ImageFormat::WebP),
        ] {
            let bytes = picture(3, 2, format);
            let target = format!("assets/{}", name.replace("JPEG", "jpg"));
            assert_eq!(load_as(name, &bytes, &target), Ok(bytes), "{name}");
        }
    }

    #[test]
    fn contents_that_do_not_match_the_ending_are_refused() {
        let jpeg = picture(2, 2, ImageFormat::Jpeg);
        assert_eq!(
            load_as("a.png", &jpeg, "a.png"),
            Err(text::not_that_picture("png"))
        );
        assert_eq!(
            load_as("a.ogg", b"just text", "audio/a.ogg"),
            Err(text::wrong_contents("ogg"))
        );
        let png = picture(2, 2, ImageFormat::Png);
        assert_eq!(
            load_as("cut.png", &png[..png.len() / 2], "a.png"),
            Err(text::damaged_picture().into())
        );
    }

    #[test]
    fn the_picked_file_must_have_the_targets_ending() {
        let png = picture(2, 2, ImageFormat::Png);
        assert_eq!(
            load_as("a.png", &png, "assets/a.jpg"),
            Err(text::replacement_wrong_ending("jpg"))
        );
    }

    #[test]
    fn a_picture_may_be_8192_pixels_a_side_and_no_more() {
        let widest = picture(MAX_PICTURE_SIDE, 1, ImageFormat::Png);
        assert!(load_as("a.png", &widest, "a.png").is_ok());
        for (w, h) in [(MAX_PICTURE_SIDE + 1, 1), (1, MAX_PICTURE_SIDE + 1)] {
            let over = picture(w, h, ImageFormat::Png);
            assert_eq!(
                load_as("a.png", &over, "a.png"),
                Err(text::too_many_pixels(MAX_PICTURE_SIDE))
            );
        }
    }

    #[test]
    fn a_file_over_the_size_bound_is_refused_unread() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.png");
        std::fs::File::create(&path)
            .unwrap()
            .set_len(MAX_FILE_BYTES + 1)
            .unwrap();
        assert_eq!(load(&path, "a.png"), Err(text::replacement_too_big(65, 64)));
    }

    #[test]
    fn a_wav_must_be_pcm() {
        let pcm = wav(1, 2, 44_100, 16);
        assert_eq!(load_as("a.wav", &pcm, "audio/a.wav"), Ok(pcm));
        assert_eq!(
            load_as("a.wav", &wav(3, 1, 44_100, 32), "audio/a.wav"),
            Err(text::wav_not_pcm().into())
        );
    }

    #[test]
    fn a_radio_call_clip_must_be_16_bit_mono_24000() {
        let target = "audio/radio/cs/alpha.wav";
        assert!(load_as("a.wav", &wav(1, 1, 24_000, 16), target).is_ok());
        for wrong in [
            wav(1, 2, 24_000, 16),
            wav(1, 1, 44_100, 16),
            wav(1, 1, 24_000, 8),
        ] {
            assert_eq!(
                load_as("a.wav", &wrong, target),
                Err(text::wav_not_radio().into())
            );
            assert!(load_as("a.wav", &wrong, "audio/radio/line.wav").is_ok());
        }
    }

    #[test]
    fn the_game_files_list_keeps_replaceable_paths_once() {
        let list = "\u{feff}res://assets/a.png\r\n  assets/a.png.import  \nres://audio/b.wav.remap\n\
                    audio/c.OGG\n../d.png\nassets/model.glb\ndata/x.json\n\n";
        assert_eq!(
            parse_game_files(list).into_iter().collect::<Vec<_>>(),
            ["assets/a.png", "audio/b.wav", "audio/c.OGG"]
        );
    }
}
