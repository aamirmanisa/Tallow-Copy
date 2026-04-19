use axum::{Router, routing::post, Json, extract::{State, Extension}};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx_core::query::query;
use crate::auth::AuthUser;
use crate::state::AppState;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PushSubscription {
    pub endpoint: String,
    #[serde(default)]
    pub keys: serde_json::Value,
}

#[derive(Serialize)]
struct PushResponse {
    status: String,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/push/subscribe", post(subscribe))
        .route("/push/unsubscribe", post(unsubscribe))
}

async fn subscribe(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Json(body): Json<PushSubscription>,
) -> Result<Json<PushResponse>, StatusCode> {
    let sub_json = serde_json::to_value(&body)
        .map_err(|e| { tracing::error!("serialize push sub: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    query(
        "INSERT INTO user_settings (user_id, push_subscription, updated_at)
         VALUES ($1, $2, now())
         ON CONFLICT (user_id)
         DO UPDATE SET push_subscription = $2, updated_at = now()"
    )
        .bind(user.id)
        .bind(sub_json)
        .execute(&state.pg)
        .await
        .map_err(|e| { tracing::error!("save push sub: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    Ok(Json(PushResponse { status: "subscribed".into() }))
}

async fn unsubscribe(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
) -> Result<Json<PushResponse>, StatusCode> {
    query(
        "INSERT INTO user_settings (user_id, push_subscription, updated_at)
         VALUES ($1, NULL, now())
         ON CONFLICT (user_id)
         DO UPDATE SET push_subscription = NULL, updated_at = now()"
    )
        .bind(user.id)
        .execute(&state.pg)
        .await
        .map_err(|e| { tracing::error!("remove push sub: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    Ok(Json(PushResponse { status: "unsubscribed".into() }))
}
