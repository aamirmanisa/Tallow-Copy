-- 008_synonyms.sql
-- Synonym table: maps surface forms (slang, regional names, translations) to canonical products.
-- Spec ref: §5.5 Synonyms.

BEGIN;

CREATE TABLE IF NOT EXISTS synonym (
    canonical_id  TEXT NOT NULL REFERENCES canonical_product(id) ON DELETE CASCADE,
    locale        TEXT NOT NULL,
    surface_form  TEXT NOT NULL,
    region_tag    TEXT,
    source        TEXT NOT NULL DEFAULT 'manual',
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (canonical_id, locale, surface_form),
    CONSTRAINT synonym_locale_format CHECK (locale ~ '^[a-z]{2}(-[A-Z]{2})?$'),
    CONSTRAINT synonym_surface_form_not_empty CHECK (length(trim(surface_form)) > 0),
    CONSTRAINT synonym_source_valid CHECK (source IN ('manual','wordnet','wikidata','user','llm','crawler'))
);

COMMENT ON TABLE synonym IS
    'Surface-form-to-canonical mapping for multilingual and regional product search.';
COMMENT ON COLUMN synonym.locale IS
    'BCP-47 locale code (e.g., en, en-US, es, es-MX).';
COMMENT ON COLUMN synonym.region_tag IS
    'Optional regional disambiguator (e.g., "south-tx", "ne-mexico").';
COMMENT ON COLUMN synonym.source IS
    'Provenance of the synonym: manual | wordnet | wikidata | user | llm | crawler.';

-- Fast lookup by (locale, surface_form) — primary search path
CREATE INDEX IF NOT EXISTS synonym_locale_surface_idx
    ON synonym (locale, surface_form);

-- Trigram index for fuzzy match
CREATE INDEX IF NOT EXISTS synonym_surface_form_trgm_idx
    ON synonym USING GIN (surface_form gin_trgm_ops);

-- Reverse lookup by canonical_id
CREATE INDEX IF NOT EXISTS synonym_canonical_id_idx
    ON synonym (canonical_id);

COMMIT;
