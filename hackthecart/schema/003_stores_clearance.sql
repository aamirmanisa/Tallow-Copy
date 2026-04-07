-- HackTheCart schema migration 003: Store hierarchy and clearance lifecycle tracking
-- Tasks: T2.13 (store hierarchy), T2.11 (clearance lifecycle)

-- =============================================================================
-- PART 1: STORE HIERARCHY (T2.13)
-- =============================================================================

CREATE TABLE chains (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,  -- 'Kroger Co', 'Walmart Inc'
    parent_company TEXT,
    country TEXT DEFAULT 'US',
    website TEXT,
    api_available BOOLEAN DEFAULT 0,
    api_docs_url TEXT,
    anti_bot_level INTEGER DEFAULT 0,  -- 0-5
    scrape_strategy TEXT  -- 'api', 'direct_scrape', 'flipp', 'instacart', 'headless_chrome'
);

CREATE TABLE banners (
    id INTEGER PRIMARY KEY,
    chain_id INTEGER NOT NULL,
    name TEXT NOT NULL,  -- 'Harris Teeter', 'Ralphs', 'Fred Meyer'
    logo_url TEXT,
    brand_color TEXT,
    loyalty_program TEXT,
    regions TEXT,  -- JSON array of states
    FOREIGN KEY (chain_id) REFERENCES chains(id)
);

-- Drop basic stores table from 001, rebuild with hierarchy
DROP TABLE IF EXISTS stores;

CREATE TABLE stores (
    id INTEGER PRIMARY KEY,
    banner_id INTEGER,
    external_id TEXT,  -- retailer's internal store ID
    name TEXT NOT NULL,
    address TEXT,
    city TEXT,
    state TEXT,
    zip TEXT,
    lat REAL,
    lng REAL,
    phone TEXT,
    store_type TEXT,  -- 'supercenter', 'neighborhood', 'warehouse', 'express', 'fuel'
    square_footage INTEGER,
    opened_date TEXT,
    services TEXT,  -- JSON: pickup, delivery, pharmacy, deli, bakery, fuel
    hours TEXT,  -- JSON: opening hours by day
    delivery_zips TEXT,  -- JSON array of ZIPs this store delivers to
    is_active BOOLEAN DEFAULT 1,
    last_verified INTEGER,
    FOREIGN KEY (banner_id) REFERENCES banners(id)
);

CREATE TABLE departments (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,  -- 'Grocery', 'Dairy', 'Meat', 'Electronics'
    parent_id INTEGER,
    gs1_gpc_code TEXT,
    FOREIGN KEY (parent_id) REFERENCES departments(id)
);

CREATE TABLE store_aisles (
    id INTEGER PRIMARY KEY,
    store_id INTEGER NOT NULL,
    aisle_number TEXT,
    department_id INTEGER,
    description TEXT,
    FOREIGN KEY (store_id) REFERENCES stores(id),
    FOREIGN KEY (department_id) REFERENCES departments(id)
);

-- Seed chains
INSERT INTO chains (id, name, parent_company, api_available, scrape_strategy) VALUES
    (1, 'Kroger Co', 'Kroger', 1, 'api'),
    (2, 'Walmart Inc', 'Walmart', 1, 'api'),
    (3, 'Target Corp', 'Target', 0, 'direct_scrape'),
    (4, 'Costco Wholesale', 'Costco', 0, 'instacart'),
    (5, 'Sam''s Club', 'Walmart', 0, 'headless_chrome'),
    (6, 'H-E-B LP', 'H-E-B', 0, 'direct_scrape'),
    (7, 'Aldi Inc', 'Aldi', 0, 'flipp'),
    (8, 'Amazon Fresh', 'Amazon', 0, 'headless_chrome'),
    (9, 'Whole Foods Market', 'Amazon', 0, 'headless_chrome'),
    (10, 'Sprouts Farmers Market', 'Sprouts', 0, 'direct_scrape'),
    (11, 'Trader Joe''s', 'Aldi Nord', 0, 'direct_scrape'),
    (12, 'Fiesta Mart', 'El Super', 0, 'direct_scrape'),
    (13, 'H Mart', 'H Mart Inc', 0, 'vtex');

