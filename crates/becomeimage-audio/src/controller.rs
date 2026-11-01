use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use parking_lot::{Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard};

use crate::car_audio::{CarAudioAction, CarAudioStateMachine, DEFAULT_RESTART_THRESHOLD};

/// Minimum allowed volume level.
pub const MIN_VOLUME: f32 = 0.0;
/// Maximum allowed volume level.
pub const MAX_VOLUME: f32 = 1.0;
/// Default initial volume level (100%).
pub const DEFAULT_VOLUME: f32 = 1.0;

/// Thread-safe volume control maintaining clamped level in [0.0, 1.0].
///
/// Uses an `AtomicU32` representation of `f32::to_bits` for lock-free atomic adjustments.
#[derive(Debug)]
pub struct VolumeControl {
    bits: AtomicU32,
}

impl Default for VolumeControl {
    fn default() -> Self {
        Self::new(DEFAULT_VOLUME)
    }
}

impl VolumeControl {
    /// Creates a new volume controller initialized to `initial` (clamped to [0.0, 1.0]).
    pub fn new(initial: f32) -> Self {
        let clamped = Self::clamp(initial);
        Self {
            bits: AtomicU32::new(clamped.to_bits()),
        }
    }

    #[inline]
    fn clamp(val: f32) -> f32 {
        if val.is_nan() || val < MIN_VOLUME {
            MIN_VOLUME
        } else if val > MAX_VOLUME {
            MAX_VOLUME
        } else {
            val
        }
    }

    /// Returns the current volume level in the range [0.0, 1.0].
    pub fn volume(&self) -> f32 {
        f32::from_bits(self.bits.load(Ordering::SeqCst))
    }

    /// Sets the volume level, clamping to [0.0, 1.0]. Returns the resulting clamped volume.
    pub fn set_volume(&self, volume: f32) -> f32 {
        let clamped = Self::clamp(volume);
        self.bits.store(clamped.to_bits(), Ordering::SeqCst);
        clamped
    }

    /// Atomically adjusts the volume by `delta`, clamping the result to [0.0, 1.0].
    ///
    /// Lock-free compare-and-swap loop prevents race conditions when multiple threads adjust volume.
    pub fn adjust_volume(&self, delta: f32) -> f32 {
        if delta.is_nan() {
            return self.volume();
        }
        let mut current_bits = self.bits.load(Ordering::SeqCst);
        loop {
            let current = f32::from_bits(current_bits);
            let new_val = Self::clamp(current + delta);
            match self.bits.compare_exchange_weak(
                current_bits,
                new_val.to_bits(),
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => return new_val,
                Err(actual) => current_bits = actual,
            }
        }
    }
}

/// Playback state of the audio engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaybackState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

impl PlaybackState {
    pub fn is_playing(&self) -> bool {
        matches!(self, Self::Playing)
    }

    pub fn is_paused(&self) -> bool {
        matches!(self, Self::Paused)
    }

    pub fn is_stopped(&self) -> bool {
        matches!(self, Self::Stopped)
    }
}

/// Playlist boundary transition strategy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransitionMode {
    /// Bounding: stops and clamps at index 0 on previous and index len - 1 on next.
    #[default]
    Bounding,
    /// Wrapping: wraps from 0 to len - 1 on previous, and from len - 1 to 0 on next.
    Wrapping,
}

/// Playlist queue managing tracks and current index transitions.
#[derive(Debug, Clone)]
pub struct PlaylistQueue<T = PathBuf> {
    items: Vec<T>,
    current_index: Option<usize>,
    mode: TransitionMode,
}

impl<T> Default for PlaylistQueue<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            current_index: None,
            mode: TransitionMode::Bounding,
        }
    }
}

impl<T> PlaylistQueue<T> {
    /// Creates an empty playlist queue with the given transition mode.
    pub fn new(mode: TransitionMode) -> Self {
        Self {
            items: Vec::new(),
            current_index: None,
            mode,
        }
    }

    /// Creates a playlist queue from existing items with the given transition mode.
    /// Sets `current_index` to 0 if the items list is not empty.
    pub fn from_items(items: Vec<T>, mode: TransitionMode) -> Self {
        let current_index = if items.is_empty() { None } else { Some(0) };
        Self {
            items,
            current_index,
            mode,
        }
    }

    /// Returns the number of items in the playlist.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns true if the playlist contains no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns the current transition mode.
    pub fn mode(&self) -> TransitionMode {
        self.mode
    }

    /// Sets the transition mode (Bounding or Wrapping).
    pub fn set_mode(&mut self, mode: TransitionMode) {
        self.mode = mode;
    }

