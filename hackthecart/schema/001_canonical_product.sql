-- HackTheCart canonical product schema
-- Migration: 001_canonical_product
-- SQLite dialect

PRAGMA foreign_keys = ON;

-- Stores (chain hierarchy)
CREATE TABLE IF NOT EXISTS stores (
    id INTEGER PRIMARY KEY,
    chain TEXT,                  -- 'Kroger'
    banner TEXT,                 -- 'Harris Teeter'
    name TEXT,                   -- 'Kroger Sugar Land #4521'
    address TEXT,
    city TEXT,
    state TEXT,
    zip TEXT,
    lat REAL,
    lng REAL,
    store_type TEXT,             -- 'supercenter', 'neighborhood', 'warehouse'
    services TEXT                -- JSON: pickup, delivery, in-store
);

-- Canonical product (one entity per real-world product)
CREATE TABLE IF NOT EXISTS canonical_products (
    id INTEGER PRIMARY KEY,
    upc TEXT,                    -- UPC-A 12 digit
    gtin TEXT,                   -- GTIN-14
    asin TEXT,                   -- Amazon
    name TEXT NOT NULL,
    brand TEXT,
    manufacturer TEXT,
    category TEXT,               -- gs1_gpc category code
    size_value REAL,             -- 12.0
    size_unit TEXT,              -- 'oz'
    pack_count INTEGER,          -- 12 (for 12-pack)
    image_url TEXT,
    image_phash TEXT,            -- perceptual hash for matching
    description TEXT,
    created_at INTEGER,
    updated_at INTEGER
);

-- Store listings (one per store per product)
CREATE TABLE IF NOT EXISTS store_listings (
    id INTEGER PRIMARY KEY,
    canonical_product_id INTEGER,
    store_id INTEGER,
    sku TEXT,                    -- store-specific SKU
    listing_url TEXT,
    listing_name TEXT,           -- as it appears in store
    last_seen_at INTEGER,
    is_active BOOLEAN DEFAULT 1,
    FOREIGN KEY (canonical_product_id) REFERENCES canonical_products(id),
    FOREIGN KEY (store_id) REFERENCES stores(id)
);

-- Price observations (immutable event log)
CREATE TABLE IF NOT EXISTS price_observations (
    id INTEGER PRIMARY KEY,
    store_listing_id INTEGER,
    observed_at INTEGER,
    price_cents INTEGER,         -- store as integer cents to avoid float bugs
    sale_price_cents INTEGER,    -- if on sale
    unit_price_cents INTEGER,    -- per oz/lb/dz
    unit_price_unit TEXT,        -- 'oz', 'lb', 'dz'
    in_stock BOOLEAN,
    stock_level TEXT,            -- 'high', 'low', 'oos'
    source TEXT,                 -- 'kroger_api', 'walmart_scrape'
    confidence REAL,             -- 0.0-1.0
    raw_html_ref TEXT,           -- R2 path if archived
    FOREIGN KEY (store_listing_id) REFERENCES store_listings(id)
);

-- Promotions (separate from price)
CREATE TABLE IF NOT EXISTS promotions (
    id INTEGER PRIMARY KEY,
    store_listing_id INTEGER,
    promo_type TEXT,             -- 'BOGO', 'percent_off', 'dollar_off', 'coupon'
    description TEXT,
    discount_value REAL,
    requires_loyalty BOOLEAN,
    requires_coupon_code TEXT,
    valid_from INTEGER,
    valid_until INTEGER,
    stackable_with TEXT,         -- JSON array
    FOREIGN KEY (store_listing_id) REFERENCES store_listings(id)
);

-- Indices for performance
CREATE INDEX IF NOT EXISTS idx_canonical_upc ON canonical_products(upc);
CREATE INDEX IF NOT EXISTS idx_canonical_phash ON canonical_products(image_phash);
CREATE INDEX IF NOT EXISTS idx_listing_canonical ON store_listings(canonical_product_id);
CREATE INDEX IF NOT EXISTS idx_listing_store ON store_listings(store_id);
CREATE INDEX IF NOT EXISTS idx_observation_listing ON price_observations(store_listing_id);
CREATE INDEX IF NOT EXISTS idx_observation_time ON price_observations(observed_at);
CREATE INDEX IF NOT EXISTS idx_store_zip ON stores(zip);
CREATE INDEX IF NOT EXISTS idx_store_geo ON stores(lat, lng);