-- Kroger operates 15 banners + other chain banners
INSERT INTO banners (chain_id, name, regions) VALUES
    (1, 'Kroger', '["OH","KY","IN","TN","GA","VA","WV","MI","AL","AR","IL","LA","MS","NC","SC","TX"]'),
    (1, 'Harris Teeter', '["NC","SC","VA","GA","FL","MD","DE","DC"]'),
    (1, 'Ralphs', '["CA"]'),
    (1, 'Fred Meyer', '["OR","WA","ID","AK"]'),
    (1, 'QFC', '["WA","OR"]'),
    (1, 'Fry''s Food Stores', '["AZ"]'),
    (1, 'King Soopers', '["CO"]'),
    (1, 'Smith''s', '["UT","NV","NM","WY","MT","ID"]'),
    (1, 'Pick ''n Save', '["WI"]'),
    (1, 'Metro Market', '["WI"]'),
    (1, 'Mariano''s', '["IL"]'),
    (1, 'Baker''s', '["NE"]'),
    (1, 'City Market', '["CO","UT","WY"]'),
    (1, 'Dillons', '["KS"]'),
    (1, 'Gerbes', '["MO"]'),
    (2, 'Walmart Supercenter', '["US"]'),
    (2, 'Walmart Neighborhood Market', '["US"]'),
    (3, 'Target', '["US"]'),
    (4, 'Costco', '["US"]'),
    (5, 'Sam''s Club', '["US"]'),
    (6, 'H-E-B', '["TX"]'),
    (6, 'Central Market', '["TX"]'),
    (6, 'Joe V''s Smart Shop', '["TX"]'),
    (7, 'Aldi', '["US"]'),
    (8, 'Amazon Fresh', '["US"]'),
    (9, 'Whole Foods Market', '["US"]'),
    (10, 'Sprouts', '["US"]'),
    (11, 'Trader Joe''s', '["US"]'),
    (12, 'Fiesta Mart', '["TX"]'),
    (13, 'H Mart', '["CA","NJ","NY","GA","TX","VA","WA","MA","MD","IL","PA"]');

CREATE INDEX idx_banner_chain ON banners(chain_id);
CREATE INDEX idx_store_banner ON stores(banner_id);
CREATE INDEX idx_store_zip ON stores(zip);
CREATE INDEX idx_store_geo ON stores(lat, lng);
CREATE INDEX idx_aisle_store ON store_aisles(store_id);

-- =============================================================================
-- PART 2: CLEARANCE LIFECYCLE TRACKING (T2.11)
-- =============================================================================

CREATE TABLE clearance_events (
    id INTEGER PRIMARY KEY,
    store_listing_id INTEGER NOT NULL,
    clearance_tier TEXT NOT NULL,  -- 'markdown', 'final', 'penny', 'ymmv'
    original_price_cents INTEGER,
    clearance_price_cents INTEGER NOT NULL,
    discount_percent REAL,
    detected_at INTEGER NOT NULL,
    sold_out_at INTEGER,  -- null if still available
    stock_count INTEGER,  -- if visible
    signal_source TEXT,  -- 'price_drop', 'tag_detected', 'internal_api', 'user_report'
    verified BOOLEAN DEFAULT 0,
    FOREIGN KEY (store_listing_id) REFERENCES store_listings(id)
);

CREATE TABLE penny_list (
    -- Walmart penny items: regular price that becomes $0.01
    id INTEGER PRIMARY KEY,
    canonical_product_id INTEGER,
    walmart_tcin TEXT,
    walmart_dpci TEXT,
    walmart_item_id TEXT,
    first_detected INTEGER,
    last_confirmed INTEGER,
    stores_confirmed TEXT,  -- JSON array of store_ids
    status TEXT,  -- 'live', 'dead', 'ymmv'
    FOREIGN KEY (canonical_product_id) REFERENCES canonical_products(id)
);

CREATE INDEX idx_clearance_listing ON clearance_events(store_listing_id);
CREATE INDEX idx_clearance_tier ON clearance_events(clearance_tier);
CREATE INDEX idx_clearance_active ON clearance_events(sold_out_at) WHERE sold_out_at IS NULL;
