use std::sync::Arc;

use axum::extract::State;
use axum::routing::get;
use axum::{Extension, Json, Router};

use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::AuthUser;
use crate::models::Alert;
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/", get(list_alerts))
}

#[utoipa::path(get, path = "/api/v1/alerts", tag = "alerts",
    responses((status = 200, description = "User alerts", body = [Alert])))]
pub async fn list_alerts(
    State(state): State<Arc<AppState>>,
    user: Option<Extension<AuthUser>>,
) -> ApiResult<Json<Vec<Alert>>> {
    let user = user.ok_or(ApiError::Unauthorized)?.0 .0.to_string();
    let alerts = state
        .alerts
        .list(&user)
        .await
        .map_err(ApiError::Internal)?;
    Ok(Json(alerts))
}
