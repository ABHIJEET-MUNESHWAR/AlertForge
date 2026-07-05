//! # alertforge-types
//!
//! Pure, dependency-light domain types for AlertForge. This crate has **no I/O**
//! and no framework dependencies; it pushes alerting invariants into the type
//! system so illegal states cannot be represented.
//!
//! Key types:
//! - [`RuleId`] / [`IncidentId`] — opaque UUID newtypes.
//! - [`Severity`] / [`Comparator`] — alert-rule vocabulary.
//! - [`AlertRule`] — a validated threshold rule with a label selector.
//! - [`Sample`] — a single metric observation to evaluate.
//! - [`Labels`] / [`Selector`] — label sets and selector matching.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod error;
pub mod ids;
pub mod rule;
pub mod sample;

pub use error::TypeError;
pub use ids::{IncidentId, RuleId};
pub use rule::{AlertRule, Comparator, Severity};
pub use sample::{MetricName, Sample};

/// A set of key/value labels attached to a sample or rule.
pub type Labels = std::collections::BTreeMap<String, String>;

/// A label selector: a sample matches when it carries **all** of these
/// key/value pairs (subset match). An empty selector matches every sample.
pub type Selector = std::collections::BTreeMap<String, String>;

/// Returns `true` when `labels` is a superset of `selector`.
///
/// An empty selector matches everything (a metric-wide rule).
#[must_use]
pub fn selector_matches(selector: &Selector, labels: &Labels) -> bool {
    selector
        .iter()
        .all(|(k, v)| labels.get(k).is_some_and(|lv| lv == v))
}

/// Builds a stable dedup key from a rule id and the matched labels.
///
/// Two samples that match the same rule with the same label set collapse onto
/// the same active incident (deduplication).
#[must_use]
pub fn dedup_key(rule: RuleId, labels: &Labels) -> String {
    let mut key = rule.to_string();
    for (k, v) in labels {
        key.push('|');
        key.push_str(k);
        key.push('=');
        key.push_str(v);
    }
    key
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, &str)]) -> Labels {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    }

    #[test]
    fn empty_selector_matches_all() {
        assert!(selector_matches(&map(&[]), &map(&[("env", "prod")])));
    }

    #[test]
    fn subset_matches() {
        let sel = map(&[("env", "prod")]);
        assert!(selector_matches(
            &sel,
            &map(&[("env", "prod"), ("region", "eu")])
        ));
        assert!(!selector_matches(&sel, &map(&[("env", "dev")])));
    }

    #[test]
    fn dedup_key_is_stable_and_label_sensitive() {
        let r = RuleId::new();
        assert_eq!(
            dedup_key(r, &map(&[("h", "a")])),
            dedup_key(r, &map(&[("h", "a")]))
        );
        assert_ne!(
            dedup_key(r, &map(&[("h", "a")])),
            dedup_key(r, &map(&[("h", "b")]))
        );
    }
}
