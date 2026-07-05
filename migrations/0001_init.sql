-- AlertForge initial schema.
--
-- The default deployment runs fully in-memory (dashmap-backed adapters). This
-- migration provisions the Postgres schema used by the optional SQL adapter for
-- horizontally-scaled, durable deployments. It demonstrates:
--   * JSONB label storage with GIN indexes for selector matching,
--   * a partial unique index enforcing one active incident per dedup key,
--   * RANGE partitioning of the high-volume `samples` table by observation time.

-- ---------------------------------------------------------------------------
-- Alert rules
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS alert_rules (
    id          UUID PRIMARY KEY,
    name        TEXT        NOT NULL,
    metric      TEXT        NOT NULL,
    comparator  TEXT        NOT NULL CHECK (comparator IN ('gt', 'gte', 'lt', 'lte')),
    threshold   DOUBLE PRECISION NOT NULL,
    severity    TEXT        NOT NULL CHECK (severity IN ('info', 'warning', 'critical')),
    for_secs    BIGINT      NOT NULL DEFAULT 0 CHECK (for_secs >= 0),
    selector    JSONB       NOT NULL DEFAULT '{}'::jsonb,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Fast lookup of rules that watch a given metric during evaluation.
CREATE INDEX IF NOT EXISTS idx_alert_rules_metric ON alert_rules (metric);
-- Selector matching against sample labels.
CREATE INDEX IF NOT EXISTS idx_alert_rules_selector ON alert_rules USING GIN (selector);

-- ---------------------------------------------------------------------------
-- Incidents
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS incidents (
    id          UUID PRIMARY KEY,
    rule_id     UUID        NOT NULL REFERENCES alert_rules (id) ON DELETE CASCADE,
    dedup_key   TEXT        NOT NULL,
    metric      TEXT        NOT NULL,
    severity    TEXT        NOT NULL,
    state       TEXT        NOT NULL CHECK (state IN ('firing', 'acked', 'resolved')),
    value       DOUBLE PRECISION NOT NULL,
    labels      JSONB       NOT NULL DEFAULT '{}'::jsonb,
    fired_at    TIMESTAMPTZ NOT NULL,
    updated_at  TIMESTAMPTZ NOT NULL
);

-- Deduplication: at most one *active* incident per dedup key.
CREATE UNIQUE INDEX IF NOT EXISTS uq_incidents_active_dedup
    ON incidents (dedup_key)
    WHERE state <> 'resolved';

CREATE INDEX IF NOT EXISTS idx_incidents_state ON incidents (state);
CREATE INDEX IF NOT EXISTS idx_incidents_rule ON incidents (rule_id);
CREATE INDEX IF NOT EXISTS idx_incidents_labels ON incidents USING GIN (labels);

-- ---------------------------------------------------------------------------
-- Samples (audit / replay) — RANGE partitioned by observation time.
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS samples (
    id           BIGSERIAL,
    metric       TEXT        NOT NULL,
    value        DOUBLE PRECISION NOT NULL,
    labels       JSONB       NOT NULL DEFAULT '{}'::jsonb,
    observed_at  TIMESTAMPTZ NOT NULL DEFAULT now()
) PARTITION BY RANGE (observed_at);

-- Monthly partitions. In production these are created ahead of time by a
-- scheduled job (e.g. pg_partman); two are seeded here as an example.
CREATE TABLE IF NOT EXISTS samples_2025_01 PARTITION OF samples
    FOR VALUES FROM ('2025-01-01') TO ('2025-02-01');
CREATE TABLE IF NOT EXISTS samples_2025_02 PARTITION OF samples
    FOR VALUES FROM ('2025-02-01') TO ('2025-03-01');

CREATE INDEX IF NOT EXISTS idx_samples_metric ON samples (metric, observed_at DESC);
