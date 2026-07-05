//! Typed errors for the domain layer.

use thiserror::Error;

/// Errors produced while constructing or validating domain values.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TypeError {
    /// A required string field was empty.
    #[error("{field} must not be empty")]
    Empty {
        /// The offending field name.
        field: &'static str,
    },

    /// A string field exceeded its maximum length.
    #[error("{field} exceeds maximum length {max}")]
    TooLong {
        /// The offending field name.
        field: &'static str,
        /// The maximum allowed length.
        max: usize,
    },

    /// A UUID could not be parsed.
    #[error("invalid id: {0}")]
    InvalidId(String),
}
