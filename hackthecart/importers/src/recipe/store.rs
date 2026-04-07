//! Persist extracted recipes to Postgres with dedupe + ingredient linking.

use anyhow::Result;
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use super::extractor::ExtractedRecipe;
use super::ingredient_matcher::IngredientMatcher;

pub struct RecipeStore<'a> {
    pub pool: &'a PgPool,
    pub matcher: Option<&'a IngredientMatcher>,
}

impl<'a> RecipeStore<'a> {
    pub fn new(pool: &'a PgPool) -> Self {
        Self { pool, matcher: None }
    }

    pub fn with_matcher(mut self, m: &'a IngredientMatcher) -> Self {
        self.matcher = Some(m);
        self
    }

    /// Stable dedupe key: sha256(source_domain | normalized name).
    pub fn recipe_hash(r: &ExtractedRecipe) -> String {
        let key = format!("{}|{}", r.source_domain.to_lowercase(), r.name.trim().to_lowercase());
        let mut h = Sha256::new();
        h.update(key.as_bytes());
        format!("{:x}", h.finalize())
    }

    pub async fn upsert(&self, r: &ExtractedRecipe) -> Result<i64> {
        let hash = Self::recipe_hash(r);

        let row = sqlx::query_scalar::<_, i64>(
            r#"
            INSERT INTO recipes (
                hash, name, description, source_url, source_domain,
                prep_time_minutes, cook_time_minutes, total_time_minutes,
                servings, image_url, cuisine, category, keywords,
                rating_value, rating_count, instructions
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)
            ON CONFLICT (hash) DO UPDATE SET
                description = EXCLUDED.description,
                image_url = EXCLUDED.image_url,
                rating_value = EXCLUDED.rating_value,
                rating_count = EXCLUDED.rating_count
            RETURNING id
            "#,
        )
        .bind(&hash)
        .bind(&r.name)
        .bind(&r.description)
        .bind(&r.source_url)
        .bind(&r.source_domain)
        .bind(r.prep_time_minutes)
        .bind(r.cook_time_minutes)
        .bind(r.total_time_minutes)
        .bind(r.servings)
        .bind(&r.image_url)
        .bind(&r.cuisine)
        .bind(&r.category)
        .bind(&r.keywords)
        .bind(r.rating_value)
        .bind(r.rating_count)
        .bind(&r.instructions)
        .fetch_one(self.pool)
        .await?;

        // Wipe and re-insert ingredients (simpler than diffing).
        sqlx::query("DELETE FROM recipe_ingredients WHERE recipe_id = $1")
            .bind(row)
            .execute(self.pool)
            .await?;

        for ing in &r.ingredients {
            let canonical = self.matcher.and_then(|m| m.match_ingredient(ing));
            let needs_review = canonical.is_none();
            sqlx::query(
                r#"
                INSERT INTO recipe_ingredients (
                    recipe_id, raw_text, quantity, unit, item,
                    canonical_product_id, needs_review
                ) VALUES ($1,$2,$3,$4,$5,$6,$7)
                "#,
            )
            .bind(row)
            .bind(&ing.raw_text)
            .bind(ing.quantity)
            .bind(&ing.unit)
            .bind(&ing.item)
            .bind(&canonical)
            .bind(needs_review)
            .execute(self.pool)
            .await?;
        }

        if let Some(n) = &r.nutrition {
            sqlx::query(
                r#"
                INSERT INTO recipe_nutrition (
                    recipe_id, calories, protein_g, carbs_g, fat_g, fiber_g, sugar_g, sodium_mg
                ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
                ON CONFLICT (recipe_id) DO UPDATE SET
                    calories = EXCLUDED.calories,
                    protein_g = EXCLUDED.protein_g,
                    carbs_g = EXCLUDED.carbs_g,
                    fat_g = EXCLUDED.fat_g,
                    fiber_g = EXCLUDED.fiber_g,
                    sugar_g = EXCLUDED.sugar_g,
                    sodium_mg = EXCLUDED.sodium_mg
                "#,
            )
            .bind(row)
            .bind(n.calories)
            .bind(n.protein_g)
            .bind(n.carbs_g)
            .bind(n.fat_g)
            .bind(n.fiber_g)
            .bind(n.sugar_g)
            .bind(n.sodium_mg)
            .execute(self.pool)
            .await?;
        }

        Ok(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedupe_hash_is_stable() {
        let mut r = ExtractedRecipe::default();
        r.name = "  Pancakes  ".into();
        r.source_domain = "Example.COM".into();
        let mut s = ExtractedRecipe::default();
        s.name = "pancakes".into();
        s.source_domain = "example.com".into();
        assert_eq!(RecipeStore::recipe_hash(&r), RecipeStore::recipe_hash(&s));
    }
}
