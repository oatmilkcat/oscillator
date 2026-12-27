//! Shared error types for the workspace.

use thiserror::Error;

/// Errors surfaced while loading [`Config`](crate::config::Config) from the
/// environment.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// A required environment variable was unset or blank.
    #[error("missing required environment variable: {0}")]
    Missing(&'static str),
    /// An environment variable was set but could not be parsed.
    #[error("invalid value for environment variable {var:?}: {reason}")]
    Invalid { var: &'static str, reason: String },
}

/// Shared error type reused across the workspace (`domain`, `workers`, ...).
#[derive(Debug, Error)]
pub enum Error {
    /// Configuration could not be loaded.
    #[error(transparent)]
    Config(#[from] ConfigError),
    /// An I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Anything else.
    #[error("{0}")]
    Other(String),
}

/// Convenience alias for results in this crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;
