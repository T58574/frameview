//! Watchdog timer enforcing a 500ms hard timeout on video decoding progress.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, bounded};
use parking_lot::Mutex;
use tracing::{info, warn};

use crate::fallback::FallbackChain;

/// Hard timeout threshold for decoder progress.
pub const DEFAULT_WATCHDOG_TIMEOUT: Duration = Duration::from_millis(500);

/// Polling tick interval for the watchdog background monitor thread.
pub const DEFAULT_MONITOR_TICK_INTERVAL: Duration = Duration::from_millis(20);

/// Channel buffer capacity for watchdog event notifications.
pub const WATCHDOG_EVENT_CHANNEL_CAPACITY: usize = 32;

/// Event emitted by the watchdog monitor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchdogEvent {
    /// Decode stalled longer than timeout threshold.
    Timeout {
        elapsed: Duration,
        timeout_limit: Duration,
    },
    /// Decoder progress resumed with a heartbeat.
    HeartbeatResumed,
}

/// Watchdog monitoring decode operations and enforcing a strict 500ms timeout.
pub struct Watchdog {
    last_heartbeat: Arc<Mutex<Instant>>,
    is_armed: Arc<AtomicBool>,
    is_running: Arc<AtomicBool>,
    timed_out: Arc<AtomicBool>,
    timeout_count: Arc<AtomicUsize>,
    timeout_duration: Duration,
    tick_interval: Duration,
    event_tx: Option<Sender<WatchdogEvent>>,
    attached_chain: Arc<Mutex<Option<Arc<Mutex<FallbackChain>>>>>,
    monitor_thread: Option<JoinHandle<()>>,
}

impl Watchdog {
    /// Creates a new watchdog with the default 500ms hard timeout.
    #[must_use]
    pub fn new() -> Self {
        Self::with_config(
            DEFAULT_WATCHDOG_TIMEOUT,
            DEFAULT_MONITOR_TICK_INTERVAL,
            None,
            None,
        )
    }

    /// Creates a watchdog with a custom timeout duration.
    #[must_use]
    pub fn with_timeout(timeout: Duration) -> Self {
        Self::with_config(timeout, DEFAULT_MONITOR_TICK_INTERVAL, None, None)
    }

    /// Creates a watchdog with an event delivery channel.
    #[must_use]
    pub fn with_event_channel(timeout: Duration) -> (Self, Receiver<WatchdogEvent>) {
        let (tx, rx) = bounded(WATCHDOG_EVENT_CHANNEL_CAPACITY);
        let watchdog = Self::with_config(timeout, DEFAULT_MONITOR_TICK_INTERVAL, Some(tx), None);
        (watchdog, rx)
    }

    /// Creates a watchdog with an attached fallback chain that automatically falls back on stall.
    #[must_use]
    pub fn with_fallback_chain(
        timeout: Duration,
        chain: Arc<Mutex<FallbackChain>>,
    ) -> (Self, Receiver<WatchdogEvent>) {
        let (tx, rx) = bounded(WATCHDOG_EVENT_CHANNEL_CAPACITY);
        let watchdog = Self::with_config(
            timeout,
            DEFAULT_MONITOR_TICK_INTERVAL,
            Some(tx),
            Some(chain),
        );
        (watchdog, rx)
    }

