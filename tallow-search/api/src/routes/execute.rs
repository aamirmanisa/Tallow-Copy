use axum::{Router, routing::post, Json, extract::{State, Path, Extension}};
use axum::http::StatusCode;
use serde::Serialize;
use sqlx_core::query::query;
use sqlx_core::row::Row;
use uuid::Uuid;
use std::collections::HashMap;

use crate::auth::AuthUser;
use crate::engine::{analyze_response, extract_data, hash_data, encrypt_data};
use crate::models::JobProgress;
use crate::proxy::build_proxied_client;
use crate::state::AppState;

/// Generate a deterministic 384-dimensional pseudo-embedding from text.
/// Uses a hash-based approach: split text into overlapping shingles, hash each
/// with different seeds, and normalize. This gives consistent vectors that
/// capture token-level similarity without loading a model.
pub fn pseudo_embedding(text: &str) -> Vec<f32> {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    const DIMS: usize = 384;
    let mut vec = vec![0.0f32; DIMS];
    let text_lower = text.to_lowercase();
    let words: Vec<&str> = text_lower.split_whitespace().collect();

    if words.is_empty() {
        return vec;
    }

    // Hash individual words and bigrams into the vector dimensions
    for (i, word) in words.iter().enumerate() {
        let mut hasher = DefaultHasher::new();
        word.hash(&mut hasher);
        let h = hasher.finish();
        let dim = (h as usize) % DIMS;
        vec[dim] += 1.0;

        // Bigrams for context
        if i + 1 < words.len() {
            let mut hasher2 = DefaultHasher::new();
            (word, words[i + 1]).hash(&mut hasher2);
            let h2 = hasher2.finish();
            let dim2 = (h2 as usize) % DIMS;
            vec[dim2] += 0.5;
        }
    }

    // L2 normalize
    let norm: f32 = vec.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for v in &mut vec {
            *v /= norm;
        }
    }

    vec
}

// Tallow engine intelligence modules
use tallow::browser::retry_intelligence::RetryIntelligence;
use tallow::browser::dlq::{DeadLetter, FailureCategory};
use tallow::browser::perf_engine::UrlDedup;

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

// ---------------------------------------------------------------------------
// Shopify API detection + URL expansion
// ---------------------------------------------------------------------------
fn is_shopify_api_url(url: &str) -> bool {
    url.contains("/products.json") || url.contains("/collections.json") || url.contains("/pages.json")
}

fn extract_shopify_domain(url: &str) -> Option<String> {
    let without_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let domain = without_scheme.split('/').next().unwrap_or("");
    if domain.is_empty() { None } else { Some(domain.to_string()) }
}

fn expand_shopify_urls(base_domain: &str) -> Vec<String> {
    let mut urls = vec![];
    for page in 1..=10 {
        urls.push(format!("https://{}/products.json?limit=250&page={}", base_domain, page));
    }
    urls.push(format!("https://{}/collections.json", base_domain));
    urls.push(format!("https://{}/pages.json", base_domain));
    urls
}

/// Extract domain from URL for retry intelligence tracking.
fn domain_from_url(url: &str) -> String {
    let without_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    without_scheme
        .split('/')
        .next()
        .unwrap_or(without_scheme)
        .split(':')
        .next()
        .unwrap_or(without_scheme)
        .to_string()
}

