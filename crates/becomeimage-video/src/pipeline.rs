//! Video controller and pipeline abstraction with background worker isolation.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, TrySendError, bounded};
use parking_lot::Mutex;
use tracing::{error, info, warn};

use crate::error::VideoError;
use crate::fallback::{DEFAULT_INITIAL_BACKEND, DecoderBackend, FallbackChain, FallbackError};
use crate::watchdog::{DEFAULT_WATCHDOG_TIMEOUT, Watchdog};

/// Default capacity for the decoded video frame buffer queue.
pub const DEFAULT_FRAME_BUFFER_CAPACITY: usize = 16;

/// Default frame duration for 30 FPS playback (approx 33.33ms).
pub const DEFAULT_FRAME_DURATION: Duration = Duration::from_millis(33);

/// Internal worker loop polling timeout.
pub const WORKER_TICK_INTERVAL: Duration = Duration::from_millis(5);

/// Default synthetic frame width in pixels.
pub const DEFAULT_FRAME_WIDTH: u32 = 1280;

/// Default synthetic frame height in pixels.
pub const DEFAULT_FRAME_HEIGHT: u32 = 720;

/// Video frame delivered to the rendering context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFrame {
    /// Frame width in pixels.
    pub width: u32,
    /// Frame height in pixels.
    pub height: u32,
    /// Presentation timestamp of the frame.
    pub timestamp: Duration,
    /// Duration this frame should be displayed.
    pub duration: Option<Duration>,
    /// Raw RGBA8 pixel bytes.
    pub rgba: Vec<u8>,
    /// Decoder backend that decoded this frame.
    pub backend: DecoderBackend,
}

/// State of the video playback pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    /// Playback is stopped and position is at start or end.
    Stopped,
    /// Video is actively playing and decoding frames.
    Playing,
    /// Video playback is paused at the current position.
    Paused,
}

/// Configuration options for the video pipeline.
#[derive(Debug, Clone)]
pub struct VideoPipelineConfig {
    /// Hard timeout threshold for watchdog stall detection.
    pub watchdog_timeout: Duration,
    /// Capacity of the frame delivery queue.
    pub frame_buffer_capacity: usize,
    /// Starting decoder backend in priority hierarchy.
    pub initial_backend: DecoderBackend,
}

impl Default for VideoPipelineConfig {
    fn default() -> Self {
        Self {
            watchdog_timeout: DEFAULT_WATCHDOG_TIMEOUT,
            frame_buffer_capacity: DEFAULT_FRAME_BUFFER_CAPACITY,
            initial_backend: DEFAULT_INITIAL_BACKEND,
        }
    }
}

/// Trait abstracting the low-level video decoder backend (e.g. GStreamer or synthetic mock).
pub trait VideoDecoderDriver: Send + 'static {
    /// Initialize or transition the decoder to a given backend.
    fn init(&mut self, backend: DecoderBackend) -> Result<(), String>;
    /// Decode the next frame from the stream. Returns `Ok(None)` on stream termination.
    fn decode_next_frame(&mut self) -> Result<Option<VideoFrame>, String>;
    /// Seek stream to the specified timestamp.
    fn seek(&mut self, target: Duration) -> Result<(), String>;
    /// Returns total stream duration if available.
    fn duration(&self) -> Option<Duration>;
}

/// Built-in simulated decoder driver for testing and systems lacking native GStreamer.
pub struct SimulatedDecoderDriver {
    current_backend: DecoderBackend,
    position: Duration,
    total_duration: Option<Duration>,
    frame_duration: Duration,
    width: u32,
    height: u32,
    pending_stall: Option<Duration>,
    pending_error: Option<String>,
}

impl SimulatedDecoderDriver {
    /// Creates a simulated decoder driver with 30-minute synthetic video duration.
    #[must_use]
    pub fn new() -> Self {
        Self {
            current_backend: DEFAULT_INITIAL_BACKEND,
            position: Duration::ZERO,
            total_duration: Some(Duration::from_secs(1800)),
            frame_duration: DEFAULT_FRAME_DURATION,
            width: DEFAULT_FRAME_WIDTH,
            height: DEFAULT_FRAME_HEIGHT,
            pending_stall: None,
            pending_error: None,
        }
    }

