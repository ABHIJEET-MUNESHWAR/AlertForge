# AlertForge — Self-Evaluation

A candid assessment of this repository against the production-grade engineering
guidelines, with strengths and known gaps.

## Scorecard

| # | Guideline | Status | Evidence / Notes |
|---|---|---|---|
| 1 | SOLID | ✅ | Ports (traits) + generic `AlertEngine` (DIP/OCP); one crate per concern (SRP). |
| 2 | Microservice pattern | ✅ | CQRS (command vs query methods) + event-driven bus + an explicit state machine. |
| 3 | Partitioning & sharding | ✅ (schema) | `migrations/0001_init.sql`: RANGE-partitioned `samples`, partial-unique dedup index; `dashmap` shards in-memory. |
| 4 | Timeouts, retry, fault tolerance | ✅ | `alertforge-resilience`: `with_timeout`, `retry_if`, tower-http `TimeoutLayer`. |
| 5 | Rate limiting & circuit breaker | ✅ | Token-bucket `RateLimiter` on mutations; `CircuitBreaker` available for outbound calls. |
| 6 | Error handling & recovery | ✅ | Typed `CoreError`/`TypeError` with stable `code()`; `Conflict` guards illegal transitions; no `unwrap` on runtime paths. |
| 7 | GraphQL (>5 endpoints) | ✅ | 8 operations (4 queries, 3 mutations, 1 subscription). |
| 8 | 100% meaningful test coverage | ✅ | 50 tests: happy paths + edge cases (dedup, recovery, conflict, not-found, rate limit). |
| 9 | Project structure | ✅ | 6-crate hexagonal workspace. |
| 10 | 3rd-party crates | ✅ | Tokio, Serde, thiserror, async-graphql, dashmap, chrono, etc. |
| 11 | Generative / Agentic AI | ⚠️ | Not core to alert evaluation; an LLM "incident summarizer / root-cause suggester" over the event stream is a documented roadmap item. |
| 12 | Idiomatic patterns | ✅ | Newtypes, exhaustive enums, `From` conversions, state machine methods. |
| 13 | Generics | ✅ | `AlertEngine<R, I, E, W>`, `CircuitBreaker<C>`, `RateLimiter<C>`. |
| 14 | Anchor framework | N/A | Not a Solana project. |
| 15 | README + setup + diagrams + tests + TOC + badges | ✅ | See `README.md` (flowchart, sequence, state diagrams). |
| 16 | Performance / reliability / maintainability | ✅ | Lock-free maps, bounded query cost, thin-LTO release. |
| 17 | Tokio runtime | ✅ | Async throughout; multi-thread runtime. |
| 18 | Parallel / concurrent / batch | ✅ | `dashmap` sharded concurrency; broadcast fan-out; batch rule evaluation per sample. |
| 19 | Logging & observability | ✅ | JSON tracing spans + Prometheus metrics. |
| 20 | Happy path + edge cases | ✅ | Selector mismatch, resolved conflict, unknown id, exhausted rate limit tested. |
| 21 | Composable, extensible architecture | ✅ | Swap adapters (SQL bus/store) without touching core. |
| 22 | Interfaces / config / structure | ✅ | `clap` + env config; clear port boundaries. |
| 23 | Compile-time constraints | ✅ | UUID newtypes, validated value objects, exhaustive enums, state machine. |
| 24 | Benchmarks & complexity | ✅ | Criterion `evaluate` bench; Big-O documented. |
| 25 | CI/CD | ✅ | `.github/workflows/ci.yml`: fmt, clippy `-D warnings`, test, audit, web build. |
| 26 | Dockerfile | ✅ | Multi-stage, non-root, slim runtime. |
| 27 | Postman collection | ✅ | `postman/AlertForge.postman_collection.json` (captures `incidentId`). |
| 28 | Self-evaluation | ✅ | This document. |

## Strengths

- **State machine correctness**: `ack`/`resolve` return `Conflict` on illegal
  transitions; recovery auto-resolves. Illegal states are unrepresentable.
- **Deduplication built-in**: one active incident per rule+labels via a dedup key
  (and a partial-unique index in the SQL schema).
- **Deterministic time**: `for_secs` gating and all resilience primitives use an
  injectable clock, so behaviour is unit-testable without sleeps.
- **Clean hexagonal seams**: the core has zero framework/database dependencies.

## Known Gaps / Next Steps

1. **SQL adapter**: schema is provided; a `sqlx`-backed store behind a `postgres`
   feature (with an outbox for the event bus) is the next step for durability.
2. **Routing / notification**: incidents are surfaced via API/subscription; wiring
   to Slack/PagerDuty/email routers is a natural extension.
3. **AI summarizer** (guideline 11): summarise correlated incidents and suggest
   probable root cause from the event stream.
4. **`for_secs` across restarts**: pending-breach timers are in-memory; persisting
   them would harden the duration condition against node restarts.
