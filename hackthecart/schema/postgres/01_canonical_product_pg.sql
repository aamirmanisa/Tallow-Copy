-- HackTheCart canonical product schema (Postgres port of 001_canonical_product.sql).

CREATE TABLE IF NOT EXISTS stores (
    id          BIGSERIAL PRIMARY KEY,
    chain       TEXT,
    banner      TEXT,
    name        TEXT,
    address     TEXT,
    city        TEXT,
    state       TEXT,
    zip         TEXT,
    lat         DOUBLE PRECISION,
    lng         DOUBLE PRECISION,
    store_type  TEXT,
    services    JSONB
);

CREATE INDEX IF NOT EXISTS stores_zip_idx   ON stores (zip);
CREATE INDEX IF NOT EXISTS stores_chain_idx ON stores (chain);
CREATE INDEX IF NOT EXISTS stores_geo_idx   ON stores (lat, lng);

CREATE TABLE IF NOT EXISTS canonical_products (
    id            BIGSERIAL PRIMARY KEY,
    upc           TEXT,
    gtin          TEXT,
    asin          TEXT,
    name          TEXT NOT NULL,
    brand         TEXT,
    manufacturer  TEXT,
    category      TEXT,
    size_value    DOUBLE PRECISION,
    size_unit     TEXT,
    pack_count    INTEGER,
    image_url     TEXT,
    image_phash   TEXT,
    description   TEXT,
    -- 384-dim sentence-transformer embedding for semantic search.
    embedding     vector(384),
    created_at    BIGINT,
    updated_at    BIGINT
);

CREATE INDEX IF NOT EXISTS canonical_products_upc_idx   ON canonical_products (upc);
CREATE INDEX IF NOT EXISTS canonical_products_gtin_idx  ON canonical_products (gtin);
CREATE INDEX IF NOT EXISTS canonical_products_brand_idx ON canonical_products (brand);
CREATE INDEX IF NOT EXISTS canonical_products_name_trgm
    ON canonical_products USING gin (name gin_trgm_ops);
-- IVF flat index for embedding ANN. Lists tuned for ~1M rows; rebuild as needed.
CREATE INDEX IF NOT EXISTS canonical_products_embedding_idx
    ON canonical_products USING ivfflat (embedding vector_cosine_ops) WITH (lists = 100);

CREATE TABLE IF NOT EXISTS store_listings (
    id                   BIGSERIAL PRIMARY KEY,
    canonical_product_id BIGINT REFERENCES canonical_products(id) ON DELETE CASCADE,
    store_id             BIGINT REFERENCES stores(id) ON DELETE CASCADE,
    sku                  TEXT,
    listing_url          TEXT,
    listing_name         TEXT,
    last_seen_at         BIGINT,
    is_active            BOOLEAN DEFAULT TRUE
);

CREATE INDEX IF NOT EXISTS store_listings_product_idx ON store_listings (canonical_product_id);
CREATE INDEX IF NOT EXISTS store_listings_store_idx   ON store_listings (store_id);
CREATE UNIQUE INDEX IF NOT EXISTS store_listings_store_sku_uniq
    ON store_listings (store_id, sku) WHERE sku IS NOT NULL;

-- Price observations: immutable event log. This table is converted to a
-- TimescaleDB hypertable in 07_price_history_timescale.sql.
CREATE TABLE IF NOT EXISTS price_observations (
    id                BIGSERIAL,
    store_listing_id  BIGINT NOT NULL REFERENCES store_listings(id) ON DELETE CASCADE,
    observed_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    price_cents       BIGINT,
    sale_price_cents  BIGINT,
    unit_price_cents  BIGINT,
    unit_price_unit   TEXT,
    in_stock          BOOLEAN,
    stock_level       TEXT,
    source            TEXT,
    confidence        DOUBLE PRECISION,
    raw_html_ref      TEXT,
    PRIMARY KEY (id, observed_at)
);

CREATE INDEX IF NOT EXISTS price_observations_listing_idx
    ON price_observations (store_listing_id, observed_at DESC);

CREATE TABLE IF NOT EXISTS promotions (
    id               BIGSERIAL PRIMARY KEY,
    store_listing_id BIGINT REFERENCES store_listings(id) ON DELETE CASCADE,
    promo_type       TEXT,
    description      TEXT,
    discount_value   DOUBLE PRECISION,
    starts_at        BIGINT,
    ends_at          BIGINT,
    metadata         JSONB
);
