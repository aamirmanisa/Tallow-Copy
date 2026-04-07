CREATE TABLE IF NOT EXISTS cpi_trends (
    id BIGSERIAL PRIMARY KEY,
    series_id TEXT NOT NULL,
    year INTEGER NOT NULL,
    month INTEGER NOT NULL,
    value DOUBLE PRECISION NOT NULL,
    category TEXT NOT NULL,
    description TEXT,
    fetched_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(series_id, year, month)
);

CREATE INDEX idx_cpi_category ON cpi_trends(category, year DESC, month DESC);
CREATE INDEX idx_cpi_series ON cpi_trends(series_id, year DESC);

-- Seed with common food categories
INSERT INTO cpi_trends (series_id, year, month, value, category, description) VALUES
    ('placeholder', 2026, 1, 0, 'seed', 'Seeded at migration — replaced by import_bls_cpi')
ON CONFLICT DO NOTHING;
