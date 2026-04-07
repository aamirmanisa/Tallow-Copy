use std::sync::Arc;

use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};

use crate::error::{ApiError, ApiResult};
use crate::models::{OptimizedBasket, Recipe};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/optimize", post(optimize_basket))
}

#[utoipa::path(post, path = "/api/v1/basket/optimize", tag = "basket",
    request_body = Recipe,
    responses((status = 200, description = "Cheapest basket", body = OptimizedBasket)))]
pub async fn optimize_basket(
    State(state): State<Arc<AppState>>,
    Json(recipe): Json<Recipe>,
) -> ApiResult<Json<OptimizedBasket>> {
    if recipe.ingredients.is_empty() {
        return Err(ApiError::BadRequest("recipe has no ingredients".into()));
    }
    let basket = state
        .basket
        .optimize(&recipe, &recipe.zip)
        .await
        .map_err(ApiError::Internal)?;
    Ok(Json(basket))
}
