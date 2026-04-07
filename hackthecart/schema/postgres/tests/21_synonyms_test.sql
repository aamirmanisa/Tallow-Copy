BEGIN;
INSERT INTO canonical_product (id, name, brand, category)
    VALUES ('test-cp-cilantro', 'Cilantro Bunch', 'Generic', 'produce')
    ON CONFLICT (id) DO NOTHING;

INSERT INTO synonym (canonical_id, locale, surface_form, source)
    VALUES ('test-cp-cilantro', 'es', 'culantro', 'manual'),
           ('test-cp-cilantro', 'en', 'coriander', 'wordnet'),
           ('test-cp-cilantro', 'es-MX', 'cilantro fresco', 'manual');

DO $$
DECLARE c INTEGER;
BEGIN
    SELECT count(*) INTO c FROM synonym WHERE canonical_id = 'test-cp-cilantro';
    ASSERT c = 3, 'expected 3 synonyms, got ' || c;
END $$;

-- locale format check
DO $$
BEGIN
    BEGIN
        INSERT INTO synonym (canonical_id, locale, surface_form)
            VALUES ('test-cp-cilantro', 'INVALID', 'x');
        RAISE EXCEPTION 'should reject bad locale';
    EXCEPTION WHEN check_violation THEN NULL;
    END;
END $$;

ROLLBACK;
