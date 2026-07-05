//! Typed domain errors for the core layer.

use alertforge_types::TypeError;
use thiserror::Error;

/// Errors returned by [`crate::AlertEngine`] operations.
#[derive(Debug, Error)]
pub enum CoreError {
    /// A domain value failed validation.
    #[error("validation: {0}")]
    Validation(#[from] TypeError),

    /// A referenced entity does not exist.
    #[error("{entity} not found: {id}")]
    NotFound {
        /// The kind of entity (e.g. "incident").
        entity: &'static str,
        /// The identifier that was not found.
        id: String,
    },

    /// An operation was invalid for the entity's current state.
    #[error("{entity} conflict: {reason}")]
    Conflict {
        /// The kind of entity (e.g. "incident").
        entity: &'static str,
        /// Why the transition was rejected.
        reason: &'static str,
    },

    /// The caller exceeded the configured rate limit.
    #[error("rate limit exceeded")]
    RateLimited,

    /// A storage/adapter failure occurred.
    #[error("storage error: {0}")]
    Storage(String),
}

impl CoreError {
    /// A stable, machine-readable code used for GraphQL error extensions.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Validation(_) => "VALIDATION",
            Self::NotFound { .. } => "NOT_FOUND",
            Self::Conflict { .. } => "CONFLICT",
            Self::RateLimited => "RATE_LIMITED",
            Self::Storage(_) => "STORAGE",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_stable() {
        assert_eq!(CoreError::RateLimited.code(), "RATE_LIMITED");
        assert_eq!(
            CoreError::NotFound {
                entity: "agent",
                id: "x".into()
            }
            .code(),
            "NOT_FOUND"
        );
        assert_eq!(CoreError::Storage("db".into()).code(), "STORAGE");
    }
}
