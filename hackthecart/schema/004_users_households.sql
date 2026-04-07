CREATE TABLE users (
    id INTEGER PRIMARY KEY,
    email TEXT UNIQUE,
    username TEXT,
    display_name TEXT,
    primary_zip TEXT,
    created_at INTEGER NOT NULL,
    subscription_tier TEXT DEFAULT 'free',  -- free, pro, family
    subscription_expires_at INTEGER,
    discord_id TEXT,
    telegram_id TEXT,
    notification_preferences TEXT,  -- JSON
    last_active_at INTEGER
);

CREATE TABLE households (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    owner_user_id INTEGER NOT NULL,
    primary_zip TEXT NOT NULL,
    household_size INTEGER DEFAULT 1,
    dietary_restrictions TEXT,  -- JSON array: ['vegetarian', 'gluten_free']
    created_at INTEGER NOT NULL,
    FOREIGN KEY (owner_user_id) REFERENCES users(id)
);

CREATE TABLE household_members (
    household_id INTEGER NOT NULL,
    user_id INTEGER NOT NULL,
    role TEXT NOT NULL,  -- 'owner', 'admin', 'member', 'view'
    joined_at INTEGER NOT NULL,
    PRIMARY KEY (household_id, user_id),
    FOREIGN KEY (household_id) REFERENCES households(id),
    FOREIGN KEY (user_id) REFERENCES users(id)
);

CREATE TABLE watchlists (
    id INTEGER PRIMARY KEY,
    household_id INTEGER,
    user_id INTEGER,  -- null if household-owned
    name TEXT NOT NULL,
    is_shared BOOLEAN DEFAULT 0,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (household_id) REFERENCES households(id),
    FOREIGN KEY (user_id) REFERENCES users(id)
);

CREATE TABLE watchlist_items (
    id INTEGER PRIMARY KEY,
    watchlist_id INTEGER NOT NULL,
    canonical_product_id INTEGER NOT NULL,
    target_price_cents INTEGER,  -- alert when below this
    max_distance_mi REAL,
    added_at INTEGER NOT NULL,
    added_by_user_id INTEGER,
    priority INTEGER DEFAULT 0,
    FOREIGN KEY (watchlist_id) REFERENCES watchlists(id),
    FOREIGN KEY (canonical_product_id) REFERENCES canonical_products(id)
);

CREATE TABLE shopping_lists (
    id INTEGER PRIMARY KEY,
    household_id INTEGER,
    user_id INTEGER,
    name TEXT NOT NULL,
    planned_date TEXT,
    status TEXT DEFAULT 'active',  -- active, completed, archived
    optimized_for_store_id INTEGER,
    total_estimated_cents INTEGER,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (household_id) REFERENCES households(id),
    FOREIGN KEY (user_id) REFERENCES users(id)
);

CREATE TABLE shopping_list_items (
    id INTEGER PRIMARY KEY,
    shopping_list_id INTEGER NOT NULL,
    canonical_product_id INTEGER,
    raw_text TEXT,  -- "2 lbs chicken" before matching
    quantity REAL,
    quantity_unit TEXT,
    checked BOOLEAN DEFAULT 0,
    estimated_price_cents INTEGER,
    actual_price_cents INTEGER,
    store_listing_id INTEGER,
    FOREIGN KEY (shopping_list_id) REFERENCES shopping_lists(id),
    FOREIGN KEY (canonical_product_id) REFERENCES canonical_products(id)
);

CREATE INDEX idx_household_owner ON households(owner_user_id);
CREATE INDEX idx_member_user ON household_members(user_id);
CREATE INDEX idx_watchlist_household ON watchlists(household_id);
CREATE INDEX idx_watchlist_user ON watchlists(user_id);
CREATE INDEX idx_shopping_household ON shopping_lists(household_id);
CREATE INDEX idx_shopping_user ON shopping_lists(user_id);
