//! # alertforge-infra
//!
//! Concrete adapters implementing the [`alertforge_core`] ports. The default
//! deployment uses lock-free in-memory stores (backed by [`dashmap`]) suitable
//! for a single control-plane node and for tests/benchmarks. A SQL-backed store
//! partitioned by time (see `migrations/`) is documented in the README for
//! horizontally-scaled deployments.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod bus;
pub mod store;

pub use bus::BroadcastEventSink;
pub use store::{InMemoryIncidentStore, InMemoryRuleStore};
