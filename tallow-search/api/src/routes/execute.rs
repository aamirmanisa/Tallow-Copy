use axum::{Router, routing::post, Json, extract::{State, Path, Extension}};
use axum::http::StatusCode;
use serde::Serialize;
use sqlx_core::query::query;
use sqlx_core::row::Row;
use uuid::Uuid;
use std::collections::HashMap;

use crate::auth::AuthUser;
use crate::engine::analyze_response;
use crate::models::JobProgress;
use crate::proxy::build_proxied_client;
use crate::state::AppState;

#[derive(Serialize)]
pub struct StartResponse {
    pub job_id: Uuid,
    pub status: String,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/jobs/{id}/start", post(start_job))
        .route("/jobs/{id}/stop", post(stop_job))
}

async fn start_job(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(job_id): Path<Uuid>,
) -> Result<Json<StartResponse>, StatusCode> {
    // Validate ownership and status
    let row = query("SELECT status, config, total_urls FROM jobs WHERE id = $1 AND user_id = $2")
        .bind(job_id)
        .bind(user.id)
        .fetch_optional(&state.pg)
        .await
        .map_err(|e| { tracing::error!("start_job lookup: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    let row = row.ok_or(StatusCode::NOT_FOUND)?;
    let status: String = row.try_get("status").unwrap_or_default();

    if status == "running" {
        return Err(StatusCode::CONFLICT);
    }

    let config: serde_json::Value = row.try_get("config").unwrap_or(serde_json::Value::Object(Default::default()));

    // Set status=running
    query("UPDATE jobs SET status = 'running', started_at = now() WHERE id = $1")
        .bind(job_id)
        .execute(&state.pg)
        .await
        .map_err(|e| { tracing::error!("start_job update: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    // Spawn the job runner
    let state_clone = state.clone();
    tokio::spawn(async move {
        if let Err(e) = run_job(state_clone, job_id, config).await {
            tracing::error!("job {job_id} failed: {e}");
        }
    });

    Ok(Json(StartResponse { job_id, status: "running".to_string() }))
}

async fn stop_job(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Path(job_id): Path<Uuid>,
) -> Result<Json<StartResponse>, StatusCode> {
    let result = query("UPDATE jobs SET status = 'paused' WHERE id = $1 AND user_id = $2 AND status = 'running'")
        .bind(job_id)
        .bind(user.id)
        .execute(&state.pg)
        .await
        .map_err(|e| { tracing::error!("stop_job: {e}"); StatusCode::INTERNAL_SERVER_ERROR })?;

    if result.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }

    Ok(Json(StartResponse { job_id, status: "paused".to_string() }))
}

async fn run_job(state: AppState, job_id: Uuid, config: serde_json::Value) -> anyhow::Result<()> {
    let urls: Vec<String> = config.get("urls")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
        .unwrap_or_default();

    let rate_delay_ms: u64 = config.get("rate_delay_ms")
        .and_then(|v| v.as_u64())
        .unwrap_or(500);

    let total = urls.len() as i64;
    let client = build_proxied_client(&state.config);
    let mut completed: i64 = 0;
    let mut failed: i64 = 0;
    let start_time = std::time::Instant::now();

    for url in &urls {
        // Check if job was stopped
        let status_row = query("SELECT status FROM jobs WHERE id = $1")
            .bind(job_id)
            .fetch_optional(&state.pg)
            .await?;

        if let Some(sr) = status_row {
            let current_status: String = sr.try_get("status").unwrap_or_default();
            if current_status != "running" {
                tracing::info!("job {job_id} stopped (status={current_status})");
                return Ok(());
            }
        }

        let fetch_start = std::time::Instant::now();
        let result = client.get(url).send().await;
        let latency_ms = fetch_start.elapsed().as_millis() as i64;

        match result {
            Ok(resp) => {
                let status_code = resp.status().as_u16() as i32;
                let headers: HashMap<String, String> = resp.headers().iter()
                    .map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
                    .collect();

                let body_text = resp.text().await.unwrap_or_default();

                // Compute body hash
                use sha2::{Sha256, Digest};
                let body_hash = hex::encode(Sha256::digest(body_text.as_bytes()));

                // Run analysis for vendor
                let analysis = analyze_response(url, status_code as u16, &headers, &body_text);
                let vendor = analysis.vendors.first().map(|v| v.name.clone());

                // Insert scrape_result
                query(
                    "INSERT INTO scrape_results (job_id, url, status_code, body_hash, vendor, latency_ms, proxy_used) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7)"
                )
                    .bind(job_id)
                    .bind(url)
                    .bind(status_code)
                    .bind(&body_hash)
                    .bind(&vendor)
                    .bind(latency_ms)
                    .bind(&state.config.proxy_url)
                    .execute(&state.pg)
                    .await?;

                completed += 1;
            }
            Err(e) => {
                tracing::warn!("job {job_id} fetch error for {url}: {e}");

                query(
                    "INSERT INTO scrape_results (job_id, url, status_code, latency_ms) \
                     VALUES ($1, $2, NULL, $3)"
                )
                    .bind(job_id)
                    .bind(url)
                    .bind(latency_ms)
                    .execute(&state.pg)
                    .await?;

                failed += 1;
            }
        }

        // Update job progress
        query("UPDATE jobs SET completed_urls = $1, failed_urls = $2 WHERE id = $3")
            .bind((completed + failed) as i32)
            .bind(failed as i32)
            .execute(&state.pg)
            .await?;

        // Broadcast progress
        let elapsed_secs = start_time.elapsed().as_secs_f64().max(0.001);
        let done = completed + failed;
        let rate = done as f64 / elapsed_secs;
        let remaining = total - done;
        let eta = if rate > 0.0 { Some((remaining as f64 / rate) as i64) } else { None };

        let progress = JobProgress {
            job_id,
            status: "running".to_string(),
            total,
            completed,
            failed,
            percent: if total > 0 { done as f64 / total as f64 * 100.0 } else { 0.0 },
            current_url: Some(url.clone()),
            vendor: None,
            rate_per_sec: rate,
            eta_seconds: eta,
            log_line: Some(format!("fetched {url} in {latency_ms}ms")),
        };
        let _ = state.progress_tx.send(progress);

        // Rate limit
        if rate_delay_ms > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(rate_delay_ms)).await;
        }
    }

    // Mark completed
    query("UPDATE jobs SET status = 'completed', completed_at = now() WHERE id = $1")
        .bind(job_id)
        .execute(&state.pg)
        .await?;

    // Final progress broadcast
    let _ = state.progress_tx.send(JobProgress {
        job_id,
        status: "completed".to_string(),
        total,
        completed,
        failed,
        percent: 100.0,
        current_url: None,
        vendor: None,
        rate_per_sec: 0.0,
        eta_seconds: Some(0),
        log_line: Some("job completed".to_string()),
    });

    tracing::info!("job {job_id} completed: {completed} ok, {failed} failed");
    Ok(())
}
