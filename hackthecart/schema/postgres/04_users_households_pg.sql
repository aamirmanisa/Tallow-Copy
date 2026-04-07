-- Users, households, watchlists, shopping lists, pantry (Postgres port).
-- User IDs are UUIDs to avoid leaking enumeration order and to support
-- offline-first client generation.

CREATE TABLE IF NOT EXISTS users (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    email           TEXT UNIQUE,
    email_hash      TEXT,         -- for lookup without exposing PII
    display_name    TEXT,
    password_hash   TEXT,         -- argon2id
    locale          TEXT DEFAULT 'en-US',
    timezone        TEXT,
    home_zip        TEXT,
    created_at      BIGINT,
    updated_at      BIGINT,
    deleted_at      BIGINT,       -- soft delete tombstone
    pqc_pubkey      BYTEA          -- ML-KEM public key (optional)
);

CREATE INDEX IF NOT EXISTS users_email_hash_idx ON users (email_hash);

CREATE TABLE IF NOT EXISTS households (
    id           BIGSERIAL PRIMARY KEY,
    name         TEXT,
    owner_id     UUID REFERENCES users(id) ON DELETE CASCADE,
    home_zip     TEXT,
    created_at   BIGINT,
    metadata     JSONB
);

CREATE TABLE IF NOT EXISTS household_members (
    id           BIGSERIAL PRIMARY KEY,
    household_id BIGINT REFERENCES households(id) ON DELETE CASCADE,
    user_id      UUID   REFERENCES users(id)      ON DELETE CASCADE,
    role         TEXT,    -- 'owner', 'member', 'viewer'
    joined_at    BIGINT,
    UNIQUE (household_id, user_id)
);

CREATE INDEX IF NOT EXISTS household_members_user_idx ON household_members (user_id);

CREATE TABLE IF NOT EXISTS watchlists (
    id                   BIGSERIAL PRIMARY KEY,
    user_id              BIGINT,                 -- legacy int, may be NULL
    household_id         BIGINT REFERENCES households(id) ON DELETE CASCADE,
    canonical_product_id BIGINT REFERENCES canonical_products(id) ON DELETE CASCADE,
    target_price_cents   BIGINT,
    created_at           BIGINT,
    notify_channels      TEXT[]                  -- {'email','push','sms'}
);

CREATE INDEX IF NOT EXISTS watchlists_user_idx ON watchlists (user_id);
CREATE INDEX IF NOT EXISTS watchlists_household_idx ON watchlists (household_id);

CREATE TABLE IF NOT EXISTS shopping_lists (
    id            BIGSERIAL PRIMARY KEY,
    user_id       BIGINT,
    household_id  BIGINT REFERENCES households(id) ON DELETE CASCADE,
    name          TEXT,
    created_at    BIGINT,
    items         JSONB        -- [{product_id, qty, note}]
);

CREATE INDEX IF NOT EXISTS shopping_lists_user_idx ON shopping_lists (user_id);

CREATE TABLE IF NOT EXISTS user_pantry (
    id                   BIGSERIAL PRIMARY KEY,
    user_id              BIGINT NOT NULL,
    canonical_product_id BIGINT REFERENCES canonical_products(id) ON DELETE CASCADE,
    quantity             DOUBLE PRECISION,
    unit                 TEXT,
    expires_at           BIGINT,
    added_at             BIGINT
);

CREATE INDEX IF NOT EXISTS user_pantry_user_idx ON user_pantry (user_id);
