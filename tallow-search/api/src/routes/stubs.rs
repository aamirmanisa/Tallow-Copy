use axum::{Router, routing::{get, post, put, delete}, Json, extract::{State, Path}};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx_core::query::query;
use sqlx_core::row::Row;
use uuid::Uuid;
use chrono::{DateTime, Utc};

use crate::state::AppState;

// ── Webhook stubs ──────────────────────────────────────────────

#[derive(Serialize, Deserialize, Default)]
pub struct WebhookConfig {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub events: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_delivery: Option<serde_json::Value>,
}

async fn get_webhooks() -> Json<WebhookConfig> {
    Json(WebhookConfig::default())
}

async fn put_webhooks(Json(_body): Json<serde_json::Value>) -> Json<WebhookConfig> {
    Json(WebhookConfig::default())
}

#[derive(Serialize)]
struct TestResult {
    success: bool,
}

async fn test_webhook(Json(_body): Json<serde_json::Value>) -> Json<TestResult> {
    Json(TestResult { success: true })
}

// ── Alert stubs ────────────────────────────────────────────────

async fn get_alerts() -> Json<Vec<serde_json::Value>> {
    Json(vec![])
}

async fn create_alert(Json(_body): Json<serde_json::Value>) -> (StatusCode, Json<serde_json::Value>) {
    (StatusCode::CREATED, Json(serde_json::json!({"id": Uuid::new_v4(), "status": "created"})))
}

async fn delete_alert(Path(_id): Path<String>) -> StatusCode {
    StatusCode::NO_CONTENT
}

// ── Push stubs ─────────────────────────────────────────────────

async fn push_subscribe(Json(_body): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(serde_json::json!({"status": "subscribed"}))
}

async fn push_unsubscribe(Json(_body): Json<serde_json::Value>) -> Json<serde_json::Value> {
    Json(serde_json::json!({"status": "unsubscribed"}))
}

// ── Exports/recent ─────────────────────────────────────────────

#[derive(Serialize)]
struct RecentExport {
    id: Uuid,
    format: String,
    created_at: DateTime<Utc>,
    file_size: i64,
}

async fn recent_exports(
    State(state): State<AppState>,
) -> Result<Json<Vec<RecentExport>>, StatusCode> {
    let rows = query("SELECT id, format, created_at, file_size FROM exports ORDER BY created_at DESC LIMIT 20")
        .fetch_all(&state.pg)
        .await
        .map_err(|e| { tracing::error!("recent exports: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let exports: Vec<RecentExport> = rows.iter().filter_map(|r| {
        Some(RecentExport {
            id: r.try_get("id").ok()?,
            format: r.try_get("format").ok()?,
            created_at: r.try_get("created_at").ok()?,
            file_size: r.try_get("file_size").unwrap_or(0),
        })
    }).collect();

    Ok(Json(exports))
}

// ── Router ─────────────────────────────────────────────────────

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/webhooks", get(get_webhooks).put(put_webhooks))
        .route("/webhooks/test", post(test_webhook))
        .route("/alerts", get(get_alerts).post(create_alert))
        .route("/alerts/{id}", delete(delete_alert))
        .route("/push/subscribe", post(push_subscribe))
        .route("/push/unsubscribe", post(push_unsubscribe))
        .route("/exports/recent", get(recent_exports))
}
