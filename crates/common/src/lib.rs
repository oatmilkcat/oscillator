//! Shared foundation for the oscillator workspace: environment-based
//! configuration, tracing setup, and error types reused by `api`, `workers`,
//! and `domain`.

pub mod config;
pub mod error;
pub mod logging;

pub use config::Config;
pub use error::{ConfigError, Error, Result};
