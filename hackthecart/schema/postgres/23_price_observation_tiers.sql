-- 010_price_observation_tiers.sql
-- Adds freshness tier to canonical_product and creates tiered price_observation hypertable.
-- Spec ref: §3 (scale tiers), §5 (price observation), §16 (Oracle provisioning).

BEGIN;

-- 1. Freshness tier on canonical_product
DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_type WHERE typname = 'product_freshness_tier'
    ) THEN
        CREATE TYPE product_freshness_tier AS ENUM ('hot','warm','cool','cold');
    END IF;
END $$;

ALTER TABLE canonical_product
    ADD COLUMN IF NOT EXISTS freshness_tier product_freshness_tier NOT NULL DEFAULT 'cool';

COMMENT ON COLUMN canonical_product.freshness_tier IS
    'How often we recrawl prices for this product: hot=hourly, warm=6h, cool=daily, cold=weekly.';

CREATE INDEX IF NOT EXISTS canonical_product_freshness_tier_idx
    ON canonical_product (freshness_tier);

-- 2. price_observation hypertable
CREATE TABLE IF NOT EXISTS price_observation (
    canonical_id        TEXT NOT NULL REFERENCES canonical_product(id) ON DELETE CASCADE,
    store_id            TEXT NOT NULL,
    observed_at         TIMESTAMPTZ NOT NULL,
    price_cents         INTEGER NOT NULL CHECK (price_cents >= 0),
    on_sale             BOOLEAN NOT NULL DEFAULT FALSE,
    snap_eligible       BOOLEAN NOT NULL DEFAULT FALSE,
    observation_source  TEXT NOT NULL,
    CONSTRAINT price_observation_source_valid
        CHECK (observation_source IN ('crawler','receipt','partner_api','user_submission','flyer_ocr'))
);

-- Convert to TimescaleDB hypertable, partitioned by month
SELECT create_hypertable(
    'price_observation',
    'observed_at',
    chunk_time_interval => INTERVAL '1 month',
    if_not_exists => TRUE
);

-- Indexes
CREATE INDEX IF NOT EXISTS price_observation_canonical_observed_idx
    ON price_observation (canonical_id, observed_at DESC);
CREATE INDEX IF NOT EXISTS price_observation_store_observed_idx
    ON price_observation (store_id, observed_at DESC);
CREATE INDEX IF NOT EXISTS price_observation_canonical_store_observed_idx
    ON price_observation (canonical_id, store_id, observed_at DESC);

-- Compression policy: compress chunks older than 7 days
ALTER TABLE price_observation SET (
    timescaledb.compress,
    timescaledb.compress_segmentby = 'canonical_id, store_id',
    timescaledb.compress_orderby = 'observed_at DESC'
);

SELECT add_compression_policy('price_observation', INTERVAL '7 days', if_not_exists => TRUE);

-- Retention: drop raw observations older than 90 days
SELECT add_retention_policy('price_observation', INTERVAL '90 days', if_not_exists => TRUE);

-- 3. Continuous aggregate: price_history_daily
CREATE MATERIALIZED VIEW IF NOT EXISTS price_history_daily
WITH (timescaledb.continuous) AS
SELECT
    canonical_id,
    store_id,
    time_bucket('1 day', observed_at) AS day,
    MIN(price_cents)                AS min_price_cents,
    MAX(price_cents)                AS max_price_cents,
    AVG(price_cents)::INTEGER       AS avg_price_cents,
    COUNT(*)                        AS observation_count,
    bool_or(on_sale)                AS any_on_sale,
    bool_or(snap_eligible)          AS any_snap_eligible
FROM price_observation
GROUP BY canonical_id, store_id, day
WITH NO DATA;

SELECT add_continuous_aggregate_policy('price_history_daily',
    start_offset => INTERVAL '30 days',
    end_offset   => INTERVAL '1 hour',
    schedule_interval => INTERVAL '1 hour',
    if_not_exists => TRUE);

-- Retain daily aggregates for 5 years
SELECT add_retention_policy('price_history_daily', INTERVAL '5 years', if_not_exists => TRUE);

CREATE INDEX IF NOT EXISTS price_history_daily_canonical_day_idx
    ON price_history_daily (canonical_id, day DESC);

COMMIT;
