//! Metric samples fed into the evaluation engine.

use serde::{Deserialize, Serialize};

use crate::error::TypeError;
use crate::Labels;

/// Maximum length of a metric name on an incoming sample.
pub const MAX_METRIC_LEN: usize = 128;

/// A validated metric name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MetricName(String);

impl MetricName {
    /// Validates and constructs a metric name.
    ///
    /// # Errors
    /// Returns [`TypeError`] when empty or too long.
    pub fn new(name: impl Into<String>) -> Result<Self, TypeError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(TypeError::Empty { field: "metric" });
        }
        if name.len() > MAX_METRIC_LEN {
            return Err(TypeError::TooLong {
                field: "metric",
                max: MAX_METRIC_LEN,
            });
        }
        Ok(Self(name))
    }

    /// Returns the metric name as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A single metric observation to evaluate against the rule set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    /// The metric name.
    pub metric: MetricName,
    /// The observed value.
    pub value: f64,
    /// Labels describing the source (host, service, env, ...).
    pub labels: Labels,
}

impl Sample {
    /// Validates and constructs a sample.
    ///
    /// # Errors
    /// Returns [`TypeError`] when the metric name is invalid.
    pub fn new(metric: impl Into<String>, value: f64, labels: Labels) -> Result<Self, TypeError> {
        Ok(Self {
            metric: MetricName::new(metric)?,
            value,
            labels,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_sample() {
        let s = Sample::new("cpu.usage", 91.0, Labels::new()).unwrap();
        assert_eq!(s.metric.as_str(), "cpu.usage");
        assert_eq!(s.value, 91.0);
    }

    #[test]
    fn empty_metric_rejected() {
        assert_eq!(
            Sample::new("", 1.0, Labels::new()).unwrap_err(),
            TypeError::Empty { field: "metric" }
        );
    }
}
