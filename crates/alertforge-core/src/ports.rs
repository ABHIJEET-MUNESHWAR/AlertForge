//! Ports: the traits the domain depends on and adapters implement.
//!
//! Following the Dependency Inversion Principle, the engine speaks only to these
//! abstractions. Infra provides in-memory (and, per the README, SQL-backed)
//! implementations; tests provide fakes/`mockall` doubles.

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use alertforge_types::{AlertRule, RuleId};

use crate::engine::Incident;
use crate::error::CoreError;
use crate::event::AlertEvent;

/// Persistence for alert rule definitions.
#[async_trait]
pub trait RuleRepository: Send + Sync {
    /// Inserts or replaces a rule.
    async fn upsert(&self, rule: AlertRule) -> Result<(), CoreError>;

    /// Fetches a single rule by id.
    async fn get(&self, id: RuleId) -> Result<Option<AlertRule>, CoreError>;

    /// Lists all rules.
    async fn list(&self) -> Result<Vec<AlertRule>, CoreError>;
}

/// Persistence for incidents.
#[async_trait]
pub trait IncidentRepository: Send + Sync {
    /// Inserts or replaces an incident.
    async fn upsert(&self, incident: Incident) -> Result<(), CoreError>;

    /// Fetches a single incident by id.
    async fn get(&self, id: alertforge_types::IncidentId) -> Result<Option<Incident>, CoreError>;

    /// Lists all incidents.
    async fn list(&self) -> Result<Vec<Incident>, CoreError>;

    /// Finds the currently-active (non-resolved) incident for a dedup key.
    async fn find_active(&self, dedup_key: &str) -> Result<Option<Incident>, CoreError>;
}

/// A fire-and-forget sink for domain events.
pub trait EventSink: Send + Sync {
    /// Publishes an event to any subscribers. Never blocks the caller.
    fn publish(&self, event: AlertEvent);
}

/// A source of wall-clock time, injected so timestamps are testable.
pub trait WallClock: Send + Sync {
    /// Returns the current UTC time.
    fn now(&self) -> DateTime<Utc>;
}

/// The production wall clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemWallClock;

impl WallClock for SystemWallClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_wall_clock_advances() {
        let c = SystemWallClock;
        assert!(c.now() <= c.now());
    }
}
