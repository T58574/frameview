//! Audio playback and navigation engine for BecomeImage.
//!
//! Provides thread-safe playback controllers, automotive skip state machine,
//! playlist management, audio stream decoding, and audio metadata extraction via Symphonia.

pub mod car_audio;
pub mod controller;
pub mod decoder;
pub mod error;
pub mod metadata;

pub use car_audio::{CarAudioAction, CarAudioStateMachine, DEFAULT_RESTART_THRESHOLD};
pub use controller::{
    AudioController, PlaybackState, PlaylistQueue, TransitionMode, VolumeControl, DEFAULT_VOLUME,
    MAX_VOLUME, MIN_VOLUME,
};
pub use decoder::AudioDecoder;
pub use error::AudioError;
pub use metadata::{
    extract_metadata, extract_metadata_from_bytes, extract_metadata_from_source, AudioMetadata,
    CoverArt,
};
