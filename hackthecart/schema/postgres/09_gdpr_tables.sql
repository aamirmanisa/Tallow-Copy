-- GDPR / CCPA compliance tables: consent log + DSAR ticket queue.

CREATE TABLE IF NOT EXISTS consent_log (
    id              BIGSERIAL PRIMARY KEY,
    user_id         UUID NOT NULL,
    consent_type    TEXT NOT NULL,    -- 'cookies','marketing','analytics','data_processing'
    consent_version TEXT NOT NULL,    -- e.g. 'v2-2026-04'
    granted         BOOLEAN NOT NULL,
    granted_at      BIGINT NOT NULL,
    ip_address      INET,
    user_agent      TEXT
);

CREATE INDEX IF NOT EXISTS consent_log_user_idx ON consent_log (user_id);
CREATE INDEX IF NOT EXISTS consent_log_type_idx ON consent_log (consent_type);

CREATE TABLE IF NOT EXISTS dsar_requests (
    id            UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id       UUID NOT NULL,
    request_type  TEXT NOT NULL,                  -- 'export','delete','rectify'
    status        TEXT NOT NULL DEFAULT 'pending',-- 'pending','processing','completed','failed'
    requested_at  BIGINT NOT NULL,
    completed_at  BIGINT,
    export_url    TEXT,                           -- signed URL to export bundle
    error         TEXT,
    payload       JSONB                            -- e.g. fields to rectify
);

CREATE INDEX IF NOT EXISTS dsar_requests_user_idx   ON dsar_requests (user_id);
CREATE INDEX IF NOT EXISTS dsar_requests_status_idx ON dsar_requests (status);
