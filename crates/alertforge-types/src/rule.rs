//! Alert-rule value objects: severity, comparator, and the validated
//! [`AlertRule`] aggregate.

use serde::{Deserialize, Serialize};

use crate::error::TypeError;
use crate::ids::RuleId;
use crate::Selector;

/// Maximum length of a rule name.
pub const MAX_NAME_LEN: usize = 128;
/// Maximum length of a metric name.
pub const MAX_METRIC_LEN: usize = 128;

/// The urgency of an alert rule / incident.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    /// Informational — lowest urgency.
    Info,
    /// Warning — requires attention soon.
    Warning,
    /// Critical — requires immediate action.
    Critical,
}

impl Severity {
    /// Returns the lowercase name of the severity.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Critical => "critical",
        }
    }
}

/// How a sample value is compared against a rule threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Comparator {
    /// value > threshold
    GreaterThan,
    /// value >= threshold
    GreaterOrEqual,
    /// value < threshold
    LessThan,
    /// value <= threshold
    LessOrEqual,
}

impl Comparator {
    /// Evaluates the comparator, returning `true` when the condition is breached.
    #[must_use]
    pub fn breaches(&self, value: f64, threshold: f64) -> bool {
        match self {
            Self::GreaterThan => value > threshold,
            Self::GreaterOrEqual => value >= threshold,
            Self::LessThan => value < threshold,
            Self::LessOrEqual => value <= threshold,
        }
    }

    /// Returns the mathematical symbol for the comparator.
    #[must_use]
    pub const fn symbol(&self) -> &'static str {
        match self {
            Self::GreaterThan => ">",
            Self::GreaterOrEqual => ">=",
            Self::LessThan => "<",
            Self::LessOrEqual => "<=",
        }
    }
}

/// A validated alerting rule.
///
/// A rule fires an incident when a matching sample's value satisfies
/// `value <comparator> threshold` continuously for at least `for_secs` seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlertRule {
    /// Stable identity.
    pub id: RuleId,
    /// Human-readable name.
    pub name: String,
    /// The metric this rule watches.
    pub metric: String,
    /// The comparison applied to incoming sample values.
    pub comparator: Comparator,
    /// The threshold the sample value is compared against.
    pub threshold: f64,
    /// Severity assigned to incidents raised by this rule.
    pub severity: Severity,
    /// How long (seconds) the breach must persist before firing. `0` = instant.
    pub for_secs: u64,
    /// Label selector: only samples whose labels are a superset match.
    pub selector: Selector,
}

impl AlertRule {
    /// Validates inputs and constructs a rule.
    ///
    /// # Errors
    /// Returns [`TypeError`] when the name or metric is empty or too long.
    #[allow(clippy::too_many_arguments)]
    pub fn define(
        id: RuleId,
        name: impl Into<String>,
        metric: impl Into<String>,
        comparator: Comparator,
        threshold: f64,
        severity: Severity,
        for_secs: u64,
        selector: Selector,
    ) -> Result<Self, TypeError> {
        let name = name.into();
        let metric = metric.into();
        validate("name", &name, MAX_NAME_LEN)?;
        validate("metric", &metric, MAX_METRIC_LEN)?;
        Ok(Self {
            id,
            name,
            metric,
            comparator,
            threshold,
            severity,
            for_secs,
            selector,
        })
    }

    /// Returns `true` when `value` breaches this rule's threshold.
    #[must_use]
    pub fn breaches(&self, value: f64) -> bool {
        self.comparator.breaches(value, self.threshold)
    }
}

fn validate(field: &'static str, value: &str, max: usize) -> Result<(), TypeError> {
    if value.trim().is_empty() {
        return Err(TypeError::Empty { field });
    }
    if value.len() > max {
        return Err(TypeError::TooLong { field, max });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(comp: Comparator, thr: f64) -> AlertRule {
        AlertRule::define(
            RuleId::new(),
            "high cpu",
            "cpu.usage",
            comp,
            thr,
            Severity::Warning,
            0,
            Selector::new(),
        )
        .unwrap()
    }

    #[test]
    fn comparators_evaluate() {
        assert!(Comparator::GreaterThan.breaches(1.0, 0.5));
        assert!(!Comparator::GreaterThan.breaches(0.5, 0.5));
        assert!(Comparator::GreaterOrEqual.breaches(0.5, 0.5));
        assert!(Comparator::LessThan.breaches(0.1, 0.5));
        assert!(Comparator::LessOrEqual.breaches(0.5, 0.5));
    }

    #[test]
    fn rule_breach_delegates_to_comparator() {
        assert!(rule(Comparator::GreaterThan, 80.0).breaches(90.0));
        assert!(!rule(Comparator::GreaterThan, 80.0).breaches(70.0));
    }

    #[test]
    fn empty_name_rejected() {
        let e = AlertRule::define(
            RuleId::new(),
            "  ",
            "m",
            Comparator::GreaterThan,
            1.0,
            Severity::Info,
            0,
            Selector::new(),
        )
        .unwrap_err();
        assert_eq!(e, TypeError::Empty { field: "name" });
    }

    #[test]
    fn too_long_metric_rejected() {
        let long = "m".repeat(MAX_METRIC_LEN + 1);
        let e = AlertRule::define(
            RuleId::new(),
            "n",
            long,
            Comparator::GreaterThan,
            1.0,
            Severity::Info,
            0,
            Selector::new(),
        )
        .unwrap_err();
        assert!(matches!(
            e,
            TypeError::TooLong {
                field: "metric",
                ..
            }
        ));
    }

    #[test]
    fn severity_orders_and_names() {
        assert!(Severity::Critical > Severity::Warning);
        assert_eq!(Severity::Info.name(), "info");
        assert_eq!(Comparator::GreaterThan.symbol(), ">");
    }
}
