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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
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

    // Try Meilisearch first
    if let Some(ref meili) = state.meili {
        let index = meili.index("scrape_results");
        let results = index.search()
            .with_query(&params.q)
            .with_limit(limit as usize)
            .with_offset(offset as usize)
            .with_attributes_to_highlight(meilisearch_sdk::search::Selectors::Some(&["url", "extracted_text", "title"]))
            .execute::<serde_json::Value>()
            .await;

        match results {
            Ok(res) => {
                let hits: Vec<SearchResult> = res.hits.iter().filter_map(|h| {
                    let r = &h.result;
                    Some(SearchResult {
                        id: r.get("id").and_then(|v| v.as_str()).and_then(|s| s.parse().ok())?,
                        job_id: r.get("job_id").and_then(|v| v.as_str()).and_then(|s| s.parse().ok())?,
                        url: r.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        status_code: r.get("status_code").and_then(|v| v.as_i64()).map(|v| v as i32),
                        vendor: r.get("vendor").and_then(|v| v.as_str()).map(|s| s.to_string()),
                        extracted: r.get("extracted_text").cloned(),
                        latency_ms: r.get("latency_ms").and_then(|v| v.as_i64()),
                        created_at: r.get("created_at")
                            .and_then(|v| v.as_str())
                            .and_then(|s| s.parse().ok())
                            .unwrap_or_default(),
                    })
                }).collect();

                let total = res.estimated_total_hits.unwrap_or(hits.len());

                return Ok(Json(SearchResponse {
                    total: total as i64,
                    results: hits,
                    took_ms: Some(res.processing_time_ms),
                    source: Some("meilisearch".to_string()),
                }));
            }
            Err(e) => {
                tracing::warn!("Meilisearch query failed, falling back to Postgres: {e}");
            }
        }
    }

    // Fallback: Postgres ILIKE
    let pattern = format!("%{}%", params.q);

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

    Ok(Json(SearchResponse { total, results, took_ms: None, source: Some("postgres".to_string()) }))
}
