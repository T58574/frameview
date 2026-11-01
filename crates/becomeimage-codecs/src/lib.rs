//! Image decoding, format detection, metadata extraction, preload buffering,
//! directory scanning, and disk thumbnail caching for BecomeImage.

pub mod cache;
pub mod decoder;
pub mod error;
pub mod metadata;
pub mod preload;
pub mod scanner;
pub mod video_poster;

pub use cache::{CacheError, ThumbnailCache, ThumbnailRecord};
pub use decoder::{DecodedImage, ImageDecoder, MAX_DIMENSION, MAX_PIXELS};
pub use error::CodecError;
pub use metadata::{ImageMetadata, MetadataExtractor};
pub use preload::PreloadBuffer;
pub use scanner::{is_supported_extension, scan_directory, MediaCategory, MediaItem};
pub use video_poster::extract_video_poster;
