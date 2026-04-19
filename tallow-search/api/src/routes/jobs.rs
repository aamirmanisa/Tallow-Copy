use axum::{Router, routing::{get, post, delete}, Json, extract::{State, Path, Query, Extension}};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use sqlx_core::query::query;
use sqlx_core::row::Row;
use uuid::Uuid;
use chrono::{DateTime, Utc};

use crate::auth::AuthUser;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct ListJobsQuery {
    pub status: Option<String>,
}

#[derive(Serialize)]
pub struct JobResponse {
    pub id: Uuid,
    pub name: String,
    pub status: String,
    pub config: serde_json::Value,
    pub total_urls: i64,
    pub completed_urls: i64,
    pub failed_urls: i64,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub struct CreateJobRequest {
    pub name: String,
    pub config: serde_json::Value,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/jobs", get(list_jobs).post(create_job))
        .route("/jobs/{id}", get(get_job).delete(delete_job))
}

fn row_to_job(r: &sqlx_postgres::PgRow) -> JobResponse {
    JobResponse {
        id: r.try_get("id").unwrap_or_default(),
        name: r.try_get("name").unwrap_or_default(),
        status: r.try_get("status").unwrap_or_default(),
        config: r.try_get("config").unwrap_or(serde_json::Value::Object(Default::default())),
        total_urls: r.try_get::<i32, _>("total_urls").unwrap_or(0) as i64,
        completed_urls: r.try_get::<i32, _>("completed_urls").unwrap_or(0) as i64,
        failed_urls: r.try_get::<i32, _>("failed_urls").unwrap_or(0) as i64,
        created_at: r.try_get("created_at").unwrap_or_default(),
        started_at: r.try_get("started_at").ok(),
        completed_at: r.try_get("completed_at").ok(),
    }
}

async fn list_jobs(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Query(params): Query<ListJobsQuery>,
) -> Result<Json<Vec<JobResponse>>, StatusCode> {
    let rows = if let Some(status) = &params.status {
        query("SELECT * FROM jobs WHERE user_id = $1 AND status = $2 ORDER BY created_at DESC")
            .bind(user.id)
            .bind(status)
            .fetch_all(&state.pg)
            .await
    } else {
        query("SELECT * FROM jobs WHERE user_id = $1 ORDER BY created_at DESC")
            .bind(user.id)
            .fetch_all(&state.pg)
            .await
    };

    let rows = rows.map_err(|e| { tracing::error!("list jobs: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;
    let jobs: Vec<JobResponse> = rows.iter().map(row_to_job).collect();
    Ok(Json(jobs))
}

async fn create_job(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Json(body): Json<CreateJobRequest>,
) -> Result<(StatusCode, Json<JobResponse>), StatusCode> {
    // Count URLs from config
    let total_urls = body.config.get("urls")
        .and_then(|v| v.as_array())
        .map(|a| a.len() as i32)
        .unwrap_or(0);

    let row = query(
        "INSERT INTO jobs (user_id, name, config, total_urls) \
         VALUES ($1, $2, $3, $4) \
         RETURNING *"
    )
        .bind(user.id)
        .bind(&body.name)
        .bind(&body.config)
        .bind(total_urls)
        .fetch_one(&state.pg)
        .await
        .map_err(|e| { tracing::error!("create job: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    Ok((StatusCode::CREATED, Json(row_to_job(&row))))
}

async fn get_job(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(job_id): Path<Uuid>,
) -> Result<Json<JobResponse>, StatusCode> {
    let row = query("SELECT * FROM jobs WHERE id = $1 AND user_id = $2")
        .bind(job_id)
        .bind(user.id)
        .fetch_optional(&state.pg)
        .await
        .map_err(|e| { tracing::error!("get job: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    match row {
        Some(r) => Ok(Json(row_to_job(&r))),
        None => Err(StatusCode::NOT_FOUND),
    }
}

async fn delete_job(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(job_id): Path<Uuid>,
) -> Result<StatusCode, StatusCode> {
    // ON DELETE CASCADE handles scrape_results + exports
    let result = query("DELETE FROM jobs WHERE id = $1 AND user_id = $2")
        .bind(job_id)
        .bind(user.id)
        .execute(&state.pg)
        .await
        .map_err(|e| { tracing::error!("delete job: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    if result.rows_affected() == 0 {
        Err(StatusCode::NOT_FOUND)
    } else {
        Ok(StatusCode::NO_CONTENT)
    }
}
