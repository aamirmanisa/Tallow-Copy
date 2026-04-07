use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;

use crate::error::{ApiError, ApiResult};
use crate::models::{Product, ProductSearchResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/search", get(search_products))
        .route("/{id}", get(get_product))
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: String,
    pub zip: Option<String>,
    #[serde(default = "default_limit")]
    pub limit: usize,

    // Dietary filters
    pub vegan: Option<bool>,
    pub vegetarian: Option<bool>,
    pub gluten_free: Option<bool>,
    pub dairy_free: Option<bool>,
    pub kosher: Option<bool>,
    pub halal: Option<bool>,
    pub organic: Option<bool>,

    /// Comma-separated allergen list to exclude, e.g. "milk,wheat,peanut".
    pub exclude_allergens: Option<String>,

    // Nutrition filters
    pub max_calories: Option<i32>,
    pub min_protein_g: Option<f64>,
    pub max_sugar_g: Option<f64>,
    pub max_sodium_mg: Option<f64>,
    pub nutri_score: Option<String>,
    pub max_nova: Option<i32>,
}

impl SearchQuery {
    fn has_dietary_or_nutrition_filters(&self) -> bool {
        self.vegan.is_some()
            || self.vegetarian.is_some()
            || self.gluten_free.is_some()
            || self.dairy_free.is_some()
            || self.kosher.is_some()
            || self.halal.is_some()
            || self.organic.is_some()
            || self.exclude_allergens.is_some()
            || self.max_calories.is_some()
            || self.min_protein_g.is_some()
            || self.max_sugar_g.is_some()
            || self.max_sodium_mg.is_some()
            || self.nutri_score.is_some()
            || self.max_nova.is_some()
    }
}

fn default_limit() -> usize {
    20
}

#[utoipa::path(get, path = "/api/v1/products/{id}", tag = "products",
    params(("id" = String, Path, description = "Product id")),
    responses(
        (status = 200, description = "Product found", body = Product),
        (status = 404, description = "Not found"),
    ))]
pub async fn get_product(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<Product>> {
    let product = state
        .products
        .get(&id)
        .await
        .map_err(ApiError::Internal)?
        .ok_or_else(|| ApiError::NotFound(format!("product {id}")))?;
    Ok(Json(product))
}

#[utoipa::path(get, path = "/api/v1/products/search", tag = "products",
    params(
        ("q" = String, Query, description = "Search query"),
        ("zip" = Option<String>, Query, description = "ZIP for locality"),
        ("limit" = Option<usize>, Query, description = "Max results"),
    ),
    responses((status = 200, description = "Results", body = [ProductSearchResult])))]
pub async fn search_products(
    State(state): State<Arc<AppState>>,
    Query(q): Query<SearchQuery>,
) -> ApiResult<Json<Vec<ProductSearchResult>>> {
    if q.q.trim().is_empty() {
        return Err(ApiError::BadRequest("q must not be empty".into()));
    }
    let limit = q.limit.min(100);

    // Fast path: no dietary/nutrition filters — delegate to the product
    // service (which may use Typesense, cache, etc.).
    if !q.has_dietary_or_nutrition_filters() {
        let results = state
            .products
            .search(&q.q, q.zip.as_deref(), limit)
            .await
            .map_err(ApiError::Internal)?;
        return Ok(Json(results));
    }

    // Filtered path: build dynamic SQL against canonical_products joined
    // with product_ingredients and product_nutrition.
    let pool = state.pool.as_ref().ok_or_else(|| {
        ApiError::Internal(anyhow::anyhow!(
            "database not connected: dietary/nutrition filters require DB"
        ))
    })?;

    let like_pattern = format!("%{}%", q.q.trim());

    let mut builder = sqlx::QueryBuilder::<sqlx::Postgres>::new(
        "SELECT DISTINCT p.id::text AS id, p.name, 1.0::float4 AS score \
         FROM canonical_products p \
         LEFT JOIN product_ingredients pi ON pi.canonical_product_id = p.id \
         LEFT JOIN product_nutrition pn ON pn.canonical_product_id = p.id \
         WHERE (p.name ILIKE ",
    );
    builder.push_bind(like_pattern.clone());
    builder.push(" OR p.brand ILIKE ");
    builder.push_bind(like_pattern);
    builder.push(")");

    if q.vegan == Some(true) {
        builder.push(" AND pi.vegan = TRUE");
    }
    if q.vegetarian == Some(true) {
        builder.push(" AND pi.vegetarian = TRUE");
    }
    if q.gluten_free == Some(true) {
        builder.push(" AND pi.gluten_free = TRUE");
    }
    if q.dairy_free == Some(true) {
        builder.push(" AND pi.dairy_free = TRUE");
    }
    if q.kosher == Some(true) {
        builder.push(" AND pi.kosher = TRUE");
    }
    if q.halal == Some(true) {
        builder.push(" AND pi.halal = TRUE");
    }
    if q.organic == Some(true) {
        builder.push(" AND pi.organic = TRUE");
    }

    if let Some(allergens) = &q.exclude_allergens {
        let allergen_list: Vec<String> = allergens
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if !allergen_list.is_empty() {
            builder.push(" AND (pi.allergens IS NULL OR NOT (pi.allergens && ");
            builder.push_bind(allergen_list);
            builder.push("))");
        }
    }

    if let Some(max_cal) = q.max_calories {
        builder.push(" AND pn.calories <= ");
        builder.push_bind(max_cal);
    }
    if let Some(min_p) = q.min_protein_g {
        builder.push(" AND pn.protein_g >= ");
        builder.push_bind(min_p);
    }
    if let Some(max_s) = q.max_sugar_g {
        builder.push(" AND pn.sugar_g <= ");
        builder.push_bind(max_s);
    }
    if let Some(max_na) = q.max_sodium_mg {
        builder.push(" AND pn.sodium_mg <= ");
        builder.push_bind(max_na);
    }
    if let Some(score) = &q.nutri_score {
        builder.push(" AND pn.nutri_score <= ");
        builder.push_bind(score.clone());
    }
    if let Some(max_nova) = q.max_nova {
        builder.push(" AND pn.nova_group <= ");
        builder.push_bind(max_nova);
    }

    builder.push(" ORDER BY p.name LIMIT ");
    builder.push_bind(limit as i64);

    let rows: Vec<(String, String, f32)> = builder
        .build_query_as()
        .fetch_all(pool)
        .await
        .map_err(|e| ApiError::Internal(e.into()))?;

    let results: Vec<ProductSearchResult> = rows
        .into_iter()
        .map(|(id, name, score)| ProductSearchResult { id, name, score })
        .collect();

    Ok(Json(results))
}
