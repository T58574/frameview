//! Image decoding, format detection, metadata extraction, and preload buffering for BecomeImage.

pub mod decoder;
pub mod error;
pub mod metadata;
pub mod preload;

pub use decoder::{DecodedImage, ImageDecoder, MAX_DIMENSION, MAX_PIXELS};
pub use error::CodecError;
pub use metadata::{ImageMetadata, MetadataExtractor};
pub use preload::PreloadBuffer;
