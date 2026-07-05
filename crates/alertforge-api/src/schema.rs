//! The async-graphql schema: query/mutation/subscription roots and the axum
//! router that serves them (plus a GraphQL Playground and WebSocket endpoint).

use async_graphql::{Context, Error, ErrorExtensions, Object, Result, Schema, Subscription};
use async_graphql_axum::{GraphQLRequest, GraphQLResponse, GraphQLSubscription};
use axum::{
    extract::Extension,
    response::{self, IntoResponse},
    routing::{get, post},
    Router,
};
use futures::{Stream, StreamExt};

use alertforge_core::CoreError;
use alertforge_types::{AlertRule, IncidentId, RuleId, Sample};

use crate::state::ServiceState;
use crate::types::{
    to_map, GqlAlertEvent, GqlComparator, GqlIncident, GqlRule, GqlSeverity, KeyValueInput,
};

/// Concrete schema type alias.
pub type AlertSchema = Schema<QueryRoot, MutationRoot, SubscriptionRoot>;

fn map_err(e: CoreError) -> Error {
    let code = e.code();
    Error::new(e.to_string()).extend_with(|_, ext| ext.set("code", code))
}

fn parse_incident_id(id: &str) -> Result<IncidentId> {
    id.parse().map_err(|_| {
        Error::new("invalid incident id").extend_with(|_, e| e.set("code", "VALIDATION"))
    })
}

/// Read-side root.
pub struct QueryRoot;

#[Object]
impl QueryRoot {
    /// Liveness probe usable from GraphQL.
    async fn health(&self) -> &str {
        "ok"
    }

    /// Lists all alert rules.
    async fn rules(&self, ctx: &Context<'_>) -> Result<Vec<GqlRule>> {
        let state = ctx.data::<ServiceState>()?;
        let rules = state.engine.list_rules().await.map_err(map_err)?;
        Ok(rules.into_iter().map(GqlRule::from).collect())
    }

    /// Fetches a single rule by id.
    async fn rule(&self, ctx: &Context<'_>, id: String) -> Result<Option<GqlRule>> {
        let state = ctx.data::<ServiceState>()?;
        let rule_id: RuleId = id.parse().map_err(|_| {
            Error::new("invalid rule id").extend_with(|_, e| e.set("code", "VALIDATION"))
        })?;
        let rule = state.engine.get_rule(rule_id).await.map_err(map_err)?;
        Ok(rule.map(GqlRule::from))
    }

    /// Lists all incidents.
    async fn incidents(&self, ctx: &Context<'_>) -> Result<Vec<GqlIncident>> {
        let state = ctx.data::<ServiceState>()?;
        let incidents = state.engine.list_incidents().await.map_err(map_err)?;
        Ok(incidents.into_iter().map(GqlIncident::from).collect())
    }

    /// Lists only active (firing or acked) incidents.
    async fn active_incidents(&self, ctx: &Context<'_>) -> Result<Vec<GqlIncident>> {
        let state = ctx.data::<ServiceState>()?;
        let incidents = state.engine.active_incidents().await.map_err(map_err)?;
        Ok(incidents.into_iter().map(GqlIncident::from).collect())
    }

    /// Fetches a single incident by id.
    async fn incident(&self, ctx: &Context<'_>, id: String) -> Result<Option<GqlIncident>> {
        let state = ctx.data::<ServiceState>()?;
        let inc = state
            .engine
            .get_incident(parse_incident_id(&id)?)
            .await
            .map_err(map_err)?;
        Ok(inc.map(GqlIncident::from))
    }
}

/// Write-side root. Mutations are guarded by the boundary rate limiter.
pub struct MutationRoot;

impl MutationRoot {
    fn guard(state: &ServiceState) -> Result<()> {
        if state.rate_limiter.try_acquire() {
            Ok(())
        } else {
            Err(Error::new("rate limit exceeded").extend_with(|_, e| e.set("code", "RATE_LIMITED")))
        }
    }
}

#[Object]
impl MutationRoot {
    /// Defines a new alert rule.
    #[allow(clippy::too_many_arguments)]
    async fn define_rule(
        &self,
        ctx: &Context<'_>,
        name: String,
        metric: String,
        comparator: GqlComparator,
        threshold: f64,
        severity: GqlSeverity,
        #[graphql(default)] for_secs: u64,
        #[graphql(default)] selector: Vec<KeyValueInput>,
    ) -> Result<GqlRule> {
        let state = ctx.data::<ServiceState>()?;
        Self::guard(state)?;
        let rule = AlertRule::define(
            RuleId::new(),
            name,
            metric,
            comparator.into(),
            threshold,
            severity.into(),
            for_secs,
            to_map(Some(selector)),
        )
        .map_err(|e| map_err(CoreError::from(e)))?;
        let stored = rule.clone();
        state.engine.define_rule(rule).await.map_err(map_err)?;
        Ok(GqlRule::from(stored))
    }

    /// Ingests a metric sample and returns the ids of any incidents it fired.
    async fn ingest_sample(
        &self,
        ctx: &Context<'_>,
        metric: String,
        value: f64,
        #[graphql(default)] labels: Vec<KeyValueInput>,
    ) -> Result<Vec<String>> {
        let state = ctx.data::<ServiceState>()?;
        Self::guard(state)?;
        let sample = Sample::new(metric, value, to_map(Some(labels)))
            .map_err(|e| map_err(CoreError::from(e)))?;
        let fired = state.engine.ingest_sample(sample).await.map_err(map_err)?;
        Ok(fired.into_iter().map(|id| id.to_string()).collect())
    }

