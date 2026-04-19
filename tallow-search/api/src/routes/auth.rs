use axum::{Router, routing::post, Json, extract::State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx_core::query::query;
use sqlx_core::row::Row;
use uuid::Uuid;

use crate::auth::{generate_token, hash_token};
use crate::state::AppState;

#[derive(Deserialize)]
pub struct AuthRequest {
    pub username: String,
}

#[derive(Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub user_id: Uuid,
    pub username: String,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
}

async fn register(
    State(state): State<AppState>,
    Json(body): Json<AuthRequest>,
) -> Result<Json<AuthResponse>, StatusCode> {
    let token = generate_token();
    let token_hash = hash_token(&token);

    let row = query("INSERT INTO users (username, token_hash) VALUES ($1, $2) RETURNING id")
        .bind(&body.username)
        .bind(&token_hash)
        .fetch_one(&state.pg)
        .await
        .map_err(|e| {
            tracing::error!("register error: {e}");
            StatusCode::CONFLICT
        })?;

    let user_id: Uuid = row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(AuthResponse {
        token,
        user_id,
        username: body.username,
    }))
}

async fn login(
    State(state): State<AppState>,
    Json(body): Json<AuthRequest>,
) -> Result<Json<AuthResponse>, StatusCode> {
    let token = generate_token();
    let token_hash = hash_token(&token);

    let row = query("UPDATE users SET token_hash = $1 WHERE username = $2 RETURNING id")
        .bind(&token_hash)
        .bind(&body.username)
        .fetch_optional(&state.pg)
        .await
        .map_err(|e| {
            tracing::error!("login error: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    match row {
        Some(row) => {
            let user_id: Uuid = row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            Ok(Json(AuthResponse {
                token,
                user_id,
                username: body.username,
            }))
        }
        None => Err(StatusCode::NOT_FOUND),
    }
}
