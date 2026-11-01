//! Video decoding subsystem for BecomeImage.
//!
//! Provides hardware-to-software decoder fallback chain (`D3D12 -> D3D11 -> CUDA -> Software CPU`),
//! atomic watchdog stall monitoring with a strict 500ms timeout threshold, and background
//! thread isolation for video decoding pipelines.

pub mod error;
pub mod fallback;
pub mod pipeline;
pub mod watchdog;

pub use error::VideoError;
pub use fallback::{
    DEFAULT_INITIAL_BACKEND, DecoderBackend, FallbackChain, FallbackError, FallbackRecord,
};
pub use pipeline::{
    DEFAULT_FRAME_BUFFER_CAPACITY, DEFAULT_FRAME_DURATION, PlaybackState, SimulatedDecoderDriver,
    VideoDecoderDriver, VideoFrame, VideoPipeline, VideoPipelineConfig,
};
pub use watchdog::{
    DEFAULT_MONITOR_TICK_INTERVAL, DEFAULT_WATCHDOG_TIMEOUT, Watchdog, WatchdogEvent,
};
