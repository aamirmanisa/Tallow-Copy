-- Store inventory and clearance signals (Postgres port).

CREATE TABLE IF NOT EXISTS store_hours (
    id          BIGSERIAL PRIMARY KEY,
    store_id    BIGINT REFERENCES stores(id) ON DELETE CASCADE,
    day_of_week SMALLINT,   -- 0=Sunday
    open_time   TEXT,       -- 'HH:MM'
    close_time  TEXT,
    is_24h      BOOLEAN DEFAULT FALSE
);

CREATE INDEX IF NOT EXISTS store_hours_store_idx ON store_hours (store_id);

CREATE TABLE IF NOT EXISTS clearance_events (
    id                BIGSERIAL PRIMARY KEY,
    store_listing_id  BIGINT REFERENCES store_listings(id) ON DELETE CASCADE,
    detected_at       BIGINT,
    markdown_pct      DOUBLE PRECISION,
    original_cents    BIGINT,
    clearance_cents   BIGINT,
    reason            TEXT,    -- 'damaged', 'expiring', 'discontinued', 'seasonal'
    quantity_left     INTEGER,
    confidence        DOUBLE PRECISION,
    metadata          JSONB
);

CREATE INDEX IF NOT EXISTS clearance_events_listing_idx ON clearance_events (store_listing_id);
CREATE INDEX IF NOT EXISTS clearance_events_detected_idx ON clearance_events (detected_at DESC);

CREATE TABLE IF NOT EXISTS store_inventory (
    id                BIGSERIAL PRIMARY KEY,
    store_listing_id  BIGINT REFERENCES store_listings(id) ON DELETE CASCADE,
    quantity          INTEGER,
    aisle             TEXT,
    shelf             TEXT,
    last_seen_at      BIGINT
);

CREATE INDEX IF NOT EXISTS store_inventory_listing_idx ON store_inventory (store_listing_id);
