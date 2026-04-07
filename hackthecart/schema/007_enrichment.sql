-- 007_enrichment.sql
-- Enrichment data: brands (Wikidata) and CPI observations (BLS).

CREATE TABLE IF NOT EXISTS brands (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    aliases TEXT,             -- JSON array of strings
    logo_url TEXT,
    parent_company TEXT,
    country TEXT,
    wikidata_qid TEXT UNIQUE,
    gs1_prefix TEXT,
    website TEXT
);

CREATE TABLE IF NOT EXISTS cpi_observations (
    id INTEGER PRIMARY KEY,
    series_id TEXT NOT NULL,
    year INTEGER NOT NULL,
    month INTEGER NOT NULL,
    value REAL NOT NULL,
    percent_change_1y REAL,
    percent_change_mom REAL,
    UNIQUE(series_id, year, month)
);

CREATE INDEX IF NOT EXISTS idx_brand_name ON brands(name);
CREATE INDEX IF NOT EXISTS idx_brand_qid ON brands(wikidata_qid);
CREATE INDEX IF NOT EXISTS idx_cpi_series ON cpi_observations(series_id, year, month);
