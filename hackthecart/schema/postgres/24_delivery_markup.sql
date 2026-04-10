-- 24_delivery_markup.sql
-- Tracks price deltas between delivery platforms (Shipt, Instacart) and
-- actual in-store shelf prices. Powers the "markup exposure" feature that
-- shows users how much delivery services inflate grocery prices.
--
-- Depends on: canonical_product (01), store tables (03).

BEGIN;

CREATE TABLE IF NOT EXISTS delivery_markup (
    id                   BIGSERIAL PRIMARY KEY,
    canonical_id         TEXT NOT NULL,
    store_id             TEXT NOT NULL,
    platform             TEXT NOT NULL CHECK (platform IN ('shipt', 'instacart', 'amazon_fresh', 'walmart_plus')),
    in_store_price_cents INTEGER NOT NULL,
    delivery_price_cents INTEGER NOT NULL,
    markup_cents         INTEGER GENERATED ALWAYS AS (delivery_price_cents - in_store_price_cents) STORED,
    markup_pct           NUMERIC(5,2) GENERATED ALWAYS AS (
        CASE WHEN in_store_price_cents > 0
            THEN ROUND(((delivery_price_cents - in_store_price_cents)::NUMERIC / in_store_price_cents) * 100, 2)
            ELSE 0
        END
    ) STORED,
    in_store_observed_at TIMESTAMPTZ NOT NULL,
    delivery_observed_at TIMESTAMPTZ NOT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS delivery_markup_canonical_platform_idx
    ON delivery_markup (canonical_id, platform, created_at DESC);

CREATE INDEX IF NOT EXISTS delivery_markup_store_platform_idx
    ON delivery_markup (store_id, platform, created_at DESC);

CREATE INDEX IF NOT EXISTS delivery_markup_high_markup_idx
    ON delivery_markup (markup_pct DESC)
    WHERE markup_pct > 10;

-- Materialized view: average markup per store × platform over last 7 days.
-- Refreshed by the indexer worker after each markup comparison run.
CREATE MATERIALIZED VIEW IF NOT EXISTS delivery_markup_7d_avg AS
SELECT
    store_id,
    platform,
    COUNT(*)                                   AS sample_count,
    ROUND(AVG(markup_pct), 1)                  AS avg_markup_pct,
    ROUND(PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY markup_pct)::NUMERIC, 1) AS median_markup_pct,
    MAX(markup_pct)                            AS max_markup_pct,
    MIN(markup_pct)                            AS min_markup_pct
FROM delivery_markup
WHERE created_at >= NOW() - INTERVAL '7 days'
GROUP BY store_id, platform
WITH NO DATA;

CREATE UNIQUE INDEX IF NOT EXISTS delivery_markup_7d_avg_idx
    ON delivery_markup_7d_avg (store_id, platform);

COMMENT ON TABLE delivery_markup IS
    'Price delta between delivery platforms and in-store shelf prices. '
    'Fed by shipt_markup_compare.tl and future Instacart/Amazon comparators. '
    'Powers the viral "markup exposure" SERP badge.';

COMMIT;
