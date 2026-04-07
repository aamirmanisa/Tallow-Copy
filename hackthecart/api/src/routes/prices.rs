use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;

use crate::error::{ApiError, ApiResult};
use crate::models::{Price, PriceHistoryPoint};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/{id}/prices", get(current_prices))
        .route("/{id}/history", get(price_history))
}

#[derive(Debug, Deserialize)]
pub struct PricesQuery {
    pub zip: String,
}

#[derive(Debug, Deserialize)]
pub struct HistoryQuery {
    #[serde(default = "default_days")]
    pub days: u32,
}
fn default_days() -> u32 {
    90
}

#[utoipa::path(get, path = "/api/v1/products/{id}/prices", tag = "prices",
    params(
        ("id" = String, Path, description = "Product id"),
        ("zip" = String, Query, description = "ZIP code for locality"),
    ),
    responses((status = 200, description = "Current prices at nearby stores", body = [Price])))]
pub async fn current_prices(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(q): Query<PricesQuery>,
) -> ApiResult<Json<Vec<Price>>> {
    let prices = state
        .prices
        .current_prices(&id, &q.zip)
        .await
        .map_err(ApiError::Internal)?;
    Ok(Json(prices))
}

#[utoipa::path(get, path = "/api/v1/products/{id}/history", tag = "prices",
    params(
        ("id" = String, Path, description = "Product id"),
        ("days" = Option<u32>, Query, description = "Days of history (default 90)"),
    ),
    responses((status = 200, description = "Price history", body = [PriceHistoryPoint])))]
pub async fn price_history(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(q): Query<HistoryQuery>,
) -> ApiResult<Json<Vec<PriceHistoryPoint>>> {
    if q.days == 0 || q.days > 3650 {
        return Err(ApiError::BadRequest("days must be 1..=3650".into()));
    }
    let hist = state
        .prices
        .history(&id, q.days)
        .await
        .map_err(ApiError::Internal)?;
    Ok(Json(hist))
}
