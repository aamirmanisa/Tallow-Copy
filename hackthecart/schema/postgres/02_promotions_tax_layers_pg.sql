-- Promotions, taxes, and price layers (Postgres port).

CREATE TABLE IF NOT EXISTS coupons (
    id              BIGSERIAL PRIMARY KEY,
    code            TEXT,
    issuer          TEXT,
    discount_type   TEXT,         -- 'percent', 'dollar', 'bogo'
    discount_value  DOUBLE PRECISION,
    min_purchase    BIGINT,       -- cents
    applies_to      JSONB,        -- {category, brand, upc, ...}
    starts_at       BIGINT,
    ends_at         BIGINT,
    stackable       BOOLEAN DEFAULT FALSE,
    source_url      TEXT
);

CREATE INDEX IF NOT EXISTS coupons_code_idx   ON coupons (code);
CREATE INDEX IF NOT EXISTS coupons_window_idx ON coupons (starts_at, ends_at);

CREATE TABLE IF NOT EXISTS sales_tax_rules (
    id              BIGSERIAL PRIMARY KEY,
    jurisdiction    TEXT NOT NULL,    -- 'US-TX-Harris'
    state           TEXT,
    county          TEXT,
    city            TEXT,
    zip             TEXT,
    base_rate       DOUBLE PRECISION, -- 0.0825
    grocery_rate    DOUBLE PRECISION, -- 0.0 in many states
    prepared_rate   DOUBLE PRECISION, -- 0.0825
    snap_exempt     BOOLEAN DEFAULT TRUE,
    effective_from  BIGINT,
    effective_to    BIGINT
);

CREATE INDEX IF NOT EXISTS sales_tax_rules_zip_idx ON sales_tax_rules (zip);

CREATE TABLE IF NOT EXISTS price_layers (
    id                BIGSERIAL PRIMARY KEY,
    store_listing_id  BIGINT REFERENCES store_listings(id) ON DELETE CASCADE,
    layer_type        TEXT,    -- 'shelf', 'sale', 'coupon', 'loyalty', 'tax'
    amount_cents      BIGINT,
    applies_at        BIGINT,
    metadata          JSONB
);

CREATE INDEX IF NOT EXISTS price_layers_listing_idx ON price_layers (store_listing_id);
