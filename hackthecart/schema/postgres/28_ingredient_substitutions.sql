-- 28_ingredient_substitutions.sql
-- Directed graph of ingredient substitutions for the recipe → basket feature.
-- Enables: "swap pine nuts ($12) for sunflower seeds ($3), save $9"
-- and dietary alternatives ("butter → coconut oil for dairy-free").
--
-- The substitution engine walks this graph when a store is missing an
-- ingredient, suggesting the best alternative by cost and dietary fit.

BEGIN;

CREATE TABLE IF NOT EXISTS ingredient_substitution (
    id               SERIAL PRIMARY KEY,
    from_ingredient  TEXT NOT NULL,          -- canonical ingredient name (e.g., "fresh basil")
    to_ingredient    TEXT NOT NULL,          -- substitution (e.g., "dried basil")
    ratio_from       NUMERIC(6,3) NOT NULL DEFAULT 1.0,  -- 3 tsp fresh basil
    ratio_to         NUMERIC(6,3) NOT NULL DEFAULT 1.0,  -- = 1 tsp dried basil
    quality_score    NUMERIC(3,2) NOT NULL DEFAULT 0.90,  -- how close the substitute is (1.0 = identical)
    tags             TEXT[] NOT NULL DEFAULT '{}',
        -- dietary/purpose tags: 'cost_saving', 'dairy_free', 'vegan',
        -- 'gluten_free', 'nut_free', 'lower_calorie', 'flavor_similar'
    notes            TEXT,                   -- human-readable explanation
    bidirectional    BOOLEAN NOT NULL DEFAULT FALSE,
        -- if true, the reverse substitution is also valid
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT sub_unique UNIQUE (from_ingredient, to_ingredient)
);

CREATE INDEX IF NOT EXISTS sub_from_idx ON ingredient_substitution (from_ingredient);
CREATE INDEX IF NOT EXISTS sub_tags_idx ON ingredient_substitution USING gin (tags);

