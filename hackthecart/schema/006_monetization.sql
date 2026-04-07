-- 006_monetization.sql
-- Subscription plans, user subscriptions, affiliate networks and click tracking.

CREATE TABLE subscription_plans (
    id INTEGER PRIMARY KEY,
    code TEXT UNIQUE NOT NULL,  -- 'free', 'pro_monthly', 'pro_annual', 'family_monthly', 'family_annual', 'ultra'
    name TEXT NOT NULL,
    price_cents INTEGER NOT NULL,
    billing_period TEXT NOT NULL,  -- 'monthly', 'annual', 'lifetime'
    features TEXT NOT NULL DEFAULT '[]',  -- JSON array
    max_watchlist_items INTEGER,
    max_household_members INTEGER,
    price_history_days INTEGER,  -- free: 30, pro: 365, family: 365, ultra: unlimited (-1)
    instant_alerts BOOLEAN,
    recipe_optimizer BOOLEAN,
    ad_free BOOLEAN,
    is_active BOOLEAN DEFAULT 1,
    sort_order INTEGER
);

INSERT INTO subscription_plans (code, name, price_cents, billing_period, features, max_watchlist_items, max_household_members, price_history_days, instant_alerts, recipe_optimizer, ad_free, sort_order) VALUES
    ('free',           'Free',          0,    'monthly', '["basic_search","watchlist_10","history_30d"]',                               10,   1,  30, 0, 0, 0, 0),
    ('pro_monthly',    'Pro',           699,  'monthly', '["unlimited_search","watchlist_500","history_365d","instant_alerts","recipe_optimizer","ad_free"]', 500,  1, 365, 1, 1, 1, 1),
    ('pro_annual',     'Pro Annual',    5900, 'annual',  '["unlimited_search","watchlist_500","history_365d","instant_alerts","recipe_optimizer","ad_free","2_months_free"]', 500,  1, 365, 1, 1, 1, 2),
    ('family_monthly', 'Family',        999,  'monthly', '["unlimited_search","watchlist_1000","history_365d","instant_alerts","recipe_optimizer","ad_free","household_5"]', 1000, 5, 365, 1, 1, 1, 3),
    ('family_annual',  'Family Annual', 8900, 'annual',  '["unlimited_search","watchlist_1000","history_365d","instant_alerts","recipe_optimizer","ad_free","household_5","2_months_free"]', 1000, 5, 365, 1, 1, 1, 4),
    ('ultra',          'Ultra',         1499, 'monthly', '["unlimited_everything","household_10","history_unlimited","instant_alerts","recipe_optimizer","ad_free","priority_support"]', -1, 10, -1, 1, 1, 1, 5);

CREATE TABLE user_subscriptions (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL,
    plan_code TEXT NOT NULL,
    status TEXT NOT NULL,  -- 'trial', 'active', 'canceled', 'expired'
    started_at INTEGER NOT NULL,
    current_period_end INTEGER NOT NULL,
    trial_end_at INTEGER,
    stripe_customer_id TEXT,
    stripe_subscription_id TEXT,
    canceled_at INTEGER,
    FOREIGN KEY (user_id) REFERENCES users(id),
    FOREIGN KEY (plan_code) REFERENCES subscription_plans(code)
);

CREATE INDEX idx_user_subs_user ON user_subscriptions(user_id);
CREATE INDEX idx_user_subs_status ON user_subscriptions(status);

CREATE TABLE affiliate_networks (
    id INTEGER PRIMARY KEY,
    code TEXT UNIQUE NOT NULL,  -- 'amazon', 'skimlinks', 'rakuten', 'impact', 'cj', 'shareasale', 'awin'
    name TEXT NOT NULL,
    base_url TEXT,
    tracking_param TEXT,  -- 'tag' for amazon, 'subid' for others
    api_key_env_var TEXT,
    commission_percent REAL,
    cookie_duration_days INTEGER,
    is_active BOOLEAN DEFAULT 1
);

INSERT INTO affiliate_networks (code, name, tracking_param, api_key_env_var, commission_percent, cookie_duration_days) VALUES
    ('amazon',    'Amazon Associates',         'tag',          'AMAZON_ASSOC_TAG',  4.0,  1),
    ('walmart',   'Walmart Affiliate',         'wmlspartner',  'WALMART_PARTNER',   4.0,  3),
    ('target',    'Target Affiliate (Impact)', 'afsrc',        'TARGET_IMPACT_ID',  5.0,  7),
    ('bestbuy',   'Best Buy Affiliate',        'ref',          'BESTBUY_REF',       1.0,  1),
    ('skimlinks', 'Skimlinks',                 'sref',         'SKIMLINKS_ID',      5.0, 30),
    ('rakuten',   'Rakuten Advertising',       'u1',           'RAKUTEN_ID',        5.0, 30),
    ('impact',    'Impact.com',                'irclickid',    'IMPACT_ID',         5.0, 30),
    ('cj',        'CJ Affiliate',              'sid',          'CJ_SID',            5.0, 30),
    ('shareasale','ShareASale',                'afftrack',     'SHAREASALE_ID',     5.0, 30),
    ('awin',      'Awin',                      'clickref',     'AWIN_ID',           5.0, 30);

CREATE TABLE affiliate_clicks (
    id INTEGER PRIMARY KEY,
    user_id INTEGER,
    canonical_product_id INTEGER,
    store_listing_id INTEGER,
    affiliate_network TEXT,
    original_url TEXT,
    wrapped_url TEXT,
    clicked_at INTEGER,
    converted_at INTEGER,  -- null if no conversion
    commission_cents INTEGER,
    FOREIGN KEY (user_id) REFERENCES users(id),
    FOREIGN KEY (canonical_product_id) REFERENCES canonical_products(id)
);

CREATE INDEX idx_aff_clicks_user ON affiliate_clicks(user_id);
CREATE INDEX idx_aff_clicks_network ON affiliate_clicks(affiliate_network);
CREATE INDEX idx_aff_clicks_clicked ON affiliate_clicks(clicked_at);
