use std::time::Duration;

/// Standard automotive audio navigation threshold: 3.0 seconds.
///
/// If playback position is greater than 3.0 seconds, pressing "previous" restarts
/// the current track from 0.0s. If at or under 3.0 seconds, pressing "previous" jumps
/// to the previous track in the playlist.
pub const DEFAULT_RESTART_THRESHOLD: Duration = Duration::from_millis(3000);

/// Action resulting from user track navigation input (e.g. Previous/Next buttons).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarAudioAction {
    /// Seek to specified position within current track (Duration::ZERO to restart track).
    Seek(Duration),
    /// Switch to previous track in playlist queue.
    PreviousTrack,
    /// Switch to next track in playlist queue.
    NextTrack,
}

impl CarAudioAction {
    /// Action to restart the current track (seek to 0.0s).
    pub const RESTART: Self = Self::Seek(Duration::ZERO);

    /// Checks if this action represents restarting the current track (seek to 0).
    pub fn is_restart(&self) -> bool {
        matches!(self, Self::Seek(d) if *d == Duration::ZERO)
    }

    /// Checks if this action represents navigating to the previous track.
    pub fn is_previous_track(&self) -> bool {
        matches!(self, Self::PreviousTrack)
    }

    /// Checks if this action represents navigating to the next track.
    pub fn is_next_track(&self) -> bool {
        matches!(self, Self::NextTrack)
    }
}

/// Car-audio track navigation state machine.
///
/// Implements standard automotive head-unit track skip logic:
/// - When playback position is > 3.0s, pressing "previous" seeks to 0 (restarts track).
/// - When playback position is <= 3.0s, pressing "previous" switches to the previous playlist index.
/// - Pressing "next" always moves to the next playlist index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarAudioStateMachine {
    threshold: Duration,
}

impl Default for CarAudioStateMachine {
    fn default() -> Self {
        Self::new(DEFAULT_RESTART_THRESHOLD)
    }
}

impl CarAudioStateMachine {
    /// Creates a new state machine with the specified elapsed time restart threshold.
    pub fn new(threshold: Duration) -> Self {
        Self { threshold }
    }

    /// Returns the restart threshold duration.
    pub fn threshold(&self) -> Duration {
        self.threshold
    }

    /// Updates the restart threshold duration.
    pub fn set_threshold(&mut self, threshold: Duration) {
        self.threshold = threshold;
    }

    /// Evaluates a "previous track" user command given the current playback position.
    ///
    /// - If `current_position > threshold` (> 3.0s): returns `CarAudioAction::Seek(Duration::ZERO)`.
    /// - If `current_position <= threshold` (<= 3.0s): returns `CarAudioAction::PreviousTrack`.
    pub fn on_previous(&self, current_position: Duration) -> CarAudioAction {
        if current_position > self.threshold {
            CarAudioAction::Seek(Duration::ZERO)
        } else {
            CarAudioAction::PreviousTrack
        }
    }

    /// Evaluates a "next track" user command. Always returns `CarAudioAction::NextTrack`.
    pub fn on_next(&self) -> CarAudioAction {
        CarAudioAction::NextTrack
    }
}
