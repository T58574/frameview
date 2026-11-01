use crate::error::CodecError;
use image::{GenericImageView, ImageFormat, ImageReader};
use std::io::Cursor;
use std::path::Path;

pub const MAX_DIMENSION: u32 = 32_768;
pub const MAX_PIXELS: u64 = 100_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba8: Vec<u8>,
    pub delay_ms: Option<u32>,
}

pub struct ImageDecoder;

impl ImageDecoder {
    pub fn check_dimensions_safety(width: u32, height: u32) -> Result<(), CodecError> {
        if width > MAX_DIMENSION || height > MAX_DIMENSION || (width as u64 * height as u64) > MAX_PIXELS {
            return Err(CodecError::ExceedsDimensionLimit { width, height });
        }
        Ok(())
    }

    pub fn decode_bytes(bytes: &[u8], extension_hint: Option<&str>) -> Result<DecodedImage, CodecError> {
        let mut reader = ImageReader::new(Cursor::new(bytes));

        if let Some(ext) = extension_hint
            && let Some(format) = ImageFormat::from_extension(ext)
        {
            reader.set_format(format);
        }

        if reader.format().is_none() {
            reader = reader.with_guessed_format()?;
        }

        let dynamic_image = reader.decode()?;
        let (width, height) = dynamic_image.dimensions();
        Self::check_dimensions_safety(width, height)?;

        let rgba = dynamic_image.to_rgba8();
        Ok(DecodedImage {
            width,
            height,
            rgba8: rgba.into_raw(),
            delay_ms: None,
        })
    }

    pub fn decode_file<P: AsRef<Path>>(path: P) -> Result<DecodedImage, CodecError> {
        let bytes = std::fs::read(&path)?;
        let ext = path.as_ref().extension().and_then(|s| s.to_str());
        Self::decode_bytes(&bytes, ext)
    }

    pub fn decode_thumbnail_bytes(
        bytes: &[u8],
        extension_hint: Option<&str>,
        max_dimension: u32,
    ) -> Result<DecodedImage, CodecError> {
        let mut reader = ImageReader::new(Cursor::new(bytes));

        if let Some(ext) = extension_hint
            && let Some(format) = ImageFormat::from_extension(ext)
        {
            reader.set_format(format);
        }

        if reader.format().is_none() {
            reader = reader.with_guessed_format()?;
        }

        let dynamic_image = reader.decode()?;
        let (orig_w, orig_h) = dynamic_image.dimensions();
        Self::check_dimensions_safety(orig_w, orig_h)?;

        let thumb = dynamic_image.thumbnail(max_dimension.max(32), max_dimension.max(32));
        let (width, height) = thumb.dimensions();
        let rgba = thumb.to_rgba8();

        Ok(DecodedImage {
            width,
            height,
            rgba8: rgba.into_raw(),
            delay_ms: None,
        })
    }

    pub fn decode_thumbnail_file<P: AsRef<Path>>(
        path: P,
        max_dimension: u32,
    ) -> Result<DecodedImage, CodecError> {
        let bytes = std::fs::read(&path)?;
        let ext = path.as_ref().extension().and_then(|s| s.to_str());
        Self::decode_thumbnail_bytes(&bytes, ext, max_dimension)
    }
}
