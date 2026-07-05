//! # alertforge-core
//!
//! The AlertForge domain core. It defines the **ports** (traits) the outside
//! world must implement and the [`AlertEngine`] use-case orchestrator that
//! drives rule definition, sample ingestion, evaluation, and the incident
//! lifecycle. It depends only on [`alertforge_types`] — never on a web framework
//! or a concrete database.
//!
//! ## Architecture (hexagonal / ports-and-adapters)
//!
//! ```text
//!   API adapter ─▶ AlertEngine ─▶ RuleRepository (port)     ─▶ infra adapter
//!                       │        ─▶ IncidentRepository (port) ─▶ infra adapter
//!                       └────────▶ EventSink (port)           ─▶ infra adapter
//! ```
//!
//! The engine is generic over its ports so tests can inject mocks and production
//! can inject SQL adapters — Dependency Inversion in practice.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod engine;
pub mod error;
pub mod event;
pub mod ports;

pub use engine::{AlertEngine, EvalConfig, Incident, IncidentState};
pub use error::CoreError;
pub use event::AlertEvent;
pub use ports::EventSink;
pub use ports::{IncidentRepository, RuleRepository, SystemWallClock, WallClock};
