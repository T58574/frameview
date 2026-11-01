//! Video decoding subsystem for BecomeImage.
//!
//! Provides hardware-to-software decoder fallback chain (`D3D12 -> D3D11 -> CUDA -> Software CPU`),
//! atomic watchdog stall monitoring with a strict 500ms timeout threshold, and background
//! thread isolation for video decoding pipelines.

pub mod error;
pub mod fallback;
pub mod fallback_driver;
pub mod generator;
pub mod pipeline;
pub mod watchdog;
pub mod wmf;

pub use error::VideoError;
pub use fallback::{
    DEFAULT_INITIAL_BACKEND, DecoderBackend, FallbackChain, FallbackError, FallbackRecord,
};
pub use fallback_driver::FallbackAnimatedDriver;
pub use generator::generate_animated_video_frame;
pub use pipeline::{
    DEFAULT_FRAME_BUFFER_CAPACITY, DEFAULT_FRAME_DURATION, PlaybackState, SimulatedDecoderDriver,
    VideoDecoderDriver, VideoFrame, VideoPipeline, VideoPipelineConfig,
};
pub use watchdog::{
    DEFAULT_MONITOR_TICK_INTERVAL, DEFAULT_WATCHDOG_TIMEOUT, Watchdog, WatchdogEvent,
};
#[cfg(windows)]
pub use wmf::WindowsMediaFoundationDriver;

/// Extracts the first video frame (poster) from a file.
///
/// On Windows, uses Windows Media Foundation (`IMFSourceReader`) with `MFVideoFormat_RGB32`.
/// On non-Windows or if hardware initialization fails, falls back to generating a procedural animated slate.
pub fn extract_first_frame(path: &std::path::Path) -> Result<VideoFrame, String> {
    #[cfg(windows)]
    {
        match WindowsMediaFoundationDriver::open(path) {
            Ok(mut driver) => match driver.decode_next_frame() {
                Ok(Some(frame)) => return Ok(frame),
                Ok(None) => tracing::warn!("Empty video stream in WindowsMediaFoundationDriver"),
                Err(e) => tracing::warn!("WindowsMediaFoundationDriver decode error: {e}"),
            },
            Err(e) => tracing::warn!("WindowsMediaFoundationDriver open error: {e}"),
        }
    }

    let mut fallback = FallbackAnimatedDriver::new(Some(path));
    fallback
        .decode_next_frame()?
        .ok_or_else(|| "Failed to generate fallback poster frame".to_string())
}
