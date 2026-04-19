use axum::{Router, routing::post, Json, extract::{State, Path, Extension}};
use axum::http::StatusCode;
use serde::Serialize;
use sqlx_core::query::query;
use sqlx_core::row::Row;
use uuid::Uuid;
use std::collections::HashMap;

use crate::auth::AuthUser;
use crate::engine::{analyze_response, extract_data, hash_data};
use crate::models::JobProgress;
use crate::proxy::build_proxied_client;
use crate::state::AppState;

// ---------------------------------------------------------------------------
// Fix 1: Chrome UA rotation + realistic headers for stealth fetching
// ---------------------------------------------------------------------------
const CHROME_USER_AGENTS: &[&str] = &[
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36",
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36",
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/129.0.0.0 Safari/537.36",
];

fn pick_ua(index: usize) -> &'static str {
    CHROME_USER_AGENTS[index % CHROME_USER_AGENTS.len()]
}

/// Build a request with stealth headers appropriate for the given level.
fn build_stealth_request(
    client: &reqwest::Client,
    url: &str,
    level: &str,
    request_index: usize,
) -> reqwest::RequestBuilder {
    let ua = pick_ua(request_index);
    let mut rb = client.get(url).header("User-Agent", ua);

    // L3+ gets the full realistic header set
    if level.starts_with("L3") || level.starts_with("L4") || level.starts_with("L5") {
        rb = rb
            .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,image/apng,*/*;q=0.8")
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("Accept-Encoding", "gzip, deflate, br")
            .header("Sec-Fetch-Dest", "document")
            .header("Sec-Fetch-Mode", "navigate")
            .header("Sec-Fetch-Site", "none")
            .header("Sec-Fetch-User", "?1")
            .header("Sec-Ch-Ua", "\"Chromium\";v=\"131\", \"Not_A Brand\";v=\"24\"")
            .header("Sec-Ch-Ua-Mobile", "?0")
            .header("Sec-Ch-Ua-Platform", "\"Windows\"")
            .header("Upgrade-Insecure-Requests", "1")
            .header("Cache-Control", "max-age=0");
    } else {
        // L1/L2 still rotate UA but add minimal headers
        rb = rb
            .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
            .header("Accept-Language", "en-US,en;q=0.9");
    }

    rb
}

/// Weibull-like random delay: base * random(0.5, 1.5)
fn stealth_delay_ms(base_ms: u64) -> u64 {
    use rand::Rng;
    let mut rng = rand::rng();
    let factor: f64 = rng.random_range(0.5..1.5);
    (base_ms as f64 * factor) as u64
}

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

    // Spawn the job runner — pass user_id for webhooks + alerts
    let state_clone = state.clone();
    let user_id = user.id;
    tokio::spawn(async move {
        if let Err(e) = run_job(state_clone, job_id, user_id, config).await {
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

async fn run_job(state: AppState, job_id: Uuid, user_id: Uuid, config: serde_json::Value) -> anyhow::Result<()> {
    let urls: Vec<String> = config.get("urls")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
        .unwrap_or_default();

    let rate_delay_ms: u64 = config.get("rate_delay_ms")
        .and_then(|v| v.as_u64())
        .unwrap_or(500);

    let level: String = config.get("level")
        .and_then(|v| v.as_str())
        .unwrap_or("L2Standard")
        .to_string();

    let job_name: String = config.get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("unnamed")
        .to_string();

    let total = urls.len() as i64;
    let client = build_proxied_client(&state.config);
    let mut completed: i64 = 0;
    let mut failed: i64 = 0;
    let mut cur_vendor: Option<String> = None;
    let mut cur_extraction_fields: u64 = 0;
    let start_time = std::time::Instant::now();

    for (req_index, url) in urls.iter().enumerate() {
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

        // Fix 1: Use stealth request builder with UA rotation + realistic headers
        let fetch_start = std::time::Instant::now();
        let result = build_stealth_request(&client, url, &level, req_index)
            .send()
            .await;
        let latency_ms = fetch_start.elapsed().as_millis() as i64;

        match result {
            Ok(resp) => {
                let status_code = resp.status().as_u16() as i32;
                let headers: HashMap<String, String> = resp.headers().iter()
                    .map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
                    .collect();

                let body_text = resp.text().await.unwrap_or_default();

                // Compute body hash (BLAKE3)
                let body_hash = hash_data(body_text.as_bytes());

                // Run analysis for vendor detection
                let analysis = analyze_response(url, status_code as u16, &headers, &body_text);
                let vendor = analysis.vendors.first().map(|v| v.name.clone());

                // Extract structured data from HTML
                let extracted = extract_data(&body_text, url);
                let extraction_fields = extracted.get("field_count")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);

                // Insert scrape_result with extracted data
                let insert_row = query(
                    "INSERT INTO scrape_results (job_id, url, status_code, body_hash, vendor, latency_ms, proxy_used, extracted, level) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id"
                )
                    .bind(job_id)
                    .bind(url)
                    .bind(status_code)
                    .bind(&body_hash)
                    .bind(&vendor)
                    .bind(latency_ms)
                    .bind(&state.config.proxy_url)
                    .bind(&extracted)
                    .bind(&level)
                    .fetch_one(&state.pg)
                    .await?;

                // Index into Meilisearch
                if let Some(ref meili) = state.meili {
                    let result_id: Uuid = insert_row.try_get("id").unwrap_or_default();
                    let title = extracted.get("title")
                        .and_then(|t| t.as_str())
                        .unwrap_or("");
                    let doc = serde_json::json!({
                        "id": result_id.to_string(),
                        "job_id": job_id.to_string(),
                        "url": url,
                        "title": title,
                        "extracted_text": serde_json::to_string(&extracted).unwrap_or_default(),
                        "vendor": vendor.clone().unwrap_or_default(),
                        "status_code": status_code,
                        "level": level,
                        "latency_ms": latency_ms,
                        "created_at": chrono::Utc::now().to_rfc3339(),
                    });
                    let index = meili.index("scrape_results");
                    index.add_documents(&[doc], Some("id")).await.ok();
                }

                // -----------------------------------------------------------
                // Fix 4: Evaluate price alerts after each successful scrape
                // -----------------------------------------------------------
                evaluate_price_alerts(&state, user_id, job_id, url, &extracted).await;

                completed += 1;
                cur_vendor = vendor.clone();
                cur_extraction_fields = extraction_fields;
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

        // Fix 5: completed_urls counts only successes, not completed+failed
        query("UPDATE jobs SET completed_urls = $1, failed_urls = $2 WHERE id = $3")
            .bind(completed as i32)
            .bind(failed as i32)
            .execute(&state.pg)
            .await?;

        // Broadcast progress
        let elapsed_secs = start_time.elapsed().as_secs_f64().max(0.001);
        let done = completed + failed;
        let rate = done as f64 / elapsed_secs;
        let remaining = total - done;
        let eta = if rate > 0.0 { Some((remaining as f64 / rate) as i64) } else { None };

        let vendor_tag = cur_vendor.as_deref().unwrap_or("none");
        let log_line = format!(
            "fetched {url} in {latency_ms}ms | vendor={vendor_tag} extracted={cur_extraction_fields} level={level}"
        );

        let progress = JobProgress {
            job_id,
            status: "running".to_string(),
            total,
            completed,
            failed,
            percent: if total > 0 { done as f64 / total as f64 * 100.0 } else { 0.0 },
            current_url: Some(url.clone()),
            vendor: cur_vendor.clone(),
            rate_per_sec: rate,
            eta_seconds: eta,
            log_line: Some(log_line),
        };
        let _ = state.progress_tx.send(progress);

        // Fix 1: Stealth delay — Weibull-like jitter for L3+, flat for L1/L2
        if rate_delay_ms > 0 {
            let delay = if level.starts_with("L3") || level.starts_with("L4") || level.starts_with("L5") {
                stealth_delay_ms(rate_delay_ms)
            } else {
                rate_delay_ms
            };
            tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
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

    // -------------------------------------------------------------------
    // Fix 3: Fire webhook on job completion
    // -------------------------------------------------------------------
    fire_completion_webhook(&state, user_id, job_id, &job_name, completed, failed).await;

    Ok(())
}

// ---------------------------------------------------------------------------
// Fix 3 helper: POST webhook on job completion
// ---------------------------------------------------------------------------
async fn fire_completion_webhook(
    state: &AppState,
    user_id: Uuid,
    job_id: Uuid,
    job_name: &str,
    completed: i64,
    failed: i64,
) {
    let row = match query("SELECT webhook_url, webhook_events FROM user_settings WHERE user_id = $1")
        .bind(user_id)
        .fetch_optional(&state.pg)
        .await
    {
        Ok(Some(r)) => r,
        Ok(None) => return,
        Err(e) => {
            tracing::warn!("webhook lookup failed for user {user_id}: {e}");
            return;
        }
    };

    let webhook_url: String = row.try_get("webhook_url").unwrap_or_default();
    let webhook_events: Vec<String> = row.try_get("webhook_events").unwrap_or_default();

    if webhook_url.is_empty() {
        return;
    }

    if !webhook_events.iter().any(|e| e == "job_complete") {
        return;
    }

    let payload = serde_json::json!({
        "event": "job_complete",
        "job_id": job_id,
        "name": job_name,
        "status": "completed",
        "completed_urls": completed,
        "failed_urls": failed,
        "timestamp": chrono::Utc::now().to_rfc3339(),
    });

    let client = build_proxied_client(&state.config);
    match client
        .post(&webhook_url)
        .json(&payload)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
    {
        Ok(resp) => {
            tracing::info!(
                "webhook fired for job {job_id} -> {} (HTTP {})",
                webhook_url,
                resp.status()
            );
        }
        Err(e) => {
            tracing::warn!("webhook POST failed for job {job_id}: {e}");
        }
    }
}

// ---------------------------------------------------------------------------
// Fix 4 helper: Evaluate price alerts after each scrape result
// ---------------------------------------------------------------------------
async fn evaluate_price_alerts(
    state: &AppState,
    user_id: Uuid,
    job_id: Uuid,
    url: &str,
    extracted: &serde_json::Value,
) {
    // Try to find a price in the extracted data
    let price = extracted.get("price")
        .and_then(|v| v.as_f64())
        .or_else(|| {
            // Also check nested fields for price-like keys
            extracted.as_object().and_then(|obj| {
                for key in ["price", "sale_price", "current_price", "amount"] {
                    if let Some(v) = obj.get(key).and_then(|v| v.as_f64()) {
                        return Some(v);
                    }
                }
                None
            })
        });

    let price = match price {
        Some(p) => p,
        None => return, // no price field, nothing to alert on
    };

    // Load alert configs for this user
    let row = match query("SELECT alert_configs FROM user_settings WHERE user_id = $1")
        .bind(user_id)
        .fetch_optional(&state.pg)
        .await
    {
        Ok(Some(r)) => r,
        _ => return,
    };

    let configs_val: serde_json::Value = row.try_get("alert_configs").unwrap_or(serde_json::json!([]));
    let configs: Vec<crate::routes::alerts::AlertConfig> = match serde_json::from_value(configs_val) {
        Ok(c) => c,
        Err(_) => return,
    };

    for alert in &configs {
        if !alert.enabled {
            continue;
        }

        let threshold = match alert.threshold {
            Some(t) => t,
            None => continue,
        };

        let triggered = match alert.condition.as_str() {
            "below" | "price_below" => price < threshold,
            "above" | "price_above" => price > threshold,
            _ => false,
        };

        if triggered {
            tracing::info!(
                "ALERT triggered: \"{}\" — price {:.2} {} threshold {:.2} | job={} url={}",
                alert.name, price, alert.condition, threshold, job_id, url
            );

            // Fire webhook notification for the alert if configured
            let wh_row = query("SELECT webhook_url, webhook_events FROM user_settings WHERE user_id = $1")
                .bind(user_id)
                .fetch_optional(&state.pg)
                .await;

            if let Ok(Some(wr)) = wh_row {
                let wh_url: String = wr.try_get("webhook_url").unwrap_or_default();
                let wh_events: Vec<String> = wr.try_get("webhook_events").unwrap_or_default();

                if !wh_url.is_empty() && wh_events.iter().any(|e| e == "price_alert" || e == "alert") {
                    let payload = serde_json::json!({
                        "event": "price_alert",
                        "alert_name": alert.name,
                        "condition": alert.condition,
                        "threshold": threshold,
                        "actual_price": price,
                        "url": url,
                        "job_id": job_id,
                        "timestamp": chrono::Utc::now().to_rfc3339(),
                    });

                    let client = build_proxied_client(&state.config);
                    if let Err(e) = client
                        .post(&wh_url)
                        .json(&payload)
                        .timeout(std::time::Duration::from_secs(10))
                        .send()
                        .await
                    {
                        tracing::warn!("price alert webhook failed: {e}");
                    }
                }
            }
        }
    }
}
