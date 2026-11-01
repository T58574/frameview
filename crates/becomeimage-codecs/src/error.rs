use thiserror::Error;

#[derive(Debug, Error)]
pub enum CodecError {
    #[error("I/O error during image operation: {0}")]
    Io(#[from] std::io::Error),
    #[error("Image format error: {0}")]
    Image(#[from] image::ImageError),
    #[error("Image dimensions exceed safety limit ({width}x{height} > max allowed)")]
    ExceedsDimensionLimit { width: u32, height: u32 },
    #[error("Unsupported image format: {0}")]
    UnsupportedFormat(String),
}
