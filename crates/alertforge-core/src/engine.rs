//! The [`AlertEngine`]: the CQRS use-case orchestrator for AlertForge.
//!
//! Commands mutate state (`define_rule`, `ingest_sample`, `ack_incident`,
//! `resolve_incident`); queries read it (`list_rules`, `list_incidents`, ...).
//! The engine is generic over its ports so it can be driven by in-memory,
//! SQL, or mock adapters without changing a line of domain logic.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tracing::instrument;

use alertforge_types::{
    dedup_key, selector_matches, AlertRule, IncidentId, Labels, RuleId, Sample, Severity,
};

use crate::error::CoreError;
use crate::event::AlertEvent;
use crate::ports::{EventSink, IncidentRepository, RuleRepository, WallClock};

/// The lifecycle state of an [`Incident`].
///
/// Legal transitions: `Firing → Acked → Resolved` and `Firing → Resolved`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IncidentState {
    /// Actively breaching; not yet acknowledged.
    Firing,
    /// Acknowledged by an operator; still unresolved.
    Acked,
    /// Closed — either recovered or manually resolved.
    Resolved,
}

impl IncidentState {
    /// The lowercase name of the state.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Firing => "firing",
            Self::Acked => "acked",
            Self::Resolved => "resolved",
        }
    }

    /// Whether the incident is still open (firing or acked).
    #[must_use]
    pub const fn is_active(&self) -> bool {
        matches!(self, Self::Firing | Self::Acked)
    }
}

/// An incident raised by a breaching rule, deduplicated by `dedup_key`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Incident {
    /// Stable identity.
    pub id: IncidentId,
    /// The rule that raised it.
    pub rule_id: RuleId,
    /// The deduplication key (rule id + matched labels).
    pub dedup_key: String,
    /// The metric that breached.
    pub metric: String,
    /// The severity inherited from the rule.
    pub severity: Severity,
    /// Current lifecycle state.
    pub state: IncidentState,
    /// The most recent breaching value.
    pub value: f64,
    /// Labels of the offending series.
    pub labels: Labels,
    /// When the incident first fired.
    pub fired_at: DateTime<Utc>,
    /// When the incident was last updated.
    pub updated_at: DateTime<Utc>,
}

impl Incident {
    fn fire(rule: &AlertRule, sample: &Sample, key: String, now: DateTime<Utc>) -> Self {
        Self {
            id: IncidentId::new(),
            rule_id: rule.id,
            dedup_key: key,
            metric: sample.metric.as_str().to_string(),
            severity: rule.severity,
            state: IncidentState::Firing,
            value: sample.value,
            labels: sample.labels.clone(),
            fired_at: now,
            updated_at: now,
        }
    }

    /// Acknowledges the incident.
    ///
    /// # Errors
    /// Returns [`CoreError::Conflict`] if the incident is already resolved.
    pub fn ack(&mut self, now: DateTime<Utc>) -> Result<(), CoreError> {
        match self.state {
            IncidentState::Firing => {
                self.state = IncidentState::Acked;
                self.updated_at = now;
                Ok(())
            }
            IncidentState::Acked => Ok(()),
            IncidentState::Resolved => Err(CoreError::Conflict {
                entity: "incident",
                reason: "cannot ack a resolved incident",
            }),
        }
    }

    /// Resolves the incident.
    ///
    /// # Errors
    /// Returns [`CoreError::Conflict`] if the incident is already resolved.
    pub fn resolve(&mut self, now: DateTime<Utc>) -> Result<(), CoreError> {
        if self.state == IncidentState::Resolved {
            return Err(CoreError::Conflict {
                entity: "incident",
                reason: "incident already resolved",
            });
        }
        self.state = IncidentState::Resolved;
        self.updated_at = now;
        Ok(())
    }
}

/// Tunable evaluation behaviour.
#[derive(Debug, Clone, Copy)]
pub struct EvalConfig {
    /// When `true`, a non-breaching sample auto-resolves the active incident.
    pub auto_resolve: bool,
}

impl Default for EvalConfig {
    fn default() -> Self {
        Self { auto_resolve: true }
    }
}

