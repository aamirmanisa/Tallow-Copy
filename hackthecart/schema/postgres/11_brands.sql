CREATE TABLE IF NOT EXISTS brands (
    id BIGSERIAL PRIMARY KEY,
    qid TEXT UNIQUE,                 -- Wikidata QID (Q12345)
    label TEXT NOT NULL,
    logo_url TEXT,
    parent_company TEXT,
    country TEXT,
    founded INTEGER,
    gs1_prefix TEXT,
    normalized_name TEXT NOT NULL,
    aliases TEXT[] NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_brands_label_trgm ON brands USING gin(label gin_trgm_ops);
CREATE INDEX idx_brands_normalized ON brands(normalized_name);
CREATE INDEX idx_brands_qid ON brands(qid);
CREATE INDEX idx_brands_aliases ON brands USING gin(aliases);
