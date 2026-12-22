//! The selected pilot's `portrait.png`: read from its folder, decoded once, and drawn above the model.

use ndiv_mod_manager::text;
use std::fs;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use eframe::egui::{
    self, Color32, FontId, Rect, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, pos2,
    vec2,
};
use ndiv_mod_manager::pilots::Pilot;

use super::theme::Palette;

/// The game's portraits are 244 × 250. The preview shows them at half size so the model keeps room.
pub const DISPLAY_HEIGHT: f32 = 125.0;
/// Space around the image inside its frame.
pub const SLOT_PAD: f32 = 8.0;
/// Height of a frame that holds a message instead of an image.
pub const MESSAGE_SLOT: f32 = 92.0;

const MAX_SIDE: u32 = 2048;
const MAX_ALLOC: u64 = 64 * 1024 * 1024;
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortraitError {
    Unreadable,
    TooLarge,
    Invalid,
}

impl PortraitError {
    fn message(self) -> &'static str {
        match self {
            Self::Unreadable => text::portrait_unreadable(),
            Self::TooLarge => text::portrait_too_large(),
            Self::Invalid => text::portrait_invalid(),
        }
    }
}

pub enum PortraitState {
    NoFolder,
    Missing,
    Failed(PortraitError),
    Ready { texture: TextureHandle, aspect: f32 },
}

#[derive(Clone, PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
}

#[derive(Clone, PartialEq, Eq)]
enum Source {
    NoFolder,
    /// `file` is `None` while `portrait.png` does not exist or is not a file.
    Folder {
        path: PathBuf,
        file: Option<Stamp>,
    },
}

impl Source {
    fn of(pilot: &Pilot) -> Self {
        let Some(path) = pilot.portrait_path() else {
            return Self::NoFolder;
        };
        let file = fs::metadata(&path)
            .ok()
            .filter(|m| m.is_file())
            .map(|m| Stamp {
                len: m.len(),
                modified: m.modified().ok(),
            });
        Self::Folder { path, file }
    }
}

struct Shown {
    key: String,
    source: Source,
    state: PortraitState,
}

/// What the panel remembers about the selected pilot's portrait between frames.
#[derive(Default)]
pub struct PortraitPreview {
    shown: Option<Shown>,
}

impl PortraitPreview {
    pub fn clear(&mut self) {
        self.shown = None;
    }

    /// Loads the portrait when the pilot, file, or file details changed.
    pub fn sync(&mut self, key: &str, pilot: &Pilot, ctx: &egui::Context) {
        let source = Source::of(pilot);
        if self
            .shown
            .as_ref()
            .is_some_and(|s| s.key == key && s.source == source)
        {
            return;
        }
        let state = match &source {
            Source::NoFolder => PortraitState::NoFolder,
            Source::Folder { file: None, .. } => PortraitState::Missing,
            Source::Folder {
                path,
                file: Some(_),
            } => match read_portrait(path) {
                Ok(image) => {
                    let aspect = image.width() as f32 / image.height().max(1) as f32;
                    let texture = ctx.load_texture(
                        format!("portrait {}", path.display()),
                        image,
                        TextureOptions::LINEAR,
                    );
                    PortraitState::Ready { texture, aspect }
                }
                Err(e) => PortraitState::Failed(e),
            },
        };
        self.shown = Some(Shown {
            key: key.to_owned(),
            source,
            state,
        });
    }

    pub fn state(&self) -> Option<&PortraitState> {
        self.shown.as_ref().map(|s| &s.state)
    }

    pub fn has_image(&self) -> bool {
        matches!(self.state(), Some(PortraitState::Ready { .. }))
    }
}

fn read_portrait(path: &Path) -> Result<egui::ColorImage, PortraitError> {
    let meta = fs::metadata(path).map_err(|_| PortraitError::Unreadable)?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(PortraitError::TooLarge);
    }
    let file = fs::File::open(path).map_err(|_| PortraitError::Unreadable)?;
    let mut reader = image::ImageReader::with_format(BufReader::new(file), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_ALLOC);
    reader.limits(limits);
    let image = reader.decode().map_err(|e| match e {
        image::ImageError::Limits(_) => PortraitError::TooLarge,
        _ => PortraitError::Invalid,
    })?;
    let rgba = image.to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

