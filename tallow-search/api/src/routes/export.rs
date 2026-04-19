use axum::{Router, routing::{post, get}, Json, extract::{State, Path, Extension}};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};
use sqlx_core::query::query;
use sqlx_core::row::Row;

use uuid::Uuid;
use chrono::{DateTime, Utc};

use crate::auth::AuthUser;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct ExportRequest {
    pub format: String,
    pub title: Option<String>,
}

#[derive(Serialize)]
pub struct ExportResponse {
    pub id: Uuid,
    pub format: String,
    pub file_size: i64,
    pub file_path: String,
    pub created_at: DateTime<Utc>,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/jobs/{id}/export", post(create_export))
        .route("/exports/{id}/download", get(download_export))
        .route("/exports/recent", get(recent_exports))
}

async fn recent_exports(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
) -> Result<Json<Vec<ExportResponse>>, StatusCode> {
    let rows = query(
        "SELECT id, format, file_size, file_path, created_at
         FROM exports WHERE user_id = $1
         ORDER BY created_at DESC LIMIT 20"
    )
        .bind(user.id)
        .fetch_all(&state.pg)
        .await
        .map_err(|e| { tracing::error!("recent exports: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let exports: Vec<ExportResponse> = rows.iter().filter_map(|r| {
        Some(ExportResponse {
            id: r.try_get("id").ok()?,
            format: r.try_get("format").ok()?,
            file_size: r.try_get("file_size").unwrap_or(0),
            file_path: r.try_get("file_path").ok()?,
            created_at: r.try_get("created_at").ok()?,
        })
    }).collect();

    Ok(Json(exports))
}

async fn create_export(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(job_id): Path<Uuid>,
    Json(body): Json<ExportRequest>,
) -> Result<Json<ExportResponse>, StatusCode> {
    let fmt = body.format.to_lowercase();
    if fmt != "csv" && fmt != "json" {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Verify job belongs to user
    let job_row = query("SELECT id FROM jobs WHERE id = $1 AND user_id = $2")
        .bind(job_id)
        .bind(user.id)
        .fetch_optional(&state.pg)
        .await
        .map_err(|e| { tracing::error!("export job lookup: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    if job_row.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }

    // Fetch all extracted JSONB from scrape_results
    let rows = query("SELECT extracted FROM scrape_results WHERE job_id = $1 AND extracted IS NOT NULL")
        .bind(job_id)
        .fetch_all(&state.pg)
        .await
        .map_err(|e| { tracing::error!("export fetch results: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let records: Vec<serde_json::Value> = rows.iter()
        .filter_map(|r| r.try_get::<serde_json::Value, _>("extracted").ok())
        .collect();

    // Generate file
    let (file_bytes, extension) = generate_export_file(&records, &fmt)
        .map_err(|e| { tracing::error!("export generate: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let file_size = file_bytes.len() as i64;
    let title_slug = body.title.as_deref().unwrap_or("export");
    let title_slug = title_slug.replace(|c: char| !c.is_alphanumeric() && c != '-' && c != '_', "_");
    let file_name = format!("{title_slug}_{job_id}.{extension}");

    // Ensure directory exists
    std::fs::create_dir_all("data/exports").map_err(|e| {
        tracing::error!("create exports dir: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let file_path = format!("data/exports/{file_name}");
    std::fs::write(&file_path, &file_bytes).map_err(|e| {
        tracing::error!("write export file: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    // Insert export record
    let row = query(
        "INSERT INTO exports (job_id, user_id, format, file_path, file_size) VALUES ($1, $2, $3, $4, $5) RETURNING id, created_at"
    )
        .bind(job_id)
        .bind(user.id)
        .bind(&fmt)
        .bind(&file_path)
        .bind(file_size)
        .fetch_one(&state.pg)
        .await
        .map_err(|e| { tracing::error!("insert export: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let id: Uuid = row.try_get("id").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let created_at: DateTime<Utc> = row.try_get("created_at").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(ExportResponse { id, format: fmt, file_size, file_path, created_at }))
}

async fn download_export(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(export_id): Path<Uuid>,
) -> Result<impl IntoResponse, StatusCode> {
    let row = query("SELECT file_path, format FROM exports WHERE id = $1 AND user_id = $2")
        .bind(export_id)
        .bind(user.id)
        .fetch_optional(&state.pg)
        .await
        .map_err(|e| { tracing::error!("download lookup: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let row = row.ok_or(StatusCode::NOT_FOUND)?;
    let file_path: String = row.try_get("file_path").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let format: String = row.try_get("format").map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let bytes = std::fs::read(&file_path).map_err(|e| {
        tracing::error!("read export file: {e}");
        StatusCode::NOT_FOUND
    })?;

    let file_name = file_path.rsplit('/').next().unwrap_or("export");
    let content_type = match format.as_str() {
        "csv" => "text/csv; charset=utf-8",
        "json" => "application/json",
        _ => "application/octet-stream",
    };

    Ok((
        [
            (axum::http::header::CONTENT_TYPE, content_type.to_string()),
            (axum::http::header::CONTENT_DISPOSITION, format!("attachment; filename=\"{file_name}\"")),
        ],
        bytes,
    ))
}

pub fn generate_export_file(records: &[serde_json::Value], fmt: &str) -> anyhow::Result<(Vec<u8>, &'static str)> {
    match fmt {
        "csv" => {
            let mut buf = Vec::new();
            // UTF-8 BOM
            buf.extend_from_slice(&[0xEF, 0xBB, 0xBF]);

            // Auto-detect headers from first record's keys
            let headers: Vec<String> = if let Some(first) = records.first() {
                if let Some(obj) = first.as_object() {
                    obj.keys().cloned().collect()
                } else {
                    vec!["value".to_string()]
                }
            } else {
                return Ok((buf, "csv"));
            };

            let mut wtr = csv::Writer::from_writer(&mut buf);
            wtr.write_record(&headers)?;

            for record in records {
                let row: Vec<String> = if let Some(obj) = record.as_object() {
                    headers.iter().map(|h| {
                        match obj.get(h) {
                            Some(serde_json::Value::String(s)) => s.clone(),
                            Some(serde_json::Value::Null) => String::new(),
                            Some(v) => v.to_string(),
                            None => String::new(),
                        }
                    }).collect()
                } else {
                    vec![record.to_string()]
                };
                wtr.write_record(&row)?;
            }
            wtr.flush()?;
            drop(wtr);
            Ok((buf, "csv"))
        }
        "json" => {
            let json = serde_json::to_vec_pretty(records)?;
            Ok((json, "json"))
        }
        _ => anyhow::bail!("unsupported format: {fmt}"),
    }
}
