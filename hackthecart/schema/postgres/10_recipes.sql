CREATE TABLE IF NOT EXISTS recipes (
    id BIGSERIAL PRIMARY KEY,
    hash TEXT UNIQUE NOT NULL,
    name TEXT NOT NULL,
    description TEXT,
    source_url TEXT NOT NULL,
    source_domain TEXT NOT NULL,
    prep_time_minutes INTEGER,
    cook_time_minutes INTEGER,
    total_time_minutes INTEGER,
    servings INTEGER,
    image_url TEXT,
    cuisine TEXT,
    category TEXT,
    keywords TEXT[],
    rating_value DOUBLE PRECISION,
    rating_count BIGINT,
    instructions TEXT[],
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_recipes_domain ON recipes(source_domain);
CREATE INDEX idx_recipes_name_trgm ON recipes USING gin(name gin_trgm_ops);
CREATE INDEX idx_recipes_hash ON recipes(hash);

CREATE TABLE IF NOT EXISTS recipe_ingredients (
    id BIGSERIAL PRIMARY KEY,
    recipe_id BIGINT NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
    raw_text TEXT NOT NULL,
    quantity DOUBLE PRECISION,
    unit TEXT,
    item TEXT NOT NULL,
    canonical_product_id BIGINT REFERENCES canonical_products(id),
    needs_review BOOLEAN NOT NULL DEFAULT TRUE,
    position INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX idx_recipe_ingredients_recipe ON recipe_ingredients(recipe_id);
CREATE INDEX idx_recipe_ingredients_canonical ON recipe_ingredients(canonical_product_id) WHERE canonical_product_id IS NOT NULL;
CREATE INDEX idx_recipe_ingredients_review ON recipe_ingredients(needs_review) WHERE needs_review = TRUE;

CREATE TABLE IF NOT EXISTS recipe_nutrition (
    recipe_id BIGINT PRIMARY KEY REFERENCES recipes(id) ON DELETE CASCADE,
    calories DOUBLE PRECISION,
    protein_g DOUBLE PRECISION,
    carbs_g DOUBLE PRECISION,
    fat_g DOUBLE PRECISION,
    fiber_g DOUBLE PRECISION,
    sugar_g DOUBLE PRECISION,
    sodium_mg DOUBLE PRECISION
);
