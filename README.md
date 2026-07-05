# AlertForge

> A resilient, observable **alert-rule evaluation & incident-management** control
> plane in Rust — define threshold rules, stream in metric samples, and drive
> incidents through a `firing → acked → resolved` lifecycle with deduplication
> and auto-recovery.

[![CI](https://github.com/ABHIJEET-MUNESHWAR/AlertForge/actions/workflows/ci.yml/badge.svg)](https://github.com/ABHIJEET-MUNESHWAR/AlertForge/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/rust-1.89-orange.svg)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![GraphQL](https://img.shields.io/badge/API-GraphQL-e10098.svg)](https://graphql.org)

## Table of Contents

- [Why AlertForge](#why-alertforge)
- [Architecture](#architecture)
- [Incident lifecycle](#incident-lifecycle)
- [Crate layout](#crate-layout)
- [GraphQL API](#graphql-api)
- [Getting started](#getting-started)
- [Web console](#web-console)
- [Configuration](#configuration)
- [Observability](#observability)
- [Resilience](#resilience)
- [Testing](#testing)
- [Benchmarks & complexity](#benchmarks--complexity)
- [Production notes](#production-notes)

## Why AlertForge

Observability platforms need a component that turns a firehose of metric samples
into a small number of *actionable, deduplicated* incidents. AlertForge is that
component, built to the team's production standards:

- **Deduplication** — many breaching samples from the same series collapse onto
  one incident (keyed by rule + labels).
- **Stateful lifecycle** — a compile-time-enforced state machine
  (`Firing → Acked → Resolved`) with legal-transition guarantees.
- **`for` durations** — a breach must persist for `for_secs` before it fires,
  suppressing flapping.
- **Auto-recovery** — a recovering sample resolves its active incident.
- **Label selectors** — rules target subsets of series (e.g. `env=prod`).

## Architecture

Hexagonal / ports-and-adapters. The domain core is pure and depends on no web
framework or database; adapters plug in at the edges. Commands and queries are
segregated (CQRS), and every state change is published as an event.

```mermaid
flowchart LR
    subgraph Edge
      GQL[async-graphql + axum]
      WS[WebSocket subscription]
    end
    subgraph Core["alertforge-core (pure domain)"]
      ENG[AlertEngine\nCQRS use-cases]
      SM[Incident state machine]
    end
    subgraph Ports
      RR[[RuleRepository]]
      IR[[IncidentRepository]]
      ES[[EventSink]]
      WC[[WallClock]]
    end
    subgraph Adapters["alertforge-infra"]
      RS[(InMemoryRuleStore)]
      IS[(InMemoryIncidentStore)]
      BUS[(BroadcastEventSink)]
    end
    GQL -->|commands / queries| ENG
    ENG --> SM
    ENG --> RR --> RS
    ENG --> IR --> IS
    ENG --> ES --> BUS --> WS
    ENG --> WC
```

## Incident lifecycle

```mermaid
sequenceDiagram
    participant C as Client
    participant E as AlertEngine
    participant I as IncidentRepo
    participant B as Event Bus
    C->>E: ingestSample(cpu.usage=95, env=prod)
    E->>E: match rules + evaluate breach
    E->>I: find_active(dedup_key)
    alt no active incident and for_secs elapsed
        E->>I: upsert(Incident: Firing)
        E->>B: IncidentFired
    else already active
        E->>I: update value/timestamp (dedup)
    end
    C->>E: ackIncident(id)
    E->>I: state = Acked
    E->>B: IncidentAcked
    C->>E: ingestSample(cpu.usage=10, env=prod)
    E->>I: state = Resolved (auto-recovery)
    E->>B: IncidentResolved
```

Legal transitions (enforced in [`crates/alertforge-core/src/engine.rs`](crates/alertforge-core/src/engine.rs)):

```mermaid
stateDiagram-v2
    [*] --> Firing: breach persists ≥ for_secs
    Firing --> Acked: ackIncident
    Firing --> Resolved: recovery / resolveIncident
    Acked --> Resolved: recovery / resolveIncident
    Resolved --> [*]
```

## Crate layout

| Crate | Responsibility | Depends on |
|---|---|---|
| [`alertforge-types`](crates/alertforge-types) | Pure value objects: ids, `Severity`, `Comparator`, `AlertRule`, `Sample`, selectors | — |
| [`alertforge-resilience`](crates/alertforge-resilience) | Clock, timeout, retry, circuit breaker, rate limiter (generic over `Clock`) | — |
| [`alertforge-core`](crates/alertforge-core) | Ports + `AlertEngine` (CQRS) + incident state machine | types, resilience |
| [`alertforge-infra`](crates/alertforge-infra) | `dashmap` stores + broadcast event bus | core, types |
| [`alertforge-api`](crates/alertforge-api) | GraphQL schema, DTOs, rate-limited resolvers | core, infra |
| [`alertforge-node`](crates/alertforge-node) | Composition root: config, telemetry, HTTP server, demo | all |

Dependencies point inward; the core never imports a framework.

## GraphQL API

8 operations (4 queries, 3 mutations, 1 subscription):

| Kind | Operation | Purpose |
|---|---|---|
| Query | `health` | Liveness probe |
| Query | `rules` / `rule(id)` | List / fetch alert rules |
| Query | `incidents` / `activeIncidents` / `incident(id)` | Inspect incidents |
| Mutation | `defineRule(...)` | Create a threshold rule |
| Mutation | `ingestSample(metric, value, labels)` | Evaluate a sample; returns fired incident ids |
| Mutation | `ackIncident(id)` / `resolveIncident(id)` | Drive the lifecycle |
| Subscription | `incidentEvents` | Live stream of `AlertEvent`s |

All mutations are guarded by a boundary token-bucket rate limiter; errors carry a
stable `code` extension (`VALIDATION`, `NOT_FOUND`, `CONFLICT`, `RATE_LIMITED`,
`STORAGE`).

## Getting started

```bash
# run the full lifecycle demo (no network needed)
cargo run -p alertforge-node -- demo

# start the GraphQL server (Playground at http://localhost:8080/)
cargo run -p alertforge-node -- serve
```

Example session:

```graphql
mutation {
  defineRule(name: "High CPU", metric: "cpu.usage",
             comparator: GREATER_THAN, threshold: 80.0, severity: CRITICAL,
             selector: [{ key: "env", value: "prod" }]) { id }
}
mutation { ingestSample(metric: "cpu.usage", value: 95.0,
                        labels: [{ key: "env", value: "prod" }]) }
query { activeIncidents { id severity state value } }
```

## Web console

A minimal **React + Vite + TypeScript** console lives in [`frontend/`](frontend):
live rules, active incidents with severity colouring, and forms to define rules,
ingest samples, and ack/resolve incidents. See [`frontend/README.md`](frontend/README.md).

## Configuration

Via flags or environment variables (12-factor):

| Variable | Flag | Default | Meaning |
|---|---|---|---|
| `AF_BIND_ADDR` | `--bind-addr` | `0.0.0.0:8080` | HTTP listen address |
| `AF_RATE_LIMIT_RPS` | `--rate-limit-rps` | `100` | Mutation rate limit (req/s) |
| `AF_AUTO_RESOLVE` | `--auto-resolve` | `true` | Recovery auto-resolves incidents |
| `RUST_LOG` | — | `info` | Tracing filter |

## Observability

- **Structured tracing** — JSON logs, `#[instrument]` spans on every command.
- **Prometheus metrics** at `/metrics`:
  `alertforge_rules_defined_total`, `alertforge_samples_total`,
  `alertforge_incidents_fired_total{severity}`,
  `alertforge_events_published_total{kind}`.
- `/health` liveness endpoint; request timeouts + tracing via `tower-http`.

## Resilience

The reusable `alertforge-resilience` crate provides `with_timeout`, `retry_if`
with backoff, a `CircuitBreaker`, and a token-bucket `RateLimiter` — all generic
over an injectable `Clock` for deterministic tests. The API applies the rate
limiter at the mutation boundary; the HTTP layer adds a 15s request timeout.

## Testing

`cargo test --workspace` — **50 tests**, all green.

| Crate | Tests | Focus |
|---|---:|---|
| alertforge-types | 13 | value-object validation, comparators, dedup keys |
| alertforge-resilience | 13 | timeout/retry/breaker/rate-limit (manual clock) |
| alertforge-core | 8 | fire/dedup/recovery, ack/resolve, conflicts, not-found |
| alertforge-infra | 4 | store round-trips, active-incident filtering |
| alertforge-api | 7 | GraphQL happy paths, validation, rate limiting |
| alertforge-node | 4 + 1 | config parsing, startup, end-to-end GraphQL flow |

Happy paths and edge cases (selector mismatch, resolved-incident conflict,
unknown id, exhausted rate limit) are all covered.

## Benchmarks & complexity

Criterion bench: [`crates/alertforge-node/benches/evaluate.rs`](crates/alertforge-node/benches/evaluate.rs)
measures `ingest_sample` as the rule count grows.

```bash
cargo bench -p alertforge-node
```

| Operation | Time complexity | Notes |
|---|---|---|
| `ingest_sample` | `O(R)` | R = defined rules; each checked for metric+selector match |
| `find_active` (in-mem) | `O(N)` | N = incidents; `O(1)` with the SQL partial-unique index |
| `ack` / `resolve` | `O(1)` | direct id lookup |
| `define_rule` | `O(1)` | sharded `dashmap` insert |

## Production notes

- **Durable adapter**: implement `RuleRepository` / `IncidentRepository` over
  `sqlx` + Postgres using [`migrations/0001_init.sql`](migrations/0001_init.sql)
  (JSONB labels + GIN indexes, a partial-unique index for one active incident per
  dedup key, and RANGE-partitioned `samples`). The event bus becomes an outbox.
- **Docker**: multi-stage, non-root image — `docker compose up node prometheus`.
- **Scaling**: shard rule evaluation by metric namespace; samples partition by
  time for cheap retention drops.
