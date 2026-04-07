-- Monetization: subscription plans, user subscriptions, affiliate clicks (Postgres port).

CREATE TABLE IF NOT EXISTS subscription_plans (
    id            BIGSERIAL PRIMARY KEY,
    code          TEXT UNIQUE NOT NULL, -- 'pro_monthly', 'pro_annual', ...
    name          TEXT NOT NULL,
    price_cents   BIGINT NOT NULL,
    interval      TEXT NOT NULL,        -- 'month','year','one_time'
    features      JSONB,
    stripe_price_id TEXT,
    active        BOOLEAN DEFAULT TRUE
);

CREATE TABLE IF NOT EXISTS user_subscriptions (
    id                     BIGSERIAL PRIMARY KEY,
    user_id                UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    plan_id                BIGINT REFERENCES subscription_plans(id),
    stripe_customer_id     TEXT,
    stripe_subscription_id TEXT UNIQUE,
    status                 TEXT NOT NULL,    -- 'trialing','active','past_due','canceled','unpaid'
    current_period_start   BIGINT,
    current_period_end     BIGINT,
    cancel_at_period_end   BOOLEAN DEFAULT FALSE,
    canceled_at            BIGINT,
    created_at             BIGINT,
    updated_at             BIGINT
);

CREATE INDEX IF NOT EXISTS user_subscriptions_user_idx   ON user_subscriptions (user_id);
CREATE INDEX IF NOT EXISTS user_subscriptions_status_idx ON user_subscriptions (status);

CREATE TABLE IF NOT EXISTS stripe_events (
    id           TEXT PRIMARY KEY,        -- Stripe event id, used for idempotency
    type         TEXT NOT NULL,
    received_at  BIGINT NOT NULL,
    payload      JSONB NOT NULL,
    processed    BOOLEAN DEFAULT FALSE,
    error        TEXT
);

CREATE TABLE IF NOT EXISTS affiliate_clicks (
    id                   BIGSERIAL PRIMARY KEY,
    user_id              UUID,
    canonical_product_id BIGINT,
    store_listing_id     BIGINT,
    network              TEXT,    -- 'amazon','impact','cj'
    click_id             TEXT,
    clicked_at           BIGINT,
    converted            BOOLEAN DEFAULT FALSE,
    commission_cents     BIGINT,
    metadata             JSONB
);

CREATE INDEX IF NOT EXISTS affiliate_clicks_user_idx ON affiliate_clicks (user_id);
CREATE INDEX IF NOT EXISTS affiliate_clicks_clicked_idx ON affiliate_clicks (clicked_at DESC);
