-- HackTheCart schema migration 002: Promotions, Tax Tracking, Layered Pricing
-- Builds on 001_canonical_product.sql
--
-- Sections:
--   1. Enhanced promotions table (T2.8)
--   2. Tax jurisdiction tracking (T2.10)
--   3. Layered price model (T2.12)

-- ============================================================================
-- SECTION 1: ENHANCED PROMOTIONS (T2.8)
-- ============================================================================
-- Replaces the basic promotions table from migration 001 with a richer schema
-- supporting BOGO, loyalty pricing, coupon codes, stacking rules, and time bounds.

DROP TABLE IF EXISTS promotions;

CREATE TABLE promotions (
    id INTEGER PRIMARY KEY,
    store_listing_id INTEGER NOT NULL,
    promo_type TEXT NOT NULL,  -- bogo, percent_off, dollar_off, coupon_code, loyalty_price, bundle, rebate
    title TEXT,
    description TEXT,

    -- Discount specification
    discount_type TEXT,  -- 'percent', 'fixed_cents', 'free_item', 'buy_x_get_y'
    discount_value REAL, -- 20 (percent) or 500 (cents)
    min_purchase_cents INTEGER, -- require $5 min
    max_discount_cents INTEGER, -- cap at $10 off
    buy_x INTEGER,  -- for BOGO
    get_y INTEGER,
    get_y_discount_percent REAL,  -- 50 for "get 2nd 50% off"

    -- Eligibility
    requires_loyalty_card BOOLEAN DEFAULT 0,
    loyalty_program TEXT,  -- 'kroger_plus', 'cvs_extracare'
    requires_coupon_code TEXT,
    requires_email_signup BOOLEAN DEFAULT 0,
    requires_app_activation BOOLEAN DEFAULT 0,
    min_quantity INTEGER DEFAULT 1,
    max_quantity INTEGER,
    limit_per_customer INTEGER,

    -- Stacking
    stackable_with_coupons BOOLEAN DEFAULT 1,
    stackable_with_sales BOOLEAN DEFAULT 1,
    stackable_with_cashback BOOLEAN DEFAULT 1,
    exclusive_group TEXT,  -- promos in same group cannot stack

    -- Time bounds
    valid_from INTEGER NOT NULL,
    valid_until INTEGER NOT NULL,
    days_of_week TEXT,  -- 'mon,tue,wed' or null for all

    -- Source / provenance
    source TEXT,  -- 'flipp', 'scrape', 'user_report', 'retailer_api'
    source_url TEXT,
    verified_at INTEGER,
    verification_count INTEGER DEFAULT 0,

    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,

    FOREIGN KEY (store_listing_id) REFERENCES store_listings(id)
);

CREATE INDEX idx_promo_listing ON promotions(store_listing_id);
CREATE INDEX idx_promo_valid ON promotions(valid_until) WHERE valid_until > 0;
CREATE INDEX idx_promo_type ON promotions(promo_type);

-- ============================================================================
-- SECTION 2: TAX JURISDICTION TRACKING (T2.10)
-- ============================================================================
-- Tracks state/county/city tax rates by category, plus special taxes
-- (sugar tax, bottle deposits, plastic-bag fees, etc).

CREATE TABLE tax_jurisdictions (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,  -- 'California', 'Philadelphia'
    jurisdiction_type TEXT NOT NULL,  -- 'state', 'county', 'city', 'district'
    parent_id INTEGER,  -- city belongs to county belongs to state
    zip_ranges TEXT,  -- JSON array of ZIP ranges

    FOREIGN KEY (parent_id) REFERENCES tax_jurisdictions(id)
);

CREATE TABLE tax_rates (
    id INTEGER PRIMARY KEY,
    jurisdiction_id INTEGER NOT NULL,
    category TEXT NOT NULL,  -- 'general', 'grocery', 'prepared_food', 'soda', 'candy', 'alcohol', 'tobacco'
    rate_percent REAL NOT NULL,  -- 8.25
    effective_from INTEGER NOT NULL,
    effective_until INTEGER,  -- NULL = current

    FOREIGN KEY (jurisdiction_id) REFERENCES tax_jurisdictions(id)
);

