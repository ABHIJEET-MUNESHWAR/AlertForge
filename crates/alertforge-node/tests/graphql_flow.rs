//! End-to-end GraphQL flow test covering the full incident lifecycle.

use std::sync::Arc;

use alertforge_api::{build_schema, ServiceState};
use alertforge_core::{AlertEngine, EvalConfig, SystemWallClock};
use alertforge_infra::{BroadcastEventSink, InMemoryIncidentStore, InMemoryRuleStore};
use alertforge_resilience::system_rate_limiter;

fn schema() -> alertforge_api::AlertSchema {
    let bus = BroadcastEventSink::new(64);
    let engine = Arc::new(AlertEngine::new(
        InMemoryRuleStore::new(),
        InMemoryIncidentStore::new(),
        bus.clone(),
        SystemWallClock,
        EvalConfig::default(),
    ));
    let state = ServiceState::new(
        engine,
        Arc::new(bus),
        Arc::new(system_rate_limiter(1000.0, 1000.0)),
    );
    build_schema(state)
}

#[tokio::test]
async fn define_ingest_ack_resolve_lifecycle() {
    let schema = schema();

    // define rule
    let def = schema
        .execute(
            r#"mutation { defineRule(name:"cpu", metric:"cpu.usage", comparator: GREATER_THAN, threshold: 80.0, severity: CRITICAL, selector: [{key:"env", value:"prod"}]) { id } }"#,
        )
        .await;
    assert!(def.errors.is_empty(), "{:?}", def.errors);

    // ingest breaching sample -> fires
    let fire = schema
        .execute(
            r#"mutation { ingestSample(metric:"cpu.usage", value: 95.0, labels: [{key:"env", value:"prod"}]) }"#,
        )
        .await;
    assert!(fire.errors.is_empty(), "{:?}", fire.errors);

    // exactly one active incident, firing
    let active = schema
        .execute("{ activeIncidents { id state severity } }")
        .await;
    assert!(active.errors.is_empty());
    let text = active.data.to_string();
    assert!(text.contains("FIRING"), "{text}");
    assert!(text.contains("CRITICAL"), "{text}");

    // extract incident id
    let incidents = schema.execute("{ incidents { id } }").await;
    let data = incidents.data.into_json().unwrap();
    let id = data["incidents"][0]["id"].as_str().unwrap().to_string();

    // ack
    let ack = schema
        .execute(format!(
            r#"mutation {{ ackIncident(id:"{id}") {{ state }} }}"#
        ))
        .await;
    assert!(ack.errors.is_empty(), "{:?}", ack.errors);
    assert!(ack.data.to_string().contains("ACKED"));

    // recovery sample resolves it
    let recover = schema
        .execute(
            r#"mutation { ingestSample(metric:"cpu.usage", value: 5.0, labels: [{key:"env", value:"prod"}]) }"#,
        )
        .await;
    assert!(recover.errors.is_empty(), "{:?}", recover.errors);

    let active2 = schema.execute("{ activeIncidents { id } }").await;
    let json = active2.data.into_json().unwrap();
    assert_eq!(json["activeIncidents"].as_array().unwrap().len(), 0);
}
