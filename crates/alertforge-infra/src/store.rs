//! Lock-free in-memory adapters backed by [`dashmap`].

use async_trait::async_trait;
use dashmap::DashMap;

use alertforge_core::{CoreError, Incident, IncidentRepository, RuleRepository};
use alertforge_types::{AlertRule, IncidentId, RuleId};

/// In-memory rule store. Sharded internally by `dashmap` for concurrent access.
#[derive(Default)]
pub struct InMemoryRuleStore {
    rules: DashMap<RuleId, AlertRule>,
}

impl InMemoryRuleStore {
    /// Creates an empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl RuleRepository for InMemoryRuleStore {
    async fn upsert(&self, rule: AlertRule) -> Result<(), CoreError> {
        self.rules.insert(rule.id, rule);
        Ok(())
    }

    async fn get(&self, id: RuleId) -> Result<Option<AlertRule>, CoreError> {
        Ok(self.rules.get(&id).map(|r| r.clone()))
    }

    async fn list(&self) -> Result<Vec<AlertRule>, CoreError> {
        Ok(self.rules.iter().map(|e| e.value().clone()).collect())
    }
}

/// In-memory incident store.
#[derive(Default)]
pub struct InMemoryIncidentStore {
    incidents: DashMap<IncidentId, Incident>,
}

impl InMemoryIncidentStore {
    /// Creates an empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl IncidentRepository for InMemoryIncidentStore {
    async fn upsert(&self, incident: Incident) -> Result<(), CoreError> {
        self.incidents.insert(incident.id, incident);
        Ok(())
    }

    async fn get(&self, id: IncidentId) -> Result<Option<Incident>, CoreError> {
        Ok(self.incidents.get(&id).map(|i| i.clone()))
    }

    async fn list(&self) -> Result<Vec<Incident>, CoreError> {
        Ok(self.incidents.iter().map(|e| e.value().clone()).collect())
    }

    async fn find_active(&self, dedup_key: &str) -> Result<Option<Incident>, CoreError> {
        Ok(self
            .incidents
            .iter()
            .find(|e| e.value().dedup_key == dedup_key && e.value().state.is_active())
            .map(|e| e.value().clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alertforge_types::{Comparator, Labels, Sample, Severity};
    use chrono::Utc;

    fn rule() -> AlertRule {
        AlertRule::define(
            RuleId::new(),
            "n",
            "cpu",
            Comparator::GreaterThan,
            1.0,
            Severity::Info,
            0,
            Labels::new(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn rule_round_trips() {
        let store = InMemoryRuleStore::new();
        let r = rule();
        store.upsert(r.clone()).await.unwrap();
        assert_eq!(store.get(r.id).await.unwrap().unwrap().id, r.id);
        assert_eq!(store.list().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn incident_find_active_filters_resolved() {
        let store = InMemoryIncidentStore::new();
        let s = Sample::new("cpu", 2.0, Labels::new()).unwrap();
        let mut inc = Incident {
            id: IncidentId::new(),
            rule_id: RuleId::new(),
            dedup_key: "k".into(),
            metric: s.metric.as_str().into(),
            severity: Severity::Info,
            state: alertforge_core::IncidentState::Firing,
            value: s.value,
            labels: Labels::new(),
            fired_at: Utc::now(),
            updated_at: Utc::now(),
        };
        store.upsert(inc.clone()).await.unwrap();
        assert!(store.find_active("k").await.unwrap().is_some());
        inc.state = alertforge_core::IncidentState::Resolved;
        store.upsert(inc).await.unwrap();
        assert!(store.find_active("k").await.unwrap().is_none());
    }
}
