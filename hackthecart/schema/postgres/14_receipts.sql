CREATE TABLE IF NOT EXISTS receipts (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID REFERENCES users(id) ON DELETE CASCADE,
    household_id UUID REFERENCES households(id),
    store_id BIGINT REFERENCES stores(id),
    store_name TEXT,
    transaction_date DATE,
    subtotal_cents BIGINT,
    tax_cents BIGINT,
    total_cents BIGINT,
    payment_method TEXT,
    loyalty_savings_cents BIGINT,
    raw_text TEXT NOT NULL,
    image_url TEXT,
    ocr_confidence DOUBLE PRECISION NOT NULL DEFAULT 0.0,
    uploaded_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    processed_at TIMESTAMPTZ
);

CREATE INDEX idx_receipts_user ON receipts(user_id);
CREATE INDEX idx_receipts_household ON receipts(household_id);
CREATE INDEX idx_receipts_store ON receipts(store_id, transaction_date DESC);

CREATE TABLE IF NOT EXISTS receipt_items (
    id BIGSERIAL PRIMARY KEY,
    receipt_id UUID NOT NULL REFERENCES receipts(id) ON DELETE CASCADE,
    raw_line TEXT NOT NULL,
    item_name TEXT NOT NULL,
    canonical_product_id BIGINT REFERENCES canonical_products(id),
    quantity DOUBLE PRECISION,
    unit_price_cents BIGINT,
    total_price_cents BIGINT,
    sku_or_upc TEXT,
    department TEXT,
    position INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX idx_receipt_items_receipt ON receipt_items(receipt_id);
CREATE INDEX idx_receipt_items_canonical ON receipt_items(canonical_product_id);

-- Drift reports from OCR validator
CREATE TABLE IF NOT EXISTS price_drift_reports (
    id BIGSERIAL PRIMARY KEY,
    receipt_id UUID REFERENCES receipts(id),
    canonical_product_id BIGINT REFERENCES canonical_products(id),
    store_id BIGINT REFERENCES stores(id),
    scraped_price_cents BIGINT NOT NULL,
    actual_price_cents BIGINT NOT NULL,
    drift_cents BIGINT NOT NULL,
    drift_percent DOUBLE PRECISION NOT NULL,
    severity TEXT NOT NULL, -- 'none', 'minor', 'moderate', 'major'
    detected_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_drift_severity ON price_drift_reports(severity, detected_at DESC) WHERE severity != 'none';
CREATE INDEX idx_drift_product ON price_drift_reports(canonical_product_id);
