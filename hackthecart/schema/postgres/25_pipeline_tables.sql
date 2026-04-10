-- 25_pipeline_tables.sql
-- Creates the 5 tables missing from the pipeline that Tallow scripts and
-- Axum routes reference but were never defined in migrations 00-24.
--
-- Identified by the deep-research gap analysis (2026-04-10):
--   1. raw_store_sku      — catalog_discovery.tl, shipt_catalog_discovery.tl
--   2. canonical_match    — canonical_matcher.tl, image_harvester.tl, shipt_markup_compare.tl
--   3. prime_queue        — crawler_t5_prime.tl, routes/prime.rs
--   4. canary_alert       — canary_watcher.tl
--   5. legal_audit_log    — @legal runtime, routes/honesty_audit.rs
--
-- Depends on: canonical_product (01), store tables (03), equivalence_group (20).

BEGIN;

-- ============================================================
-- 1. raw_store_sku — landing table for all discovered SKUs
-- ============================================================
-- Every catalog discovery script (direct store crawl, Shipt, future
-- sources) writes here. The canonical_matcher then links these to
-- canonical_product via the canonical_match join table.

CREATE TABLE IF NOT EXISTS raw_store_sku (
    id                   BIGSERIAL PRIMARY KEY,
    store_id             TEXT NOT NULL,
    source               TEXT NOT NULL DEFAULT 'direct',
        -- 'direct' = scraped from store website
        -- 'shipt'  = discovered via Shipt
        -- 'manual' = manually entered
    external_id          TEXT NOT NULL,
        -- Store-specific product ID or Shipt product slug.
        -- Unique per (store_id, source, external_id).
    name                 TEXT NOT NULL,
    brand                TEXT,
    size                 TEXT,
    upc                  TEXT,
    image_url            TEXT,
    category             TEXT,
    in_stock             BOOLEAN NOT NULL DEFAULT TRUE,
    source_url           TEXT,
    -- Prices from the discovery source. For Shipt, this is the
    -- delivery-marked-up price (not ground truth).
    price_cents          INTEGER,
    delivery_price_cents INTEGER,
    -- Metadata
    discovered_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT raw_store_sku_unique
        UNIQUE (store_id, source, external_id)
);

CREATE INDEX IF NOT EXISTS raw_store_sku_store_source_idx
    ON raw_store_sku (store_id, source);

CREATE INDEX IF NOT EXISTS raw_store_sku_upc_idx
    ON raw_store_sku (upc)
    WHERE upc IS NOT NULL;

CREATE INDEX IF NOT EXISTS raw_store_sku_name_trgm_idx
    ON raw_store_sku USING gin (name gin_trgm_ops);

CREATE INDEX IF NOT EXISTS raw_store_sku_discovered_idx
    ON raw_store_sku (discovered_at DESC);

-- Touch updated_at on every UPDATE.
CREATE OR REPLACE FUNCTION touch_raw_store_sku_updated()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS raw_store_sku_touch ON raw_store_sku;
CREATE TRIGGER raw_store_sku_touch
    BEFORE UPDATE ON raw_store_sku
    FOR EACH ROW EXECUTE FUNCTION touch_raw_store_sku_updated();


-- ============================================================
-- 2. canonical_match — links raw SKUs to canonical products
-- ============================================================
-- Written by canonical_matcher.tl (3-stage pipeline: UPC → attribute
-- → embedding). Read by image_harvester.tl, shipt_markup_compare.tl,
-- and the Meilisearch indexer for enrichment joins.

CREATE TABLE IF NOT EXISTS canonical_match (
    id               BIGSERIAL PRIMARY KEY,
    raw_sku_id       TEXT NOT NULL,
        -- References raw_store_sku.external_id (not the BIGSERIAL id,
        -- because the matcher works with external IDs for cross-source joins).
    store_id         TEXT NOT NULL,
    canonical_id     TEXT NOT NULL,
        -- FK to canonical_product.id
    match_stage      TEXT NOT NULL CHECK (match_stage IN ('upc', 'attribute', 'embedding', 'manual')),
    confidence       NUMERIC(4,3) NOT NULL DEFAULT 1.000,
        -- 1.000 for UPC exact match, 0.970 for attribute, 0.920+ for embedding
    matched_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT canonical_match_unique
        UNIQUE (raw_sku_id, store_id, canonical_id)
);

