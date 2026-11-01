use image::ImageReader;
use std::io::Cursor;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImageMetadata {
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub date_taken: Option<String>,
    pub camera_model: Option<String>,
    pub software: Option<String>,
    pub orientation: Option<u32>,
}

pub struct MetadataExtractor;

impl MetadataExtractor {
    pub fn extract(bytes: &[u8], extension_hint: Option<&str>) -> ImageMetadata {
        let mut meta = ImageMetadata::default();

        if let Ok(reader) = ImageReader::new(Cursor::new(bytes)).with_guessed_format() {
            if let Some(fmt) = reader.format() {
                meta.format = format!("{fmt:?}");
            }
            if let Ok((w, h)) = reader.into_dimensions() {
                meta.width = w;
                meta.height = h;
            }
        }

        if meta.format.is_empty() {
            meta.format = extension_hint.unwrap_or("unknown").to_uppercase();
        }

        meta
    }
}
