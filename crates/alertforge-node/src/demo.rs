//! A self-contained demo exercising the full alerting lifecycle end to end.

use std::sync::Arc;

use tracing::info;

use alertforge_core::{AlertEngine, EvalConfig, IncidentState, SystemWallClock};
use alertforge_infra::{BroadcastEventSink, InMemoryIncidentStore, InMemoryRuleStore};
use alertforge_types::{AlertRule, Comparator, Labels, RuleId, Sample, Severity};

type DemoEngine =
    AlertEngine<InMemoryRuleStore, InMemoryIncidentStore, BroadcastEventSink, SystemWallClock>;

fn engine() -> Arc<DemoEngine> {
    let bus = BroadcastEventSink::new(64);
    Arc::new(AlertEngine::new(
        InMemoryRuleStore::new(),
        InMemoryIncidentStore::new(),
        bus,
        SystemWallClock,
        EvalConfig::default(),
    ))
}

fn labels(pairs: &[(&str, &str)]) -> Labels {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

/// Runs the scenario and returns the number of incidents still active at the
/// end (used by tests to assert the recovery path).
///
/// # Errors
/// Propagates any engine error.
pub async fn scenario() -> anyhow::Result<usize> {
    let eng = engine();

    // 1. Define a critical CPU rule scoped to prod.
    let rule = AlertRule::define(
        RuleId::new(),
        "High CPU (prod)",
        "cpu.usage",
        Comparator::GreaterThan,
        80.0,
        Severity::Critical,
        0,
        labels(&[("env", "prod")]),
    )?;
    eng.define_rule(rule).await?;
    info!("defined rule: cpu.usage > 80 (prod)");

    // 2. A prod host breaches -> incident fires.
    let fired = eng
        .ingest_sample(Sample::new(
            "cpu.usage",
            95.0,
            labels(&[("env", "prod"), ("host", "web-1")]),
        )?)
        .await?;
    info!(count = fired.len(), "breaching sample ingested");

    // 3. A dev host at the same value does NOT fire (selector mismatch).
    eng.ingest_sample(Sample::new(
        "cpu.usage",
        99.0,
        labels(&[("env", "dev"), ("host", "lab-1")]),
    )?)
    .await?;

    // 4. Operator acknowledges the incident.
    if let Some(id) = fired.first() {
        let acked = eng.ack_incident(*id).await?;
        info!(state = acked.state.name(), "incident acknowledged");
    }

    // 5. The host recovers -> incident auto-resolves.
    eng.ingest_sample(Sample::new(
        "cpu.usage",
        12.0,
        labels(&[("env", "prod"), ("host", "web-1")]),
    )?)
    .await?;

    let active = eng.active_incidents().await?;
    for inc in &active {
        info!(id = %inc.id, state = inc.state.name(), "still active");
    }
    debug_assert!(active.iter().all(|i| i.state != IncidentState::Resolved));
    info!(active = active.len(), "demo complete");
    Ok(active.len())
}

/// Runs the demo scenario and prints a one-line summary.
///
/// # Errors
/// Propagates any engine error.
pub async fn run() -> anyhow::Result<()> {
    let active = scenario().await?;
    println!("demo complete: {active} incident(s) still active");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn scenario_ends_with_no_active_incidents() {
        // Fires one incident, acks it, then recovery resolves it -> 0 active.
        assert_eq!(scenario().await.unwrap(), 0);
    }
}
