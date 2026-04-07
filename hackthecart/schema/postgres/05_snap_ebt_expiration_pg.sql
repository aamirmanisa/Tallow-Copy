-- SNAP/EBT eligibility and product expiration tracking (Postgres port).

CREATE TABLE IF NOT EXISTS snap_eligibility (
    id                   BIGSERIAL PRIMARY KEY,
    canonical_product_id BIGINT UNIQUE REFERENCES canonical_products(id) ON DELETE CASCADE,
    snap_eligible        BOOLEAN NOT NULL DEFAULT FALSE,
    wic_eligible         BOOLEAN NOT NULL DEFAULT FALSE,
    category_code        TEXT,
    notes                TEXT,
    source               TEXT,
    updated_at           BIGINT
);

CREATE TABLE IF NOT EXISTS product_expiration (
    id                   BIGSERIAL PRIMARY KEY,
    canonical_product_id BIGINT REFERENCES canonical_products(id) ON DELETE CASCADE,
    shelf_life_days      INTEGER,
    refrigerated_days    INTEGER,
    frozen_days          INTEGER,
    pantry_days          INTEGER,
    open_days            INTEGER,
    storage_notes        TEXT
);

CREATE INDEX IF NOT EXISTS product_expiration_product_idx
    ON product_expiration (canonical_product_id);
