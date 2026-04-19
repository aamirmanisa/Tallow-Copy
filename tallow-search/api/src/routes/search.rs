use axum::{Router, routing::get, Json, extract::{State, Query}};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx_core::query::query;
use sqlx_core::row::Row;
use uuid::Uuid;
use chrono::{DateTime, Utc};

use crate::state::AppState;

#[derive(Deserialize)]
pub struct SearchQuery {
    pub q: String,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Serialize)]
pub struct SearchResponse {
    pub total: i64,
    pub results: Vec<SearchResult>,
}

#[derive(Serialize)]
pub struct SearchResult {
    pub id: Uuid,
    pub job_id: Uuid,
    pub url: String,
    pub status_code: Option<i32>,
    pub vendor: Option<String>,
    pub extracted: Option<serde_json::Value>,
    pub latency_ms: Option<i64>,
    pub created_at: DateTime<Utc>,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/search", get(search))
}

async fn search(
    State(state): State<AppState>,
    Query(params): Query<SearchQuery>,
) -> Result<Json<SearchResponse>, StatusCode> {
    let limit = params.limit.unwrap_or(50).min(200);
    let offset = params.offset.unwrap_or(0);
    let pattern = format!("%{}%", params.q);

    // Count total matches
    let count_row = query(
        "SELECT COUNT(*) as cnt FROM scrape_results WHERE url ILIKE $1 OR extracted::text ILIKE $1"
    )
        .bind(&pattern)
        .fetch_one(&state.pg)
        .await
        .map_err(|e| { tracing::error!("search count: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let total: i64 = count_row.try_get("cnt").unwrap_or(0);

    let rows = query(
        "SELECT id, job_id, url, status_code, vendor, extracted, latency_ms, created_at \
         FROM scrape_results \
         WHERE url ILIKE $1 OR extracted::text ILIKE $1 \
         ORDER BY created_at DESC \
         LIMIT $2 OFFSET $3"
    )
        .bind(&pattern)
        .bind(limit)
        .bind(offset)
        .fetch_all(&state.pg)
        .await
        .map_err(|e| { tracing::error!("search query: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let results: Vec<SearchResult> = rows.iter().map(|r| {
        SearchResult {
            id: r.try_get("id").unwrap_or_default(),
            job_id: r.try_get("job_id").unwrap_or_default(),
            url: r.try_get("url").unwrap_or_default(),
            status_code: r.try_get("status_code").ok(),
            vendor: r.try_get("vendor").ok(),
            extracted: r.try_get("extracted").ok(),
            latency_ms: r.try_get("latency_ms").ok(),
            created_at: r.try_get("created_at").unwrap_or_default(),
        }
    }).collect();

    Ok(Json(SearchResponse { total, results }))
}
