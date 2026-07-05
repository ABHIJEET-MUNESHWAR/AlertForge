//! Startup wiring: construct the engine, its adapters, and the HTTP router.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use axum::http::StatusCode;
use axum::routing::get;
use axum::Router;
use metrics_exporter_prometheus::PrometheusHandle;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;
use tracing::info;

use alertforge_api::{build_schema, router as graphql_router, ConcreteEngine, ServiceState};
use alertforge_core::{AlertEngine, EvalConfig, SystemWallClock};
use alertforge_infra::{BroadcastEventSink, InMemoryIncidentStore, InMemoryRuleStore};
use alertforge_resilience::system_rate_limiter;

use crate::config::ServeArgs;

/// Assembles the shared [`ServiceState`] from configuration.
#[must_use]
pub fn build_state(args: &ServeArgs) -> ServiceState {
    let bus = BroadcastEventSink::new(1024);
    let engine: Arc<ConcreteEngine> = Arc::new(AlertEngine::new(
        InMemoryRuleStore::new(),
        InMemoryIncidentStore::new(),
        bus.clone(),
        SystemWallClock,
        EvalConfig {
            auto_resolve: args.auto_resolve,
        },
    ));
    let rps = f64::from(args.rate_limit_rps.max(1));
    let rate_limiter = Arc::new(system_rate_limiter(rps, rps));
    ServiceState::new(engine, Arc::new(bus), rate_limiter)
}

/// Builds the full HTTP router: GraphQL, playground, subscriptions, `/metrics`,
/// `/health`, plus timeout and tracing middleware.
pub fn build_router(state: ServiceState, metrics: PrometheusHandle) -> Router {
    let schema = build_schema(state);
    graphql_router(schema)
        .route("/health", get(|| async { "ok" }))
        .route("/metrics", get(move || async move { metrics.render() }))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(15),
        ))
        .layer(TraceLayer::new_for_http())
}

/// Runs the GraphQL server until a shutdown signal is received.
///
/// # Errors
/// Fails if the Prometheus recorder cannot be installed or the socket cannot be
/// bound.
pub async fn serve(args: &ServeArgs) -> anyhow::Result<()> {
    let metrics = crate::telemetry::init_metrics()?;
    let state = build_state(args);
    let app = build_router(state, metrics);

    let listener = tokio::net::TcpListener::bind(&args.bind_addr)
        .await
        .with_context(|| format!("binding {}", args.bind_addr))?;
    info!(addr = %args.bind_addr, "alertforge-node listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;
    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    info!("shutdown signal received");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_state_constructs() {
        let _ = build_state(&ServeArgs::default());
    }
}
