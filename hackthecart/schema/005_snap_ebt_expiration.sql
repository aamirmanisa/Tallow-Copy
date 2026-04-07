-- SNAP/EBT eligibility tracking
CREATE TABLE snap_eligible_categories (
    id INTEGER PRIMARY KEY,
    category TEXT UNIQUE NOT NULL,
    snap_eligible BOOLEAN NOT NULL,
    wic_eligible BOOLEAN DEFAULT 0,
    hsa_eligible BOOLEAN DEFAULT 0,
    notes TEXT
);

-- Seed SNAP eligibility (based on USDA rules)
INSERT INTO snap_eligible_categories (category, snap_eligible, wic_eligible, notes) VALUES
    ('fruits_vegetables', 1, 1, 'All fresh/frozen/canned produce'),
    ('meat_poultry_fish', 1, 0, 'Unprepared meats'),
    ('dairy', 1, 1, 'Milk, cheese, yogurt'),
    ('breads_cereals', 1, 1, 'Including whole grains'),
    ('snack_foods', 1, 0, 'Chips, candy (yes, technically)'),
    ('non_alcoholic_beverages', 1, 0, 'Juice, soda eligible'),
    ('seeds_plants', 1, 0, 'Plants that produce food'),
    ('hot_foods', 0, 0, 'Prepared hot foods NOT eligible'),
    ('alcohol', 0, 0, 'Beer, wine, liquor NOT eligible'),
    ('tobacco', 0, 0, 'NOT eligible'),
    ('vitamins', 0, 0, 'NOT eligible (HSA yes)'),
    ('pet_food', 0, 0, 'NOT eligible'),
    ('household_supplies', 0, 0, 'NOT eligible'),
    ('baby_formula', 1, 1, 'Eligible'),
    ('baby_food', 1, 1, 'Eligible');

-- Per-product override (in case category is wrong)
ALTER TABLE canonical_products ADD COLUMN snap_eligible BOOLEAN DEFAULT NULL;
ALTER TABLE canonical_products ADD COLUMN wic_eligible BOOLEAN DEFAULT NULL;
ALTER TABLE canonical_products ADD COLUMN hsa_eligible BOOLEAN DEFAULT NULL;

-- Store SNAP acceptance
ALTER TABLE stores ADD COLUMN accepts_snap BOOLEAN DEFAULT 1;
ALTER TABLE stores ADD COLUMN accepts_wic BOOLEAN DEFAULT 0;
ALTER TABLE stores ADD COLUMN accepts_ebt BOOLEAN DEFAULT 1;

-- Expiration date tracking (T4.39)
CREATE TABLE user_pantry (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL,
    household_id INTEGER,
    canonical_product_id INTEGER,
    raw_name TEXT,
    quantity REAL,
    quantity_unit TEXT,
    purchased_at INTEGER,
    expires_at INTEGER,
    storage_location TEXT,  -- 'pantry', 'fridge', 'freezer'
    is_open BOOLEAN DEFAULT 0,
    opened_at INTEGER,
    FOREIGN KEY (user_id) REFERENCES users(id),
    FOREIGN KEY (household_id) REFERENCES households(id),
    FOREIGN KEY (canonical_product_id) REFERENCES canonical_products(id)
);

-- Default shelf-life by category for expiration estimates
CREATE TABLE shelf_life_defaults (
    category TEXT PRIMARY KEY,
    pantry_days INTEGER,
    fridge_days INTEGER,
    freezer_days INTEGER,
    after_opening_days INTEGER
);

INSERT INTO shelf_life_defaults (category, pantry_days, fridge_days, freezer_days, after_opening_days) VALUES
    ('eggs', 0, 35, 365, 7),
    ('milk', 0, 7, 90, 5),
    ('bread', 7, 14, 90, 0),
    ('chicken_raw', 0, 2, 270, 0),
    ('ground_beef', 0, 2, 120, 0),
    ('lettuce', 0, 10, 0, 0),
    ('apples', 7, 60, 0, 0),
    ('bananas', 7, 0, 90, 0),
    ('yogurt', 0, 14, 60, 7),
    ('cheese_hard', 0, 180, 180, 90),
    ('cheese_soft', 0, 14, 0, 7),
    ('pasta_dry', 730, 0, 0, 365),
    ('rice_dry', 730, 0, 0, 365),
    ('canned_goods', 1825, 0, 0, 7);