    fn with_config(
        timeout: Duration,
        tick_interval: Duration,
        event_tx: Option<Sender<WatchdogEvent>>,
        fallback_chain: Option<Arc<Mutex<FallbackChain>>>,
    ) -> Self {
        let last_heartbeat = Arc::new(Mutex::new(Instant::now()));
        let is_armed = Arc::new(AtomicBool::new(true));
        let is_running = Arc::new(AtomicBool::new(true));
        let timed_out = Arc::new(AtomicBool::new(false));
        let timeout_count = Arc::new(AtomicUsize::new(0));
        let attached_chain = Arc::new(Mutex::new(fallback_chain));

        let t_heartbeat = Arc::clone(&last_heartbeat);
        let t_armed = Arc::clone(&is_armed);
        let t_running = Arc::clone(&is_running);
        let t_timed_out = Arc::clone(&timed_out);
        let t_count = Arc::clone(&timeout_count);
        let t_chain = Arc::clone(&attached_chain);
        let t_event_tx = event_tx.clone();

        let monitor_thread = thread::Builder::new()
            .name("becomeimage-watchdog".into())
            .spawn(move || {
                while t_running.load(Ordering::SeqCst) {
                    thread::sleep(tick_interval);

                    if !t_running.load(Ordering::SeqCst) {
                        break;
                    }

                    if !t_armed.load(Ordering::SeqCst) {
                        continue;
                    }

                    let elapsed = {
                        let guard = t_heartbeat.lock();
                        guard.elapsed()
                    };

                    if elapsed >= timeout {
                        t_count.fetch_add(1, Ordering::SeqCst);
                        t_timed_out.store(true, Ordering::SeqCst);

                        // Reset heartbeat timer baseline so subsequent stalls can re-trigger
                        {
                            let mut guard = t_heartbeat.lock();
                            *guard = Instant::now();
                        }

                        warn!(
                            elapsed_ms = elapsed.as_millis(),
                            timeout_ms = timeout.as_millis(),
                            "Watchdog detected decoder stall exceeding timeout threshold"
                        );

                        // Trigger fallback on attached fallback chain if present
                        if let Some(chain_ref) = &*t_chain.lock() {
                            let reason = format!(
                                "Decoder stall detected: {:?} elapsed without frame progress (> {:?})",
                                elapsed, timeout
                            );
                            let mut chain = chain_ref.lock();
                            let _ = chain.report_failure(reason);
                        }

                        // Send timeout event
                        if let Some(ref tx) = t_event_tx {
                            let _ = tx.try_send(WatchdogEvent::Timeout {
                                elapsed,
                                timeout_limit: timeout,
                            });
                        }
                    }
                }
            })
            .ok();

        Self {
            last_heartbeat,
            is_armed,
            is_running,
            timed_out,
            timeout_count,
            timeout_duration: timeout,
            tick_interval,
            event_tx,
            attached_chain,
            monitor_thread,
        }
    }

    /// Feeds the watchdog, proving decoder progress and resetting the stall timer.
    pub fn heartbeat(&self) {
        {
            let mut guard = self.last_heartbeat.lock();
            *guard = Instant::now();
        }

        if self.timed_out.swap(false, Ordering::SeqCst) {
            info!("Watchdog heartbeat recovered after previous timeout");
            if let Some(ref tx) = self.event_tx {
                let _ = tx.try_send(WatchdogEvent::HeartbeatResumed);
            }
        }
    }

    /// Arms the watchdog to actively monitor progress.
    pub fn arm(&self) {
        {
            let mut guard = self.last_heartbeat.lock();
            *guard = Instant::now();
        }
        self.timed_out.store(false, Ordering::SeqCst);
        self.is_armed.store(true, Ordering::SeqCst);
    }

    /// Disarms the watchdog, pausing stall checks (e.g., when playback is paused).
    pub fn disarm(&self) {
        self.is_armed.store(false, Ordering::SeqCst);
    }

    /// Returns `true` if the watchdog is currently armed.
    #[must_use]
    pub fn is_armed(&self) -> bool {
        self.is_armed.load(Ordering::SeqCst)
    }

    /// Returns `true` if the watchdog is currently in a timed-out state.
    #[must_use]
    pub fn is_timed_out(&self) -> bool {
        self.timed_out.load(Ordering::SeqCst)
    }

    /// Returns the total number of timeouts detected.
    #[must_use]
    pub fn timeout_count(&self) -> usize {
        self.timeout_count.load(Ordering::SeqCst)
    }

    /// Returns the duration elapsed since the last heartbeat.
    #[must_use]
    pub fn elapsed_since_heartbeat(&self) -> Duration {
        let guard = self.last_heartbeat.lock();
        guard.elapsed()
    }

    /// Returns the configured timeout duration.
    #[must_use]
    pub const fn timeout_duration(&self) -> Duration {
        self.timeout_duration
    }

    /// Returns the tick interval for monitor polls.
    #[must_use]
    pub const fn tick_interval(&self) -> Duration {
        self.tick_interval
    }

    /// Attaches a fallback chain to receive automatic failure reports on timeout.
    pub fn attach_fallback_chain(&self, chain: Arc<Mutex<FallbackChain>>) {
        let mut guard = self.attached_chain.lock();
        *guard = Some(chain);
    }

    /// Detaches any attached fallback chain.
    pub fn detach_fallback_chain(&self) {
        let mut guard = self.attached_chain.lock();
        *guard = None;
    }

    /// Explicitly stops the background watchdog thread.
    pub fn stop(&mut self) {
        self.is_running.store(false, Ordering::SeqCst);
        if let Some(handle) = self.monitor_thread.take() {
            let _ = handle.join();
        }
    }
}

impl Default for Watchdog {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        self.stop();
    }
}