CREATE INDEX IF NOT EXISTS canonical_match_canonical_idx
    ON canonical_match (canonical_id);

CREATE INDEX IF NOT EXISTS canonical_match_raw_sku_idx
    ON canonical_match (raw_sku_id, store_id);

CREATE INDEX IF NOT EXISTS canonical_match_stage_idx
    ON canonical_match (match_stage, confidence DESC);

-- Review queue: matches below confidence threshold go here for
-- manual adjudication. The canonical_matcher flags these; an admin
-- UI (v1.1) surfaces them.
CREATE TABLE IF NOT EXISTS canonical_review_queue (
    id               BIGSERIAL PRIMARY KEY,
    raw_sku_id       TEXT NOT NULL,
    store_id         TEXT NOT NULL,
    candidate_canonical_id TEXT NOT NULL,
    match_stage      TEXT NOT NULL,
    confidence       NUMERIC(4,3) NOT NULL,
    status           TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'approved', 'rejected', 'skipped')),
    reviewed_by      TEXT,
    reviewed_at      TIMESTAMPTZ,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS canonical_review_queue_status_idx
    ON canonical_review_queue (status, created_at);


-- ============================================================
-- 3. prime_queue — on-demand T5 price refresh requests
-- ============================================================
-- Written by routes/prime.rs (POST /api/v1/prime/:id).
-- Read by crawler_t5_prime.tl via LISTEN/NOTIFY on channel
-- 'prime_queue_new'. The T5 crawler polls this FIFO, scrapes the
-- requested equivalence group, and marks the row complete within
-- the 15-second API response budget.

CREATE TABLE IF NOT EXISTS prime_queue (
    job_id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    equivalence_group_id    TEXT NOT NULL,
    priority                TEXT NOT NULL DEFAULT 'T5',
    status                  TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'processing', 'complete', 'failed')),
    min_price_cents         INTEGER,
    max_price_cents         INTEGER,
    error                   TEXT,
    enqueued_at             TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    started_at              TIMESTAMPTZ,
    completed_at            TIMESTAMPTZ,
    requested_by_ip         INET
);

CREATE INDEX IF NOT EXISTS prime_queue_status_idx
    ON prime_queue (status, enqueued_at)
    WHERE status = 'pending';

CREATE INDEX IF NOT EXISTS prime_queue_eqg_idx
    ON prime_queue (equivalence_group_id, enqueued_at DESC);

-- NOTIFY trigger: fires on every INSERT so crawler_t5_prime.tl
-- can LISTEN without polling.
CREATE OR REPLACE FUNCTION notify_prime_queue_new()
RETURNS TRIGGER AS $$
BEGIN
    PERFORM pg_notify('prime_queue_new', NEW.job_id::TEXT);
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS prime_queue_notify ON prime_queue;
CREATE TRIGGER prime_queue_notify
    AFTER INSERT ON prime_queue
    FOR EACH ROW EXECUTE FUNCTION notify_prime_queue_new();

