//! User allergen management endpoints.
//!
//! Allows authenticated users to list, add, and remove allergens that
//! should be filtered out of search results and suppressed from
//! watchlist price alerts.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::routing::{delete, get};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::AuthUser;
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/account/allergens", get(list_allergens).post(add_allergen))
        .route("/account/allergens/{allergen}", delete(remove_allergen))
}

#[derive(Debug, Serialize)]
pub struct AllergenEntry {
    pub allergen: String,
    pub severity: String,
    pub added_at: String,
}

#[derive(Debug, Deserialize)]
pub struct AddAllergenRequest {
    pub allergen: String,
    /// One of: "avoid" (default), "severe", "anaphylactic".
    pub severity: Option<String>,
}

fn pool<'a>(state: &'a AppState) -> Result<&'a sqlx::PgPool, ApiError> {
    state
        .pool
        .as_ref()
        .ok_or_else(|| ApiError::Internal(anyhow::anyhow!("database not connected")))
}

pub async fn list_allergens(
    auth_user: AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<AllergenEntry>>> {
    let pool = pool(&state)?;
    let rows: Vec<(String, String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT allergen, severity, added_at \
         FROM user_allergens \
         WHERE user_id = $1 \
         ORDER BY added_at DESC",
    )
    .bind(auth_user.0)
    .fetch_all(pool)
    .await
    .map_err(|e| ApiError::Internal(e.into()))?;

    Ok(Json(
        rows.into_iter()
            .map(|(allergen, severity, added_at)| AllergenEntry {
                allergen,
                severity,
                added_at: added_at.to_rfc3339(),
            })
            .collect(),
    ))
}

pub async fn add_allergen(
    auth_user: AuthUser,
    State(state): State<Arc<AppState>>,
    Json(req): Json<AddAllergenRequest>,
) -> ApiResult<Json<AllergenEntry>> {
    let allergen = req.allergen.trim().to_string();
    if allergen.is_empty() {
        return Err(ApiError::BadRequest("allergen must not be empty".into()));
    }
    let severity = req
        .severity
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "avoid".to_string());
    if !matches!(severity.as_str(), "avoid" | "severe" | "anaphylactic") {
        return Err(ApiError::BadRequest(format!(
            "invalid severity: {severity}"
        )));
    }

    let pool = pool(&state)?;
    sqlx::query(
        "INSERT INTO user_allergens (user_id, allergen, severity) \
         VALUES ($1, $2, $3) \
         ON CONFLICT (user_id, allergen) DO UPDATE SET severity = EXCLUDED.severity",
    )
    .bind(auth_user.0)
    .bind(&allergen)
    .bind(&severity)
    .execute(pool)
    .await
    .map_err(|e| ApiError::Internal(e.into()))?;

    Ok(Json(AllergenEntry {
        allergen,
        severity,
        added_at: chrono::Utc::now().to_rfc3339(),
    }))
}

pub async fn remove_allergen(
    auth_user: AuthUser,
    Path(allergen): Path<String>,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<serde_json::Value>> {
    let pool = pool(&state)?;
    sqlx::query("DELETE FROM user_allergens WHERE user_id = $1 AND allergen = $2")
        .bind(auth_user.0)
        .bind(&allergen)
        .execute(pool)
        .await
        .map_err(|e| ApiError::Internal(e.into()))?;
    Ok(Json(serde_json::json!({ "ok": true })))
}
