//! Auth HTTP routes.
//!
//! Endpoints:
//!   POST /auth/passkey/register/start
//!   POST /auth/passkey/register/finish
//!   POST /auth/passkey/login/start
//!   POST /auth/passkey/login/finish
//!   POST /auth/magic-link/request
//!   GET  /auth/magic-link/verify?token=...
//!   POST /auth/logout
//!   GET  /auth/me

use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;

use super::magic_links::MagicLinkManager;
use super::passkeys::{
    AuthChallenge, AuthResponse, PasskeyManager, RegisterChallenge, RegisterResponse,
};
use super::sessions::SessionManager;

#[derive(Clone)]
pub struct AuthState {
    pub sessions: Arc<SessionManager>,
    pub passkeys: Arc<PasskeyManager>,
    pub magic_links: Arc<MagicLinkManager>,
    /// Postgres pool for user upsert on magic-link verify.
    /// None in dev mode without DATABASE_URL.
    pub pool: Option<sqlx::PgPool>,
}

pub fn router(state: AuthState) -> Router {
    Router::new()
        .route("/auth/passkey/register/start", post(passkey_register_start))
        .route(
            "/auth/passkey/register/finish",
            post(passkey_register_finish),
        )
        .route("/auth/passkey/login/start", post(passkey_login_start))
        .route("/auth/passkey/login/finish", post(passkey_login_finish))
        // /auth/magic-link/request mounted only via the AppState shim
        // (it needs the mailer from AppState).
        .route("/auth/magic-link/verify", get(magic_link_verify))
        .route("/auth/logout", post(logout))
        .route("/auth/me", get(me))
        .with_state(state)
}

#[derive(Deserialize)]
pub struct RegisterStartReq {
    pub username: String,
}

async fn passkey_register_start(
    State(state): State<AuthState>,
    Json(body): Json<RegisterStartReq>,
) -> Json<RegisterChallenge> {
    let user_id = Uuid::new_v4();
    Json(state.passkeys.start_registration(user_id, &body.username).await)
}

#[derive(Deserialize)]
pub struct RegisterFinishReq {
    pub challenge: RegisterChallenge,
    pub response: RegisterResponse,
}

async fn passkey_register_finish(
    State(state): State<AuthState>,
    Json(body): Json<RegisterFinishReq>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let cred = state
        .passkeys
        .finish_registration(body.challenge, body.response)
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let (token, _) = state.sessions.create(cred.user_id, None, None).await;
    Ok(Json(serde_json::json!({
        "user_id": cred.user_id,
        "session_token": token,
    })))
}

#[derive(Deserialize)]
pub struct LoginStartReq {
    pub user_id: Option<Uuid>,
}

async fn passkey_login_start(
    State(state): State<AuthState>,
    Json(body): Json<LoginStartReq>,
) -> Json<AuthChallenge> {
    Json(state.passkeys.start_authentication(body.user_id).await)
}

#[derive(Deserialize)]
pub struct LoginFinishReq {
    pub challenge: AuthChallenge,
    pub response: AuthResponse,
}

async fn passkey_login_finish(
    State(state): State<AuthState>,
    Json(body): Json<LoginFinishReq>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let user_id = state
        .passkeys
        .finish_authentication(body.challenge, body.response)
        .await
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    let (token, _) = state.sessions.create(user_id, None, None).await;
    Ok(Json(serde_json::json!({
        "user_id": user_id,
        "session_token": token,
    })))
}

#[derive(Deserialize)]
pub struct MagicLinkReq {
    pub email: String,
}

// magic_link_request now lives in `magic_link_request_appstate` below — it
// needs `AppState` (for the mailer) rather than the slimmer `AuthState`.

#[derive(Deserialize)]
pub struct VerifyQuery {
    pub token: String,
}

