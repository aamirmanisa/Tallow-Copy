use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::Json;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct EquivalentsResponse {
    pub equivalence_group_id: String,
    pub name: String,
    pub category_path: Vec<String>,
    pub canonical_products: Vec<CanonicalEntry>,
    pub stores: Vec<StoreEntry>,
    pub price_history_30d: Vec<PricePoint>,
}

#[derive(Debug, Serialize)]
pub struct CanonicalEntry {
    pub canonical_product_id: String,
    pub brand: String,
    pub name: String,
    pub upc: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct StoreEntry {
    pub store_id: String,
    pub store_name: String,
    pub price_cents: i64,
    pub on_sale: bool,
    pub last_seen_unix: i64,
}

#[derive(Debug, Serialize)]
pub struct PricePoint {
    pub day: String,
    pub min_cents: i64,
    pub max_cents: i64,
    pub avg_cents: i64,
}

pub async fn equivalents(
    State(state): State<std::sync::Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<EquivalentsResponse>, ApiError> {
    // 1. Fetch the equivalence group itself
    let row: Option<(String, Vec<String>, Vec<String>)> = sqlx::query_as(
        "SELECT name, category_path, canonical_ids
         FROM equivalence_group WHERE id = $1"
    ).bind(&id).fetch_optional(
        state.pool.as_ref().ok_or_else(|| ApiError::Internal(anyhow::anyhow!("database unavailable")))?
    ).await
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("db: {}", e)))?;

    let (name, category_path, canonical_ids) =
        row.ok_or(ApiError::NotFound(format!("equivalence group '{}' not found", id)))?;

    // 2. Fetch canonical products whose id is in the group's canonical_ids array
    let canonical: Vec<CanonicalEntry> = if canonical_ids.is_empty() {
        vec![]
    } else {
        sqlx::query_as::<_, (String, Option<String>, String, Option<String>)>(
            "SELECT id::text, brand, name, upc FROM canonical_products
             WHERE id::text = ANY($1)"
        ).bind(&canonical_ids).fetch_all(state.pool.as_ref().ok_or_else(|| ApiError::Internal(anyhow::anyhow!("db unavailable")))?).await.unwrap_or_default()
            .into_iter().map(|(canonical_product_id, brand, name, upc)| CanonicalEntry {
                canonical_product_id,
                brand: brand.unwrap_or_default(),
                name,
                upc,
            }).collect()
    };

    // 3. Fetch latest prices from price_observation joined with stores
    let stores: Vec<StoreEntry> = if canonical_ids.is_empty() {
        vec![]
    } else {
        sqlx::query_as::<_, (String, Option<String>, i32, bool, i64)>(
            "SELECT p.store_id, s.name, p.price_cents, p.on_sale,
                    EXTRACT(EPOCH FROM p.observed_at)::bigint
             FROM price_observation p
             LEFT JOIN stores s ON s.id::text = p.store_id
             WHERE p.canonical_id = ANY($1)
               AND p.observed_at = (
                   SELECT MAX(p2.observed_at) FROM price_observation p2
                   WHERE p2.canonical_id = p.canonical_id
                     AND p2.store_id = p.store_id
               )
             ORDER BY p.store_id"
        ).bind(&canonical_ids).fetch_all(state.pool.as_ref().ok_or_else(|| ApiError::Internal(anyhow::anyhow!("db unavailable")))?).await.unwrap_or_default()
            .into_iter().map(|(store_id, store_name, price_cents, on_sale, last_seen_unix)| StoreEntry {
                store_id,
                store_name: store_name.unwrap_or_default(),
                price_cents: price_cents as i64,
                on_sale,
                last_seen_unix,
            }).collect()
    };

    // 4. Fetch 30-day price history from the materialized view
    let history: Vec<PricePoint> = if canonical_ids.is_empty() {
        vec![]
    } else {
        sqlx::query_as::<_, (chrono::NaiveDate, i32, i32, i32)>(
            "SELECT day::date, min_price_cents, max_price_cents, avg_price_cents
             FROM price_history_daily
             WHERE canonical_id = ANY($1)
               AND day >= CURRENT_DATE - INTERVAL '30 days'
             ORDER BY day"
        ).bind(&canonical_ids).fetch_all(state.pool.as_ref().ok_or_else(|| ApiError::Internal(anyhow::anyhow!("db unavailable")))?).await.unwrap_or_default()
            .into_iter().map(|(day, min_cents, max_cents, avg_cents)| PricePoint {
                day: day.to_string(),
                min_cents: min_cents as i64,
                max_cents: max_cents as i64,
                avg_cents: avg_cents as i64,
            }).collect()
    };

    Ok(Json(EquivalentsResponse {
        equivalence_group_id: id,
        name,
        category_path,
        canonical_products: canonical,
        stores,
        price_history_30d: history,
    }))
}
