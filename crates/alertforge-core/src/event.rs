//! Domain events emitted by the [`crate::AlertEngine`].

use alertforge_types::{IncidentId, RuleId, Severity};
use serde::{Deserialize, Serialize};

/// A significant state change in the alerting domain.
///
/// Events are fire-and-forget: published to an [`crate::EventSink`] and fanned
/// out to GraphQL subscribers. They never block the command path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AlertEvent {
    /// A new rule was defined.
    RuleDefined {
        /// The rule id.
        rule_id: RuleId,
        /// The rule name.
        name: String,
    },
    /// A sample was ingested and evaluated.
    SampleEvaluated {
        /// The metric name.
        metric: String,
        /// The observed value.
        value: f64,
        /// Whether the sample breached any matching rule.
        breached: bool,
    },
    /// An incident transitioned into the firing state.
    IncidentFired {
        /// The incident id.
        incident_id: IncidentId,
        /// The rule that fired.
        rule_id: RuleId,
        /// The severity.
        severity: Severity,
    },
    /// An incident was acknowledged by an operator.
    IncidentAcked {
        /// The incident id.
        incident_id: IncidentId,
    },
    /// An incident was resolved (manually or by recovery).
    IncidentResolved {
        /// The incident id.
        incident_id: IncidentId,
    },
}

impl AlertEvent {
    /// A stable discriminant string used for metrics labels and DTOs.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::RuleDefined { .. } => "RULE_DEFINED",
            Self::SampleEvaluated { .. } => "SAMPLE_EVALUATED",
            Self::IncidentFired { .. } => "INCIDENT_FIRED",
            Self::IncidentAcked { .. } => "INCIDENT_ACKED",
            Self::IncidentResolved { .. } => "INCIDENT_RESOLVED",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_are_stable() {
        assert_eq!(
            AlertEvent::RuleDefined {
                rule_id: RuleId::new(),
                name: "x".into()
            }
            .kind(),
            "RULE_DEFINED"
        );
        assert_eq!(
            AlertEvent::IncidentResolved {
                incident_id: IncidentId::new()
            }
            .kind(),
            "INCIDENT_RESOLVED"
        );
    }
}
