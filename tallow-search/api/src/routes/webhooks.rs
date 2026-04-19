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

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct IntegrationConfig {
    #[serde(default)]
    pub discord_webhook_url: String,
    #[serde(default)]
    pub telegram_bot_token: String,
    #[serde(default)]
    pub telegram_chat_id: String,
}

#[derive(Serialize)]
struct TestResult {
    success: bool,
    status_code: Option<u16>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct DiscordTestPayload {
    #[serde(default)]
    webhook_url: String,
}

#[derive(Deserialize)]
struct TelegramTestPayload {
    #[serde(default)]
    bot_token: String,
    #[serde(default)]
    chat_id: String,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/webhooks", get(get_webhook).put(put_webhook))
        .route("/webhooks/test", post(test_webhook))
        .route("/integrations", get(get_integrations).put(put_integrations))
        .route("/integrations/discord-test", post(test_discord))
        .route("/integrations/telegram-test", post(test_telegram))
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
    let client = crate::proxy::build_proxied_client(&state.config);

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

// ---------------------------------------------------------------------------
// Discord / Telegram integration formatters
// ---------------------------------------------------------------------------

/// Format a payload as a Discord embed message.
pub fn format_discord_webhook(job_name: &str, status: &str, items: i64, _url: &str) -> serde_json::Value {
    serde_json::json!({
        "embeds": [{
            "title": format!("\u{1f50d} {}", job_name),
            "description": format!("{} items scraped", items),
            "color": if status == "completed" { 3066993 } else { 15158332 },
            "fields": [
                { "name": "Status", "value": status, "inline": true },
                { "name": "Items",  "value": items.to_string(), "inline": true },
            ],
            "footer": { "text": "Tallow Search Engine" },
            "timestamp": chrono::Utc::now().to_rfc3339()
        }]
    })
}

/// Format a payload as a Telegram sendMessage body.
pub fn format_telegram_webhook(job_name: &str, status: &str, items: i64, chat_id: &str) -> serde_json::Value {
    serde_json::json!({
        "chat_id": chat_id,
        "text": format!("*{}*\n{} items scraped\nStatus: {}", job_name, items, status),
        "parse_mode": "Markdown"
    })
}

/// Auto-detect the webhook platform from the URL and return a formatted payload.
pub fn format_webhook_payload(
    webhook_url: &str,
    job_name: &str,
    status: &str,
    items: i64,
    telegram_chat_id: Option<&str>,
) -> serde_json::Value {
    if webhook_url.contains("discord.com/api/webhooks") {
        format_discord_webhook(job_name, status, items, webhook_url)
    } else if webhook_url.contains("api.telegram.org/bot") {
        let chat_id = telegram_chat_id.unwrap_or("0");
        format_telegram_webhook(job_name, status, items, chat_id)
    } else {
        // Generic webhook — plain JSON
        serde_json::json!({
            "event": "job_update",
            "job_name": job_name,
            "status": status,
            "items": items,
            "timestamp": chrono::Utc::now().to_rfc3339(),
        })
    }
}

// ---------------------------------------------------------------------------
// Integration settings CRUD
// ---------------------------------------------------------------------------

async fn get_integrations(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
) -> Result<Json<IntegrationConfig>, StatusCode> {
    let row = query(
        "SELECT discord_webhook_url, telegram_bot_token, telegram_chat_id
         FROM user_settings WHERE user_id = $1"
    )
        .bind(user.id)
        .fetch_optional(&state.pg)
        .await
        .map_err(|e| { tracing::error!("get integrations: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let cfg = match row {
        Some(r) => IntegrationConfig {
            discord_webhook_url: r.try_get("discord_webhook_url").unwrap_or_default(),
            telegram_bot_token:  r.try_get("telegram_bot_token").unwrap_or_default(),
            telegram_chat_id:    r.try_get("telegram_chat_id").unwrap_or_default(),
        },
        None => IntegrationConfig::default(),
    };

    Ok(Json(cfg))
}

async fn put_integrations(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Json(body): Json<IntegrationConfig>,
) -> Result<Json<IntegrationConfig>, StatusCode> {
    query(
        "INSERT INTO user_settings (user_id, discord_webhook_url, telegram_bot_token, telegram_chat_id, updated_at)
         VALUES ($1, $2, $3, $4, now())
         ON CONFLICT (user_id)
         DO UPDATE SET discord_webhook_url = $2, telegram_bot_token = $3, telegram_chat_id = $4, updated_at = now()"
    )
        .bind(user.id)
        .bind(&body.discord_webhook_url)
        .bind(&body.telegram_bot_token)
        .bind(&body.telegram_chat_id)
        .execute(&state.pg)
        .await
        .map_err(|e| { tracing::error!("put integrations: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    Ok(Json(body))
}

// ---------------------------------------------------------------------------
// Test endpoints for Discord / Telegram
// ---------------------------------------------------------------------------

async fn test_discord(
    State(state): State<AppState>,
    Extension(_user): Extension<AuthUser>,
    Json(body): Json<DiscordTestPayload>,
) -> Result<Json<TestResult>, StatusCode> {
    if body.webhook_url.is_empty() {
        return Ok(Json(TestResult {
            success: false,
            status_code: None,
            error: Some("Discord webhook URL is empty".into()),
        }));
    }

    let payload = format_discord_webhook(
        "Test Notification",
        "completed",
        42,
        &body.webhook_url,
    );

    let client = crate::proxy::build_proxied_client(&state.config);
    match client.post(&body.webhook_url)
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

async fn test_telegram(
    State(state): State<AppState>,
    Extension(_user): Extension<AuthUser>,
    Json(body): Json<TelegramTestPayload>,
) -> Result<Json<TestResult>, StatusCode> {
    if body.bot_token.is_empty() || body.chat_id.is_empty() {
        return Ok(Json(TestResult {
            success: false,
            status_code: None,
            error: Some("Bot token and chat ID are both required".into()),
        }));
    }

    let url = format!(
        "https://api.telegram.org/bot{}/sendMessage",
        body.bot_token
    );

    let payload = format_telegram_webhook(
        "Test Notification",
        "completed",
        42,
        &body.chat_id,
    );

    let client = crate::proxy::build_proxied_client(&state.config);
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

