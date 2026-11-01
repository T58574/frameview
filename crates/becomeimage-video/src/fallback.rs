//! Video decoder fallback chain and priority state machine.

use std::fmt;
use thiserror::Error;
use tracing::{error, info, warn};

/// Default initial decoder backend in priority order.
pub const DEFAULT_INITIAL_BACKEND: DecoderBackend = DecoderBackend::D3D12;

/// Supported video decoder backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DecoderBackend {
    /// Direct3D 12 video decoding (Windows 11 modern hardware acceleration).
    D3D12,
    /// Direct3D 11 video decoding (Legacy DirectX hardware acceleration).
    D3D11,
    /// NVIDIA CUDA video decoding (NVDEC hardware acceleration).
    Cuda,
    /// Software CPU video decoding (fallback CPU implementation).
    CpuSoftware,
}

impl DecoderBackend {
    /// Ordered fallback chain priority list.
    pub const PRIORITY_ORDER: &'static [DecoderBackend] = &[
        DecoderBackend::D3D12,
        DecoderBackend::D3D11,
        DecoderBackend::Cuda,
        DecoderBackend::CpuSoftware,
    ];

    /// Returns the human-readable display name for the backend.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::D3D12 => "Direct3D 12",
            Self::D3D11 => "Direct3D 11",
            Self::Cuda => "NVIDIA CUDA",
            Self::CpuSoftware => "Software CPU",
        }
    }

    /// Returns `true` if this backend represents hardware acceleration.
    #[must_use]
    pub const fn is_hardware(&self) -> bool {
        match self {
            Self::D3D12 | Self::D3D11 | Self::Cuda => true,
            Self::CpuSoftware => false,
        }
    }

    /// Returns the next fallback backend in the priority chain, or `None` if exhausted.
    #[must_use]
    pub const fn next_fallback(&self) -> Option<DecoderBackend> {
        match self {
            Self::D3D12 => Some(DecoderBackend::D3D11),
            Self::D3D11 => Some(DecoderBackend::Cuda),
            Self::Cuda => Some(DecoderBackend::CpuSoftware),
            Self::CpuSoftware => None,
        }
    }
}

impl fmt::Display for DecoderBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// Errors related to decoder fallback chain transitions.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FallbackError {
    /// All decoder backends in the chain have been exhausted.
    #[error("all video decoder backends in fallback chain have been exhausted")]
    AllBackendsExhausted,

    /// Transition failed due to an invalid state.
    #[error("invalid fallback transition from {from:?} to {to:?}: {reason}")]
    InvalidTransition {
        from: DecoderBackend,
        to: DecoderBackend,
        reason: String,
    },
}

/// A record representing a transition between decoder backends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackRecord {
    /// Backend transitioned from.
    pub from: DecoderBackend,
    /// Backend transitioned to, or `None` if the chain was exhausted.
    pub to: Option<DecoderBackend>,
    /// Reason or error causing the transition.
    pub reason: String,
}

/// State machine managing the priority fallback chain across video decoders.
///
/// Hierarchy: `D3D12 -> D3D11 -> CUDA -> Software CPU`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackChain {
    active_backend: DecoderBackend,
    failure_count: usize,
    history: Vec<FallbackRecord>,
    exhausted: bool,
}

impl Default for FallbackChain {
    fn default() -> Self {
        Self::new()
    }
}

impl FallbackChain {
    /// Creates a new fallback chain starting with the highest priority backend (`D3D12`).
    #[must_use]
    pub fn new() -> Self {
        Self::with_initial_backend(DEFAULT_INITIAL_BACKEND)
    }

    /// Creates a new fallback chain starting with a custom initial backend.
    #[must_use]
    pub fn with_initial_backend(backend: DecoderBackend) -> Self {
        Self {
            active_backend: backend,
            failure_count: 0,
            history: Vec::new(),
            exhausted: false,
        }
    }

    /// Returns the currently active decoder backend.
    #[must_use]
    pub const fn active_backend(&self) -> DecoderBackend {
        self.active_backend
    }

    /// Returns the total number of failures encountered.
    #[must_use]
    pub const fn failure_count(&self) -> usize {
        self.failure_count
    }

    /// Returns the transition history of this fallback chain.
    #[must_use]
    pub fn history(&self) -> &[FallbackRecord] {
        &self.history
    }

    /// Returns `true` if all backends have failed and the chain is exhausted.
    #[must_use]
    pub const fn is_exhausted(&self) -> bool {
        self.exhausted
    }

    /// Reports a failure on the current backend, triggering automatic transition to the next backend.
    ///
    /// # Errors
    /// Returns `FallbackError::AllBackendsExhausted` if the current backend is `CpuSoftware` and fails.
    pub fn report_failure(
        &mut self,
        reason: impl Into<String>,
    ) -> Result<DecoderBackend, FallbackError> {
        let reason_str = reason.into();
        self.failure_count += 1;

        let previous_backend = self.active_backend;
        match previous_backend.next_fallback() {
            Some(next_backend) => {
                self.history.push(FallbackRecord {
                    from: previous_backend,
                    to: Some(next_backend),
                    reason: reason_str.clone(),
                });
                self.active_backend = next_backend;
                warn!(
                    from = %previous_backend,
                    to = %next_backend,
                    reason = %reason_str,
                    failure_count = self.failure_count,
                    "Video decoder failure: falling back to next backend"
                );
                Ok(next_backend)
            }
            None => {
                self.exhausted = true;
                self.history.push(FallbackRecord {
                    from: previous_backend,
                    to: None,
                    reason: reason_str.clone(),
                });
                error!(
                    failed_backend = %previous_backend,
                    reason = %reason_str,
                    total_failures = self.failure_count,
                    "All video decoder backends exhausted in fallback chain"
                );
                Err(FallbackError::AllBackendsExhausted)
            }
        }
    }

    /// Reports successful decoding on the active backend.
    pub fn report_success(&mut self) {
        info!(
            backend = %self.active_backend,
            "Video decoding successful on active backend"
        );
    }

    /// Resets the fallback chain back to the default priority starting backend.
    pub fn reset(&mut self) {
        self.active_backend = DEFAULT_INITIAL_BACKEND;
        self.failure_count = 0;
        self.history.clear();
        self.exhausted = false;
        info!("Video decoder fallback chain reset to default");
    }
}
