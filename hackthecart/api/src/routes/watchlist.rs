use std::sync::Arc;

use axum::extract::State;
use axum::routing::get;
use axum::{Extension, Json, Router};

use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::AuthUser;
use crate::models::Watchlist;
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/", get(list_watchlists))
}

#[utoipa::path(get, path = "/api/v1/watchlists", tag = "watchlists",
    responses((status = 200, description = "User watchlists", body = [Watchlist])))]
pub async fn list_watchlists(
    State(state): State<Arc<AppState>>,
    user: Option<Extension<AuthUser>>,
) -> ApiResult<Json<Vec<Watchlist>>> {
    let user = user.ok_or(ApiError::Unauthorized)?.0 .0.to_string();
    let lists = state
        .watchlists
        .list(&user)
        .await
        .map_err(ApiError::Internal)?;
    Ok(Json(lists))
}
