//! GDPR / CCPA endpoints — Article 15 (access), 16 (rectification), 17 (erasure),
//! plus a consent log endpoint. Persistence goes through the [`GdprStore`]
//! trait on `AppState` so the API compiles standalone (in-memory by default,
//! Postgres-backed once `hackthecart-storage` lands).

use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::ConnectInfo;
use axum::http::HeaderMap;
use axum::{extract::State, routing::post, Json, Router};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::middleware::auth::{AuthUser, OptionalAuthUser};
use crate::state::{AppState, ConsentRecord, DsarRecord};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/account/export", post(export_data))
        .route("/account/delete", post(request_deletion))
        .route("/account/rectify", post(rectify_data))
        .route("/consent", post(record_consent))
}

#[derive(Debug, Serialize)]
pub struct DsarResponse {
    pub request_id: String,
    pub status: String,
    pub eta_days: i32,
    pub message: String,
}

#[derive(Debug, Deserialize)]
pub struct RectifyRequest {
    pub field: String,
    pub new_value: String,
}

#[derive(Debug, Deserialize)]
pub struct ConsentRequest {
    pub consent_type: String,    // 'cookies','marketing','analytics','data_processing'
    pub consent_version: String, // 'v2-2026-04'
    pub granted: bool,
    pub user_agent: Option<String>,
    pub ip_address: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ConsentResponse {
    pub recorded: bool,
    pub consent_id: String,
}

/// GDPR Art. 15 — Right of access. Records a DSAR row and returns a
/// reference; a background worker (job queue) will assemble the export
/// bundle and email a signed download URL within 30 days.
pub async fn export_data(
    auth_user: AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<DsarResponse>> {
    let user_id = auth_user.0;
    let request_id = Uuid::new_v4();
    let now = Utc::now().timestamp();

    state
        .gdpr
        .insert_dsar(DsarRecord {
            id: request_id,
            user_id,
            request_type: "export".into(),
            status: "pending".into(),
            requested_at: now,
            payload: None,
        })
        .await
        .map_err(ApiError::Internal)?;

    tracing::info!(%request_id, %user_id, "DSAR export requested");

    Ok(Json(DsarResponse {
        request_id: request_id.to_string(),
        status: "pending".into(),
        eta_days: 30,
        message: "Your data export is being prepared. You'll receive an email within 30 days."
            .into(),
    }))
}

/// GDPR Art. 17 — Right to erasure. Tombstones the user immediately,
/// invalidates all sessions, and schedules hard deletion after a 30-day
/// grace period.
pub async fn request_deletion(
    auth_user: AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<DsarResponse>> {
    let user_id = auth_user.0;
    let request_id = Uuid::new_v4();
    let now = Utc::now().timestamp();

    state
        .gdpr
        .soft_delete_user(user_id, now)
        .await
        .map_err(ApiError::Internal)?;

    state
        .gdpr
        .insert_dsar(DsarRecord {
            id: request_id,
            user_id,
            request_type: "delete".into(),
            status: "processing".into(),
            requested_at: now,
            payload: None,
        })
        .await
        .map_err(ApiError::Internal)?;

    // Best-effort session invalidation; never block the deletion on this.
    let _ = state.gdpr.invalidate_sessions(user_id).await;

    tracing::info!(%request_id, %user_id, "DSAR deletion requested");

    Ok(Json(DsarResponse {
        request_id: request_id.to_string(),
        status: "processing".into(),
        eta_days: 30,
        message: "Account scheduled for deletion. All data will be permanently removed in 30 days."
            .into(),
    }))
}

/// GDPR Art. 16 — Right to rectification. Whitelists modifiable fields
/// and updates the user record.
pub async fn rectify_data(
    auth_user: AuthUser,
    State(state): State<Arc<AppState>>,
    Json(req): Json<RectifyRequest>,
) -> ApiResult<Json<DsarResponse>> {
    const ALLOWED: &[&str] = &["email", "display_name", "primary_zip", "locale"];
    if !ALLOWED.contains(&req.field.as_str()) {
        return Err(ApiError::BadRequest(
            "field not modifiable via rectify".into(),
        ));
    }

    let user_id = auth_user.0;
    let request_id = Uuid::new_v4();
    let now = Utc::now().timestamp();

    state
        .gdpr
        .rectify_user_field(user_id, &req.field, &req.new_value)
        .await
        .map_err(ApiError::Internal)?;

    // Audit-log the rectification as a DSAR row.
    state
        .gdpr
        .insert_dsar(DsarRecord {
            id: request_id,
            user_id,
            request_type: "rectify".into(),
            status: "completed".into(),
            requested_at: now,
            payload: Some(serde_json::json!({"field": req.field})),
        })
        .await
        .map_err(ApiError::Internal)?;

    Ok(Json(DsarResponse {
        request_id: request_id.to_string(),
        status: "completed".into(),
        eta_days: 0,
        message: format!("Field '{}' updated", req.field),
    }))
}

/// Cookie + data-processing consent log. Anonymous calls are allowed
/// (consent is recorded against a synthetic UUID derived from the session).
pub async fn record_consent(
    OptionalAuthUser(auth_user): OptionalAuthUser,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(payload): Json<ConsentRequest>,
) -> ApiResult<Json<ConsentResponse>> {
    let consent_id = Uuid::new_v4();
    let user_id = auth_user.map(|u| u.0).unwrap_or_else(Uuid::new_v4);

    // Prefer X-Forwarded-For for reverse-proxy scenarios; fall back to socket addr.
    let ip = headers
        .get("x-forwarded-for")
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| addr.ip().to_string());

    state
        .gdpr
        .insert_consent(ConsentRecord {
            id: consent_id,
            user_id,
            consent_type: payload.consent_type.clone(),
            consent_version: payload.consent_version.clone(),
            granted: payload.granted,
            granted_at: Utc::now().timestamp(),
            ip_address: Some(ip),
            user_agent: payload.user_agent,
        })
        .await
        .map_err(ApiError::Internal)?;

    tracing::info!(
        consent_type = %payload.consent_type,
        version = %payload.consent_version,
        granted = payload.granted,
        "consent recorded"
    );
    Ok(Json(ConsentResponse {
        recorded: true,
        consent_id: consent_id.to_string(),
    }))
}