CREATE TABLE special_taxes (
    id INTEGER PRIMARY KEY,
    jurisdiction_id INTEGER NOT NULL,
    name TEXT NOT NULL,  -- 'Philly Sugar Tax', 'Bottle Deposit'
    applies_to_category TEXT NOT NULL,  -- 'soda', 'bottles', 'plastic_bag'
    tax_type TEXT NOT NULL,  -- 'per_oz', 'per_unit', 'percent', 'flat'
    amount_cents INTEGER,  -- 150 = $1.50/gal for sugar tax
    per_unit TEXT,  -- 'gallon', 'liter', 'bottle'
    effective_from INTEGER NOT NULL,
    effective_until INTEGER,

    FOREIGN KEY (jurisdiction_id) REFERENCES tax_jurisdictions(id)
);

-- Seed data for common jurisdictions
INSERT INTO tax_jurisdictions (id, name, jurisdiction_type) VALUES
    (1, 'Texas', 'state'),
    (2, 'California', 'state'),
    (3, 'New York', 'state'),
    (4, 'Philadelphia', 'city'),
    (5, 'Oregon', 'state');

INSERT INTO tax_rates (jurisdiction_id, category, rate_percent, effective_from) VALUES
    (1, 'grocery', 0.0, 0),      -- TX: groceries tax-exempt
    (1, 'prepared_food', 8.25, 0),
    (2, 'grocery', 0.0, 0),      -- CA: cold food exempt
    (2, 'prepared_food', 7.25, 0),
    (3, 'grocery', 0.0, 0),      -- NY: unprepared exempt
    (3, 'prepared_food', 4.0, 0);

INSERT INTO special_taxes (jurisdiction_id, name, applies_to_category, tax_type, amount_cents, per_unit, effective_from) VALUES
    (4, 'Philadelphia Sugar Tax', 'soda', 'per_oz', 15, 'oz', 0),
    (5, 'Oregon Bottle Deposit', 'bottles', 'flat', 10, 'bottle', 0);

-- ============================================================================
-- SECTION 3: LAYERED PRICE MODEL (T2.12)
-- ============================================================================
-- Three layers built on top of raw price_observations (from migration 001):
--   confirmed_prices  — multiple observations agree (consensus)
--   effective_prices  — confirmed price after promos/coupons/loyalty/cashback
--   final_prices      — effective price plus base + special taxes for a ZIP

CREATE TABLE confirmed_prices (
    id INTEGER PRIMARY KEY,
    canonical_product_id INTEGER NOT NULL,
    store_id INTEGER NOT NULL,
    price_cents INTEGER NOT NULL,
    source_observation_ids TEXT NOT NULL,  -- JSON array of price_observations.id that agreed
    agreement_count INTEGER NOT NULL,
    confidence REAL NOT NULL,
    confirmed_at INTEGER NOT NULL,

    FOREIGN KEY (canonical_product_id) REFERENCES canonical_products(id),
    FOREIGN KEY (store_id) REFERENCES stores(id)
);

CREATE TABLE effective_prices (
    -- Price after promos, coupons, loyalty, cashback
    id INTEGER PRIMARY KEY,
    confirmed_price_id INTEGER NOT NULL,
    applied_promos TEXT,  -- JSON array of promo ids
    cashback_cents INTEGER DEFAULT 0,
    loyalty_discount_cents INTEGER DEFAULT 0,
    coupon_discount_cents INTEGER DEFAULT 0,
    effective_price_cents INTEGER NOT NULL,

    FOREIGN KEY (confirmed_price_id) REFERENCES confirmed_prices(id)
);

CREATE TABLE final_prices (
    -- Effective price + taxes (depends on shopper ZIP)
    id INTEGER PRIMARY KEY,
    effective_price_id INTEGER NOT NULL,
    zip TEXT NOT NULL,
    base_tax_cents INTEGER DEFAULT 0,
    special_tax_cents INTEGER DEFAULT 0,
    total_tax_cents INTEGER DEFAULT 0,
    final_price_cents INTEGER NOT NULL,

    FOREIGN KEY (effective_price_id) REFERENCES effective_prices(id)
);

CREATE INDEX idx_confirmed_product ON confirmed_prices(canonical_product_id);
CREATE INDEX idx_confirmed_store ON confirmed_prices(store_id);
CREATE INDEX idx_effective_confirmed ON effective_prices(confirmed_price_id);
CREATE INDEX idx_final_effective ON final_prices(effective_price_id);
CREATE INDEX idx_final_zip ON final_prices(zip);
