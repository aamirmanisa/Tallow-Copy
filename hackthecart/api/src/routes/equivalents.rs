use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::Json;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct EquivalentsResponse {
    pub equivalence_group_id: String,
    pub name: String,
    pub category_path: String,
    pub canonical_products: Vec<CanonicalEntry>,
    pub stores: Vec<StoreEntry>,
    pub nutrition: serde_json::Value,
    pub allergens: Vec<String>,
    pub certifications: Vec<String>,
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
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<EquivalentsResponse>, ApiError> {
    let row: Option<(String, String, serde_json::Value, Vec<String>, Vec<String>)> = sqlx::query_as(
        "SELECT name, category_path, COALESCE(nutrition, '{}'::jsonb), COALESCE(allergens, ARRAY[]::text[]),
         COALESCE(certifications, ARRAY[]::text[])
         FROM equivalence_group WHERE equivalence_group_id = $1"
    ).bind(&id).fetch_optional(&state.pg).await
        .map_err(|e| ApiError::Internal(format!("db: {}", e)))?;

    let (name, category_path, nutrition, allergens, certifications) =
        row.ok_or(ApiError::NotFound)?;

    let canonical: Vec<CanonicalEntry> = sqlx::query_as::<_, (String, String, String, Option<String>)>(
        "SELECT canonical_product_id::text, brand, name, upc FROM canonical_product
         WHERE equivalence_group_id = $1"
    ).bind(&id).fetch_all(&state.pg).await.unwrap_or_default()
        .into_iter().map(|(canonical_product_id, brand, name, upc)| CanonicalEntry { canonical_product_id, brand, name, upc }).collect();

    let stores: Vec<StoreEntry> = sqlx::query_as::<_, (String, String, i64, bool, i64)>(
        "SELECT s.store_id::text, s.name, p.price_cents, p.on_sale, EXTRACT(EPOCH FROM p.observed_at)::bigint
         FROM store_product sp
         JOIN store s ON s.store_id = sp.store_id
         JOIN LATERAL (
           SELECT price_cents, on_sale, observed_at FROM price_observation
           WHERE store_product_id = sp.store_product_id ORDER BY observed_at DESC LIMIT 1
         ) p ON true
         WHERE sp.equivalence_group_id = $1"
    ).bind(&id).fetch_all(&state.pg).await.unwrap_or_default()
        .into_iter().map(|(store_id, store_name, price_cents, on_sale, last_seen_unix)| StoreEntry { store_id, store_name, price_cents, on_sale, last_seen_unix }).collect();

    let history: Vec<PricePoint> = sqlx::query_as::<_, (chrono::NaiveDate, i64, i64, i64)>(
        "SELECT day, min_cents, max_cents, avg_cents FROM price_history_daily
         WHERE equivalence_group_id = $1 AND day >= CURRENT_DATE - INTERVAL '30 days'
         ORDER BY day"
    ).bind(&id).fetch_all(&state.pg).await.unwrap_or_default()
        .into_iter().map(|(day, min_cents, max_cents, avg_cents)| PricePoint { day: day.to_string(), min_cents, max_cents, avg_cents }).collect();

    Ok(Json(EquivalentsResponse {
        equivalence_group_id: id,
        name,
        category_path,
        canonical_products: canonical,
        stores,
        nutrition,
        allergens,
        certifications,
        price_history_30d: history,
    }))
}
