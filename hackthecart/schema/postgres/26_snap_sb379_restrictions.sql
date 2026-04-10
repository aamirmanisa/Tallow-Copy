-- 26_snap_sb379_restrictions.sql
-- Texas SB 379 (eff. April 1, 2026): SNAP/EBT no longer covers candy
-- and sweetened beverages in Texas. This migration adds the tracking
-- column and a classification function.
--
-- Background: USDA FNS waiver approved Aug 4, 2025. Applies April 1,
-- 2026 through March 31, 2028. 17 other states have similar waivers
-- at various stages, so the schema is state-aware from day one.
--
-- Sources:
--   https://www.hhs.texas.gov/services/food/snap-food-benefits/snap-purchase-restrictions
--   https://gov.texas.gov/news/post/governor-abbott-announces-federal-approval-of-snap-healthy-foods-waiver
--   https://www.texastribune.org/2026/03/18/texas-food-stamps-snap-lone-star-card-sweet-drinks-candy/

BEGIN;

-- 1. Add snap restriction tracking to canonical_product.
ALTER TABLE canonical_product
    ADD COLUMN IF NOT EXISTS snap_restricted_states TEXT[] NOT NULL DEFAULT '{}';
    -- Array of state codes where this product is SNAP-ineligible.
    -- e.g., {'TX'} for candy/sweetened drinks under SB 379.
    -- Empty array = SNAP-eligible everywhere (default).

COMMENT ON COLUMN canonical_product.snap_restricted_states IS
    'State codes where this product is SNAP/EBT ineligible due to '
    'state-specific restrictions (e.g., TX under SB 379 for candy '
    'and sweetened drinks). Empty = eligible everywhere.';

CREATE INDEX IF NOT EXISTS canonical_product_snap_restricted_idx
    ON canonical_product USING gin (snap_restricted_states)
    WHERE snap_restricted_states != '{}';

-- 2. Restriction category enum for auditability.
CREATE TABLE IF NOT EXISTS snap_state_restriction (
    id              SERIAL PRIMARY KEY,
    state_code      TEXT NOT NULL,          -- 'TX'
    restriction_type TEXT NOT NULL,          -- 'candy' | 'sweetened_drink'
    legislation     TEXT NOT NULL,          -- 'SB 379'
    effective_date  DATE NOT NULL,          -- '2026-04-01'
    expiry_date     DATE,                   -- '2028-03-31' (waiver period)
    description     TEXT NOT NULL,
    exceptions      TEXT,                   -- human-readable exception list
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT snap_state_restriction_unique
        UNIQUE (state_code, restriction_type, legislation)
);

-- Seed Texas SB 379 restrictions.
INSERT INTO snap_state_restriction
    (state_code, restriction_type, legislation, effective_date, expiry_date, description, exceptions)
VALUES
    ('TX', 'candy', 'SB 379', '2026-04-01', '2028-03-31',
     'Candy bars, gum, taffy, and nuts/raisins/fruits coated with chocolate, yogurt, or caramel',
     'Baking items (chocolate chips, cake sprinkles) are NOT candy'),
    ('TX', 'sweetened_drink', 'SB 379', '2026-04-01', '2028-03-31',
     'Non-alcoholic beverages with >=5g added sugar/serving OR any artificial sweetener. Covers regular soda, diet soda, energy drinks, juice drinks with <50% real juice.',
     'Exemptions: milk/soy/rice milk-based drinks, >50% real juice, stevia/monk fruit only with <5g sugar, medical electrolyte drinks')
ON CONFLICT (state_code, restriction_type, legislation) DO NOTHING;

-- 3. Classification function: given a product's category + ingredients,
--    returns which state restrictions apply.
--    Called by the enrichment pipeline after OFF/USDA import.
CREATE OR REPLACE FUNCTION classify_snap_restrictions(
    p_category_path TEXT[],
    p_name TEXT,
    p_ingredients TEXT DEFAULT NULL
)
RETURNS TEXT[]
LANGUAGE plpgsql STABLE AS $$
DECLARE
    restrictions TEXT[] := '{}';
    lower_name TEXT := LOWER(p_name);
    lower_cat TEXT;
    lower_ingredients TEXT := COALESCE(LOWER(p_ingredients), '');
BEGIN
    -- Flatten category path for matching.
    lower_cat := LOWER(ARRAY_TO_STRING(p_category_path, ' '));

    -- === TEXAS SB 379: CANDY ===
    -- Match candy categories and common candy product names.
    IF lower_cat ~ '(candy|confection|gum|taffy|chocolate.*(bar|coated))'
       OR lower_name ~ '(candy bar|gummy|gummies|taffy|caramel corn|chocolate coated|yogurt coated|candy)'
    THEN
        -- Exception: baking items.
        IF lower_cat !~ '(baking|bake)' AND lower_name !~ '(chocolate chips|baking|cake sprinkles|cocoa powder)' THEN
            restrictions := restrictions || 'TX';
        END IF;
    END IF;

    -- === TEXAS SB 379: SWEETENED DRINKS ===
    IF lower_cat ~ '(soda|soft drink|energy drink|sport.* drink|juice drink|sweetened beverage|carbonated)'
       OR lower_name ~ '(coca.cola|pepsi|sprite|dr.pepper|mountain dew|fanta|gatorade|monster|red bull|bang energy|celsius|diet.*soda|diet.*coke|diet.*pepsi|sweet tea|lemonade|fruit punch|kool.aid|capri.sun|sunny.d|hawaiian punch)'
    THEN
        -- Exceptions: milk-based, >50% juice, stevia-only, medical electrolyte.
        IF lower_name !~ '(milk|soy milk|rice milk|oat milk|almond milk|protein shake|ensure|pedialyte|100% juice|pure juice)'
           AND lower_cat !~ '(milk|dairy)'
           AND lower_ingredients !~ '(milk|cream|whey)'
        THEN
            restrictions := restrictions || 'TX';
        END IF;
    END IF;

    -- Deduplicate (TX can appear once max).
    RETURN ARRAY(SELECT DISTINCT unnest(restrictions));
END;
$$;

-- 4. Batch-classify existing products (run once after migration).
-- UPDATE canonical_product
-- SET snap_restricted_states = classify_snap_restrictions(
--     category_path, name, ingredients
-- )
-- WHERE snap_restricted_states = '{}';
-- Note: uncomment and run manually after verifying classify logic
-- against a sample set. The function is conservative (may miss some
-- products); manual review of edge cases is recommended.

COMMIT;
