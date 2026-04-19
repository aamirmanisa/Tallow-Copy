use axum::{Router, routing::get, Json, extract::{State, Query}};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx_core::query::query;
use sqlx_core::row::Row;

use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct ChangeEvent {
    pub id: String,
    pub url: String,
    pub change_type: String,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub detected_at: String,
}

#[derive(Debug, Deserialize)]
pub struct ChangesQuery {
    pub url: Option<String>,
    pub limit: Option<i64>,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/changes", get(list_changes))
        .route("/changes/recent", get(recent_changes))
}

async fn list_changes(
    State(state): State<AppState>,
    Query(params): Query<ChangesQuery>,
) -> Result<Json<Vec<ChangeEvent>>, StatusCode> {
    let limit = params.limit.unwrap_or(20).min(100);

    let rows = if let Some(ref url) = params.url {
        query(
            "SELECT id, url, change_type, old_value, new_value, detected_at \
             FROM change_events WHERE url = $1 ORDER BY detected_at DESC LIMIT $2"
        )
            .bind(url)
            .bind(limit)
            .fetch_all(&state.pg)
            .await
            .map_err(|e| { tracing::error!("list_changes: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?
    } else {
        query(
            "SELECT id, url, change_type, old_value, new_value, detected_at \
             FROM change_events ORDER BY detected_at DESC LIMIT $1"
        )
            .bind(limit)
            .fetch_all(&state.pg)
            .await
            .map_err(|e| { tracing::error!("list_changes: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?
    };

    let events: Vec<ChangeEvent> = rows.iter().map(|row| {
        let id: uuid::Uuid = row.try_get("id").unwrap_or_default();
        let detected_at: chrono::DateTime<chrono::Utc> = row.try_get("detected_at").unwrap_or_default();
        ChangeEvent {
            id: id.to_string(),
            url: row.try_get("url").unwrap_or_default(),
            change_type: row.try_get("change_type").unwrap_or_default(),
            old_value: row.try_get("old_value").ok(),
            new_value: row.try_get("new_value").ok(),
            detected_at: detected_at.to_rfc3339(),
        }
    }).collect();

    Ok(Json(events))
}

async fn recent_changes(
    State(state): State<AppState>,
    Query(params): Query<ChangesQuery>,
) -> Result<Json<Vec<ChangeEvent>>, StatusCode> {
    let limit = params.limit.unwrap_or(50).min(200);

    let rows = query(
        "SELECT id, url, change_type, old_value, new_value, detected_at \
         FROM change_events ORDER BY detected_at DESC LIMIT $1"
    )
        .bind(limit)
        .fetch_all(&state.pg)
        .await
        .map_err(|e| { tracing::error!("recent_changes: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let events: Vec<ChangeEvent> = rows.iter().map(|row| {
        let id: uuid::Uuid = row.try_get("id").unwrap_or_default();
        let detected_at: chrono::DateTime<chrono::Utc> = row.try_get("detected_at").unwrap_or_default();
        ChangeEvent {
            id: id.to_string(),
            url: row.try_get("url").unwrap_or_default(),
            change_type: row.try_get("change_type").unwrap_or_default(),
            old_value: row.try_get("old_value").ok(),
            new_value: row.try_get("new_value").ok(),
            detected_at: detected_at.to_rfc3339(),
        }
    }).collect();

    Ok(Json(events))
}

/// Detect changes by comparing the current scrape against the last snapshot.
/// Call this after each successful scrape result is inserted.
pub async fn detect_changes(
    pg: &crate::state::PgPool,
    url: &str,
    body_hash: &str,
    extracted: &serde_json::Value,
) {
    // Compute extracted hash
    let extracted_hash = blake3::hash(
        serde_json::to_string(extracted).unwrap_or_default().as_bytes()
    ).to_hex().to_string();

    // Extract price in cents from extracted data
    let price_cents: Option<i32> = extract_price_cents(extracted);

    // Fetch the latest snapshot for this URL
    let prev = query(
        "SELECT body_hash, extracted_hash, price_cents FROM page_snapshots \
         WHERE url = $1 ORDER BY created_at DESC LIMIT 1"
    )
        .bind(url)
        .fetch_optional(pg)
        .await;

    if let Ok(Some(prev_row)) = prev {
        let prev_body_hash: String = prev_row.try_get("body_hash").unwrap_or_default();
        let prev_extracted_hash: Option<String> = prev_row.try_get("extracted_hash").ok();
        let prev_price_cents: Option<i32> = prev_row.try_get("price_cents").ok().flatten();

        // Check price change
        if let (Some(old_price), Some(new_price)) = (prev_price_cents, price_cents) {
            if old_price != new_price {
                let old_val = format_cents(old_price);
                let new_val = format_cents(new_price);
                let _ = query(
                    "INSERT INTO change_events (url, change_type, old_value, new_value) \
                     VALUES ($1, $2, $3, $4)"
                )
                    .bind(url)
                    .bind("price_change")
                    .bind(&old_val)
                    .bind(&new_val)
                    .execute(pg)
                    .await;

                tracing::info!("change detected: price {old_val} -> {new_val} on {url}");
            }
        }

        // Check content change (body hash differs but price didn't change, or no price)
        if prev_body_hash != body_hash {
            let price_already_logged = prev_price_cents.is_some()
                && price_cents.is_some()
                && prev_price_cents != price_cents;

            if !price_already_logged {
                let _ = query(
                    "INSERT INTO change_events (url, change_type, old_value, new_value) \
                     VALUES ($1, $2, $3, $4)"
                )
                    .bind(url)
                    .bind("content_change")
                    .bind(&prev_body_hash)
                    .bind(body_hash)
                    .execute(pg)
                    .await;
            }
        }
    }

    // Insert new snapshot
    let _ = query(
        "INSERT INTO page_snapshots (url, body_hash, extracted_hash, price_cents) \
         VALUES ($1, $2, $3, $4)"
    )
        .bind(url)
        .bind(body_hash)
        .bind(&extracted_hash)
        .bind(price_cents)
        .execute(pg)
        .await;
}

fn extract_price_cents(extracted: &serde_json::Value) -> Option<i32> {
    // Try common price field names
    let price_val = extracted.get("price")
        .or_else(|| extracted.get("sale_price"))
        .or_else(|| extracted.get("current_price"))
        .or_else(|| extracted.get("amount"));

    if let Some(v) = price_val {
        if let Some(f) = v.as_f64() {
            return Some((f * 100.0).round() as i32);
        }
        if let Some(s) = v.as_str() {
            let cleaned = s.trim_start_matches('$').replace(',', "");
            if let Ok(f) = cleaned.parse::<f64>() {
                return Some((f * 100.0).round() as i32);
            }
        }
    }

    None
}

fn format_cents(cents: i32) -> String {
    let dollars = cents as f64 / 100.0;
    format!("${:.2}", dollars)
}
