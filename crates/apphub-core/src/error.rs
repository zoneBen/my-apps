use thiserror::Error;

/// Framework-independent domain errors.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoreError {
    #[error("invalid semantic version: {0}")]
    InvalidVersion(String),
    #[error("unknown scope: {0}")]
    UnknownScope(String),
    #[error("invalid enum value: {0}")]
    InvalidEnumValue(String),
}
