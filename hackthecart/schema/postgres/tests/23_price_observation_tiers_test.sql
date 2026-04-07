BEGIN;

INSERT INTO canonical_product (id, name, brand, category, freshness_tier)
    VALUES ('test-cp-bread', 'Test Bread', 'TestBrand', 'bakery', 'hot')
    ON CONFLICT (id) DO UPDATE SET freshness_tier = EXCLUDED.freshness_tier;

-- Insert observations
INSERT INTO price_observation (canonical_id, store_id, observed_at, price_cents, on_sale, snap_eligible, observation_source)
    VALUES ('test-cp-bread', 'store-1', NOW() - INTERVAL '1 hour', 299, false, true, 'crawler'),
           ('test-cp-bread', 'store-1', NOW() - INTERVAL '30 minutes', 279, true, true, 'crawler'),
           ('test-cp-bread', 'store-2', NOW() - INTERVAL '2 hours', 319, false, true, 'partner_api');

DO $$
DECLARE c INTEGER;
BEGIN
    SELECT count(*) INTO c FROM price_observation WHERE canonical_id = 'test-cp-bread';
    ASSERT c = 3, 'expected 3 observations, got ' || c;
END $$;

-- Negative price should fail
DO $$
BEGIN
    BEGIN
        INSERT INTO price_observation (canonical_id, store_id, observed_at, price_cents, observation_source)
            VALUES ('test-cp-bread', 'store-1', NOW(), -1, 'crawler');
        RAISE EXCEPTION 'should reject negative price';
    EXCEPTION WHEN check_violation THEN NULL;
    END;
END $$;

-- Invalid source should fail
DO $$
BEGIN
    BEGIN
        INSERT INTO price_observation (canonical_id, store_id, observed_at, price_cents, observation_source)
            VALUES ('test-cp-bread', 'store-1', NOW(), 100, 'unknown_source');
        RAISE EXCEPTION 'should reject invalid source';
    EXCEPTION WHEN check_violation THEN NULL;
    END;
END $$;

ROLLBACK;
