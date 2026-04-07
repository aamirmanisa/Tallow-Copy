use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;

use crate::error::{ApiError, ApiResult};
use crate::models::Store;
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/near/{zip}", get(stores_near))
}

#[derive(Debug, Deserialize)]
pub struct NearQuery {
    #[serde(default = "default_radius")]
    pub radius: f64,
}
fn default_radius() -> f64 {
    15.0
}

#[utoipa::path(get, path = "/api/v1/stores/near/{zip}", tag = "stores",
    params(
        ("zip" = String, Path, description = "ZIP code"),
        ("radius" = Option<f64>, Query, description = "Radius in miles"),
    ),
    responses((status = 200, description = "Nearby stores", body = [Store])))]
pub async fn stores_near(
    State(state): State<Arc<AppState>>,
    Path(zip): Path<String>,
    Query(q): Query<NearQuery>,
) -> ApiResult<Json<Vec<Store>>> {
    if q.radius <= 0.0 || q.radius > 500.0 {
        return Err(ApiError::BadRequest("radius must be 0..500".into()));
    }
    let stores = state
        .stores
        .near(&zip, q.radius)
        .await
        .map_err(ApiError::Internal)?;
    Ok(Json(stores))
}