/// Helper: get current epoch seconds for DeadLetter timestamps.
fn epoch_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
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
    let mut urls: Vec<String> = config.get("urls")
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

    // -----------------------------------------------------------------------
    // Upgrade 1: Smart Shopify API detection — expand URLs if Shopify detected
    // -----------------------------------------------------------------------
    let mut shopify_domains: Vec<String> = Vec::new();
    for url in &urls {
        if is_shopify_api_url(url) {
            if let Some(domain) = extract_shopify_domain(url) {
                if !shopify_domains.contains(&domain) {
                    shopify_domains.push(domain);
                }
            }
        }
    }
    // If any URL is a Shopify API URL, expand to full paginated product/collection/page URLs
    if !shopify_domains.is_empty() {
        let mut expanded: Vec<String> = Vec::new();
        for domain in &shopify_domains {
            expanded.extend(expand_shopify_urls(domain));
        }
        // Keep non-Shopify URLs and add expanded Shopify URLs
        let non_shopify: Vec<String> = urls.iter()
            .filter(|u| !is_shopify_api_url(u))
            .cloned()
            .collect();
        urls = non_shopify;
        urls.extend(expanded);
    }

    let mut total = urls.len() as i64;

    // Update total_urls in DB to reflect expanded URLs
    query("UPDATE jobs SET total_urls = $1 WHERE id = $2")
        .bind(total as i32)
        .bind(job_id)
        .execute(&state.pg)
        .await?;

    let client = build_proxied_client(&state.config);
    let mut completed: i64 = 0;
    let mut failed: i64 = 0;
    let mut cur_vendor: Option<String> = None;
    let mut cur_extraction_fields: u64 = 0;
    let start_time = std::time::Instant::now();

    // -----------------------------------------------------------------------
    // Tallow Engine: Retry Intelligence + Bloom Filter URL Dedup
    // -----------------------------------------------------------------------
    let mut retry_intel = RetryIntelligence::new();
    let url_dedup = UrlDedup::new(total.max(1000) as usize, 0.01);
    let proxy_tag = if state.config.proxy_url.is_empty() { "direct".to_string() } else { state.config.proxy_url.clone() };

    let mut req_index: usize = 0;
    let mut url_idx: usize = 0;

    while url_idx < urls.len() {
        let url = urls[url_idx].clone();
        url_idx += 1;

        // Bloom filter dedup — skip URLs already scraped in this job
        if url_dedup.check_and_mark(&url) {
            tracing::debug!("job {job_id} dedup skip: {url}");
            continue;
        }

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

        // Use stealth request builder with UA rotation + realistic headers
        let fetch_start = std::time::Instant::now();
        let result = build_stealth_request(&client, &url, &level, req_index)
            .send()
            .await;
        let latency_ms = fetch_start.elapsed().as_millis() as i64;
        req_index += 1;

        match result {
            Ok(resp) => {
                let status_code = resp.status().as_u16() as i32;
                let headers: HashMap<String, String> = resp.headers().iter()
                    .map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
                    .collect();

                let content_type = headers.get("content-type")
                    .map(|s| s.as_str())
                    .unwrap_or("");

                let body_text = resp.text().await.unwrap_or_default();

                // -----------------------------------------------------------
                // Upgrade 1: JSON response handling (Shopify API)
                // -----------------------------------------------------------
                if content_type.contains("application/json") {
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&body_text) {
                        // Shopify products.json response
                        if let Some(products) = json.get("products").and_then(|p| p.as_array()) {
                            // Stop paginating when empty
                            if products.is_empty() {
                                // Remove remaining pagination URLs for this domain
                                if let Some(domain) = extract_shopify_domain(&url) {
                                    let prefix = format!("https://{}/products.json", domain);
                                    let idx = url_idx;
                                    urls = urls.into_iter().enumerate()
                                        .filter(|(i, u)| *i < idx || !u.starts_with(&prefix))
                                        .map(|(_, u)| u)
                                        .collect();
                                    // Recalculate total
                                    total = urls.len() as i64;
                                }
                                // Update progress
                                query("UPDATE jobs SET total_urls = $1, completed_urls = $2, failed_urls = $3 WHERE id = $4")
                                    .bind(total as i32)
                                    .bind(completed as i32)
                                    .bind(failed as i32)
                                    .bind(job_id)
                                    .execute(&state.pg)
                                    .await?;

                                // Stealth delay
                                if rate_delay_ms > 0 {
                                    let delay = if level.starts_with("L3") || level.starts_with("L4") || level.starts_with("L5") {
                                        stealth_delay_ms(rate_delay_ms)
                                    } else {
                                        rate_delay_ms
                                    };
                                    tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
                                }
                                continue;
                            }

                            // Tallow Engine: record success for the Shopify API page fetch
                            retry_intel.record_success(
                                &domain_from_url(&url), &proxy_tag,
                                latency_ms as u64, &level,
                                Some(pick_ua(req_index.saturating_sub(1))),
                            );

                            for product in products {
                                let product_title = product.get("title")
                                    .and_then(|t| t.as_str())
                                    .unwrap_or("Untitled");
                                let product_handle = product.get("handle")
                                    .and_then(|h| h.as_str())
                                    .unwrap_or("");
                                let product_url = if let Some(domain) = extract_shopify_domain(&url) {
                                    format!("https://{}/products/{}", domain, product_handle)
                                } else {
                                    url.clone()
                                };

                                let extracted = serde_json::json!({
                                    "title": product_title,
                                    "handle": product_handle,
                                    "price": product.get("variants")
                                        .and_then(|v| v.as_array())
                                        .and_then(|v| v.first())
                                        .and_then(|v| v.get("price"))
                                        .and_then(|p| p.as_str()),
                                    "vendor": product.get("vendor"),
                                    "product_type": product.get("product_type"),
                                    "tags": product.get("tags"),
                                    "images": product.get("images")
                                        .and_then(|i| i.as_array())
                                        .map(|imgs| imgs.iter()
                                            .filter_map(|i| i.get("src").and_then(|s| s.as_str()))
                                            .collect::<Vec<_>>()),
                                    "variants": product.get("variants"),
                                    "body_html": product.get("body_html"),
                                    "created_at": product.get("created_at"),
                                    "updated_at": product.get("updated_at"),
                                    "field_count": 11,
                                    "source": "shopify_api",
                                    "source_url": url,
                                });

                                let body_hash = hash_data(product.to_string().as_bytes());

                                // Upgrade 2: 5-layer encryption
                                let encrypted = encrypt_data(
                                    serde_json::to_string(&extracted).unwrap_or_default().as_bytes()
                                );

                                let vendor_str: Option<String> = product.get("vendor")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string());

                                query(
                                    "INSERT INTO scrape_results (job_id, url, status_code, body_hash, vendor, latency_ms, proxy_used, extracted, level, encrypted_data) \
                                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)"
                                )
                                    .bind(job_id)
                                    .bind(&product_url)
                                    .bind(status_code)
                                    .bind(&body_hash)
                                    .bind(&vendor_str)
                                    .bind(latency_ms)
                                    .bind(&state.config.proxy_url)
                                    .bind(&extracted)
                                    .bind(&level)
                                    .bind(&encrypted)
                                    .execute(&state.pg)
                                    .await.ok();

                                // Insert price history if price is present
                                if let Some(price_str) = extracted.get("price").and_then(|v| v.as_str()) {
                                    if let Some(cents) = super::price_history::parse_price_to_cents(price_str) {
                                        super::price_history::insert_price_point(
                                            &state.pg,
                                            &product_url,
                                            Some(product_title),
                                            cents,
                                            vendor_str.as_deref(),
                                        ).await;
                                    }
                                }

                                // Detect changes (snapshots + change events)
                                super::changes::detect_changes(&state.pg, &product_url, &body_hash, &extracted).await;

                                // Evaluate price alerts for each product
                                evaluate_price_alerts(&state, user_id, job_id, &product_url, &extracted).await;

                                completed += 1;
                                cur_vendor = vendor_str;
                                cur_extraction_fields = 11;
                            }

                            // Update total dynamically — each product counts as one
                            total = total.max(completed + failed + (urls.len() as i64 - url_idx as i64));

                            // Update progress
                            query("UPDATE jobs SET total_urls = $1, completed_urls = $2, failed_urls = $3 WHERE id = $4")
                                .bind(total as i32)
                                .bind(completed as i32)
                                .bind(failed as i32)
                                .bind(job_id)
                                .execute(&state.pg)
                                .await?;

                            // Broadcast progress
                            let elapsed_secs = start_time.elapsed().as_secs_f64().max(0.001);
                            let done = completed + failed;
                            let rate = done as f64 / elapsed_secs;
                            let remaining = total - done;
                            let eta = if rate > 0.0 { Some((remaining as f64 / rate) as i64) } else { None };

                            let vendor_tag = cur_vendor.as_deref().unwrap_or("shopify");
                            let product_count = products.len();
                            let log_line = format!(
                                "fetched {url} -> {product_count} products in {latency_ms}ms | vendor={vendor_tag} source=shopify_api level={level}"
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

                            // Stealth delay
                            if rate_delay_ms > 0 {
                                let delay = if level.starts_with("L3") || level.starts_with("L4") || level.starts_with("L5") {
                                    stealth_delay_ms(rate_delay_ms)
                                } else {
                                    rate_delay_ms
                                };
                                tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
                            }
                            continue;
                        }

                        // Shopify collections.json response
                        if let Some(collections) = json.get("collections").and_then(|c| c.as_array()) {
                            // Tallow Engine: record success for the collections page fetch
                            retry_intel.record_success(
                                &domain_from_url(&url), &proxy_tag,
                                latency_ms as u64, &level,
                                Some(pick_ua(req_index.saturating_sub(1))),
                            );

                            for collection in collections {
                                let coll_title = collection.get("title")
                                    .and_then(|t| t.as_str())
                                    .unwrap_or("Untitled");
                                let coll_handle = collection.get("handle")
                                    .and_then(|h| h.as_str())
                                    .unwrap_or("");
                                let coll_url = if let Some(domain) = extract_shopify_domain(&url) {
                                    format!("https://{}/collections/{}", domain, coll_handle)
                                } else {
                                    url.clone()
                                };

                                let extracted = serde_json::json!({
                                    "title": coll_title,
                                    "handle": coll_handle,
                                    "body_html": collection.get("body_html"),
                                    "image": collection.get("image"),
                                    "products_count": collection.get("products_count"),
                                    "field_count": 5,
                                    "source": "shopify_api",
                                    "source_url": url,
                                });

                                let body_hash = hash_data(collection.to_string().as_bytes());
                                let encrypted = encrypt_data(
                                    serde_json::to_string(&extracted).unwrap_or_default().as_bytes()
                                );

                                query(
                                    "INSERT INTO scrape_results (job_id, url, status_code, body_hash, vendor, latency_ms, proxy_used, extracted, level, encrypted_data) \
                                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)"
                                )
                                    .bind(job_id)
                                    .bind(&coll_url)
                                    .bind(status_code)
                                    .bind(&body_hash)
                                    .bind::<Option<&str>>(None)
                                    .bind(latency_ms)
                                    .bind(&state.config.proxy_url)
                                    .bind(&extracted)
                                    .bind(&level)
                                    .bind(&encrypted)
                                    .execute(&state.pg)
                                    .await.ok();

                                completed += 1;
                                cur_extraction_fields = 5;
                            }

                            // Update progress
                            query("UPDATE jobs SET completed_urls = $1, failed_urls = $2 WHERE id = $3")
                                .bind(completed as i32)
                                .bind(failed as i32)
                                .bind(job_id)
                                .execute(&state.pg)
                                .await?;

                            // Stealth delay
                            if rate_delay_ms > 0 {
                                let delay = if level.starts_with("L3") || level.starts_with("L4") || level.starts_with("L5") {
                                    stealth_delay_ms(rate_delay_ms)
                                } else {
                                    rate_delay_ms
                                };
                                tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
                            }
                            continue;
                        }
                    }
                }

                // -----------------------------------------------------------
                // Standard HTML response path
                // -----------------------------------------------------------

                // Compute body hash (BLAKE3)
                let body_hash = hash_data(body_text.as_bytes());

                // Run analysis for vendor detection
                let analysis = analyze_response(&url, status_code as u16, &headers, &body_text);
                let vendor = analysis.vendors.first().map(|v| v.name.clone());

                // Extract structured data from HTML
                let extracted = extract_data(&body_text, &url);
                let extraction_fields = extracted.get("field_count")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);

                // Upgrade 2: 5-layer encryption on every scrape result
                let encrypted = encrypt_data(body_text.as_bytes());

                // Insert scrape_result with extracted data + encrypted_data
                let insert_row = query(
                    "INSERT INTO scrape_results (job_id, url, status_code, body_hash, vendor, latency_ms, proxy_used, extracted, level, encrypted_data) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) RETURNING id"
                )
                    .bind(job_id)
                    .bind(&url)
                    .bind(status_code)
                    .bind(&body_hash)
                    .bind(&vendor)
                    .bind(latency_ms)
                    .bind(&state.config.proxy_url)
                    .bind(&extracted)
                    .bind(&level)
                    .bind(&encrypted)
                    .fetch_one(&state.pg)
                    .await?;

                // Insert price history for HTML-extracted prices
                {
                    let price_val = extracted.get("price")
                        .and_then(|v| {
                            // Handle both string prices ("$12.99") and numeric (12.99)
                            if let Some(s) = v.as_str() {
                                super::price_history::parse_price_to_cents(s)
                            } else if let Some(n) = v.as_f64() {
                                Some((n * 100.0).round() as i32)
                            } else {
                                None
                            }
                        });
                    if let Some(cents) = price_val {
                        let title = extracted.get("title")
                            .and_then(|t| t.as_str());
                        super::price_history::insert_price_point(
                            &state.pg,
                            &url,
                            title,
                            cents,
                            vendor.as_deref(),
                        ).await;
                    }
                }

                // Index into Meilisearch (with vector embedding for hybrid search)
                if let Some(ref meili) = state.meili {
                    let result_id: Uuid = insert_row.try_get("id").unwrap_or_default();
                    let title = extracted.get("title")
                        .and_then(|t| t.as_str())
                        .unwrap_or("");
                    let extracted_text = serde_json::to_string(&extracted).unwrap_or_default();

                    // Build embedding text from title + description + extracted
                    let embed_text = format!("{} {}", title, extracted_text);
                    let embedding = pseudo_embedding(&embed_text);

                    let doc = serde_json::json!({
                        "id": result_id.to_string(),
                        "job_id": job_id.to_string(),
                        "url": url,
                        "title": title,
                        "extracted_text": extracted_text,
                        "vendor": vendor.clone().unwrap_or_default(),
                        "status_code": status_code,
                        "level": level,
                        "latency_ms": latency_ms,
                        "created_at": chrono::Utc::now().to_rfc3339(),
                        "_vectors": {
                            "default": embedding
                        }
                    });
                    let index = meili.index("scrape_results");
                    index.add_documents(&[doc], Some("id")).await.ok();
                }

                // Detect changes (snapshots + change events)
                super::changes::detect_changes(&state.pg, &url, &body_hash, &extracted).await;

                // Evaluate price alerts after each successful scrape
                evaluate_price_alerts(&state, user_id, job_id, &url, &extracted).await;

                completed += 1;
                cur_vendor = vendor.clone();
                cur_extraction_fields = extraction_fields;

                // Tallow Engine: record success for retry intelligence learning
                retry_intel.record_success(
                    &domain_from_url(&url), &proxy_tag,
                    latency_ms as u64, &level,
                    Some(pick_ua(req_index.saturating_sub(1))),
                );
            }
            Err(e) => {
                let err_str = e.to_string();
                tracing::warn!("job {job_id} fetch error for {url}: {err_str}");

                // Tallow Engine: classify failure + intelligent retry
                let failure_type = retry_intel.classify_failure(
                    None, &HashMap::new(), "", &err_str,
                );
                let dl = DeadLetter {
                    id: format!("{job_id}-{url_idx}"),
                    job_type: "scrape".to_string(),
                    target: domain_from_url(&url),
                    url: url.clone(),
                    attempts: 1,
                    final_error: err_str.clone(),
                    last_http_status: None,
                    response_body_snippet: String::new(),
                    response_headers: HashMap::new(),
                    failed_at: epoch_now(),
                    reason_category: FailureCategory::NetworkError,
                };
                retry_intel.record_failure(&dl);
                let rec = retry_intel.recommend_retry(&dl);

                let retry_log = format!(
                    "RETRY_INTEL: {} | retry={} delay={}ms change_proxy={} escalate={} confidence={:.0}%%  --  {}",
                    failure_type.as_str(), rec.should_retry, rec.delay_ms,
                    rec.change_proxy, rec.upgrade_tier,
                    rec.confidence * 100.0, rec.reason,
                );
                tracing::info!("{retry_log}");

                // If retryable, wait the recommended delay and retry once
                if rec.should_retry && rec.suggested_max_retries > 0 {
                    tokio::time::sleep(std::time::Duration::from_millis(rec.delay_ms)).await;
                    let retry_result = build_stealth_request(&client, &url, &level, req_index)
                        .send()
                        .await;
                    req_index += 1;

                    if let Ok(retry_resp) = retry_result {
                        if retry_resp.status().is_success() {
                            let retry_latency = fetch_start.elapsed().as_millis() as i64;
                            let retry_body = retry_resp.text().await.unwrap_or_default();
                            let bh = hash_data(retry_body.as_bytes());
                            let enc = encrypt_data(retry_body.as_bytes());

                            query(
                                "INSERT INTO scrape_results (job_id, url, status_code, body_hash, latency_ms, proxy_used, level, encrypted_data) \
                                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"
                            )
                                .bind(job_id).bind(&url).bind(200i32).bind(&bh)
                                .bind(retry_latency).bind(&state.config.proxy_url)
                                .bind(&level).bind(&enc)
                                .execute(&state.pg).await?;

                            retry_intel.record_success(
                                &domain_from_url(&url), &proxy_tag,
                                retry_latency as u64, &level,
                                Some(pick_ua(req_index.saturating_sub(1))),
                            );
                            completed += 1;
                            tracing::info!("job {job_id} retry SUCCESS for {url}");

                            let elapsed_secs = start_time.elapsed().as_secs_f64().max(0.001);
                            let done = completed + failed;
                            let rate = done as f64 / elapsed_secs;
                            let remaining = total - done;
                            let eta = if rate > 0.0 { Some((remaining as f64 / rate) as i64) } else { None };
                            let _ = state.progress_tx.send(JobProgress {
                                job_id, status: "running".to_string(),
                                total, completed, failed,
                                percent: if total > 0 { done as f64 / total as f64 * 100.0 } else { 0.0 },
                                current_url: Some(url.clone()), vendor: cur_vendor.clone(),
                                rate_per_sec: rate, eta_seconds: eta,
                                log_line: Some(format!("RETRY OK: {url} | {retry_log}")),
                            });

                            query("UPDATE jobs SET completed_urls = $1, failed_urls = $2 WHERE id = $3")
                                .bind(completed as i32).bind(failed as i32).bind(job_id)
                                .execute(&state.pg).await?;

                            if rate_delay_ms > 0 {
                                let delay = if level.starts_with("L3") || level.starts_with("L4") || level.starts_with("L5") {
                                    stealth_delay_ms(rate_delay_ms)
                                } else { rate_delay_ms };
                                tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
                            }
                            continue;
                        }
                    }
                    tracing::warn!("job {job_id} retry also failed for {url}");
                }

                query(
                    "INSERT INTO scrape_results (job_id, url, status_code, latency_ms) \
                     VALUES ($1, $2, NULL, $3)"
                )
                    .bind(job_id)
                    .bind(&url)
                    .bind(latency_ms)
                    .execute(&state.pg)
                    .await?;

                failed += 1;
            }
        }

        // completed_urls counts only successes, not completed+failed
        query("UPDATE jobs SET completed_urls = $1, failed_urls = $2 WHERE id = $3")
            .bind(completed as i32)
            .bind(failed as i32)
            .bind(job_id)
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

        // Stealth delay — Weibull-like jitter for L3+, flat for L1/L2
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
    let dedup_count = url_dedup.count();
    let intel_domains = retry_intel.known_domain_count();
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
        log_line: Some(format!(
            "job completed | dedup_urls={dedup_count} intel_domains={intel_domains}"
        )),
    });

    tracing::info!(
        "job {job_id} completed: {completed} ok, {failed} failed, {dedup_count} unique URLs, {intel_domains} domains tracked"
    );

    // Fire webhook on job completion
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
