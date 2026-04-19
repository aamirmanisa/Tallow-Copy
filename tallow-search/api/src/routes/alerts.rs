use axum::{Router, routing::{get, delete}, Json, extract::{State, Path, Extension}};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx_core::query::query;
use sqlx_core::row::Row;

use crate::auth::AuthUser;
use crate::state::AppState;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AlertConfig {
    pub name: String,
    #[serde(default)]
    pub condition: String,
    #[serde(default)]
    pub threshold: Option<f64>,
    #[serde(default)]
    pub enabled: bool,
}

#[derive(Serialize)]
struct AlertWithIndex {
    index: usize,
    #[serde(flatten)]
    config: AlertConfig,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/alerts", get(list_alerts).post(create_alert))
        .route("/alerts/{index}", delete(delete_alert))
}

async fn list_alerts(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
) -> Result<Json<Vec<AlertWithIndex>>, StatusCode> {
    let configs = load_alert_configs(&state.pg, user.id).await?;
    let result: Vec<AlertWithIndex> = configs
        .into_iter()
        .enumerate()
        .map(|(i, config)| AlertWithIndex { index: i, config })
        .collect();
    Ok(Json(result))
}

async fn create_alert(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Json(body): Json<AlertConfig>,
) -> Result<(StatusCode, Json<AlertWithIndex>), StatusCode> {
    let mut configs = load_alert_configs(&state.pg, user.id).await?;
    configs.push(body.clone());
    save_alert_configs(&state.pg, user.id, &configs).await?;

    let index = configs.len() - 1;
    Ok((StatusCode::CREATED, Json(AlertWithIndex { index, config: body })))
}

async fn delete_alert(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(index): Path<usize>,
) -> Result<StatusCode, StatusCode> {
    let mut configs = load_alert_configs(&state.pg, user.id).await?;

    if index >= configs.len() {
        return Err(StatusCode::NOT_FOUND);
    }

    configs.remove(index);
    save_alert_configs(&state.pg, user.id, &configs).await?;

    Ok(StatusCode::NO_CONTENT)
}

async fn load_alert_configs(
    pg: &crate::state::PgPool,
    user_id: uuid::Uuid,
) -> Result<Vec<AlertConfig>, StatusCode> {
    let row = query("SELECT alert_configs FROM user_settings WHERE user_id = $1")
        .bind(user_id)
        .fetch_optional(pg)
        .await
        .map_err(|e| { tracing::error!("load alerts: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    match row {
        Some(r) => {
            let val: serde_json::Value = r.try_get("alert_configs").unwrap_or(serde_json::json!([]));
            serde_json::from_value(val)
                .map_err(|e| { tracing::error!("parse alerts: {e}"); StatusCode::INTERNAL_SERVER_ERROR })
        }
        None => Ok(vec![]),
    }
}

async fn save_alert_configs(
    pg: &crate::state::PgPool,
    user_id: uuid::Uuid,
    configs: &[AlertConfig],
) -> Result<(), StatusCode> {
    let json = serde_json::to_value(configs)
        .map_err(|e| { tracing::error!("serialize alerts: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    query(
        "INSERT INTO user_settings (user_id, alert_configs, updated_at)
         VALUES ($1, $2, now())
         ON CONFLICT (user_id)
         DO UPDATE SET alert_configs = $2, updated_at = now()"
    )
        .bind(user_id)
        .bind(json)
        .execute(pg)
        .await
        .map_err(|e| { tracing::error!("save alerts: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    Ok(())
}