/// Draws the image, or the reason there isn't one, in a centred frame of `slot_height`.
pub fn show(ui: &mut egui::Ui, state: Option<&PortraitState>, image_height: f32, slot_height: f32) {
    let pal = Palette::of(ui);
    let full_width = ui.available_width();
    let max_slot_width = (full_width - 16.0).max(120.0);
    let (row, _) = ui.allocate_exact_size(vec2(full_width, slot_height), Sense::hover());
    let painter = ui.painter();

    if let Some(PortraitState::Ready { texture, aspect }) = state {
        let max_image_width = (max_slot_width - 2.0 * SLOT_PAD).max(1.0);
        let mut size = vec2(image_height * aspect, image_height);
        if size.x > max_image_width {
            size *= max_image_width / size.x;
        }
        let slot_width = (size.x + 2.0 * SLOT_PAD).min(max_slot_width);
        let slot = Rect::from_center_size(row.center(), vec2(slot_width, slot_height));
        painter.rect(
            slot,
            4.0,
            pal.stripe,
            Stroke::new(1.0, pal.line),
            StrokeKind::Inside,
        );
        let image = Rect::from_center_size(slot.center(), size);
        painter.image(
            texture.id(),
            image,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        return;
    }

    let (message, color) = match state {
        Some(PortraitState::NoFolder) => (text::portrait_no_folder(), pal.dim),
        Some(PortraitState::Failed(e)) => (e.message(), pal.danger),
        _ => (text::portrait_missing(), pal.dim),
    };
    let slot_width = max_slot_width.min(320.0);
    let slot = Rect::from_center_size(row.center(), vec2(slot_width, slot_height));
    painter.rect(
        slot,
        4.0,
        pal.stripe,
        Stroke::new(1.0, pal.line),
        StrokeKind::Inside,
    );
    let galley = painter.layout(
        message.to_owned(),
        FontId::proportional(12.0),
        color,
        slot_width - 20.0,
    );
    painter.galley(slot.center() - galley.size() / 2.0, galley, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(path: &Path, width: u32, height: u32) {
        image::RgbaImage::from_pixel(width, height, image::Rgba([10, 20, 30, 128]))
            .save(path)
            .unwrap();
    }

    #[test]
    fn a_png_keeps_its_size_and_alpha() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("portrait.png");
        png(&path, 3, 2);

        let image = read_portrait(&path).unwrap();
        assert_eq!((image.width(), image.height()), (3, 2));
        assert_eq!(
            image.pixels()[0],
            Color32::from_rgba_unmultiplied(10, 20, 30, 128)
        );
    }

    #[test]
    fn corrupt_and_non_png_files_are_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let corrupt = tmp.path().join("corrupt.png");
        fs::write(&corrupt, b"not a png").unwrap();
        assert_eq!(read_portrait(&corrupt).unwrap_err(), PortraitError::Invalid);

        let jpeg = tmp.path().join("jpeg.png");
        let mut bytes = Vec::new();
        let mut cursor = std::io::Cursor::new(&mut bytes);
        image::DynamicImage::ImageRgb8(image::RgbImage::new(2, 2))
            .write_to(&mut cursor, image::ImageFormat::Jpeg)
            .unwrap();
        fs::write(&jpeg, bytes).unwrap();
        assert_eq!(read_portrait(&jpeg).unwrap_err(), PortraitError::Invalid);
    }

    #[test]
    fn an_oversized_png_is_rejected_before_it_is_drawn() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("wide.png");
        png(&path, MAX_SIDE + 1, 1);
        assert_eq!(read_portrait(&path).unwrap_err(), PortraitError::TooLarge);
    }

    #[test]
    fn a_file_over_the_size_cap_is_refused_before_decoding() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("big.png");
        let file = fs::File::create(&path).unwrap();
        file.set_len(MAX_FILE_BYTES + 1).unwrap();
        drop(file);
        assert_eq!(read_portrait(&path).unwrap_err(), PortraitError::TooLarge);

        let good = tmp.path().join("good.png");
        png(&good, 3, 2);
        let mut bytes = fs::read(&good).unwrap();
        bytes.truncate(bytes.len() / 2);
        let cut = tmp.path().join("cut.png");
        fs::write(&cut, bytes).unwrap();
        assert_eq!(read_portrait(&cut).unwrap_err(), PortraitError::Invalid);
    }

    #[test]
    fn an_unreadable_path_is_reported() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(
            read_portrait(&tmp.path().join("missing.png")).unwrap_err(),
            PortraitError::Unreadable
        );
    }
}