async fn magic_link_verify(
    State(state): State<AuthState>,
    Query(q): Query<VerifyQuery>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let email = state
        .magic_links
        .verify(&q.token)
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    // Upsert the user into the users table. On first login, a new row is
    // created; on subsequent logins, the existing user_id is returned.
    // Falls back to deterministic v5 UUID when DB is unavailable (dev mode).
    let user_id = if let Some(pool) = state.pool.as_ref() {
        let row: Option<(uuid::Uuid,)> = sqlx::query_as(
            "INSERT INTO users (email, created_at) VALUES ($1, NOW()) \
             ON CONFLICT (email) DO UPDATE SET last_login_at = NOW() \
             RETURNING id",
        )
        .bind(&email)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten();
        row.map(|r| r.0)
            .unwrap_or_else(|| Uuid::new_v5(&Uuid::NAMESPACE_DNS, email.as_bytes()))
    } else {
        Uuid::new_v5(&Uuid::NAMESPACE_DNS, email.as_bytes())
    };
    let (token, _) = state.sessions.create(user_id, None, None).await;
    Ok(Json(serde_json::json!({
        "email": email,
        "user_id": user_id,
        "session_token": token,
    })))
}

#[derive(Deserialize)]
pub struct LogoutReq {
    pub token: String,
}

async fn logout(State(state): State<AuthState>, Json(body): Json<LogoutReq>) -> impl IntoResponse {
    state.sessions.delete(&body.token).await;
    StatusCode::NO_CONTENT
}

#[derive(Serialize)]
pub struct MeResp {
    pub user_id: Uuid,
}

async fn me(
    State(state): State<AuthState>,
    Query(q): Query<VerifyQuery>,
) -> Result<Json<MeResp>, StatusCode> {
    let session = state
        .sessions
        .get(&q.token)
        .await
        .ok_or(StatusCode::UNAUTHORIZED)?;
    Ok(Json(MeResp {
        user_id: session.user_id,
    }))
}

// =====================================================================
// AppState-bound shims. These let the auth handlers be mounted directly
// on the main `Router<Arc<AppState>>` without juggling a second state.
// They simply forward to the AuthState handlers above after building an
// `AuthState` view from the parent `AppState`.
// =====================================================================

use crate::state::AppState;

pub async fn passkey_register_start_appstate(
    State(state): State<Arc<AppState>>,
    Json(body): Json<RegisterStartReq>,
) -> Json<RegisterChallenge> {
    passkey_register_start(State(state.auth_state()), Json(body)).await
}

pub async fn passkey_register_finish_appstate(
    State(state): State<Arc<AppState>>,
    Json(body): Json<RegisterFinishReq>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    passkey_register_finish(State(state.auth_state()), Json(body)).await
}

pub async fn passkey_login_start_appstate(
    State(state): State<Arc<AppState>>,
    Json(body): Json<LoginStartReq>,
) -> Json<AuthChallenge> {
    passkey_login_start(State(state.auth_state()), Json(body)).await
}

pub async fn passkey_login_finish_appstate(
    State(state): State<Arc<AppState>>,
    Json(body): Json<LoginFinishReq>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    passkey_login_finish(State(state.auth_state()), Json(body)).await
}

pub async fn magic_link_request_appstate(
    State(state): State<Arc<AppState>>,
    Json(body): Json<MagicLinkReq>,
) -> Result<Json<serde_json::Value>, crate::error::ApiError> {
    let url = state.magic_links.generate(&body.email);
    let msg = hackthecart_mailer::templates::magic_link(body.email.clone(), &url);
    state
        .mailer
        .send(msg)
        .await
        .map_err(crate::error::ApiError::Internal)?;

    let response = if cfg!(debug_assertions) {
        serde_json::json!({ "sent": true, "dev_url": url })
    } else {
        serde_json::json!({ "sent": true })
    };
    Ok(Json(response))
}

pub async fn magic_link_verify_appstate(
    State(state): State<Arc<AppState>>,
    Query(q): Query<VerifyQuery>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    magic_link_verify(State(state.auth_state()), Query(q)).await
}

pub async fn logout_appstate(
    State(state): State<Arc<AppState>>,
    Json(body): Json<LogoutReq>,
) -> impl IntoResponse {
    logout(State(state.auth_state()), Json(body)).await
}

pub async fn me_appstate(
    State(state): State<Arc<AppState>>,
    Query(q): Query<VerifyQuery>,
) -> Result<Json<MeResp>, StatusCode> {
    me(State(state.auth_state()), Query(q)).await
}
