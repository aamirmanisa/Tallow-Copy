-- Nutrition facts + ingredients + dietary labels
-- Sources: USDA FoodData Central (Branded Foods), Open Food Facts

CREATE TABLE IF NOT EXISTS product_nutrition (
    canonical_product_id BIGINT PRIMARY KEY REFERENCES canonical_products(id) ON DELETE CASCADE,

    -- Serving info
    serving_size_value DOUBLE PRECISION,
    serving_size_unit TEXT,
    serving_size_text TEXT,            -- "1 cup (240ml)"
    servings_per_container DOUBLE PRECISION,

    -- Macros (per serving)
    calories DOUBLE PRECISION,
    calories_from_fat DOUBLE PRECISION,
    total_fat_g DOUBLE PRECISION,
    saturated_fat_g DOUBLE PRECISION,
    trans_fat_g DOUBLE PRECISION,
    polyunsaturated_fat_g DOUBLE PRECISION,
    monounsaturated_fat_g DOUBLE PRECISION,
    cholesterol_mg DOUBLE PRECISION,
    sodium_mg DOUBLE PRECISION,
    total_carbs_g DOUBLE PRECISION,
    fiber_g DOUBLE PRECISION,
    sugar_g DOUBLE PRECISION,
    added_sugar_g DOUBLE PRECISION,
    sugar_alcohol_g DOUBLE PRECISION,
    protein_g DOUBLE PRECISION,

    -- Vitamins (per serving)
    vitamin_a_iu DOUBLE PRECISION,
    vitamin_a_rae_mcg DOUBLE PRECISION,
    vitamin_c_mg DOUBLE PRECISION,
    vitamin_d_iu DOUBLE PRECISION,
    vitamin_d_mcg DOUBLE PRECISION,
    vitamin_e_mg DOUBLE PRECISION,
    vitamin_k_mcg DOUBLE PRECISION,
    thiamine_mg DOUBLE PRECISION,
    riboflavin_mg DOUBLE PRECISION,
    niacin_mg DOUBLE PRECISION,
    vitamin_b6_mg DOUBLE PRECISION,
    folate_mcg DOUBLE PRECISION,
    vitamin_b12_mcg DOUBLE PRECISION,
    biotin_mcg DOUBLE PRECISION,
    pantothenic_acid_mg DOUBLE PRECISION,

    -- Minerals (per serving)
    calcium_mg DOUBLE PRECISION,
    iron_mg DOUBLE PRECISION,
    magnesium_mg DOUBLE PRECISION,
    phosphorus_mg DOUBLE PRECISION,
    potassium_mg DOUBLE PRECISION,
    zinc_mg DOUBLE PRECISION,
    copper_mg DOUBLE PRECISION,
    manganese_mg DOUBLE PRECISION,
    selenium_mcg DOUBLE PRECISION,

    -- Other
    caffeine_mg DOUBLE PRECISION,
    alcohol_g DOUBLE PRECISION,
    water_g DOUBLE PRECISION,
    ash_g DOUBLE PRECISION,

    -- Classifications
    nutri_score CHAR(1),               -- A, B, C, D, E
    nutri_score_value DOUBLE PRECISION, -- raw 0-100 score
    nova_group INTEGER CHECK (nova_group BETWEEN 1 AND 4),  -- 1-4 food processing level
    eco_score CHAR(1),                 -- A, B, C, D, E (Open Food Facts)

    -- Provenance
    source TEXT NOT NULL,              -- 'usda_fdc', 'open_food_facts', 'user_submitted', 'manufacturer'
    source_id TEXT,                    -- USDA fdc_id or OFF code
    confidence DOUBLE PRECISION NOT NULL DEFAULT 1.0,
    last_updated TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_nutrition_nutri_score ON product_nutrition(nutri_score) WHERE nutri_score IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_nutrition_nova ON product_nutrition(nova_group) WHERE nova_group IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_nutrition_calories ON product_nutrition(calories) WHERE calories IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_nutrition_source ON product_nutrition(source);

-- Ingredients and dietary labels
CREATE TABLE IF NOT EXISTS product_ingredients (
    canonical_product_id BIGINT PRIMARY KEY REFERENCES canonical_products(id) ON DELETE CASCADE,

    -- Raw text
    ingredients_text TEXT,              -- full ingredients string
    ingredients_list TEXT[] NOT NULL DEFAULT '{}',  -- parsed individual ingredients
    ingredients_count INTEGER,

    -- Allergens (FDA Major 9 + EU 14)
    allergens TEXT[] NOT NULL DEFAULT '{}',        -- ['milk', 'wheat', 'soy', 'peanut', 'tree_nut', 'egg', 'fish', 'shellfish', 'sesame']
    traces TEXT[] NOT NULL DEFAULT '{}',           -- "may contain traces of..."

    -- Dietary labels (computed from ingredients)
    vegan BOOLEAN,
    vegetarian BOOLEAN,
    gluten_free BOOLEAN,
    dairy_free BOOLEAN,
    kosher BOOLEAN,
    halal BOOLEAN,
    organic BOOLEAN,
    non_gmo BOOLEAN,

    -- Certifications
    labels TEXT[] NOT NULL DEFAULT '{}',           -- 'usda_organic', 'kosher_ou', 'halal_ifanca', 'non_gmo_project', 'fair_trade', etc.

    -- Additives (E-numbers / FDA)
    additives TEXT[] NOT NULL DEFAULT '{}',        -- ['e330', 'e322', 'e621']
    preservatives TEXT[] NOT NULL DEFAULT '{}',
    colors TEXT[] NOT NULL DEFAULT '{}',
    flavors TEXT[] NOT NULL DEFAULT '{}',
    artificial_sweeteners TEXT[] NOT NULL DEFAULT '{}',

    -- Palm oil
    palm_oil BOOLEAN,                              -- contains palm oil
    palm_oil_sustainable BOOLEAN,                  -- RSPO certified

    -- Provenance
    source TEXT NOT NULL,
    source_id TEXT,
    confidence DOUBLE PRECISION NOT NULL DEFAULT 1.0,
    last_updated TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_ingredients_allergens ON product_ingredients USING gin(allergens);
CREATE INDEX IF NOT EXISTS idx_ingredients_labels ON product_ingredients USING gin(labels);
CREATE INDEX IF NOT EXISTS idx_ingredients_additives ON product_ingredients USING gin(additives);
CREATE INDEX IF NOT EXISTS idx_ingredients_vegan ON product_ingredients(vegan) WHERE vegan = TRUE;
CREATE INDEX IF NOT EXISTS idx_ingredients_vegetarian ON product_ingredients(vegetarian) WHERE vegetarian = TRUE;
CREATE INDEX IF NOT EXISTS idx_ingredients_gluten_free ON product_ingredients(gluten_free) WHERE gluten_free = TRUE;
CREATE INDEX IF NOT EXISTS idx_ingredients_dairy_free ON product_ingredients(dairy_free) WHERE dairy_free = TRUE;
CREATE INDEX IF NOT EXISTS idx_ingredients_kosher ON product_ingredients(kosher) WHERE kosher = TRUE;
CREATE INDEX IF NOT EXISTS idx_ingredients_halal ON product_ingredients(halal) WHERE halal = TRUE;
CREATE INDEX IF NOT EXISTS idx_ingredients_organic ON product_ingredients(organic) WHERE organic = TRUE;

-- Full-text search on ingredients
CREATE INDEX IF NOT EXISTS idx_ingredients_text_trgm ON product_ingredients USING gin(ingredients_text gin_trgm_ops);

-- Junction table for user allergens (for alert filtering)
CREATE TABLE IF NOT EXISTS user_allergens (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    allergen TEXT NOT NULL,
    severity TEXT NOT NULL DEFAULT 'avoid',  -- 'avoid', 'severe', 'anaphylactic'
    added_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, allergen)
);

CREATE INDEX IF NOT EXISTS idx_user_allergens_user ON user_allergens(user_id);
