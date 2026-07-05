//! # alertforge-api
//!
//! The GraphQL surface for AlertForge. Exposes queries (rules, incidents),
//! mutations (define rule, ingest sample, ack/resolve incident) guarded by a
//! boundary rate limiter, and a live `incidentEvents` subscription. Errors carry
//! a stable `code` extension for machine-friendly clients.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod schema;
pub mod state;
pub mod types;

pub use schema::{build_schema, router, AlertSchema, MutationRoot, QueryRoot, SubscriptionRoot};
pub use state::{ConcreteEngine, ServiceState};