    /// Schedules an artificial stall on the next decode call.
    pub fn schedule_stall(&mut self, duration: Duration) {
        self.pending_stall = Some(duration);
    }

    /// Schedules an artificial decode error on the next decode call.
    pub fn schedule_error(&mut self, message: impl Into<String>) {
        self.pending_error = Some(message.into());
    }
}

impl Default for SimulatedDecoderDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl VideoDecoderDriver for SimulatedDecoderDriver {
    fn init(&mut self, backend: DecoderBackend) -> Result<(), String> {
        self.current_backend = backend;
        info!(backend = %backend, "Simulated decoder driver initialized on backend");
        Ok(())
    }

    fn decode_next_frame(&mut self) -> Result<Option<VideoFrame>, String> {
        if let Some(stall) = self.pending_stall.take() {
            thread::sleep(stall);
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

        let rgba = crate::generator::generate_animated_video_frame(
            self.width,
            self.height,
            frame_ts,
            self.total_duration.unwrap_or(Duration::from_secs(1800)),
            "Simulated",
        );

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

enum PipelineCommand {
    Play,
    Pause,
    Seek(Duration),
    Stop,
    InjectStall(Duration),
    InjectError(String),
}

/// Video playback pipeline orchestrating background decoding, fallback transitions, and watchdog monitoring.
pub struct VideoPipeline {
    command_tx: Sender<PipelineCommand>,
    state: Arc<Mutex<PlaybackState>>,
    current_position: Arc<Mutex<Duration>>,
    stream_duration: Arc<Mutex<Option<Duration>>>,
    fallback_chain: Arc<Mutex<FallbackChain>>,
    watchdog: Arc<Watchdog>,
    is_running: Arc<AtomicBool>,
    worker_thread: Option<JoinHandle<()>>,
}

impl VideoPipeline {
    /// Creates a video pipeline with default configuration and simulated decoder driver.
    pub fn new(config: VideoPipelineConfig) -> Result<(Self, Receiver<VideoFrame>), VideoError> {
        Self::with_driver(config, SimulatedDecoderDriver::new())
    }

    /// Opens a video file using the native hardware driver on Windows (MFVideoFormat_RGB32),
    /// or smooth animated fallback generator on non-Windows / fallback.
    pub fn open_file(
        path: impl AsRef<std::path::Path>,
        config: VideoPipelineConfig,
    ) -> Result<(Self, Receiver<VideoFrame>), VideoError> {
        let path_ref = path.as_ref();
        #[cfg(windows)]
        {
            match crate::wmf::WindowsMediaFoundationDriver::open(path_ref) {
                Ok(driver) => return Self::with_driver(config, driver),
                Err(e) => {
                    warn!(error = %e, "Native Windows Media Foundation driver open failed, falling back to animated driver");
                }
            }
        }
        Self::with_driver(
            config,
            crate::fallback_driver::FallbackAnimatedDriver::new(Some(path_ref)),
        )
    }

    /// Creates a video pipeline with a custom decoder driver.
    pub fn with_driver<D: VideoDecoderDriver>(
        config: VideoPipelineConfig,
        mut driver: D,
    ) -> Result<(Self, Receiver<VideoFrame>), VideoError> {
        let (cmd_tx, cmd_rx) = bounded::<PipelineCommand>(32);
        let (frame_tx, frame_rx) = bounded::<VideoFrame>(config.frame_buffer_capacity);

        let fallback_chain = Arc::new(Mutex::new(FallbackChain::with_initial_backend(
            config.initial_backend,
        )));
        let (watchdog_instance, _watchdog_rx) =
            Watchdog::with_fallback_chain(config.watchdog_timeout, Arc::clone(&fallback_chain));
        let watchdog = Arc::new(watchdog_instance);

        let state = Arc::new(Mutex::new(PlaybackState::Stopped));
        let current_position = Arc::new(Mutex::new(Duration::ZERO));
        let stream_duration = Arc::new(Mutex::new(driver.duration()));
        let is_running = Arc::new(AtomicBool::new(true));

        let t_state = Arc::clone(&state);
        let t_pos = Arc::clone(&current_position);
        let t_chain = Arc::clone(&fallback_chain);
        let t_watchdog = Arc::clone(&watchdog);
        let t_running = Arc::clone(&is_running);

        if let Err(e) = driver.init(config.initial_backend) {
            warn!(error = %e, backend = %config.initial_backend, "Initial driver backend failed");
        }

        let worker_thread = thread::Builder::new()
            .name("becomeimage-video-worker".into())
            .spawn(move || {
                let mut current_backend = config.initial_backend;

                while t_running.load(Ordering::SeqCst) {
                    // Check commands
                    while let Ok(cmd) = cmd_rx.try_recv() {
                        match cmd {
                            PipelineCommand::Play => {
                                *t_state.lock() = PlaybackState::Playing;
                                t_watchdog.arm();
                            }
                            PipelineCommand::Pause => {
                                *t_state.lock() = PlaybackState::Paused;
                                t_watchdog.disarm();
                            }
                            PipelineCommand::Seek(pos) => {
                                if let Err(e) = driver.seek(pos) {
                                    warn!(error = %e, "Driver seek error");
                                }
                                *t_pos.lock() = pos;
                                t_watchdog.heartbeat();
                            }
                            PipelineCommand::Stop => {
                                *t_state.lock() = PlaybackState::Stopped;
                                t_watchdog.disarm();
                            }
                            PipelineCommand::InjectStall(stall_dur) => {
                                thread::sleep(stall_dur);
                            }
                            PipelineCommand::InjectError(err_msg) => {
                                warn!(error = %err_msg, "Injected decode error received");
                                let fallback_res = t_chain.lock().report_failure(err_msg);
                                if let Ok(next) = fallback_res {
                                    current_backend = next;
                                    let _ = driver.init(next);
                                }
                            }
                        }
                    }

                    // Check if watchdog or other process triggered fallback
                    {
                        let active = t_chain.lock().active_backend();
                        if active != current_backend {
                            info!(from = %current_backend, to = %active, "Switching driver backend after fallback");
                            let _ = driver.init(active);
                            current_backend = active;
                            t_watchdog.heartbeat();
                        }
                    }

                    let current_playback_state = *t_state.lock();
                    if current_playback_state == PlaybackState::Playing {
                        let decode_start = Instant::now();
                        match driver.decode_next_frame() {
                            Ok(Some(frame)) => {
                                t_watchdog.heartbeat();
                                *t_pos.lock() = frame.timestamp;

                                match frame_tx.try_send(frame) {
                                    Ok(()) => {}
                                    Err(TrySendError::Full(_dropped)) => {
                                        // Drop oldest frame or skip to prevent latency accumulation
                                        warn!("Frame queue full; dropped frame to maintain real-time sync");
                                    }
                                    Err(TrySendError::Disconnected(_)) => {
                                        info!("Frame receiver disconnected; stopping decode worker");
                                        break;
                                    }
                                }
                            }
                            Ok(None) => {
                                // End of stream reached
                                *t_state.lock() = PlaybackState::Stopped;
                                t_watchdog.disarm();
                                info!("End of video stream reached");
                            }
                            Err(e) => {
                                warn!(error = %e, backend = %current_backend, "Decode frame error");
                                let fallback_res = t_chain.lock().report_failure(format!("Decode failure: {}", e));
                                match fallback_res {
                                    Ok(next) => {
                                        current_backend = next;
                                        let _ = driver.init(next);
                                        t_watchdog.heartbeat();
                                    }
                                    Err(FallbackError::AllBackendsExhausted) => {
                                        error!("All decoder backends exhausted; stopping playback");
                                        *t_state.lock() = PlaybackState::Stopped;
                                        t_watchdog.disarm();
                                    }
                                    Err(_) => {}
                                }
                            }
                        }

                        // Short sleep to throttle frame generation to normal cadence if decoding is instantaneous
                        let decode_elapsed = decode_start.elapsed();
                        if decode_elapsed < WORKER_TICK_INTERVAL {
                            thread::sleep(WORKER_TICK_INTERVAL - decode_elapsed);
                        }
                    } else {
                        // Paused or stopped: sleep briefly before polling commands
                        thread::sleep(WORKER_TICK_INTERVAL);
                    }
                }

                info!("Video worker thread shutting down");
            })
            .map_err(|e| VideoError::CommandDispatch(format!("failed to spawn video worker thread: {}", e)))?;

        Ok((
            Self {
                command_tx: cmd_tx,
                state,
                current_position,
                stream_duration,
                fallback_chain,
                watchdog,
                is_running,
                worker_thread: Some(worker_thread),
            },
            frame_rx,
        ))
    }

    /// Starts or resumes video playback.
    pub fn play(&self) -> Result<(), VideoError> {
        self.command_tx
            .send(PipelineCommand::Play)
            .map_err(|e| VideoError::CommandDispatch(e.to_string()))
    }

    /// Pauses video playback at the current position.
    pub fn pause(&self) -> Result<(), VideoError> {
        self.command_tx
            .send(PipelineCommand::Pause)
            .map_err(|e| VideoError::CommandDispatch(e.to_string()))
    }

    /// Seeks to a given playback timestamp.
    pub fn seek(&self, target: Duration) -> Result<(), VideoError> {
        self.command_tx
            .send(PipelineCommand::Seek(target))
            .map_err(|e| VideoError::CommandDispatch(e.to_string()))
    }

    /// Stops video playback and resets state.
    pub fn stop(&self) -> Result<(), VideoError> {
        self.command_tx
            .send(PipelineCommand::Stop)
            .map_err(|e| VideoError::CommandDispatch(e.to_string()))
    }

    /// Simulates a blocking stall in the worker thread (useful for testing watchdog timeout).
    pub fn inject_stall(&self, stall_duration: Duration) -> Result<(), VideoError> {
        self.command_tx
            .send(PipelineCommand::InjectStall(stall_duration))
            .map_err(|e| VideoError::CommandDispatch(e.to_string()))
    }

    /// Simulates a decode error in the worker thread.
    pub fn inject_error(&self, message: impl Into<String>) -> Result<(), VideoError> {
        self.command_tx
            .send(PipelineCommand::InjectError(message.into()))
            .map_err(|e| VideoError::CommandDispatch(e.to_string()))
    }

    /// Returns the current playback state.
    #[must_use]
    pub fn state(&self) -> PlaybackState {
        *self.state.lock()
    }

    /// Returns the current playback position timestamp.
    #[must_use]
    pub fn current_position(&self) -> Duration {
        *self.current_position.lock()
    }

    /// Returns total stream duration if known.
    #[must_use]
    pub fn duration(&self) -> Option<Duration> {
        *self.stream_duration.lock()
    }

    /// Returns the currently active decoder backend.
    #[must_use]
    pub fn active_backend(&self) -> DecoderBackend {
        self.fallback_chain.lock().active_backend()
    }

    /// Returns a shared reference to the fallback chain.
    #[must_use]
    pub fn fallback_chain(&self) -> Arc<Mutex<FallbackChain>> {
        Arc::clone(&self.fallback_chain)
    }

    /// Returns a shared reference to the watchdog monitor.
    #[must_use]
    pub fn watchdog(&self) -> &Watchdog {
        &self.watchdog
    }

    /// Returns `true` if the worker thread is actively running.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.is_running.load(Ordering::SeqCst)
    }
}

impl Drop for VideoPipeline {
    fn drop(&mut self) {
        self.is_running.store(false, Ordering::SeqCst);
        let _ = self.command_tx.send(PipelineCommand::Stop);
        if let Some(handle) = self.worker_thread.take() {
            let _ = handle.join();
        }
    }
}
