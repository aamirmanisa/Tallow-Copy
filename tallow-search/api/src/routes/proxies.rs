use axum::{Router, routing::{get, delete}, Json, extract::{State, Path, Extension}};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx_core::query::query;
use sqlx_core::row::Row;
use uuid::Uuid;
use chrono::{DateTime, Utc};

use crate::auth::AuthUser;
use crate::state::AppState;

#[derive(Serialize)]
pub struct ProxyResponse {
    pub id: Uuid,
    pub url: String,
    pub proxy_type: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct ProxyListResponse {
    pub proxies: Vec<ProxyResponse>,
    pub default_proxy: String,
}

#[derive(Deserialize)]
pub struct AddProxyRequest {
    pub url: String,
    pub proxy_type: Option<String>,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/proxies", get(list_proxies).post(add_proxy))
        .route("/proxies/{id}", delete(remove_proxy))
}

async fn list_proxies(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
) -> Result<Json<ProxyListResponse>, StatusCode> {
    let rows = query("SELECT id, url, proxy_type, is_active, created_at FROM user_proxies WHERE user_id = $1 ORDER BY created_at DESC")
        .bind(user.id)
        .fetch_all(&state.pg)
        .await
        .map_err(|e| { tracing::error!("list proxies: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let proxies: Vec<ProxyResponse> = rows.iter().map(|r| {
        ProxyResponse {
            id: r.try_get("id").unwrap_or_default(),
            url: r.try_get("url").unwrap_or_default(),
            proxy_type: r.try_get("proxy_type").unwrap_or_default(),
            is_active: r.try_get("is_active").unwrap_or(true),
            created_at: r.try_get("created_at").unwrap_or_default(),
        }
    }).collect();

    Ok(Json(ProxyListResponse {
        proxies,
        default_proxy: state.config.proxy_url.clone(),
    }))
}

async fn add_proxy(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Json(body): Json<AddProxyRequest>,
) -> Result<Json<ProxyResponse>, StatusCode> {
    // Auto-detect type from URL prefix
    let proxy_type = body.proxy_type.unwrap_or_else(|| {
        if body.url.starts_with("socks5://") {
            "socks5".to_string()
        } else if body.url.starts_with("socks4://") {
            "socks4".to_string()
        } else if body.url.starts_with("https://") {
            "https".to_string()
        } else {
            "http".to_string()
        }
    });

    let row = query(
        "INSERT INTO user_proxies (user_id, url, proxy_type) VALUES ($1, $2, $3) RETURNING id, is_active, created_at"
    )
        .bind(user.id)
        .bind(&body.url)
        .bind(&proxy_type)
        .fetch_one(&state.pg)
        .await
        .map_err(|e| { tracing::error!("add proxy: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    Ok(Json(ProxyResponse {
        id: row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        url: body.url,
        proxy_type,
        is_active: row.try_get("is_active").unwrap_or(true),
        created_at: row.try_get("created_at").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
    }))
}

async fn remove_proxy(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(proxy_id): Path<Uuid>,
) -> Result<StatusCode, StatusCode> {
    let result = query("DELETE FROM user_proxies WHERE id = $1 AND user_id = $2")
        .bind(proxy_id)
        .bind(user.id)
        .execute(&state.pg)
        .await
        .map_err(|e| { tracing::error!("delete proxy: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    if result.rows_affected() == 0 {
        Err(StatusCode::NOT_FOUND)
    } else {
        Ok(StatusCode::NO_CONTENT)
    }
}
