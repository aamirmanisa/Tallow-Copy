use axum::{Router, routing::get, Json, extract::{State, Query}};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx_core::query::query;
use sqlx_core::row::Row;

use crate::state::AppState;

#[derive(Deserialize)]
pub struct PriceHistoryQuery {
    pub url: String,
    pub days: Option<i32>,
}

#[derive(Serialize)]
pub struct PricePoint {
    pub date: String,
    pub price: f64,
    pub store: Option<String>,
}

#[derive(Serialize)]
pub struct PriceHistoryResponse {
    pub url: String,
    pub points: Vec<PricePoint>,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/price-history", get(get_price_history))
}

async fn get_price_history(
    State(state): State<AppState>,
    Query(params): Query<PriceHistoryQuery>,
) -> Result<Json<PriceHistoryResponse>, StatusCode> {
    let days = params.days.unwrap_or(90).min(365).max(1);

    let rows = query(
        "SELECT price_cents, currency, store, scraped_at \
         FROM price_history \
         WHERE product_url = $1 \
           AND scraped_at >= now() - ($2 || ' days')::interval \
         ORDER BY scraped_at ASC"
    )
        .bind(&params.url)
        .bind(days.to_string())
        .fetch_all(&state.pg)
        .await
        .map_err(|e| {
            tracing::error!("price_history query: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    let points: Vec<PricePoint> = rows.iter().map(|row| {
        let price_cents: i32 = row.try_get("price_cents").unwrap_or(0);
        let store: Option<String> = row.try_get("store").ok();
        let scraped_at: chrono::DateTime<chrono::Utc> = row.try_get("scraped_at")
            .unwrap_or_else(|_| chrono::Utc::now());

        PricePoint {
            date: scraped_at.format("%Y-%m-%d").to_string(),
            price: price_cents as f64 / 100.0,
            store,
        }
    }).collect();

    Ok(Json(PriceHistoryResponse {
        url: params.url,
        points,
    }))
}

/// Parse a price string like "$628.00", "12.99", "1,299.50" into cents.
/// Returns None if the string cannot be parsed.
pub fn parse_price_to_cents(price_str: &str) -> Option<i32> {
    let cleaned: String = price_str
        .trim()
        .replace('$', "")
        .replace(',', "");

    if cleaned.is_empty() {
        return None;
    }

    // Try parsing as f64
    cleaned.parse::<f64>().ok().map(|v| (v * 100.0).round() as i32)
}

/// Insert a price history record. Called from execute.rs after each scrape result.
pub async fn insert_price_point(
    pool: &crate::state::PgPool,
    product_url: &str,
    product_title: Option<&str>,
    price_cents: i32,
    store: Option<&str>,
) {
    let result = query(
        "INSERT INTO price_history (product_url, product_title, price_cents, store) \
         VALUES ($1, $2, $3, $4)"
    )
        .bind(product_url)
        .bind(product_title)
        .bind(price_cents)
        .bind(store)
        .execute(pool)
        .await;

    if let Err(e) = result {
        tracing::warn!("price_history insert failed: {e}");
    }
}
