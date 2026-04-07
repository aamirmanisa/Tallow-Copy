CREATE TABLE IF NOT EXISTS shrinkflation_events (
    id BIGSERIAL PRIMARY KEY,
    canonical_product_id BIGINT NOT NULL REFERENCES canonical_products(id),
    brand TEXT NOT NULL,
    product_name TEXT NOT NULL,
    original_size_value DOUBLE PRECISION NOT NULL,
    original_size_unit TEXT NOT NULL,
    new_size_value DOUBLE PRECISION NOT NULL,
    new_size_unit TEXT NOT NULL,
    size_decrease_percent DOUBLE PRECISION NOT NULL,
    original_price_cents BIGINT NOT NULL,
    new_price_cents BIGINT NOT NULL,
    effective_price_increase_percent DOUBLE PRECISION NOT NULL,
    detected_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    verified BOOLEAN NOT NULL DEFAULT FALSE,
    verified_at TIMESTAMPTZ,
    source TEXT NOT NULL
);

CREATE INDEX idx_shrink_product ON shrinkflation_events(canonical_product_id);
CREATE INDEX idx_shrink_detected ON shrinkflation_events(detected_at DESC);
CREATE INDEX idx_shrink_verified ON shrinkflation_events(verified, detected_at DESC);
