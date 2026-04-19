use axum::{Router, routing::{get, post}, Json, extract::{State, Extension}};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx_core::query::query;
use sqlx_core::row::Row;

use crate::auth::AuthUser;
use crate::state::AppState;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WebhookConfig {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub events: Vec<String>,
}

#[derive(Serialize)]
struct TestResult {
    success: bool,
    status_code: Option<u16>,
    error: Option<String>,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/webhooks", get(get_webhook).put(put_webhook))
        .route("/webhooks/test", post(test_webhook))
}

async fn get_webhook(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
) -> Result<Json<WebhookConfig>, StatusCode> {
    let row = query(
        "SELECT webhook_url, webhook_events FROM user_settings WHERE user_id = $1"
    )
        .bind(user.id)
        .fetch_optional(&state.pg)
        .await
        .map_err(|e| { tracing::error!("get webhook: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let config = match row {
        Some(r) => {
            let url: String = r.try_get("webhook_url").unwrap_or_default();
            let events: Vec<String> = r.try_get("webhook_events").unwrap_or_default();
            WebhookConfig { url, events }
        }
        None => WebhookConfig { url: String::new(), events: vec![] },
    };

    Ok(Json(config))
}

async fn put_webhook(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Json(body): Json<WebhookConfig>,
) -> Result<Json<WebhookConfig>, StatusCode> {
    query(
        "INSERT INTO user_settings (user_id, webhook_url, webhook_events, updated_at)
         VALUES ($1, $2, $3, now())
         ON CONFLICT (user_id)
         DO UPDATE SET webhook_url = $2, webhook_events = $3, updated_at = now()"
    )
        .bind(user.id)
        .bind(&body.url)
        .bind(&body.events)
        .execute(&state.pg)
        .await
        .map_err(|e| { tracing::error!("put webhook: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    Ok(Json(body))
}

async fn test_webhook(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
) -> Result<Json<TestResult>, StatusCode> {
    // Fetch the user's webhook URL
    let row = query("SELECT webhook_url FROM user_settings WHERE user_id = $1")
        .bind(user.id)
        .fetch_optional(&state.pg)
        .await
        .map_err(|e| { tracing::error!("test webhook lookup: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let url: String = match row {
        Some(r) => r.try_get("webhook_url").unwrap_or_default(),
        None => return Ok(Json(TestResult {
            success: false,
            status_code: None,
            error: Some("No webhook URL configured".into()),
        })),
    };

    if url.is_empty() {
        return Ok(Json(TestResult {
            success: false,
            status_code: None,
            error: Some("Webhook URL is empty".into()),
        }));
    }

    let payload = serde_json::json!({
        "event": "test",
        "message": "This is a test webhook delivery from Tallow Search",
        "timestamp": chrono::Utc::now().to_rfc3339(),
        "user": user.username,
    });

    // Build a client using the configured proxy
    let client = build_proxied_client(&state.config.proxy_url);

    match client.post(&url)
        .json(&payload)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
    {
        Ok(resp) => {
            let status = resp.status().as_u16();
            Ok(Json(TestResult {
                success: resp.status().is_success(),
                status_code: Some(status),
                error: if resp.status().is_success() { None } else { Some(format!("HTTP {status}")) },
            }))
        }
        Err(e) => Ok(Json(TestResult {
            success: false,
            status_code: None,
            error: Some(format!("Request failed: {e}")),
        })),
    }
}

fn build_proxied_client(proxy_url: &str) -> reqwest::Client {
    let mut builder = reqwest::Client::builder()
        .danger_accept_invalid_certs(false);

    if !proxy_url.is_empty() {
        if let Ok(proxy) = reqwest::Proxy::all(proxy_url) {
            builder = builder.proxy(proxy);
        }
    }

    builder.build().unwrap_or_else(|_| reqwest::Client::new())
}
