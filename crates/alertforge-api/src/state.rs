//! Shared GraphQL service state injected into every resolver.

use std::sync::Arc;

use alertforge_core::{AlertEngine, SystemWallClock};
use alertforge_infra::{BroadcastEventSink, InMemoryIncidentStore, InMemoryRuleStore};
use alertforge_resilience::RateLimiter;

/// The concrete engine wired for the default in-memory deployment.
pub type ConcreteEngine =
    AlertEngine<InMemoryRuleStore, InMemoryIncidentStore, BroadcastEventSink, SystemWallClock>;

/// Immutable, cheaply-cloneable state shared by all resolvers.
#[derive(Clone)]
pub struct ServiceState {
    /// The domain engine.
    pub engine: Arc<ConcreteEngine>,
    /// The event bus (for subscriptions).
    pub bus: Arc<BroadcastEventSink>,
    /// Boundary rate limiter guarding mutations.
    pub rate_limiter: Arc<RateLimiter>,
}

impl ServiceState {
    /// Assembles the state from its parts.
    #[must_use]
    pub fn new(
        engine: Arc<ConcreteEngine>,
        bus: Arc<BroadcastEventSink>,
        rate_limiter: Arc<RateLimiter>,
    ) -> Self {
        Self {
            engine,
            bus,
            rate_limiter,
        }
    }
}
