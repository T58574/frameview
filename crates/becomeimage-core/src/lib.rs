//! Core data structures, configuration and portable paths for BecomeImage.

pub mod config;
pub mod paths;

pub use config::{ConfigError, Settings, Theme};
pub use paths::PortablePaths;
