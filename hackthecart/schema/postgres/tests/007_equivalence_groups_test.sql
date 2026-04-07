-- Test for migration 007. Run with: psql -d hackthecart -v ON_ERROR_STOP=1 -f tests/007_equivalence_groups_test.sql
BEGIN;

-- Insert a canonical_product to satisfy FK
INSERT INTO canonical_product (id, name, brand, category)
    VALUES ('test-cp-milk-1', 'Test Milk', 'TestBrand', 'dairy')
    ON CONFLICT (id) DO NOTHING;

-- Happy path
INSERT INTO equivalence_group (id, name, category_path, defining_attrs, canonical_ids)
    VALUES ('eg-test-1', '1gal 2% milk', ARRAY['dairy','milk'], '{"size_oz":128,"fat_pct":2}'::jsonb, ARRAY['test-cp-milk-1']);

DO $$
DECLARE c INTEGER;
BEGIN
    SELECT brand_count INTO c FROM equivalence_group WHERE id = 'eg-test-1';
    ASSERT c = 1, 'brand_count should be 1, got ' || c;
END $$;

-- FK trigger should reject unknown canonical_id
DO $$
BEGIN
    BEGIN
        INSERT INTO equivalence_group (id, name, category_path, canonical_ids)
            VALUES ('eg-test-2', 'bad', ARRAY['x'], ARRAY['nonexistent-cp']);
        RAISE EXCEPTION 'should have failed FK trigger';
    EXCEPTION WHEN foreign_key_violation THEN NULL;
    END;
END $$;

ROLLBACK;