    /// Returns a slice of all items in the playlist.
    pub fn items(&self) -> &[T] {
        &self.items
    }

    /// Returns the active track index, or None if the playlist is empty.
    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    /// Returns a reference to the active track item, or None if the playlist is empty.
    pub fn current_item(&self) -> Option<&T> {
        self.current_index.and_then(|i| self.items.get(i))
    }

    /// Sets the current track index if within bounds. Returns true on success.
    pub fn set_current_index(&mut self, index: usize) -> bool {
        if index < self.items.len() {
            self.current_index = Some(index);
            true
        } else {
            false
        }
    }

    /// Appends an item to the end of the playlist.
    pub fn push(&mut self, item: T) {
        self.items.push(item);
        if self.current_index.is_none() {
            self.current_index = Some(0);
        }
    }

    /// Clears the playlist.
    pub fn clear(&mut self) {
        self.items.clear();
        self.current_index = None;
    }

    /// Advances to the next track.
    ///
    /// - `TransitionMode::Wrapping`: Wraps from `len - 1` back to `0`.
    /// - `TransitionMode::Bounding`: Clamps at `len - 1`.
    ///
    /// Returns the updated track index, or None if the playlist is empty.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<usize> {
        if self.items.is_empty() {
            return None;
        }
        let next_idx = match self.current_index {
            None => 0,
            Some(curr) => match self.mode {
                TransitionMode::Wrapping => (curr + 1) % self.items.len(),
                TransitionMode::Bounding => (curr + 1).min(self.items.len() - 1),
            },
        };
        self.current_index = Some(next_idx);
        Some(next_idx)
    }

    /// Moves to the previous track.
    ///
    /// - `TransitionMode::Wrapping`: Wraps from `0` to `len - 1`.
    /// - `TransitionMode::Bounding`: Clamps at `0`.
    ///
    /// Returns the updated track index, or None if the playlist is empty.
    pub fn previous(&mut self) -> Option<usize> {
        if self.items.is_empty() {
            return None;
        }
        let prev_idx = match self.current_index {
            None => 0,
            Some(curr) => match self.mode {
                TransitionMode::Wrapping => {
                    if curr == 0 {
                        self.items.len() - 1
                    } else {
                        curr - 1
                    }
                }
                TransitionMode::Bounding => curr.saturating_sub(1),
            },
        };
        self.current_index = Some(prev_idx);
        Some(prev_idx)
    }
}

/// Thread-safe controller for audio playback state, volume, seeks, and playlist queue.
pub struct AudioController<T = PathBuf> {
    volume: VolumeControl,
    playback_state: RwLock<PlaybackState>,
    position: RwLock<Duration>,
    pending_seek: Mutex<Option<Duration>>,
    queue: RwLock<PlaylistQueue<T>>,
    car_nav: CarAudioStateMachine,
}

impl<T> Default for AudioController<T> {
    fn default() -> Self {
        Self::new(TransitionMode::Bounding)
    }
}

impl<T> AudioController<T> {
    /// Creates a new AudioController with the specified playlist transition mode.
    pub fn new(mode: TransitionMode) -> Self {
        Self {
            volume: VolumeControl::new(DEFAULT_VOLUME),
            playback_state: RwLock::new(PlaybackState::Stopped),
            position: RwLock::new(Duration::ZERO),
            pending_seek: Mutex::new(None),
            queue: RwLock::new(PlaylistQueue::new(mode)),
            car_nav: CarAudioStateMachine::new(DEFAULT_RESTART_THRESHOLD),
        }
    }

    /// Creates an AudioController with an initial playlist.
    pub fn with_playlist(items: Vec<T>, mode: TransitionMode) -> Self {
        Self {
            volume: VolumeControl::new(DEFAULT_VOLUME),
            playback_state: RwLock::new(PlaybackState::Stopped),
            position: RwLock::new(Duration::ZERO),
            pending_seek: Mutex::new(None),
            queue: RwLock::new(PlaylistQueue::from_items(items, mode)),
            car_nav: CarAudioStateMachine::new(DEFAULT_RESTART_THRESHOLD),
        }
    }

    // --- Volume Control ---

    /// Returns current volume in range [0.0, 1.0].
    pub fn volume(&self) -> f32 {
        self.volume.volume()
    }

    /// Sets volume clamped to [0.0, 1.0].
    pub fn set_volume(&self, volume: f32) -> f32 {
        self.volume.set_volume(volume)
    }

