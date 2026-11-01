use thiserror::Error;

/// Errors that can occur during audio operations, metadata extraction, or playback control.
#[derive(Debug, Error)]
pub enum AudioError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Audio format/codec error: {0}")]
    Symphonia(#[from] symphonia::core::errors::Error),

    #[error("No supported audio tracks found")]
    NoSupportedAudioTrack,

    #[error("Track index {requested} out of bounds (playlist length: {total})")]
    IndexOutOfBounds { requested: usize, total: usize },

    #[error("Unsupported audio format or container")]
    UnsupportedFormat,

    #[error("Seek error: {0}")]
    SeekFailed(String),
}