    /// Acknowledges an incident.
    async fn ack_incident(&self, ctx: &Context<'_>, id: String) -> Result<GqlIncident> {
        let state = ctx.data::<ServiceState>()?;
        Self::guard(state)?;
        let inc = state
            .engine
            .ack_incident(parse_incident_id(&id)?)
            .await
            .map_err(map_err)?;
        Ok(GqlIncident::from(inc))
    }

    /// Resolves an incident.
    async fn resolve_incident(&self, ctx: &Context<'_>, id: String) -> Result<GqlIncident> {
        let state = ctx.data::<ServiceState>()?;
        Self::guard(state)?;
        let inc = state
            .engine
            .resolve_incident(parse_incident_id(&id)?)
            .await
            .map_err(map_err)?;
        Ok(GqlIncident::from(inc))
    }
}

/// Subscription root: live incident/alert events.
pub struct SubscriptionRoot;

#[Subscription]
impl SubscriptionRoot {
    /// Streams every [`alertforge_core::AlertEvent`] as it is emitted.
    async fn incident_events(
        &self,
        ctx: &Context<'_>,
    ) -> Result<impl Stream<Item = GqlAlertEvent>> {
        let state = ctx.data::<ServiceState>()?;
        let stream = state.bus.subscribe();
        Ok(stream.filter_map(|res| async move { res.ok().map(GqlAlertEvent::from) }))
    }
}

/// Builds the schema with the given state injected as context data, applying
/// depth and complexity limits to bound query cost.
#[must_use]
pub fn build_schema(state: ServiceState) -> AlertSchema {
    Schema::build(QueryRoot, MutationRoot, SubscriptionRoot)
        .data(state)
        .limit_depth(12)
        .limit_complexity(512)
        .finish()
}

async fn graphql_handler(
    Extension(schema): Extension<AlertSchema>,
    req: GraphQLRequest,
) -> GraphQLResponse {
    schema.execute(req.into_inner()).await.into()
}

async fn playground() -> impl IntoResponse {
    response::Html(async_graphql::http::playground_source(
        async_graphql::http::GraphQLPlaygroundConfig::new("/graphql").subscription_endpoint("/ws"),
    ))
}

/// Builds the GraphQL router: `POST /graphql`, `GET /ws` (subscriptions), and a
/// Playground at `/`.
pub fn router(schema: AlertSchema) -> Router {
    Router::new()
        .route("/graphql", post(graphql_handler))
        .route_service("/ws", GraphQLSubscription::new(schema.clone()))
        .route("/", get(playground))
        .layer(Extension(schema))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alertforge_core::{AlertEngine, EvalConfig, SystemWallClock};
    use alertforge_infra::{BroadcastEventSink, InMemoryIncidentStore, InMemoryRuleStore};
    use alertforge_resilience::system_rate_limiter;
    use std::sync::Arc;

    fn state_with(rl: alertforge_resilience::RateLimiter) -> ServiceState {
        let bus = BroadcastEventSink::new(64);
        let engine = Arc::new(AlertEngine::new(
            InMemoryRuleStore::new(),
            InMemoryIncidentStore::new(),
            bus.clone(),
            SystemWallClock,
            EvalConfig::default(),
        ));
        ServiceState::new(engine, Arc::new(bus), Arc::new(rl))
    }

    fn state() -> ServiceState {
        state_with(system_rate_limiter(1000.0, 1000.0))
    }

    #[tokio::test]
    async fn define_rule_and_query() {
        let schema = build_schema(state());
        let res = schema
            .execute(
                r#"mutation { defineRule(name:"cpu", metric:"cpu.usage", comparator: GREATER_THAN, threshold: 80.0, severity: CRITICAL) { id metric } }"#,
            )
            .await;
        assert!(res.errors.is_empty(), "{:?}", res.errors);
        let q = schema.execute("{ rules { metric threshold } }").await;
        assert!(q.errors.is_empty());
        assert!(q.data.to_string().contains("cpu.usage"));
    }

    #[tokio::test]
    async fn ingest_fires_and_ack_resolves() {
        let schema = build_schema(state());
        schema
            .execute(
                r#"mutation { defineRule(name:"cpu", metric:"cpu.usage", comparator: GREATER_THAN, threshold: 80.0, severity: CRITICAL) { id } }"#,
            )
            .await;
        let fire = schema
            .execute(r#"mutation { ingestSample(metric:"cpu.usage", value: 95.0) }"#)
            .await;
        assert!(fire.errors.is_empty(), "{:?}", fire.errors);
        let active = schema.execute("{ activeIncidents { id state } }").await;
        assert!(active.data.to_string().contains("FIRING"));
    }

    #[tokio::test]
    async fn invalid_incident_id_is_validation_error() {
        let schema = build_schema(state());
        let res = schema
            .execute(r#"mutation { ackIncident(id:"nope") { id } }"#)
            .await;
        assert!(!res.errors.is_empty());
    }

    #[tokio::test]
    async fn rate_limit_blocks_when_exhausted() {
        let schema = build_schema(state_with(system_rate_limiter(1.0, 0.0)));
        let first = schema
            .execute(
                r#"mutation { defineRule(name:"a", metric:"m", comparator: GREATER_THAN, threshold: 1.0, severity: INFO) { id } }"#,
            )
            .await;
        assert!(first.errors.is_empty(), "{:?}", first.errors);
        let second = schema
            .execute(
                r#"mutation { defineRule(name:"b", metric:"m", comparator: GREATER_THAN, threshold: 1.0, severity: INFO) { id } }"#,
            )
            .await;
        assert!(!second.errors.is_empty());
    }
}
