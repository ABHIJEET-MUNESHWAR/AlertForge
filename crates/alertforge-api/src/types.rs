//! GraphQL data-transfer objects and conversions from domain types.
//!
//! DTOs decouple the wire schema from the domain model so the two can evolve
//! independently. Conversions live here (never in the domain crate).

use async_graphql::{Enum, InputObject, SimpleObject};

use alertforge_core::{AlertEvent, Incident, IncidentState};
use alertforge_types::{AlertRule, Comparator, Labels, Severity};

/// A single label key/value pair (output).
#[derive(SimpleObject, Clone)]
pub struct KeyValue {
    /// Label key.
    pub key: String,
    /// Label value.
    pub value: String,
}

/// A single label key/value pair (input).
#[derive(InputObject, Clone)]
pub struct KeyValueInput {
    /// Label key.
    pub key: String,
    /// Label value.
    pub value: String,
}

/// Collapses a list of key/value inputs into a [`Labels`] map.
#[must_use]
pub fn to_map(pairs: Option<Vec<KeyValueInput>>) -> Labels {
    pairs
        .unwrap_or_default()
        .into_iter()
        .map(|kv| (kv.key, kv.value))
        .collect()
}

fn from_map(labels: &Labels) -> Vec<KeyValue> {
    labels
        .iter()
        .map(|(k, v)| KeyValue {
            key: k.clone(),
            value: v.clone(),
        })
        .collect()
}

/// GraphQL mirror of [`Severity`].
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum GqlSeverity {
    /// Informational.
    Info,
    /// Warning.
    Warning,
    /// Critical.
    Critical,
}

impl From<Severity> for GqlSeverity {
    fn from(s: Severity) -> Self {
        match s {
            Severity::Info => Self::Info,
            Severity::Warning => Self::Warning,
            Severity::Critical => Self::Critical,
        }
    }
}

impl From<GqlSeverity> for Severity {
    fn from(s: GqlSeverity) -> Self {
        match s {
            GqlSeverity::Info => Self::Info,
            GqlSeverity::Warning => Self::Warning,
            GqlSeverity::Critical => Self::Critical,
        }
    }
}

/// GraphQL mirror of [`Comparator`].
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum GqlComparator {
    /// value > threshold
    GreaterThan,
    /// value >= threshold
    GreaterOrEqual,
    /// value < threshold
    LessThan,
    /// value <= threshold
    LessOrEqual,
}

impl From<Comparator> for GqlComparator {
    fn from(c: Comparator) -> Self {
        match c {
            Comparator::GreaterThan => Self::GreaterThan,
            Comparator::GreaterOrEqual => Self::GreaterOrEqual,
            Comparator::LessThan => Self::LessThan,
            Comparator::LessOrEqual => Self::LessOrEqual,
        }
    }
}

impl From<GqlComparator> for Comparator {
    fn from(c: GqlComparator) -> Self {
        match c {
            GqlComparator::GreaterThan => Self::GreaterThan,
            GqlComparator::GreaterOrEqual => Self::GreaterOrEqual,
            GqlComparator::LessThan => Self::LessThan,
            GqlComparator::LessOrEqual => Self::LessOrEqual,
        }
    }
}

/// GraphQL mirror of [`IncidentState`].
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum GqlIncidentState {
    /// Firing.
    Firing,
    /// Acknowledged.
    Acked,
    /// Resolved.
    Resolved,
}

impl From<IncidentState> for GqlIncidentState {
    fn from(s: IncidentState) -> Self {
        match s {
            IncidentState::Firing => Self::Firing,
            IncidentState::Acked => Self::Acked,
            IncidentState::Resolved => Self::Resolved,
        }
    }
}

/// An alert rule as returned by the API.
#[derive(SimpleObject)]
pub struct GqlRule {
    /// Rule id.
    pub id: String,
    /// Rule name.
    pub name: String,
    /// Watched metric.
    pub metric: String,
    /// Comparator.
    pub comparator: GqlComparator,
    /// Threshold.
    pub threshold: f64,
    /// Severity.
    pub severity: GqlSeverity,
    /// Seconds the breach must persist before firing.
    pub for_secs: u64,
    /// Label selector.
    pub selector: Vec<KeyValue>,
}

impl From<AlertRule> for GqlRule {
    fn from(r: AlertRule) -> Self {
        Self {
            id: r.id.to_string(),
            name: r.name,
            metric: r.metric,
            comparator: r.comparator.into(),
            threshold: r.threshold,
            severity: r.severity.into(),
            for_secs: r.for_secs,
            selector: from_map(&r.selector),
        }
    }
}

/// An incident as returned by the API.
#[derive(SimpleObject)]
pub struct GqlIncident {
    /// Incident id.
    pub id: String,
    /// Originating rule id.
    pub rule_id: String,
    /// Metric that breached.
    pub metric: String,
    /// Severity.
    pub severity: GqlSeverity,
    /// Lifecycle state.
    pub state: GqlIncidentState,
    /// Latest breaching value.
    pub value: f64,
    /// Labels of the offending series.
    pub labels: Vec<KeyValue>,
    /// RFC3339 timestamp of first fire.
    pub fired_at: String,
    /// RFC3339 timestamp of last update.
    pub updated_at: String,
}

impl From<Incident> for GqlIncident {
    fn from(i: Incident) -> Self {
        Self {
            id: i.id.to_string(),
            rule_id: i.rule_id.to_string(),
            metric: i.metric,
            severity: i.severity.into(),
            state: i.state.into(),
            value: i.value,
            labels: from_map(&i.labels),
            fired_at: i.fired_at.to_rfc3339(),
            updated_at: i.updated_at.to_rfc3339(),
        }
    }
}

/// A domain event streamed over the subscription: a kind plus a JSON payload.
#[derive(SimpleObject)]
pub struct GqlAlertEvent {
    /// Stable event discriminant (e.g. `INCIDENT_FIRED`).
    pub kind: String,
    /// JSON-encoded event payload.
    pub payload: String,
}

impl From<AlertEvent> for GqlAlertEvent {
    fn from(e: AlertEvent) -> Self {
        let kind = e.kind().to_string();
        let payload = serde_json::to_string(&e).unwrap_or_else(|_| "{}".to_string());
        Self { kind, payload }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alertforge_types::RuleId;

    #[test]
    fn to_map_round_trips() {
        let m = to_map(Some(vec![KeyValueInput {
            key: "env".into(),
            value: "prod".into(),
        }]));
        assert_eq!(m.get("env").unwrap(), "prod");
        assert!(to_map(None).is_empty());
    }

    #[test]
    fn event_dto_carries_kind_and_json() {
        let dto: GqlAlertEvent = AlertEvent::RuleDefined {
            rule_id: RuleId::new(),
            name: "x".into(),
        }
        .into();
        assert_eq!(dto.kind, "RULE_DEFINED");
        assert!(dto.payload.contains("RuleDefined"));
    }

    #[test]
    fn severity_and_comparator_round_trip() {
        assert_eq!(
            Severity::from(GqlSeverity::from(Severity::Critical)),
            Severity::Critical
        );
        assert_eq!(
            Comparator::from(GqlComparator::from(Comparator::LessOrEqual)),
            Comparator::LessOrEqual
        );
    }
}
