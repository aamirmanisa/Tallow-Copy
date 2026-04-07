-- 007_equivalence_groups.sql
-- Equivalence groups: cross-brand product equivalence (e.g., "1 gallon 2% milk").
-- Spec ref: §5.2 Equivalence Groups.

BEGIN;

CREATE TABLE IF NOT EXISTS equivalence_group (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    name_es         TEXT,
    category_path   TEXT[] NOT NULL,
    defining_attrs  JSONB NOT NULL DEFAULT '{}'::jsonb,
    canonical_ids   TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[],
    brand_count     INTEGER GENERATED ALWAYS AS (cardinality(canonical_ids)) STORED,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT equivalence_group_name_not_empty CHECK (length(trim(name)) > 0),
    CONSTRAINT equivalence_group_category_not_empty CHECK (cardinality(category_path) > 0)
);

COMMENT ON TABLE equivalence_group IS
    'Cross-brand equivalence: groups canonical products that satisfy the same need.';
COMMENT ON COLUMN equivalence_group.defining_attrs IS
    'JSONB attributes that define equivalence (e.g., {"size_oz": 128, "fat_pct": 2}).';
COMMENT ON COLUMN equivalence_group.canonical_ids IS
    'Array of canonical_product.id values that belong to this group.';
COMMENT ON COLUMN equivalence_group.brand_count IS
    'Generated column: number of canonical products in this group.';

CREATE INDEX IF NOT EXISTS equivalence_group_category_path_gin
    ON equivalence_group USING GIN (category_path);

CREATE INDEX IF NOT EXISTS equivalence_group_canonical_ids_gin
    ON equivalence_group USING GIN (canonical_ids);

CREATE INDEX IF NOT EXISTS equivalence_group_defining_attrs_gin
    ON equivalence_group USING GIN (defining_attrs jsonb_path_ops);

-- Trigger: validate every canonical_id in canonical_ids exists in canonical_product.
CREATE OR REPLACE FUNCTION equivalence_group_validate_canonical_ids()
RETURNS TRIGGER AS $$
DECLARE
    missing_id TEXT;
BEGIN
    IF NEW.canonical_ids IS NULL OR cardinality(NEW.canonical_ids) = 0 THEN
        RETURN NEW;
    END IF;
    SELECT cid INTO missing_id
    FROM unnest(NEW.canonical_ids) AS cid
    WHERE NOT EXISTS (SELECT 1 FROM canonical_product WHERE id = cid)
    LIMIT 1;
    IF missing_id IS NOT NULL THEN
        RAISE EXCEPTION 'equivalence_group.canonical_ids references missing canonical_product: %', missing_id
            USING ERRCODE = 'foreign_key_violation';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS equivalence_group_validate_canonical_ids_trg ON equivalence_group;
CREATE TRIGGER equivalence_group_validate_canonical_ids_trg
    BEFORE INSERT OR UPDATE OF canonical_ids ON equivalence_group
    FOR EACH ROW
    EXECUTE FUNCTION equivalence_group_validate_canonical_ids();

-- Trigger: maintain updated_at.
CREATE OR REPLACE FUNCTION equivalence_group_touch_updated_at()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS equivalence_group_touch_updated_at_trg ON equivalence_group;
CREATE TRIGGER equivalence_group_touch_updated_at_trg
    BEFORE UPDATE ON equivalence_group
    FOR EACH ROW
    EXECUTE FUNCTION equivalence_group_touch_updated_at();

COMMIT;
