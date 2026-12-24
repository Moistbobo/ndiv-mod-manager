//! Format-limited image decoding for files that come with a mod.

use std::io::Cursor;

/// Largest width or height a picture may have.
pub const MAX_SIDE: u32 = 2048;
/// Largest number of bytes the decoded image may allocate.
pub const MAX_ALLOC: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureError {
    TooLarge,
    Invalid,
}

pub fn decode(bytes: &[u8], format: image::ImageFormat) -> Result<image::RgbaImage, PictureError> {
    decode_within(bytes, format, MAX_SIDE, MAX_ALLOC).map(|image| image.to_rgba8())
}

/// Like `decode`, with the caller's own limits.
pub fn decode_within(
    bytes: &[u8],
    format: image::ImageFormat,
    max_side: u32,
    max_alloc: u64,
) -> Result<image::DynamicImage, PictureError> {
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(max_side);
    limits.max_image_height = Some(max_side);
    limits.max_alloc = Some(max_alloc);
    reader.limits(limits);
    reader.decode().map_err(|e| match e {
        image::ImageError::Limits(_) => PictureError::TooLarge,
        _ => PictureError::Invalid,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = Vec::new();
        image::RgbaImage::from_pixel(width, height, image::Rgba([10, 20, 30, 128]))
            .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    fn jpeg() -> Vec<u8> {
        let mut out = Vec::new();
        image::DynamicImage::ImageRgb8(image::RgbImage::new(2, 2))
            .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Jpeg)
            .unwrap();
        out
    }

    #[test]
    fn a_png_keeps_its_size_and_alpha() {
        let image = decode(&png(3, 2), image::ImageFormat::Png).unwrap();
        assert_eq!((image.width(), image.height()), (3, 2));
        assert_eq!(image.get_pixel(0, 0).0, [10, 20, 30, 128]);
    }

    #[test]
    fn a_jpeg_decodes_as_jpeg() {
        let image = decode(&jpeg(), image::ImageFormat::Jpeg).unwrap();
        assert_eq!((image.width(), image.height()), (2, 2));
    }

    #[test]
    fn corrupt_and_wrong_format_bytes_are_rejected() {
        assert_eq!(
            decode(b"not a png", image::ImageFormat::Png).unwrap_err(),
            PictureError::Invalid
        );
        assert_eq!(
            decode(&jpeg(), image::ImageFormat::Png).unwrap_err(),
            PictureError::Invalid
        );
        assert_eq!(
            decode(&png(1, 1), image::ImageFormat::Jpeg).unwrap_err(),
            PictureError::Invalid
        );
    }

    #[test]
    fn an_oversized_image_is_rejected() {
        assert_eq!(
            decode(&png(MAX_SIDE + 1, 1), image::ImageFormat::Png).unwrap_err(),
            PictureError::TooLarge
        );
    }
}
