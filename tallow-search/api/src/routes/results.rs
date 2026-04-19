use axum::{Router, routing::get, Json, extract::{State, Path, Query, Extension}};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx_core::query::query;
use sqlx_core::row::Row;
use uuid::Uuid;
use chrono::{DateTime, Utc};

use crate::auth::AuthUser;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct ResultsQuery {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Serialize)]
pub struct ResultsResponse {
    pub total: i64,
    pub results: Vec<ScrapeResultResponse>,
}

#[derive(Serialize)]
pub struct ScrapeResultResponse {
    pub id: Uuid,
    pub url: String,
    pub status_code: Option<i32>,
    pub body_hash: Option<String>,
    pub vendor: Option<String>,
    pub extracted: Option<serde_json::Value>,
    pub proxy_used: Option<String>,
    pub latency_ms: Option<i64>,
    pub created_at: DateTime<Utc>,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/jobs/{id}/results", get(get_results))
}

async fn get_results(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(job_id): Path<Uuid>,
    Query(params): Query<ResultsQuery>,
) -> Result<Json<ResultsResponse>, StatusCode> {
    // Verify job belongs to user
    let job_row = query("SELECT id FROM jobs WHERE id = $1 AND user_id = $2")
        .bind(job_id)
        .bind(user.id)
        .fetch_optional(&state.pg)
        .await
        .map_err(|e| { tracing::error!("results job check: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    if job_row.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }

    let limit = params.limit.unwrap_or(100).min(500);
    let offset = params.offset.unwrap_or(0);

    let count_row = query("SELECT COUNT(*) as cnt FROM scrape_results WHERE job_id = $1")
        .bind(job_id)
        .fetch_one(&state.pg)
        .await
        .map_err(|e| { tracing::error!("results count: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let total: i64 = count_row.try_get("cnt").unwrap_or(0);

    let rows = query(
        "SELECT id, url, status_code, body_hash, vendor, extracted, proxy_used, latency_ms, created_at \
         FROM scrape_results WHERE job_id = $1 ORDER BY created_at ASC LIMIT $2 OFFSET $3"
    )
        .bind(job_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(&state.pg)
        .await
        .map_err(|e| { tracing::error!("results query: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let results: Vec<ScrapeResultResponse> = rows.iter().map(|r| {
        ScrapeResultResponse {
            id: r.try_get("id").unwrap_or_default(),
            url: r.try_get("url").unwrap_or_default(),
            status_code: r.try_get("status_code").ok(),
            body_hash: r.try_get("body_hash").ok(),
            vendor: r.try_get("vendor").ok(),
            extracted: r.try_get("extracted").ok(),
            proxy_used: r.try_get("proxy_used").ok(),
            latency_ms: r.try_get("latency_ms").ok(),
            created_at: r.try_get("created_at").unwrap_or_default(),
        }
    }).collect();

    Ok(Json(ResultsResponse { total, results }))
}