-- Seed common substitutions
INSERT INTO ingredient_substitution (from_ingredient, to_ingredient, ratio_from, ratio_to, quality_score, tags, notes, bidirectional) VALUES
    -- Herbs (fresh ↔ dried)
    ('fresh basil', 'dried basil', 3, 1, 0.80, '{cost_saving,flavor_similar}', '3:1 fresh-to-dried ratio', true),
    ('fresh oregano', 'dried oregano', 3, 1, 0.85, '{cost_saving,flavor_similar}', '3:1 fresh-to-dried ratio', true),
    ('fresh thyme', 'dried thyme', 3, 1, 0.85, '{cost_saving,flavor_similar}', '3:1 fresh-to-dried ratio', true),
    ('fresh rosemary', 'dried rosemary', 3, 1, 0.80, '{cost_saving,flavor_similar}', '3:1 fresh-to-dried ratio', true),
    ('fresh cilantro', 'dried cilantro', 3, 1, 0.60, '{cost_saving}', 'Dried cilantro is much weaker; consider fresh parsley instead', false),
    ('fresh cilantro', 'fresh parsley', 1, 1, 0.70, '{flavor_similar}', 'Different flavor but works in most Tex-Mex dishes', true),
    ('fresh parsley', 'dried parsley', 3, 1, 0.75, '{cost_saving}', NULL, true),

    -- Dairy alternatives
    ('butter', 'coconut oil', 1, 1, 0.85, '{dairy_free,vegan}', 'Works for baking and sauteing', false),
    ('butter', 'olive oil', 1, 0.75, 0.75, '{dairy_free,vegan,lower_calorie}', '3/4 cup oil per 1 cup butter', false),
    ('butter', 'margarine', 1, 1, 0.90, '{dairy_free}', 'Closest texture match', false),
    ('whole milk', 'oat milk', 1, 1, 0.85, '{dairy_free,vegan}', 'Best for baking and cereal', false),
    ('whole milk', 'almond milk', 1, 1, 0.80, '{dairy_free,vegan,lower_calorie}', 'Thinner; add 1 tbsp oil for richness', false),
    ('heavy cream', 'coconut cream', 1, 1, 0.80, '{dairy_free,vegan}', 'Full-fat coconut cream works for sauces', false),
    ('sour cream', 'Greek yogurt', 1, 1, 0.90, '{lower_calorie,flavor_similar}', 'Higher protein alternative', true),
    ('cream cheese', 'cashew cream cheese', 1, 1, 0.75, '{dairy_free,vegan}', NULL, false),

    -- Flour alternatives
    ('all-purpose flour', 'whole wheat flour', 1, 1, 0.85, '{flavor_similar}', 'Denser; use 7/8 cup per 1 cup AP', false),
    ('all-purpose flour', 'almond flour', 1, 1, 0.70, '{gluten_free,lower_calorie}', 'Works for coating; not for bread', false),
    ('all-purpose flour', 'oat flour', 1, 1, 0.75, '{gluten_free}', 'Blend oats into flour; good for pancakes', false),
    ('breadcrumbs', 'crushed crackers', 1, 1, 0.80, '{flavor_similar}', NULL, false),
    ('breadcrumbs', 'panko', 1, 1, 0.95, '{flavor_similar}', 'Crispier coating', true),

    -- Protein swaps
    ('ground beef', 'ground turkey', 1, 1, 0.85, '{lower_calorie}', '93% lean turkey is closest', false),
    ('ground beef', 'ground pork', 1, 1, 0.80, '{flavor_similar}', NULL, true),
    ('chicken breast', 'chicken thigh', 1, 1, 0.90, '{cost_saving,flavor_similar}', 'Thighs are juicier and cheaper', false),
    ('salmon', 'tilapia', 1, 1, 0.65, '{cost_saving}', 'Much milder; different flavor profile', false),
    ('shrimp', 'chicken breast', 1, 1, 0.60, '{cost_saving,nut_free}', 'For stir-fries and pasta; different texture', false),

    -- Nuts (common allergen swaps)
    ('pine nuts', 'sunflower seeds', 1, 1, 0.80, '{cost_saving,nut_free}', 'Save $9+ per recipe; toast for similar flavor', false),
    ('almonds', 'sunflower seeds', 1, 1, 0.75, '{nut_free,cost_saving}', NULL, false),
    ('peanuts', 'sunflower seeds', 1, 1, 0.80, '{nut_free,cost_saving}', NULL, false),
    ('peanut butter', 'sunflower seed butter', 1, 1, 0.85, '{nut_free}', NULL, false),
    ('walnuts', 'pecans', 1, 1, 0.90, '{flavor_similar}', 'Very similar in baking', true),

    -- Sweeteners
    ('white sugar', 'brown sugar', 1, 1, 0.90, '{flavor_similar}', 'Adds molasses note', true),
    ('honey', 'maple syrup', 1, 1, 0.85, '{vegan}', 'Maple is vegan; slightly different flavor', false),
    ('white sugar', 'honey', 0.75, 1, 0.80, '{flavor_similar}', '3/4 cup honey per 1 cup sugar; reduce liquid', false),

    -- Eggs
    ('egg', 'flax egg', 1, 1, 0.70, '{vegan}', '1 tbsp ground flax + 3 tbsp water per egg', false),
    ('egg', 'applesauce', 1, 0.25, 0.65, '{vegan}', '1/4 cup applesauce per egg; for baking only', false),

    -- Oils
    ('vegetable oil', 'canola oil', 1, 1, 0.95, '{flavor_similar}', 'Essentially interchangeable', true),
    ('olive oil', 'avocado oil', 1, 1, 0.90, '{flavor_similar}', 'Higher smoke point', true),

    -- Tex-Mex specifics (Houston market)
    ('queso fresco', 'feta cheese', 1, 1, 0.80, '{flavor_similar}', 'Saltier; use slightly less', false),
    ('crema mexicana', 'sour cream', 1, 1, 0.85, '{flavor_similar}', 'Thicker; thin with lime juice', true),
    ('masa harina', 'corn flour', 1, 1, 0.60, '{cost_saving}', 'NOT the same — masa is nixtamalized; corn flour is not. Use only for coating, not tamales/tortillas', false),
    ('tomatillos', 'green tomatoes', 1, 1, 0.65, '{cost_saving}', 'Different flavor; add lime juice to compensate', false),
    ('serrano pepper', 'jalapeno', 1, 1, 0.85, '{flavor_similar}', 'Jalapeno is milder; use 1.5x for similar heat', false),
    ('chipotle in adobo', 'smoked paprika', 1, 0.5, 0.60, '{cost_saving}', '1/2 tsp smoked paprika per chipotle; less smoky depth', false)
ON CONFLICT (from_ingredient, to_ingredient) DO NOTHING;

COMMENT ON TABLE ingredient_substitution IS
    'Directed graph of ingredient substitutions for recipe→basket. '
    'Walked by substitution_engine.tl when a store is missing an ingredient. '
    'Tags enable dietary filtering (dairy_free, vegan, gluten_free, nut_free). '
    'quality_score ranges 0-1 (1.0 = identical replacement).';

COMMIT;
