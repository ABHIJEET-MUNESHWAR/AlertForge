//! Criterion benchmark for the sample-evaluation hot path.
//!
//! Measures `ingest_sample` throughput as the number of defined rules grows,
//! characterising the O(R) per-sample evaluation cost (R = rule count).

use std::sync::Arc;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use tokio::runtime::Runtime;

use alertforge_core::{AlertEngine, EvalConfig, SystemWallClock};
use alertforge_infra::{BroadcastEventSink, InMemoryIncidentStore, InMemoryRuleStore};
use alertforge_types::{AlertRule, Comparator, Labels, RuleId, Sample, Severity};

type Eng =
    AlertEngine<InMemoryRuleStore, InMemoryIncidentStore, BroadcastEventSink, SystemWallClock>;

fn build(rule_count: usize) -> Arc<Eng> {
    let bus = BroadcastEventSink::new(16);
    let eng = Arc::new(AlertEngine::new(
        InMemoryRuleStore::new(),
        InMemoryIncidentStore::new(),
        bus,
        SystemWallClock,
        EvalConfig::default(),
    ));
    let rt = Runtime::new().unwrap();
    rt.block_on(async {
        for i in 0..rule_count {
            let rule = AlertRule::define(
                RuleId::new(),
                format!("rule-{i}"),
                "cpu.usage",
                Comparator::GreaterThan,
                80.0,
                Severity::Warning,
                0,
                Labels::new(),
            )
            .unwrap();
            eng.define_rule(rule).await.unwrap();
        }
    });
    eng
}

fn bench_ingest(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let mut group = c.benchmark_group("ingest_sample");
    for &rules in &[10usize, 100, 1000] {
        let eng = build(rules);
        group.bench_with_input(BenchmarkId::from_parameter(rules), &rules, |b, _| {
            b.iter(|| {
                rt.block_on(async {
                    let s = Sample::new("cpu.usage", 50.0, Labels::new()).unwrap();
                    eng.ingest_sample(s).await.unwrap();
                });
            });
        });
    }
    group.finish();
}

criterion_group!(benches, bench_ingest);
criterion_main!(benches);
