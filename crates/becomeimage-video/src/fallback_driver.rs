//! Smooth animated fallback video decoder driver for cross-platform support and testing.

use std::path::{Path, PathBuf};
use std::time::Duration;
use tracing::info;

use crate::fallback::{DEFAULT_INITIAL_BACKEND, DecoderBackend};
use crate::generator::generate_animated_video_frame;
use crate::pipeline::{
    DEFAULT_FRAME_DURATION, DEFAULT_FRAME_HEIGHT, DEFAULT_FRAME_WIDTH, VideoDecoderDriver,
    VideoFrame,
};

/// Fallback video decoder driver that generates smooth animated moving video frames.
pub struct FallbackAnimatedDriver {
    current_backend: DecoderBackend,
    position: Duration,
    total_duration: Option<Duration>,
    frame_duration: Duration,
    width: u32,
    height: u32,
    file_path: Option<PathBuf>,
    pending_stall: Option<Duration>,
    pending_error: Option<String>,
}

impl FallbackAnimatedDriver {
    /// Creates a fallback driver for an optional file path.
    #[must_use]
    pub fn new(path: Option<&Path>) -> Self {
        Self {
            current_backend: DEFAULT_INITIAL_BACKEND,
            position: Duration::ZERO,
            total_duration: Some(Duration::from_secs(120)),
            frame_duration: DEFAULT_FRAME_DURATION,
            width: DEFAULT_FRAME_WIDTH,
            height: DEFAULT_FRAME_HEIGHT,
            file_path: path.map(Path::to_path_buf),
            pending_stall: None,
            pending_error: None,
        }
    }

    /// Schedules an artificial stall.
    pub fn schedule_stall(&mut self, duration: Duration) {
        self.pending_stall = Some(duration);
    }

    /// Schedules an artificial decode error.
    pub fn schedule_error(&mut self, message: impl Into<String>) {
        self.pending_error = Some(message.into());
    }
}

impl Default for FallbackAnimatedDriver {
    fn default() -> Self {
        Self::new(None)
    }
}

impl VideoDecoderDriver for FallbackAnimatedDriver {
    fn init(&mut self, backend: DecoderBackend) -> Result<(), String> {
        self.current_backend = backend;
        info!(backend = %backend, "Fallback animated video driver initialized");
        Ok(())
    }

    fn decode_next_frame(&mut self) -> Result<Option<VideoFrame>, String> {
        if let Some(stall) = self.pending_stall.take() {
            std::thread::sleep(stall);
        }

        if let Some(err) = self.pending_error.take() {
            return Err(err);
        }

        if let Some(total) = self.total_duration
            && self.position >= total
        {
            return Ok(None);
        }

        let frame_ts = self.position;
        self.position += self.frame_duration;

        let label = self
            .file_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("Video");

        let total = self.total_duration.unwrap_or(Duration::from_secs(120));
        let rgba = generate_animated_video_frame(self.width, self.height, frame_ts, total, label);

        Ok(Some(VideoFrame {
            width: self.width,
            height: self.height,
            timestamp: frame_ts,
            duration: Some(self.frame_duration),
            rgba,
            backend: self.current_backend,
        }))
    }

    fn seek(&mut self, target: Duration) -> Result<(), String> {
        self.position = target;
        Ok(())
    }

    fn duration(&self) -> Option<Duration> {
        self.total_duration
    }
}