/// The alerting use-case orchestrator, generic over its ports.
pub struct AlertEngine<R, I, E, W> {
    rules: R,
    incidents: I,
    sink: E,
    clock: W,
    eval: EvalConfig,
    /// Tracks first-breach timestamps per dedup key for `for_secs` gating.
    pending: Mutex<HashMap<String, DateTime<Utc>>>,
}

impl<R, I, E, W> AlertEngine<R, I, E, W>
where
    R: RuleRepository,
    I: IncidentRepository,
    E: EventSink,
    W: WallClock,
{
    /// Assembles an engine from its ports and configuration.
    pub fn new(rules: R, incidents: I, sink: E, clock: W, eval: EvalConfig) -> Self {
        Self {
            rules,
            incidents,
            sink,
            clock,
            eval,
            pending: Mutex::new(HashMap::new()),
        }
    }

    // ---- Commands -----------------------------------------------------------

    /// Defines (or replaces) an alert rule.
    ///
    /// # Errors
    /// Propagates storage failures from the rule repository.
    #[instrument(skip(self, rule), fields(rule_id = %rule.id))]
    pub async fn define_rule(&self, rule: AlertRule) -> Result<RuleId, CoreError> {
        let id = rule.id;
        let name = rule.name.clone();
        self.rules.upsert(rule).await?;
        metrics::counter!("alertforge_rules_defined_total").increment(1);
        self.sink
            .publish(AlertEvent::RuleDefined { rule_id: id, name });
        Ok(id)
    }

    /// Ingests a sample, evaluates it against all matching rules, and drives the
    /// incident lifecycle (fire / update / auto-resolve). Returns the ids of any
    /// incidents that newly fired.
    ///
    /// # Errors
    /// Propagates storage failures.
    #[instrument(skip(self, sample), fields(metric = %sample.metric.as_str(), value = sample.value))]
    pub async fn ingest_sample(&self, sample: Sample) -> Result<Vec<IncidentId>, CoreError> {
        let now = self.clock.now();
        let rules = self.rules.list().await?;
        let mut fired = Vec::new();
        let mut any_breach = false;

        for rule in rules
            .iter()
            .filter(|r| r.metric == sample.metric.as_str())
            .filter(|r| selector_matches(&r.selector, &sample.labels))
        {
            let key = dedup_key(rule.id, &sample.labels);
            if rule.breaches(sample.value) {
                any_breach = true;
                if let Some(mut inc) = self.incidents.find_active(&key).await? {
                    inc.value = sample.value;
                    inc.updated_at = now;
                    self.incidents.upsert(inc).await?;
                } else if self.breach_is_ready(&key, rule.for_secs, now) {
                    let inc = Incident::fire(rule, &sample, key.clone(), now);
                    let id = inc.id;
                    let severity = inc.severity;
                    self.incidents.upsert(inc).await?;
                    self.pending.lock().remove(&key);
                    metrics::counter!("alertforge_incidents_fired_total", "severity" => severity.name())
                        .increment(1);
                    self.sink.publish(AlertEvent::IncidentFired {
                        incident_id: id,
                        rule_id: rule.id,
                        severity,
                    });
                    fired.push(id);
                }
            } else {
                self.pending.lock().remove(&key);
                if self.eval.auto_resolve {
                    if let Some(mut inc) = self.incidents.find_active(&key).await? {
                        inc.resolve(now)?;
                        let id = inc.id;
                        self.incidents.upsert(inc).await?;
                        self.sink
                            .publish(AlertEvent::IncidentResolved { incident_id: id });
                    }
                }
            }
        }

        metrics::counter!("alertforge_samples_total").increment(1);
        self.sink.publish(AlertEvent::SampleEvaluated {
            metric: sample.metric.as_str().to_string(),
            value: sample.value,
            breached: any_breach,
        });
        Ok(fired)
    }

    /// Acknowledges an incident.
    ///
    /// # Errors
    /// [`CoreError::NotFound`] if unknown, [`CoreError::Conflict`] if resolved.
    #[instrument(skip(self))]
    pub async fn ack_incident(&self, id: IncidentId) -> Result<Incident, CoreError> {
        let mut inc = self.load_incident(id).await?;
        inc.ack(self.clock.now())?;
        self.incidents.upsert(inc.clone()).await?;
        self.sink
            .publish(AlertEvent::IncidentAcked { incident_id: id });
        Ok(inc)
    }

    /// Resolves an incident.
    ///
    /// # Errors
    /// [`CoreError::NotFound`] if unknown, [`CoreError::Conflict`] if resolved.
    #[instrument(skip(self))]
    pub async fn resolve_incident(&self, id: IncidentId) -> Result<Incident, CoreError> {
        let mut inc = self.load_incident(id).await?;
        inc.resolve(self.clock.now())?;
        self.incidents.upsert(inc.clone()).await?;
        self.sink
            .publish(AlertEvent::IncidentResolved { incident_id: id });
        Ok(inc)
    }

    // ---- Queries ------------------------------------------------------------

    /// Lists all rules.
    ///
    /// # Errors
    /// Propagates storage failures.
    pub async fn list_rules(&self) -> Result<Vec<AlertRule>, CoreError> {
        self.rules.list().await
    }

    /// Fetches a rule by id.
    ///
    /// # Errors
    /// Propagates storage failures.
    pub async fn get_rule(&self, id: RuleId) -> Result<Option<AlertRule>, CoreError> {
        self.rules.get(id).await
    }

    /// Lists all incidents.
    ///
    /// # Errors
    /// Propagates storage failures.
    pub async fn list_incidents(&self) -> Result<Vec<Incident>, CoreError> {
        self.incidents.list().await
    }

    /// Lists only the active (firing or acked) incidents.
    ///
    /// # Errors
    /// Propagates storage failures.
    pub async fn active_incidents(&self) -> Result<Vec<Incident>, CoreError> {
        Ok(self
            .incidents
            .list()
            .await?
            .into_iter()
            .filter(|i| i.state.is_active())
            .collect())
    }

    /// Fetches an incident by id.
    ///
    /// # Errors
    /// Propagates storage failures.
    pub async fn get_incident(&self, id: IncidentId) -> Result<Option<Incident>, CoreError> {
        self.incidents.get(id).await
    }

    // ---- Internals ----------------------------------------------------------

    async fn load_incident(&self, id: IncidentId) -> Result<Incident, CoreError> {
        self.incidents.get(id).await?.ok_or(CoreError::NotFound {
            entity: "incident",
            id: id.to_string(),
        })
    }

    /// Records/checks the first-breach time and reports whether `for_secs` has
    /// elapsed. `for_secs == 0` fires immediately.
    fn breach_is_ready(&self, key: &str, for_secs: u64, now: DateTime<Utc>) -> bool {
        let mut pending = self.pending.lock();
        let since = *pending.entry(key.to_string()).or_insert(now);
        let elapsed = (now - since).num_seconds().max(0) as u64;
        elapsed >= for_secs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::{IncidentRepository, RuleRepository};
    use async_trait::async_trait;
    use parking_lot::Mutex as PMutex;
    use std::sync::Arc;

    use alertforge_types::Comparator;

    #[derive(Default)]
    struct FakeRules(PMutex<Vec<AlertRule>>);

    #[async_trait]
    impl RuleRepository for FakeRules {
        async fn upsert(&self, rule: AlertRule) -> Result<(), CoreError> {
            let mut v = self.0.lock();
            v.retain(|r| r.id != rule.id);
            v.push(rule);
            Ok(())
        }
        async fn get(&self, id: RuleId) -> Result<Option<AlertRule>, CoreError> {
            Ok(self.0.lock().iter().find(|r| r.id == id).cloned())
        }
        async fn list(&self) -> Result<Vec<AlertRule>, CoreError> {
            Ok(self.0.lock().clone())
        }
    }

    #[derive(Default)]
    struct FakeIncidents(PMutex<Vec<Incident>>);

    #[async_trait]
    impl IncidentRepository for FakeIncidents {
        async fn upsert(&self, inc: Incident) -> Result<(), CoreError> {
            let mut v = self.0.lock();
            v.retain(|i| i.id != inc.id);
            v.push(inc);
            Ok(())
        }
        async fn get(&self, id: IncidentId) -> Result<Option<Incident>, CoreError> {
            Ok(self.0.lock().iter().find(|i| i.id == id).cloned())
        }
        async fn list(&self) -> Result<Vec<Incident>, CoreError> {
            Ok(self.0.lock().clone())
        }
        async fn find_active(&self, key: &str) -> Result<Option<Incident>, CoreError> {
            Ok(self
                .0
                .lock()
                .iter()
                .find(|i| i.dedup_key == key && i.state.is_active())
                .cloned())
        }
    }

    #[derive(Default, Clone)]
    struct CollectingSink(Arc<PMutex<Vec<AlertEvent>>>);
    impl EventSink for CollectingSink {
        fn publish(&self, event: AlertEvent) {
            self.0.lock().push(event);
        }
    }

    struct FixedClock(DateTime<Utc>);
    impl WallClock for FixedClock {
        fn now(&self) -> DateTime<Utc> {
            self.0
        }
    }

    fn engine() -> AlertEngine<FakeRules, FakeIncidents, CollectingSink, FixedClock> {
        AlertEngine::new(
            FakeRules::default(),
            FakeIncidents::default(),
            CollectingSink::default(),
            FixedClock(Utc::now()),
            EvalConfig::default(),
        )
    }

    fn cpu_rule() -> AlertRule {
        AlertRule::define(
            RuleId::new(),
            "high cpu",
            "cpu.usage",
            Comparator::GreaterThan,
            80.0,
            Severity::Critical,
            0,
            Labels::new(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn breach_fires_incident_then_recovery_resolves() {
        let eng = engine();
        let rule = cpu_rule();
        eng.define_rule(rule.clone()).await.unwrap();

        let breach = Sample::new("cpu.usage", 95.0, Labels::new()).unwrap();
        let fired = eng.ingest_sample(breach).await.unwrap();
        assert_eq!(fired.len(), 1);
        assert_eq!(eng.active_incidents().await.unwrap().len(), 1);

        // duplicate breach does not create a second incident
        let again = Sample::new("cpu.usage", 97.0, Labels::new()).unwrap();
        assert!(eng.ingest_sample(again).await.unwrap().is_empty());
        assert_eq!(eng.active_incidents().await.unwrap().len(), 1);

        // recovery auto-resolves
        let ok = Sample::new("cpu.usage", 10.0, Labels::new()).unwrap();
        eng.ingest_sample(ok).await.unwrap();
        assert_eq!(eng.active_incidents().await.unwrap().len(), 0);
    }

    #[tokio::test]
    async fn ack_then_resolve_lifecycle() {
        let eng = engine();
        eng.define_rule(cpu_rule()).await.unwrap();
        let id = eng
            .ingest_sample(Sample::new("cpu.usage", 90.0, Labels::new()).unwrap())
            .await
            .unwrap()[0];

        let acked = eng.ack_incident(id).await.unwrap();
        assert_eq!(acked.state, IncidentState::Acked);
        let resolved = eng.resolve_incident(id).await.unwrap();
        assert_eq!(resolved.state, IncidentState::Resolved);
    }

    #[tokio::test]
    async fn ack_resolved_incident_conflicts() {
        let eng = engine();
        eng.define_rule(cpu_rule()).await.unwrap();
        let id = eng
            .ingest_sample(Sample::new("cpu.usage", 90.0, Labels::new()).unwrap())
            .await
            .unwrap()[0];
        eng.resolve_incident(id).await.unwrap();
        let err = eng.ack_incident(id).await.unwrap_err();
        assert_eq!(err.code(), "CONFLICT");
    }

    #[tokio::test]
    async fn non_matching_metric_does_not_fire() {
        let eng = engine();
        eng.define_rule(cpu_rule()).await.unwrap();
        let fired = eng
            .ingest_sample(Sample::new("mem.usage", 99.0, Labels::new()).unwrap())
            .await
            .unwrap();
        assert!(fired.is_empty());
    }

    #[tokio::test]
    async fn ack_unknown_incident_not_found() {
        let eng = engine();
        let err = eng.ack_incident(IncidentId::new()).await.unwrap_err();
        assert_eq!(err.code(), "NOT_FOUND");
    }
}
