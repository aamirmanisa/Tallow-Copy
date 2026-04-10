-- 27_scraper_source_failures.sql
-- Tracks per-source scraper failures for the multi-source fallback system.
-- Powers the health dashboard and auto-degradation logic.
--
-- When a source fails, fallback_scraper.tl writes here. The health
-- summary query aggregates failures by store × source × time window
-- to determine if a source should be temporarily disabled.

BEGIN;

CREATE TABLE IF NOT EXISTS scraper_source_failure (
    id          BIGSERIAL PRIMARY KEY,
    store_id    TEXT NOT NULL,
    source_type TEXT NOT NULL CHECK (source_type IN ('direct', 'shipt', 'instacart', 'api')),
    sku_id      BIGINT NOT NULL,
    error       TEXT NOT NULL,
    failed_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS ssf_store_source_time_idx
    ON scraper_source_failure (store_id, source_type, failed_at DESC);

CREATE INDEX IF NOT EXISTS ssf_recent_idx
    ON scraper_source_failure (failed_at DESC)
    WHERE failed_at >= NOW() - INTERVAL '7 days';

-- Dead letter queue for SKUs where ALL sources failed.
CREATE TABLE IF NOT EXISTS dead_letter_queue (
    id            BIGSERIAL PRIMARY KEY,
    store_id      TEXT NOT NULL,
    sku_id        BIGINT NOT NULL,
    sources_tried INTEGER NOT NULL,
    last_error    TEXT NOT NULL,
    status        TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'retried', 'resolved', 'abandoned')),
    retry_count   INTEGER NOT NULL DEFAULT 0,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    resolved_at   TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS dlq_pending_idx
    ON dead_letter_queue (status, created_at)
    WHERE status = 'pending';

-- 90-day retention on failure logs (they're diagnostic, not legal).
-- Run via pg_cron or a periodic cleanup job.
-- DELETE FROM scraper_source_failure WHERE failed_at < NOW() - INTERVAL '90 days';

COMMIT;