-- Auto-expire stale pending jobs older than 5 minutes (crawler
-- didn't pick them up — network issue or overload).
-- Run via pg_cron or a periodic SQL job.
-- CREATE EXTENSION IF NOT EXISTS pg_cron;
-- SELECT cron.schedule('expire-stale-primes', '*/5 * * * *',
--     $$UPDATE prime_queue SET status = 'failed', error = 'timeout', completed_at = NOW()
--       WHERE status = 'pending' AND enqueued_at < NOW() - INTERVAL '5 minutes'$$);


-- ============================================================
-- 4. canary_alert — drift detection from canary_watcher.tl
-- ============================================================
-- The canary watcher runs every 15 minutes (systemd timer), checks
-- 240 Houston canaries against their expected selector matches, and
-- writes here on any drift. The DLQ module also emits to this table.

CREATE TABLE IF NOT EXISTS canary_alert (
    id               BIGSERIAL PRIMARY KEY,
    canary_id        TEXT NOT NULL,
    store_id         TEXT NOT NULL,
    domain           TEXT NOT NULL,
    reason           TEXT NOT NULL,
    severity         TEXT NOT NULL DEFAULT 'warning'
        CHECK (severity IN ('info', 'warning', 'critical')),
    resolved         BOOLEAN NOT NULL DEFAULT FALSE,
    resolved_at      TIMESTAMPTZ,
    resolved_by      TEXT,
    detected_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS canary_alert_unresolved_idx
    ON canary_alert (resolved, detected_at DESC)
    WHERE resolved = FALSE;

CREATE INDEX IF NOT EXISTS canary_alert_store_idx
    ON canary_alert (store_id, detected_at DESC);

CREATE INDEX IF NOT EXISTS canary_alert_domain_idx
    ON canary_alert (domain, detected_at DESC);


-- ============================================================
-- 5. legal_audit_log — @legal compile-time audit persistence
-- ============================================================
-- Every function annotated with @legal in Tallow emits an audit
-- record at runtime. This table stores those records for the
-- /honesty-audit.json endpoint (routes/honesty_audit.rs) which
-- returns a rolling 7-day window with a SHA-256 verification hash.
--
-- The table is append-only in production. Rows are never updated
-- or deleted (legal compliance requirement).

CREATE TABLE IF NOT EXISTS legal_audit_log (
    id               BIGSERIAL PRIMARY KEY,
    function_name    TEXT NOT NULL,
    legal_basis      TEXT NOT NULL,
    purpose          TEXT NOT NULL,
    jurisdiction     TEXT[] NOT NULL DEFAULT ARRAY['us'],
    personal_data    BOOLEAN NOT NULL DEFAULT FALSE,
    robots_txt       TEXT NOT NULL DEFAULT 'respect',
    rate_limit       TEXT,
    records_processed INTEGER NOT NULL DEFAULT 0,
    compliance_status TEXT NOT NULL DEFAULT 'COMPLIANT'
        CHECK (compliance_status IN ('COMPLIANT', 'WARNING', 'VIOLATION')),
    tallow_version   TEXT,
    binary_hash      TEXT,
        -- SHA-256 of the compiled binary that produced this entry.
        -- Allows auditors to verify which code version generated it.
    details          JSONB,
        -- Freeform metadata: URLs accessed, error counts, timing, etc.
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS legal_audit_log_created_idx
    ON legal_audit_log (created_at DESC);

CREATE INDEX IF NOT EXISTS legal_audit_log_function_idx
    ON legal_audit_log (function_name, created_at DESC);

CREATE INDEX IF NOT EXISTS legal_audit_log_basis_idx
    ON legal_audit_log (legal_basis);

-- Materialized view for the /honesty-audit.json endpoint.
-- Pre-computes the rolling 7-day summary so the API route is fast.
CREATE MATERIALIZED VIEW IF NOT EXISTS legal_audit_7d AS
SELECT
    function_name,
    legal_basis,
    COUNT(*)                    AS invocation_count,
    SUM(records_processed)      AS total_records,
    MIN(created_at)             AS window_start,
    MAX(created_at)             AS window_end,
    BOOL_AND(compliance_status = 'COMPLIANT') AS all_compliant
FROM legal_audit_log
WHERE created_at >= NOW() - INTERVAL '7 days'
GROUP BY function_name, legal_basis
WITH NO DATA;

CREATE UNIQUE INDEX IF NOT EXISTS legal_audit_7d_idx
    ON legal_audit_7d (function_name, legal_basis);

COMMENT ON TABLE legal_audit_log IS
    'Append-only audit trail from @legal-annotated Tallow functions. '
    'Never UPDATE or DELETE rows — legal compliance requires immutability. '
    'The /honesty-audit.json endpoint reads the legal_audit_7d materialized view.';

COMMIT;
