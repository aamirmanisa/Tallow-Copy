-- TimescaleDB hypertable + continuous aggregates for price_observations.
-- Requires 01_canonical_product_pg.sql (defines price_observations) and the
-- timescaledb extension from 00_init.sql.

SELECT create_hypertable('price_observations', 'observed_at',
    chunk_time_interval => INTERVAL '1 day',
    if_not_exists => TRUE);

ALTER TABLE price_observations SET (
    timescaledb.compress,
    timescaledb.compress_segmentby = 'store_listing_id',
    timescaledb.compress_orderby   = 'observed_at DESC'
);

SELECT add_compression_policy('price_observations', INTERVAL '7 days', if_not_exists => TRUE);

-- Hourly continuous aggregate.
CREATE MATERIALIZED VIEW IF NOT EXISTS price_observations_hourly
WITH (timescaledb.continuous) AS
SELECT
    store_listing_id,
    time_bucket('1 hour', observed_at) AS hour,
    AVG(price_cents)::BIGINT AS avg_price_cents,
    MIN(price_cents)         AS min_price_cents,
    MAX(price_cents)         AS max_price_cents,
    COUNT(*)                 AS observation_count
FROM price_observations
GROUP BY store_listing_id, hour
WITH NO DATA;

SELECT add_continuous_aggregate_policy('price_observations_hourly',
    start_offset      => INTERVAL '7 days',
    end_offset        => INTERVAL '1 hour',
    schedule_interval => INTERVAL '1 hour',
    if_not_exists     => TRUE);

-- Daily continuous aggregate.
CREATE MATERIALIZED VIEW IF NOT EXISTS price_observations_daily
WITH (timescaledb.continuous) AS
SELECT
    store_listing_id,
    time_bucket('1 day', observed_at) AS day,
    AVG(price_cents)::BIGINT AS avg_price_cents,
    MIN(price_cents)         AS min_price_cents,
    MAX(price_cents)         AS max_price_cents,
    COUNT(*)                 AS observation_count
FROM price_observations
GROUP BY store_listing_id, day
WITH NO DATA;

SELECT add_continuous_aggregate_policy('price_observations_daily',
    start_offset      => INTERVAL '90 days',
    end_offset        => INTERVAL '1 day',
    schedule_interval => INTERVAL '1 day',
    if_not_exists     => TRUE);

-- Drop raw rows after 90 days; rely on continuous aggregates for long-range queries.
SELECT add_retention_policy('price_observations', INTERVAL '90 days', if_not_exists => TRUE);
