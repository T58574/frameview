//! Error types for video decoding and playback pipeline.

use crate::fallback::FallbackError;
use thiserror::Error;

/// Errors occurring within the video subsystem.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum VideoError {
    /// Background decoding worker thread has terminated.
    #[error("background video worker thread is not running")]
    WorkerTerminated,

    /// Command failed to be sent to background worker.
    #[error("failed to dispatch command to video worker: {0}")]
    CommandDispatch(String),

    /// Decoder driver encountered an unrecoverable failure.
    #[error("decoder driver failure: {0}")]
    DriverFailure(String),

    /// Fallback chain failure.
    #[error("decoder fallback error: {0}")]
    Fallback(#[from] FallbackError),
}
