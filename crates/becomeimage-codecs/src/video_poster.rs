//! Video poster and thumbnail extraction using Windows Media Foundation and procedural fallback.

use std::path::Path;
use std::time::Duration;

use crate::decoder::DecodedImage;
use crate::error::CodecError;

/// Extracts the opening video frame (poster) and downscales it to `max_dimension`.
///
/// On Windows, extracts the first frame using Windows Media Foundation (`IMFSourceReader`) with `MFVideoFormat_RGB32`.
/// On non-Windows or if decoding fails, generates a high-contrast procedural video slate with film reel borders.
pub fn extract_video_poster<P: AsRef<Path>>(
    path: P,
    max_dimension: u32,
) -> Result<DecodedImage, CodecError> {
    let p = path.as_ref();
    let target = max_dimension.max(32);

    match becomeimage_video::extract_first_frame(p) {
        Ok(frame) => {
            if let Some(img) = image::RgbaImage::from_raw(frame.width, frame.height, frame.rgba) {
                let thumb = image::imageops::thumbnail(&img, target, target);
                let (w, h) = thumb.dimensions();
                Ok(DecodedImage {
                    width: w,
                    height: h,
                    rgba8: thumb.into_raw(),
                    delay_ms: None,
                })
            } else {
                // Buffer dimension mismatch: generate high-contrast fallback
                generate_fallback_poster(p, target)
            }
        }
        Err(e) => {
            tracing::warn!(error = %e, path = %p.display(), "First frame extraction failed; generating procedural slate");
            generate_fallback_poster(p, target)
        }
    }
}

/// Generates a high-contrast procedural video slate thumbnail with film reel borders.
fn generate_fallback_poster(path: &Path, target: u32) -> Result<DecodedImage, CodecError> {
    let width = target;
    // 16:9 aspect ratio standard for video slates
    let height = ((target as u64 * 9) / 16).max(32) as u32;

    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Video");

    let rgba = becomeimage_video::generate_animated_video_frame(
        width,
        height,
        Duration::ZERO,
        Duration::from_secs(120),
        filename,
    );

    Ok(DecodedImage {
        width,
        height,
        rgba8: rgba,
        delay_ms: None,
    })
}
