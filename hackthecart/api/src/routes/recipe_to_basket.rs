//! POST /api/v1/recipe-to-basket
//!
//! Accepts a recipe URL, delegates parsing to the Tallow `RecipeParser`
//! dispatch layer (stubbed here until the FFI bridge lands), resolves each
//! ingredient to a canonical equivalence group via the `ingredient_synonym`
//! table, then calls the cross-store basket optimizer to compute the cheapest
//! basket and returns per-store baskets plus the overall cheapest total.
//!
//! NOTE: The plan spec (docs/superpowers/plans/2026-04-06-hackthecart-search-engine.md
//! lines 3978-4128) references `state.tallow_dispatch`, `state.pg`, and
//! `state.basket_optimizer` which do not yet exist on `AppState`. This route
//! is written against the actual `AppState` surface (`state.pool`,
//! `state.basket`) and keeps the public request/response schema identical so
//! the contract is stable when the real dispatch bridge is wired in.

use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::models::{Ingredient, Recipe};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct R2bRequest {
    pub url: String,
    /// Optional ZIP for basket optimization; defaults to "00000" so the
    /// optimizer stub accepts the call in dev mode.
    #[serde(default)]
    pub zip: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct R2bResponse {
    pub recipe_url: String,
    pub recipe_title: String,
    pub ingredients: Vec<ResolvedIngredient>,
    pub baskets: Vec<Basket>,
    pub cheapest_total_cents: i64,
}

#[derive(Debug, Serialize)]
pub struct ResolvedIngredient {
    pub raw_text: String,
    pub equivalence_group_id: Option<String>,
    pub canonical_name: Option<String>,
    pub qty: f64,
    pub unit: String,
}

#[derive(Debug, Serialize)]
pub struct Basket {
    pub store_id: String,
    pub store_name: String,
    pub total_cents: i64,
    pub line_items: Vec<LineItem>,
}

#[derive(Debug, Serialize)]
pub struct LineItem {
    pub equivalence_group_id: String,
    pub name: String,
    pub price_cents: i64,
    pub qty: f64,
}

/// Intermediate shape produced by the Tallow `RecipeParser` dispatch.
/// Kept local until the FFI bridge publishes a shared type.
struct ParsedRecipe {
    title: String,
    ingredients: Vec<ParsedIngredient>,
}

struct ParsedIngredient {
    text: String,
    qty: f64,
    unit: String,
}

/// Placeholder for the Tallow dispatch call. Returns an empty-ingredients
/// recipe titled after the URL host so the route shape can be exercised
/// end-to-end in tests and dev mode. Swap for the real dispatch bridge once
/// `state.tallow_dispatch.parse_recipe` is wired.
async fn tallow_parse_recipe(url: &str) -> Result<ParsedRecipe, String> {
    let title = url
        .split("://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or("recipe")
        .to_string();
    Ok(ParsedRecipe {
        title,
        ingredients: Vec::new(),
    })
}

pub async fn recipe_to_basket(
    State(state): State<Arc<AppState>>,
    Json(req): Json<R2bRequest>,
) -> Result<Json<R2bResponse>, ApiError> {
    if !req.url.starts_with("http://") && !req.url.starts_with("https://") {
        return Err(ApiError::BadRequest("url must be http(s)".into()));
    }

    let parsed = tallow_parse_recipe(&req.url)
        .await
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("recipe parse: {}", e)))?;

    // Resolve each raw ingredient to a canonical equivalence group via the
    // `ingredient_synonym` table. Fall back to unresolved when the DB pool
    // is unavailable (dev mode) or the synonym is unknown.
    let mut resolved: Vec<ResolvedIngredient> = Vec::with_capacity(parsed.ingredients.len());
    for ing in &parsed.ingredients {
        let row: Option<(String, String)> = if let Some(pool) = state.pool.as_ref() {
            sqlx::query_as(
                "SELECT equivalence_group_id::text, canonical_name \
                 FROM ingredient_synonym \
                 WHERE lower(synonym) = lower($1) LIMIT 1",
            )
            .bind(&ing.text)
            .fetch_optional(pool)
            .await
            .map_err(|e| ApiError::Internal(anyhow::anyhow!("db: {}", e)))?
        } else {
            None
        };
        resolved.push(ResolvedIngredient {
            raw_text: ing.text.clone(),
            equivalence_group_id: row.as_ref().map(|r| r.0.clone()),
            canonical_name: row.as_ref().map(|r| r.1.clone()),
            qty: ing.qty,
            unit: ing.unit.clone(),
        });
    }

    // Call the existing cross-store basket optimizer by constructing a Recipe
    // from the resolved ingredients. This goes through the `BasketOptimizer`
    // trait on `AppState` which is backed by `src/browser/basket_optimizer.rs`
    // in production wiring.
    let zip = req.zip.clone().unwrap_or_else(|| "00000".to_string());
    let recipe = Recipe {
        name: parsed.title.clone(),
        ingredients: resolved
            .iter()
            .map(|r| Ingredient {
                name: r.canonical_name.clone().unwrap_or_else(|| r.raw_text.clone()),
                quantity: r.qty,
                unit: r.unit.clone(),
            })
            .collect(),
        zip,
    };

    let out_baskets: Vec<Basket>;
    let cheapest_total_cents: i64;
    if recipe.ingredients.is_empty() {
        out_baskets = Vec::new();
        cheapest_total_cents = 0;
    } else {
        let optimized = state
            .basket
            .optimize(&recipe, &recipe.zip)
            .await
            .map_err(ApiError::Internal)?;
        cheapest_total_cents = optimized.total_cents;
        out_baskets = vec![Basket {
            store_id: optimized.store_id.clone(),
            store_name: optimized.store_id,
            total_cents: optimized.total_cents,
            line_items: optimized
                .items
                .into_iter()
                .map(|it| LineItem {
                    equivalence_group_id: it.product_id,
                    name: it.name,
                    price_cents: it.price_cents,
                    qty: it.quantity,
                })
                .collect(),
        }];
    }

    Ok(Json(R2bResponse {
        recipe_url: req.url,
        recipe_title: parsed.title,
        ingredients: resolved,
        baskets: out_baskets,
        cheapest_total_cents,
    }))
}