    /// Atomically adjusts volume by delta, clamped to [0.0, 1.0].
    pub fn adjust_volume(&self, delta: f32) -> f32 {
        self.volume.adjust_volume(delta)
    }

    // --- Playback State ---

    /// Returns the current playback state.
    pub fn playback_state(&self) -> PlaybackState {
        *self.playback_state.read()
    }

    /// Sets the playback state.
    pub fn set_playback_state(&self, state: PlaybackState) {
        *self.playback_state.write() = state;
    }

    /// Transitions state to `PlaybackState::Playing`.
    pub fn play(&self) {
        self.set_playback_state(PlaybackState::Playing);
    }

    /// Transitions state to `PlaybackState::Paused`.
    pub fn pause(&self) {
        self.set_playback_state(PlaybackState::Paused);
    }

    /// Transitions state to `PlaybackState::Stopped` and resets position to 0.
    pub fn stop(&self) {
        self.set_playback_state(PlaybackState::Stopped);
        self.set_position(Duration::ZERO);
    }

    /// Toggles between Playing and Paused. If Stopped, transitions to Playing.
    pub fn toggle_play_pause(&self) -> PlaybackState {
        let mut state = self.playback_state.write();
        let new_state = match *state {
            PlaybackState::Playing => PlaybackState::Paused,
            PlaybackState::Paused | PlaybackState::Stopped => PlaybackState::Playing,
        };
        *state = new_state;
        new_state
    }

    // --- Position & Seek ---

    /// Returns current playback position.
    pub fn position(&self) -> Duration {
        *self.position.read()
    }

    /// Updates current playback position.
    pub fn set_position(&self, position: Duration) {
        *self.position.write() = position;
    }

    /// Requests a seek to `target` position.
    pub fn request_seek(&self, target: Duration) {
        *self.pending_seek.lock() = Some(target);
    }

    /// Takes the pending seek request, clearing it from the queue.
    pub fn take_seek_request(&self) -> Option<Duration> {
        self.pending_seek.lock().take()
    }

    /// Returns true if there is a pending seek request.
    pub fn has_pending_seek(&self) -> bool {
        self.pending_seek.lock().is_some()
    }

    // --- Playlist Navigation ---

    /// Grants read-access to the underlying playlist queue.
    pub fn queue(&self) -> RwLockReadGuard<'_, PlaylistQueue<T>> {
        self.queue.read()
    }

    /// Grants write-access to the underlying playlist queue.
    pub fn queue_mut(&self) -> RwLockWriteGuard<'_, PlaylistQueue<T>> {
        self.queue.write()
    }

    /// Replaces the playlist items and sets transition mode.
    pub fn load_playlist(&self, items: Vec<T>, mode: TransitionMode) {
        *self.queue.write() = PlaylistQueue::from_items(items, mode);
        self.set_position(Duration::ZERO);
        *self.pending_seek.lock() = None;
    }

    /// Returns a clone of the active track, if any.
    pub fn current_track(&self) -> Option<T>
    where
        T: Clone,
    {
        self.queue.read().current_item().cloned()
    }

    /// Returns current track index.
    pub fn current_index(&self) -> Option<usize> {
        self.queue.read().current_index()
    }

    /// Transitions to the next playlist track.
    pub fn next_track(&self) -> Option<usize> {
        let idx = self.queue.write().next();
        self.set_position(Duration::ZERO);
        self.request_seek(Duration::ZERO);
        idx
    }

    /// Transitions to the previous playlist track.
    pub fn previous_track(&self) -> Option<usize> {
        let idx = self.queue.write().previous();
        self.set_position(Duration::ZERO);
        self.request_seek(Duration::ZERO);
        idx
    }

    /// Returns the car-audio navigation state machine.
    pub fn car_audio(&self) -> &CarAudioStateMachine {
        &self.car_nav
    }

    /// Handles a "previous track" button event using automotive car-audio logic:
    ///
    /// - If current position > 3.0s: seeks back to 0.0s (restarts track).
    /// - If current position <= 3.0s: jumps to the previous track index in the playlist.
    pub fn handle_previous(&self) -> CarAudioAction {
        let pos = self.position();
        let action = self.car_nav.on_previous(pos);
        match action {
            CarAudioAction::Seek(target) => {
                self.request_seek(target);
                self.set_position(target);
            }
            CarAudioAction::PreviousTrack => {
                self.previous_track();
            }
            CarAudioAction::NextTrack => {}
        }
        action
    }

    /// Handles a "next track" button event. Advances to the next playlist track.
    pub fn handle_next(&self) -> CarAudioAction {
        self.next_track();
        self.car_nav.on_next()
    }
}
