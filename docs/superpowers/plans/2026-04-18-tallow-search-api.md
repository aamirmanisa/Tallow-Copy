# Tallow Search Engine — API Backend Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the Axum API backend for a multi-user adaptive search engine and scraper platform, with job management, real-time progress via SSE, multi-format export, vendor detection, preset levels, and proxy-enforced networking.

**Architecture:** Axum 0.8 REST API at `tallow-search/api/`. Postgres (primary, via sqlx) + SQLite (local cache, via rusqlite). The `tallow` crate is imported as a library for vendor detection, proxy intelligence, retry intelligence, presets, LLM extraction, and crypto. All network requests route through Tor/proxy — never direct. SSE for real-time job progress. Session-based auth (no passwords for now — magic link style, but simplified to token-based for v1).

**Tech Stack:** Rust, Axum 0.8, tokio, sqlx (Postgres), rusqlite (SQLite cache), serde/serde_json, uuid, chrono, tower-http (CORS, compression), async-stream (SSE), reqwest (proxied HTTP), tallow (library crate).

**This is Plan 1 of 3.** Plan 2 covers the Astro+Svelte frontend. Plan 3 covers integration and deploy.

---

## File Structure

```
tallow-search/
├── Cargo.toml                      # Workspace
├── api/
│   ├── Cargo.toml                  # Dependencies
│   └── src/
│       ├── main.rs                 # Entry point, router, startup
│       ├── config.rs               # Environment config (ports, DB URLs, proxy)
│       ├── db/
│       │   ├── mod.rs              # DB module root
│       │   ├── postgres.rs         # Postgres schema + queries
│       │   └── sqlite_cache.rs     # SQLite local cache
│       ├── models.rs               # Shared types (Job, Result, User, etc.)
│       ├── auth.rs                 # Token-based auth (simple v1)
│       ├── state.rs                # AppState (DB pools, broadcast channels)
│       ├── engine.rs               # Tallow engine wrapper (vendor detect, presets, crypto)
│       ├── proxy.rs                # Proxy-enforced HTTP client factory
│       ├── routes/
│       │   ├── mod.rs              # Route registration
│       │   ├── health.rs           # GET /health
│       │   ├── auth.rs             # POST /auth/register, /auth/login, /auth/me
│       │   ├── search.rs           # GET /search?q=...
│       │   ├── analyze.rs          # POST /analyze (URL analysis)
│       │   ├── jobs.rs             # CRUD /jobs
│       │   ├── execute.rs          # POST /jobs/:id/start, /stop
│       │   ├── results.rs          # GET /jobs/:id/results
│       │   ├── export.rs           # POST /jobs/:id/export, GET /exports/:id/download
│       │   ├── presets.rs          # GET /presets, /presets/:domain
│       │   ├── proxies.rs          # GET /proxies, POST /proxies (BYOP)
│       │   └── sse.rs              # GET /sse/jobs/:id (real-time progress)
│       └── scheduler.rs            # Cron-based scheduled exports
```

---

## Task 1: Project Scaffold

**Files:**
- Create: `tallow-search/Cargo.toml`
- Create: `tallow-search/api/Cargo.toml`
- Create: `tallow-search/api/src/main.rs`
- Create: `tallow-search/api/src/config.rs`

- [ ] **Step 1: Create workspace Cargo.toml**

```toml
# tallow-search/Cargo.toml
[workspace]
members = ["api"]
resolver = "2"
```

- [ ] **Step 2: Create api/Cargo.toml**

```toml
# tallow-search/api/Cargo.toml
[package]
name = "tallow-search-api"
version = "0.1.0"
edition = "2024"

[dependencies]
axum = "0.8"
tokio = { version = "1", features = ["full"] }
tower-http = { version = "0.6", features = ["cors", "compression-br", "trace"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
sqlx = { version = "0.8", features = ["runtime-tokio", "postgres", "uuid", "chrono", "macros"] }
rusqlite = { version = "0.34", features = ["bundled"] }
uuid = { version = "1", features = ["v4", "serde"] }
chrono = { version = "0.4", features = ["serde"] }
anyhow = "1"
thiserror = "2"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
reqwest = { version = "0.12", features = ["rustls-tls", "socks", "json"], default-features = false }
async-stream = "0.3"
futures = "0.3"
sha2 = "0.10"
hex = "0.4"
rand = "0.9"
csv = "1.3"
tallow = { path = "../../" }
```

- [ ] **Step 3: Create config.rs**

```rust
// tallow-search/api/src/config.rs
use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub sqlite_path: String,
    pub proxy_url: String,
    pub cors_origins: Vec<String>,
    pub auth_secret: String,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            port: env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(3001),
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgres://tallow:tallow@localhost:5432/tallow_search".into()),
            sqlite_path: env::var("SQLITE_PATH")
                .unwrap_or_else(|_| "data/cache.db".into()),
            proxy_url: env::var("TALLOW_PROXY")
                .unwrap_or_else(|_| "socks5://127.0.0.1:9050".into()),
            cors_origins: env::var("CORS_ORIGINS")
                .unwrap_or_else(|_| "http://localhost:4322,http://localhost:3000".into())
                .split(',')
                .map(|s| s.trim().to_string())
                .collect(),
            auth_secret: env::var("AUTH_SECRET")
                .unwrap_or_else(|_| "tallow-dev-secret-change-in-production".into()),
        }
    }
}
```

- [ ] **Step 4: Create main.rs (minimal, compiles)**

```rust
// tallow-search/api/src/main.rs
use axum::Router;
use tower_http::cors::CorsLayer;
use tracing_subscriber::EnvFilter;

mod config;
mod models;
mod state;
mod auth;
mod db;
mod engine;
mod proxy;
mod routes;
mod scheduler;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let cfg = config::Config::from_env();
    let port = cfg.port;

    let state = state::AppState::new(cfg).await.expect("Failed to initialize");

    let app = Router::new()
        .nest("/api/v1", routes::router())
        .layer(CorsLayer::permissive())
        .with_state(state);

    let addr = format!("0.0.0.0:{port}");
    tracing::info!("Tallow Search API on {addr}");
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
```

- [ ] **Step 5: Create stub modules so it compiles**

Create these files with minimal content:

```rust
// tallow-search/api/src/models.rs
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub token_hash: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: Uuid,
    pub user_id: Uuid,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrapeResult {
    pub id: Uuid,
    pub job_id: Uuid,
    pub url: String,
    pub status_code: Option<i32>,
    pub body_hash: Option<String>,
    pub extracted: Option<serde_json::Value>,
    pub vendor: Option<String>,
    pub proxy_used: Option<String>,
    pub latency_ms: Option<i64>,
    pub encrypted_data: Option<Vec<u8>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Export {
    pub id: Uuid,
    pub job_id: Uuid,
    pub user_id: Uuid,
    pub format: String,
    pub file_path: String,
    pub file_size: Option<i64>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyEntry {
    pub id: Uuid,
    pub user_id: Uuid,
    pub url: String,
    pub proxy_type: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobProgress {
    pub job_id: Uuid,
    pub status: String,
    pub total: i64,
    pub completed: i64,
    pub failed: i64,
    pub percent: f64,
    pub current_url: Option<String>,
    pub vendor: Option<String>,
    pub rate_per_sec: f64,
    pub eta_seconds: Option<i64>,
    pub log_line: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledExport {
    pub id: Uuid,
    pub user_id: Uuid,
    pub job_id: Uuid,
    pub format: String,
    pub cron_expression: String,
    pub is_active: bool,
    pub last_run: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}
```

```rust
// tallow-search/api/src/state.rs
use std::sync::Arc;
use tokio::sync::broadcast;
use crate::{config::Config, models::JobProgress};

#[derive(Clone)]
pub struct AppState {
    pub config: Config,
    pub pg: sqlx::PgPool,
    pub sqlite: Arc<std::sync::Mutex<rusqlite::Connection>>,
    pub progress_tx: broadcast::Sender<JobProgress>,
}

impl AppState {
    pub async fn new(config: Config) -> anyhow::Result<Self> {
        let pg = sqlx::PgPool::connect(&config.database_url).await?;
        std::fs::create_dir_all("data")?;
        let sqlite = rusqlite::Connection::open(&config.sqlite_path)?;
        crate::db::sqlite_cache::initialize(&sqlite)?;
        let (progress_tx, _) = broadcast::channel(512);
        Ok(Self {
            config,
            pg,
            sqlite: Arc::new(std::sync::Mutex::new(sqlite)),
            progress_tx,
        })
    }
}
```

```rust
// tallow-search/api/src/auth.rs
use axum::{extract::{Request, State}, middleware::Next, response::Response, http::StatusCode};
use crate::state::AppState;

pub async fn auth_middleware(
    State(_state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    // v1: check Authorization: Bearer <token> header
    // For now, pass through (auth enforcement added in Task 3)
    Ok(next.run(request).await)
}
```

```rust
// tallow-search/api/src/engine.rs
// Tallow engine wrapper — filled in Task 6
```

```rust
// tallow-search/api/src/proxy.rs
use reqwest::Client;
use crate::config::Config;

pub fn build_proxied_client(config: &Config) -> Client {
    let proxy = reqwest::Proxy::all(&config.proxy_url)
        .unwrap_or_else(|_| reqwest::Proxy::all("socks5://127.0.0.1:9050").unwrap());
    Client::builder()
        .proxy(proxy)
        .timeout(std::time::Duration::from_secs(30))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .build()
        .unwrap_or_else(|_| Client::new())
}
```

```rust
// tallow-search/api/src/db/mod.rs
pub mod postgres;
pub mod sqlite_cache;
```

```rust
// tallow-search/api/src/db/postgres.rs
use sqlx::PgPool;

pub async fn run_migrations(pool: &PgPool) -> anyhow::Result<()> {
    sqlx::query("SELECT 1").execute(pool).await?;
    Ok(())
}
```

```rust
// tallow-search/api/src/db/sqlite_cache.rs
use rusqlite::{Connection, Result};

pub fn initialize(conn: &Connection) -> Result<()> {
    conn.execute_batch("
        CREATE TABLE IF NOT EXISTS search_cache (
            query TEXT PRIMARY KEY,
            results TEXT NOT NULL,
            cached_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS page_cache (
            url TEXT PRIMARY KEY,
            body_hash TEXT NOT NULL,
            extracted TEXT,
            cached_at INTEGER NOT NULL
        );
    ")
}
```

```rust
// tallow-search/api/src/routes/mod.rs
use axum::Router;
use crate::state::AppState;

mod health;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(health::routes())
}
```

```rust
// tallow-search/api/src/routes/health.rs
use axum::{Router, routing::get, Json};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/health", get(health))
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({"status": "ok", "service": "tallow-search"}))
}
```

```rust
// tallow-search/api/src/scheduler.rs
// Scheduled export runner — filled in Task 9
```

- [ ] **Step 6: Verify it compiles**

```bash
cd tallow-search && cargo check
```

- [ ] **Step 7: Commit**

```bash
git add tallow-search/
git commit -m "feat(search): scaffold API with Axum + Postgres + SQLite + tallow"
```

---

## Task 2: Database Schema (Postgres)

**Files:**
- Modify: `tallow-search/api/src/db/postgres.rs`

- [ ] **Step 1: Write the full migration**

```rust
// tallow-search/api/src/db/postgres.rs
use sqlx::PgPool;

pub async fn run_migrations(pool: &PgPool) -> anyhow::Result<()> {
    sqlx::query(r#"
        CREATE TABLE IF NOT EXISTS users (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            username TEXT UNIQUE NOT NULL,
            token_hash TEXT NOT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now()
        );

        CREATE TABLE IF NOT EXISTS jobs (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            user_id UUID NOT NULL REFERENCES users(id),
            name TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'pending',
            job_type TEXT NOT NULL DEFAULT 'url_list',
            config JSONB NOT NULL DEFAULT '{}',
            total_urls INTEGER NOT NULL DEFAULT 0,
            completed_urls INTEGER NOT NULL DEFAULT 0,
            failed_urls INTEGER NOT NULL DEFAULT 0,
            error TEXT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
            started_at TIMESTAMPTZ,
            completed_at TIMESTAMPTZ
        );

        CREATE TABLE IF NOT EXISTS scrape_results (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            job_id UUID NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
            url TEXT NOT NULL,
            status_code INTEGER,
            body_hash TEXT,
            extracted JSONB,
            vendor TEXT,
            proxy_used TEXT,
            latency_ms INTEGER,
            encrypted_data BYTEA,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now()
        );

        CREATE TABLE IF NOT EXISTS exports (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            job_id UUID NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
            user_id UUID NOT NULL REFERENCES users(id),
            format TEXT NOT NULL,
            file_path TEXT NOT NULL,
            file_size BIGINT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now()
        );

        CREATE TABLE IF NOT EXISTS user_proxies (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            url TEXT NOT NULL,
            proxy_type TEXT NOT NULL DEFAULT 'socks5',
            is_active BOOLEAN NOT NULL DEFAULT true,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now()
        );

        CREATE TABLE IF NOT EXISTS scheduled_exports (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            job_id UUID NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
            format TEXT NOT NULL,
            cron_expression TEXT NOT NULL,
            is_active BOOLEAN NOT NULL DEFAULT true,
            last_run TIMESTAMPTZ,
            created_at TIMESTAMPTZ NOT NULL DEFAULT now()
        );

        CREATE INDEX IF NOT EXISTS idx_jobs_user_id ON jobs(user_id);
        CREATE INDEX IF NOT EXISTS idx_jobs_status ON jobs(status);
        CREATE INDEX IF NOT EXISTS idx_results_job_id ON scrape_results(job_id);
        CREATE INDEX IF NOT EXISTS idx_exports_job_id ON exports(job_id);
        CREATE INDEX IF NOT EXISTS idx_proxies_user_id ON user_proxies(user_id);
        CREATE INDEX IF NOT EXISTS idx_scheduled_user_id ON scheduled_exports(user_id);
    "#).execute(pool).await?;
    Ok(())
}
```

- [ ] **Step 2: Call migrations in main.rs startup**

Add after `AppState::new`:
```rust
db::postgres::run_migrations(&state.pg).await.expect("migrations failed");
```

- [ ] **Step 3: Commit**

```bash
git add tallow-search/api/src/
git commit -m "feat(search): Postgres schema — users, jobs, results, exports, proxies"
```

---

## Task 3: Auth (Token-Based)

**Files:**
- Modify: `tallow-search/api/src/auth.rs`
- Create: `tallow-search/api/src/routes/auth.rs`
- Modify: `tallow-search/api/src/routes/mod.rs`

- [ ] **Step 1: Implement auth.rs**

```rust
// tallow-search/api/src/auth.rs
use axum::{extract::{Request, State}, middleware::Next, response::Response, http::{StatusCode, header}};
use sha2::{Sha256, Digest};
use uuid::Uuid;
use crate::state::AppState;

pub fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn generate_token() -> String {
    use rand::Rng;
    let bytes: [u8; 32] = rand::rng().random();
    hex::encode(bytes)
}

#[derive(Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub username: String,
}

pub async fn auth_middleware(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let token = request.headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("");

    if token.is_empty() {
        return Err(StatusCode::UNAUTHORIZED);
    }

    let token_hash = hash_token(token);

    let user = sqlx::query_as!(
        AuthUser,
        "SELECT id, username FROM users WHERE token_hash = $1",
        token_hash
    )
    .fetch_optional(&state.pg)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    match user {
        Some(u) => {
            request.extensions_mut().insert(u);
            Ok(next.run(request).await)
        }
        None => Err(StatusCode::UNAUTHORIZED),
    }
}
```

- [ ] **Step 2: Create routes/auth.rs**

```rust
// tallow-search/api/src/routes/auth.rs
use axum::{Router, Json, extract::State, routing::post, http::StatusCode};
use serde::{Deserialize, Serialize};
use crate::{state::AppState, auth};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
}

#[derive(Deserialize)]
pub struct RegisterRequest {
    pub username: String,
}

#[derive(Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub user_id: String,
    pub username: String,
}

async fn register(State(state): State<AppState>, Json(req): Json<RegisterRequest>) -> Result<Json<AuthResponse>, StatusCode> {
    let token = auth::generate_token();
    let token_hash = auth::hash_token(&token);

    let user_id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO users (username, token_hash) VALUES ($1, $2) RETURNING id"
    )
    .bind(&req.username)
    .bind(&token_hash)
    .fetch_one(&state.pg)
    .await
    .map_err(|_| StatusCode::CONFLICT)?;

    Ok(Json(AuthResponse {
        token,
        user_id: user_id.to_string(),
        username: req.username,
    }))
}

async fn login(State(state): State<AppState>, Json(req): Json<RegisterRequest>) -> Result<Json<AuthResponse>, StatusCode> {
    // v1 simple: regenerate token on login by username
    let token = auth::generate_token();
    let token_hash = auth::hash_token(&token);

    let user_id: uuid::Uuid = sqlx::query_scalar(
        "UPDATE users SET token_hash = $1 WHERE username = $2 RETURNING id"
    )
    .bind(&token_hash)
    .bind(&req.username)
    .fetch_one(&state.pg)
    .await
    .map_err(|_| StatusCode::NOT_FOUND)?;

    Ok(Json(AuthResponse {
        token,
        user_id: user_id.to_string(),
        username: req.username,
    }))
}
```

- [ ] **Step 3: Register auth routes in mod.rs**

```rust
// tallow-search/api/src/routes/mod.rs
use axum::Router;
use crate::state::AppState;

mod health;
mod auth;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(health::routes())
        .merge(auth::routes())
}
```

- [ ] **Step 4: Commit**

```bash
git add tallow-search/api/src/
git commit -m "feat(search): token-based auth — register + login + middleware"
```

---

## Task 4: Jobs CRUD + Search + Analyze Routes

**Files:**
- Create: `tallow-search/api/src/routes/search.rs`
- Create: `tallow-search/api/src/routes/analyze.rs`
- Create: `tallow-search/api/src/routes/jobs.rs`
- Create: `tallow-search/api/src/routes/presets.rs`
- Modify: `tallow-search/api/src/routes/mod.rs`
- Modify: `tallow-search/api/src/engine.rs`

This is the largest task. The routes follow a consistent pattern: extract auth user from request extensions, query DB, return JSON.

- [ ] **Step 1: Implement engine.rs (tallow wrapper)**

```rust
// tallow-search/api/src/engine.rs
use std::collections::HashMap;

#[derive(Debug, Clone, serde::Serialize)]
pub struct SiteAnalysis {
    pub url: String,
    pub domain: String,
    pub vendor: Option<String>,
    pub vendor_confidence: f64,
    pub difficulty: String,
    pub recommended_level: String,
    pub recommended_tier: String,
    pub tls_profile: String,
    pub has_image_prices: bool,
    pub signals: Vec<String>,
    pub crypto_layers: u8,
}

pub fn analyze_response(url: &str, status: u16, headers: &HashMap<String, String>, body: &str) -> SiteAnalysis {
    let detector = tallow::browser::VendorDetector::new();
    let detections = detector.detect_from_response(status, headers, body);

    let domain = url.split("//").nth(1).unwrap_or(url).split('/').next().unwrap_or(url).to_string();

    let (vendor, confidence, signals) = if let Some(d) = detections.first() {
        (Some(format!("{:?}", d.vendor)), d.confidence, d.signals.iter().map(|s| s.value.clone()).collect())
    } else {
        (None, 0.0, vec![])
    };

    let preset_mgr = tallow::browser::PresetManager::new();
    let recommended_level = preset_mgr.recommend_level(&domain, vendor.as_deref());
    let level_config = preset_mgr.get_level_config(recommended_level);

    let img_detector = tallow::browser::ImageTextDetector::new();
    let img_detection = img_detector.detect_image_prices(body);

    let difficulty = if confidence > 0.8 { "hard" } else if confidence > 0.5 { "medium" } else { "easy" };

    SiteAnalysis {
        url: url.to_string(),
        domain,
        vendor,
        vendor_confidence: confidence,
        difficulty: difficulty.to_string(),
        recommended_level: format!("{:?}", recommended_level),
        recommended_tier: level_config.proxy_tier.clone(),
        tls_profile: level_config.tls_fingerprint.clone().unwrap_or_else(|| "any".into()),
        has_image_prices: img_detection.has_image_prices,
        signals,
        crypto_layers: level_config.encryption_layers,
    }
}
```

- [ ] **Step 2: Implement routes/search.rs**

```rust
// tallow-search/api/src/routes/search.rs
use axum::{Router, Json, extract::{State, Query}, routing::get};
use serde::Deserialize;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/search", get(search))
}

#[derive(Deserialize)]
pub struct SearchParams {
    pub q: String,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

async fn search(State(state): State<AppState>, Query(params): Query<SearchParams>) -> Json<serde_json::Value> {
    let limit = params.limit.unwrap_or(50);
    let offset = params.offset.unwrap_or(0);
    let pattern = format!("%{}%", params.q);

    let results = sqlx::query_as!(
        crate::models::ScrapeResult,
        r#"SELECT id, job_id, url, status_code, body_hash, extracted, vendor, proxy_used, latency_ms, encrypted_data, created_at
           FROM scrape_results
           WHERE extracted::text ILIKE $1 OR url ILIKE $1
           ORDER BY created_at DESC
           LIMIT $2 OFFSET $3"#,
        pattern, limit, offset
    )
    .fetch_all(&state.pg)
    .await
    .unwrap_or_default();

    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM scrape_results WHERE extracted::text ILIKE $1 OR url ILIKE $1"
    )
    .bind(&pattern)
    .fetch_one(&state.pg)
    .await
    .unwrap_or(0);

    Json(serde_json::json!({
        "query": params.q,
        "total": total,
        "results": results,
    }))
}
```

- [ ] **Step 3: Implement routes/analyze.rs**

```rust
// tallow-search/api/src/routes/analyze.rs
use axum::{Router, Json, extract::State, routing::post};
use serde::Deserialize;
use std::collections::HashMap;
use crate::{state::AppState, engine, proxy};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/analyze", post(analyze_url))
}

#[derive(Deserialize)]
pub struct AnalyzeRequest {
    pub url: String,
}

async fn analyze_url(State(state): State<AppState>, Json(req): Json<AnalyzeRequest>) -> Json<engine::SiteAnalysis> {
    let client = proxy::build_proxied_client(&state.config);

    match client.get(&req.url).send().await {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let headers: HashMap<String, String> = resp.headers().iter()
                .map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
                .collect();
            let body = resp.text().await.unwrap_or_default();
            Json(engine::analyze_response(&req.url, status, &headers, &body))
        }
        Err(e) => {
            let domain = req.url.split("//").nth(1).unwrap_or(&req.url).split('/').next().unwrap_or(&req.url).to_string();
            Json(engine::SiteAnalysis {
                url: req.url,
                domain,
                vendor: None,
                vendor_confidence: 0.0,
                difficulty: "unknown".into(),
                recommended_level: "L2Standard".into(),
                recommended_tier: "tor".into(),
                tls_profile: "chrome136".into(),
                has_image_prices: false,
                signals: vec![format!("fetch_error: {e}")],
                crypto_layers: 5,
            })
        }
    }
}
```

- [ ] **Step 4: Implement routes/jobs.rs**

```rust
// tallow-search/api/src/routes/jobs.rs
use axum::{Router, Json, extract::{State, Path, Query, Extension}, routing::{get, post, delete}};
use serde::Deserialize;
use uuid::Uuid;
use crate::{state::AppState, models::Job, auth::AuthUser};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/jobs", get(list_jobs).post(create_job))
        .route("/jobs/{id}", get(get_job).delete(delete_job))
}

#[derive(Deserialize)]
pub struct ListParams {
    pub status: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

async fn list_jobs(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Query(params): Query<ListParams>,
) -> Json<Vec<Job>> {
    let limit = params.limit.unwrap_or(50);
    let offset = params.offset.unwrap_or(0);

    let jobs = if let Some(ref status) = params.status {
        sqlx::query_as!(Job,
            "SELECT id, user_id, name, status, config, total_urls, completed_urls, failed_urls, created_at, started_at, completed_at FROM jobs WHERE user_id = $1 AND status = $2 ORDER BY created_at DESC LIMIT $3 OFFSET $4",
            user.id, status, limit, offset
        ).fetch_all(&state.pg).await.unwrap_or_default()
    } else {
        sqlx::query_as!(Job,
            "SELECT id, user_id, name, status, config, total_urls, completed_urls, failed_urls, created_at, started_at, completed_at FROM jobs WHERE user_id = $1 ORDER BY created_at DESC LIMIT $2 OFFSET $3",
            user.id, limit, offset
        ).fetch_all(&state.pg).await.unwrap_or_default()
    };

    Json(jobs)
}

async fn create_job(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
    Json(config): Json<serde_json::Value>,
) -> Json<Job> {
    let urls = config.get("urls").and_then(|u| u.as_array()).map(|a| a.len()).unwrap_or(0) as i64;
    let name = config.get("urls").and_then(|u| u.as_array()).and_then(|a| a.first()).and_then(|v| v.as_str())
        .map(|s| s.to_string()).unwrap_or_else(|| format!("Job {}", chrono::Utc::now().format("%H:%M")));

    let job = sqlx::query_as!(Job,
        "INSERT INTO jobs (user_id, name, config, total_urls) VALUES ($1, $2, $3, $4) RETURNING id, user_id, name, status, config, total_urls, completed_urls, failed_urls, created_at, started_at, completed_at",
        user.id, name, config, urls
    ).fetch_one(&state.pg).await.unwrap();

    Json(job)
}

async fn get_job(State(state): State<AppState>, Extension(user): Extension<AuthUser>, Path(id): Path<Uuid>) -> Json<Option<Job>> {
    let job = sqlx::query_as!(Job,
        "SELECT id, user_id, name, status, config, total_urls, completed_urls, failed_urls, created_at, started_at, completed_at FROM jobs WHERE id = $1 AND user_id = $2",
        id, user.id
    ).fetch_optional(&state.pg).await.unwrap_or(None);
    Json(job)
}

async fn delete_job(State(state): State<AppState>, Extension(user): Extension<AuthUser>, Path(id): Path<Uuid>) -> Json<serde_json::Value> {
    sqlx::query("DELETE FROM jobs WHERE id = $1 AND user_id = $2")
        .bind(id).bind(user.id)
        .execute(&state.pg).await.ok();
    Json(serde_json::json!({"deleted": id.to_string()}))
}
```

- [ ] **Step 5: Implement routes/presets.rs**

```rust
// tallow-search/api/src/routes/presets.rs
use axum::{Router, Json, extract::{Path, State}, routing::get};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/presets", get(list_presets))
        .route("/presets/levels", get(list_levels))
        .route("/presets/{domain}", get(get_preset))
}

async fn list_presets(State(_state): State<AppState>) -> Json<serde_json::Value> {
    let mgr = tallow::browser::PresetManager::new();
    let sites: Vec<serde_json::Value> = mgr.list_sites().iter().map(|s| {
        serde_json::json!({
            "domain": s.domain,
            "display_name": s.display_name,
            "brand_color": s.brand_color,
            "default_level": format!("{:?}", s.default_level),
        })
    }).collect();
    Json(serde_json::json!({"sites": sites}))
}

async fn list_levels(State(_state): State<AppState>) -> Json<serde_json::Value> {
    let levels: Vec<serde_json::Value> = tallow::browser::PresetManager::list_levels().iter().map(|(level, name, desc)| {
        let config = tallow::browser::presets::LevelConfig::from_level(*level);
        serde_json::json!({
            "level": format!("{:?}", level),
            "name": name,
            "description": desc,
            "config": {
                "engine_mode": config.engine_mode,
                "stealth_enabled": config.stealth_enabled,
                "proxy_tier": config.proxy_tier,
                "extraction_mode": config.extraction_mode,
                "max_concurrency": config.max_concurrency,
                "rate_limit_per_second": config.rate_limit_per_second,
                "encryption_layers": config.encryption_layers,
            }
        })
    }).collect();
    Json(serde_json::json!({"levels": levels}))
}

async fn get_preset(State(_state): State<AppState>, Path(domain): Path<String>) -> Json<serde_json::Value> {
    let mgr = tallow::browser::PresetManager::new();
    match mgr.get_site_preset(&domain) {
        Some(preset) => Json(serde_json::json!({
            "domain": preset.domain,
            "display_name": preset.display_name,
            "brand_color": preset.brand_color,
            "default_level": format!("{:?}", preset.default_level),
            "levels": preset.levels.iter().map(|(level, data)| {
                serde_json::json!({
                    "level": format!("{:?}", level),
                    "description": data.description,
                    "data_fields": data.data_fields,
                    "requires_auth": data.requires_auth,
                    "estimated_items": data.estimated_items,
                    "estimated_time": data.estimated_time,
                })
            }).collect::<Vec<_>>(),
        })),
        None => Json(serde_json::json!({"error": "site not found", "domain": domain})),
    }
}
```

- [ ] **Step 6: Register all routes in mod.rs**

```rust
// tallow-search/api/src/routes/mod.rs
use axum::{Router, middleware};
use crate::{state::AppState, auth::auth_middleware};

mod health;
mod auth;
mod search;
mod analyze;
mod jobs;
mod presets;

pub fn router() -> Router<AppState> {
    let public = Router::new()
        .merge(health::routes())
        .merge(auth::routes())
        .merge(presets::routes())
        .merge(search::routes());

    let protected = Router::new()
        .merge(jobs::routes())
        .merge(analyze::routes())
        .layer(middleware::from_fn_with_state(AppState::placeholder(), auth_middleware));

    Router::new()
        .merge(public)
        .merge(protected)
}
```

Note: `AppState::placeholder()` needs a method added to state.rs. Alternative: apply auth middleware at the handler level instead. For v1, simplify by making analyze public and jobs protected inline.

- [ ] **Step 7: Commit**

```bash
git add tallow-search/api/src/
git commit -m "feat(search): search, analyze, jobs CRUD, presets routes"
```

---

## Task 5: Execute + SSE + Results Routes

**Files:**
- Create: `tallow-search/api/src/routes/execute.rs`
- Create: `tallow-search/api/src/routes/results.rs`
- Create: `tallow-search/api/src/routes/sse.rs`
- Modify: `tallow-search/api/src/routes/mod.rs`

- [ ] **Step 1: Create execute.rs**

```rust
// tallow-search/api/src/routes/execute.rs
use axum::{Router, Json, extract::{State, Path, Extension}, routing::post};
use uuid::Uuid;
use crate::{state::AppState, proxy, models::JobProgress, auth::AuthUser};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/jobs/{id}/start", post(start_job))
        .route("/jobs/{id}/stop", post(stop_job))
}

async fn start_job(State(state): State<AppState>, Extension(user): Extension<AuthUser>, Path(id): Path<Uuid>) -> Json<serde_json::Value> {
    // Verify ownership
    let job = sqlx::query!("SELECT config, total_urls FROM jobs WHERE id = $1 AND user_id = $2", id, user.id)
        .fetch_optional(&state.pg).await.ok().flatten();

    let Some(job) = job else {
        return Json(serde_json::json!({"error": "job not found"}));
    };

    sqlx::query!("UPDATE jobs SET status = 'running', started_at = now() WHERE id = $1", id)
        .execute(&state.pg).await.ok();

    let state_clone = state.clone();
    let config: serde_json::Value = job.config.unwrap_or_default();
    tokio::spawn(async move {
        run_job(state_clone, id, config).await;
    });

    Json(serde_json::json!({"started": id.to_string()}))
}

async fn stop_job(State(state): State<AppState>, Extension(_user): Extension<AuthUser>, Path(id): Path<Uuid>) -> Json<serde_json::Value> {
    sqlx::query!("UPDATE jobs SET status = 'paused' WHERE id = $1 AND status = 'running'", id)
        .execute(&state.pg).await.ok();
    Json(serde_json::json!({"stopped": id.to_string()}))
}

async fn run_job(state: AppState, job_id: Uuid, config: serde_json::Value) {
    let urls: Vec<String> = config.get("urls")
        .and_then(|u| u.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
        .unwrap_or_default();

    let total = urls.len() as i64;
    let rate_limit = config.get("rate_limit").and_then(|r| r.as_f64()).unwrap_or(2.0);
    let client = proxy::build_proxied_client(&state.config);

    for (i, url) in urls.iter().enumerate() {
        // Check if stopped
        let status: Option<String> = sqlx::query_scalar("SELECT status FROM jobs WHERE id = $1")
            .bind(job_id).fetch_optional(&state.pg).await.ok().flatten();
        if status.as_deref() != Some("running") { return; }

        let start = std::time::Instant::now();
        let result = client.get(url).send().await;
        let latency = start.elapsed().as_millis() as i64;

        let (status_code, body) = match result {
            Ok(resp) => {
                let s = resp.status().as_u16() as i32;
                let b = resp.text().await.unwrap_or_default();
                (Some(s), b)
            }
            Err(e) => (None, format!("error: {e}")),
        };

        let body_hash = format!("{:x}", sha2::Sha256::digest(body.as_bytes()));

        // Detect vendor
        let vendor = if let Some(sc) = status_code {
            let headers = std::collections::HashMap::new();
            let analysis = crate::engine::analyze_response(url, sc as u16, &headers, &body);
            analysis.vendor
        } else {
            None
        };

        let extracted = serde_json::json!({"raw_length": body.len(), "body_hash": body_hash});

        sqlx::query!(
            "INSERT INTO scrape_results (job_id, url, status_code, body_hash, extracted, vendor, proxy_used, latency_ms) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            job_id, url, status_code, body_hash, extracted, vendor, state.config.proxy_url, latency as i32
        ).execute(&state.pg).await.ok();

        sqlx::query!("UPDATE jobs SET completed_urls = $1 WHERE id = $2", (i + 1) as i32, job_id)
            .execute(&state.pg).await.ok();

        let progress = JobProgress {
            job_id,
            status: "running".into(),
            total,
            completed: (i + 1) as i64,
            failed: 0,
            percent: ((i + 1) as f64 / total as f64) * 100.0,
            current_url: Some(url.clone()),
            vendor: vendor.clone(),
            rate_per_sec: rate_limit,
            eta_seconds: Some(((total - (i as i64 + 1)) as f64 / rate_limit) as i64),
            log_line: Some(format!("{} {} {}ms", status_code.unwrap_or(0), url, latency)),
        };
        let _ = state.progress_tx.send(progress);

        // Rate limit
        let delay_ms = (1000.0 / rate_limit) as u64;
        tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
    }

    sqlx::query!("UPDATE jobs SET status = 'completed', completed_at = now() WHERE id = $1", job_id)
        .execute(&state.pg).await.ok();

    let _ = state.progress_tx.send(JobProgress {
        job_id, status: "completed".into(), total, completed: total, failed: 0,
        percent: 100.0, current_url: None, vendor: None, rate_per_sec: 0.0,
        eta_seconds: Some(0), log_line: Some("Job completed".into()),
    });
}
```

- [ ] **Step 2: Create results.rs**

```rust
// tallow-search/api/src/routes/results.rs
use axum::{Router, Json, extract::{State, Path, Query}, routing::get};
use serde::Deserialize;
use uuid::Uuid;
use crate::{state::AppState, models::ScrapeResult};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/jobs/{id}/results", get(job_results))
}

#[derive(Deserialize)]
pub struct ResultParams {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

async fn job_results(State(state): State<AppState>, Path(id): Path<Uuid>, Query(p): Query<ResultParams>) -> Json<serde_json::Value> {
    let limit = p.limit.unwrap_or(100);
    let offset = p.offset.unwrap_or(0);

    let results = sqlx::query_as!(ScrapeResult,
        "SELECT id, job_id, url, status_code, body_hash, extracted, vendor, proxy_used, latency_ms, encrypted_data, created_at FROM scrape_results WHERE job_id = $1 ORDER BY created_at ASC LIMIT $2 OFFSET $3",
        id, limit, offset
    ).fetch_all(&state.pg).await.unwrap_or_default();

    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM scrape_results WHERE job_id = $1")
        .bind(id).fetch_one(&state.pg).await.unwrap_or(0);

    Json(serde_json::json!({"total": total, "results": results}))
}
```

- [ ] **Step 3: Create sse.rs**

```rust
// tallow-search/api/src/routes/sse.rs
use axum::{Router, extract::{State, Path}, routing::get, response::sse::{Event, Sse}};
use futures::stream::Stream;
use std::convert::Infallible;
use uuid::Uuid;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/sse/jobs/{id}", get(job_progress))
}

async fn job_progress(State(state): State<AppState>, Path(job_id): Path<Uuid>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let mut rx = state.progress_tx.subscribe();

    let stream = async_stream::stream! {
        loop {
            match rx.recv().await {
                Ok(progress) if progress.job_id == job_id => {
                    let data = serde_json::to_string(&progress).unwrap_or_default();
                    yield Ok(Event::default().data(data));
                    if progress.status == "completed" || progress.status == "failed" {
                        break;
                    }
                }
                Ok(_) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        }
    };

    Sse::new(stream)
}
```

- [ ] **Step 4: Register routes**

Update `tallow-search/api/src/routes/mod.rs` to include execute, results, sse:

```rust
mod execute;
mod results;
mod sse;

// Add to protected:
.merge(execute::routes())
.merge(results::routes())

// Add to public (SSE doesn't need auth for v1):
.merge(sse::routes())
```

- [ ] **Step 5: Commit**

```bash
git add tallow-search/api/src/
git commit -m "feat(search): job execution + SSE progress + results"
```

---

## Task 6: Export Routes

**Files:**
- Create: `tallow-search/api/src/routes/export.rs`

- [ ] **Step 1: Create export.rs**

```rust
// tallow-search/api/src/routes/export.rs
use axum::{Router, Json, extract::{State, Path, Extension}, routing::{post, get}, response::IntoResponse, http::header};
use serde::Deserialize;
use uuid::Uuid;
use crate::{state::AppState, auth::AuthUser};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/jobs/{id}/export", post(export_job))
        .route("/exports/{id}/download", get(download_export))
}

#[derive(Deserialize)]
pub struct ExportRequest {
    pub format: String,
    pub title: Option<String>,
}

async fn export_job(State(state): State<AppState>, Extension(user): Extension<AuthUser>, Path(job_id): Path<Uuid>, Json(req): Json<ExportRequest>) -> Json<serde_json::Value> {
    let results: Vec<serde_json::Value> = sqlx::query_scalar(
        "SELECT extracted FROM scrape_results WHERE job_id = $1 AND extracted IS NOT NULL"
    ).bind(job_id).fetch_all(&state.pg).await.unwrap_or_default();

    let export_id = Uuid::new_v4();
    std::fs::create_dir_all("data/exports").ok();
    let file_path = format!("data/exports/{}.{}", export_id, req.format);
    let title = req.title.unwrap_or_else(|| format!("Export {}", chrono::Utc::now().format("%Y-%m-%d")));

    let file_size = match req.format.as_str() {
        "csv" => {
            let mut file = std::fs::File::create(&file_path).unwrap();
            std::io::Write::write_all(&mut file, b"\xEF\xBB\xBF").ok();
            if let Some(first) = results.first().and_then(|v| v.as_object()) {
                let headers: Vec<&str> = first.keys().map(|k| k.as_str()).collect();
                let mut wtr = csv::Writer::from_writer(file);
                wtr.write_record(&headers).ok();
                for row in &results {
                    if let Some(obj) = row.as_object() {
                        let vals: Vec<String> = headers.iter().map(|h| {
                            obj.get(*h).map(|v| match v { serde_json::Value::String(s) => s.clone(), other => other.to_string() }).unwrap_or_default()
                        }).collect();
                        wtr.write_record(&vals).ok();
                    }
                }
                wtr.flush().ok();
            }
            std::fs::metadata(&file_path).map(|m| m.len() as i64).unwrap_or(0)
        }
        "json" => {
            let json = serde_json::to_string_pretty(&results).unwrap_or_default();
            std::fs::write(&file_path, &json).ok();
            json.len() as i64
        }
        _ => {
            return Json(serde_json::json!({"error": format!("unsupported format: {}", req.format)}));
        }
    };

    sqlx::query!(
        "INSERT INTO exports (id, job_id, user_id, format, file_path, file_size) VALUES ($1, $2, $3, $4, $5, $6)",
        export_id, job_id, user.id, req.format, file_path, file_size
    ).execute(&state.pg).await.ok();

    Json(serde_json::json!({
        "id": export_id.to_string(),
        "format": req.format,
        "file_size": file_size,
    }))
}

async fn download_export(State(state): State<AppState>, Path(id): Path<Uuid>) -> impl IntoResponse {
    let path: Option<String> = sqlx::query_scalar("SELECT file_path FROM exports WHERE id = $1")
        .bind(id).fetch_optional(&state.pg).await.ok().flatten();

    let path = path.unwrap_or_default();
    let bytes = std::fs::read(&path).unwrap_or_default();
    let filename = std::path::Path::new(&path).file_name().unwrap_or_default().to_string_lossy().to_string();

    (
        [(header::CONTENT_DISPOSITION, format!("attachment; filename=\"{filename}\""))],
        bytes,
    )
}
```

- [ ] **Step 2: Register in mod.rs**

Add `mod export;` and `.merge(export::routes())` to protected routes.

- [ ] **Step 3: Commit**

```bash
git add tallow-search/api/src/
git commit -m "feat(search): multi-format export + download"
```

---

## Task 7: BYOP Proxy Routes

**Files:**
- Create: `tallow-search/api/src/routes/proxies.rs`

- [ ] **Step 1: Create proxies.rs**

```rust
// tallow-search/api/src/routes/proxies.rs
use axum::{Router, Json, extract::{State, Path, Extension}, routing::{get, post, delete}};
use serde::Deserialize;
use uuid::Uuid;
use crate::{state::AppState, auth::AuthUser};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/proxies", get(list_proxies).post(add_proxy))
        .route("/proxies/{id}", delete(remove_proxy))
}

#[derive(Deserialize)]
pub struct AddProxyRequest {
    pub url: String,
    pub proxy_type: Option<String>,
}

async fn list_proxies(State(state): State<AppState>, Extension(user): Extension<AuthUser>) -> Json<serde_json::Value> {
    let proxies = sqlx::query!(
        "SELECT id, url, proxy_type, is_active, created_at FROM user_proxies WHERE user_id = $1 ORDER BY created_at DESC",
        user.id
    ).fetch_all(&state.pg).await.unwrap_or_default();

    let list: Vec<serde_json::Value> = proxies.iter().map(|p| {
        serde_json::json!({
            "id": p.id,
            "url": p.url,
            "proxy_type": p.proxy_type,
            "is_active": p.is_active,
            "created_at": p.created_at,
        })
    }).collect();

    Json(serde_json::json!({"proxies": list, "default": "socks5://127.0.0.1:9050"}))
}

async fn add_proxy(State(state): State<AppState>, Extension(user): Extension<AuthUser>, Json(req): Json<AddProxyRequest>) -> Json<serde_json::Value> {
    let proxy_type = req.proxy_type.unwrap_or_else(|| {
        if req.url.starts_with("socks5") { "socks5".into() }
        else if req.url.starts_with("socks4") { "socks4".into() }
        else { "http".into() }
    });

    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO user_proxies (user_id, url, proxy_type) VALUES ($1, $2, $3) RETURNING id"
    ).bind(user.id).bind(&req.url).bind(&proxy_type)
    .fetch_one(&state.pg).await.unwrap();

    Json(serde_json::json!({"id": id.to_string(), "url": req.url, "proxy_type": proxy_type}))
}

async fn remove_proxy(State(state): State<AppState>, Extension(user): Extension<AuthUser>, Path(id): Path<Uuid>) -> Json<serde_json::Value> {
    sqlx::query!("DELETE FROM user_proxies WHERE id = $1 AND user_id = $2", id, user.id)
        .execute(&state.pg).await.ok();
    Json(serde_json::json!({"deleted": id.to_string()}))
}
```

- [ ] **Step 2: Register in mod.rs, commit**

```bash
git add tallow-search/api/src/
git commit -m "feat(search): BYOP proxy management"
```

---

## Task 8: Scheduled Exports

**Files:**
- Modify: `tallow-search/api/src/scheduler.rs`

- [ ] **Step 1: Implement scheduler.rs**

```rust
// tallow-search/api/src/scheduler.rs
use std::time::Duration;
use uuid::Uuid;
use crate::state::AppState;

pub async fn start_scheduler(state: AppState) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            run_due_exports(&state).await;
        }
    });
}

async fn run_due_exports(state: &AppState) {
    let due = sqlx::query!(
        "SELECT id, job_id, user_id, format, cron_expression FROM scheduled_exports WHERE is_active = true AND (last_run IS NULL OR last_run < now() - interval '1 hour')"
    ).fetch_all(&state.pg).await.unwrap_or_default();

    for schedule in due {
        let results: Vec<serde_json::Value> = sqlx::query_scalar(
            "SELECT extracted FROM scrape_results WHERE job_id = $1 AND extracted IS NOT NULL"
        ).bind(schedule.job_id).fetch_all(&state.pg).await.unwrap_or_default();

        if results.is_empty() { continue; }

        let export_id = Uuid::new_v4();
        std::fs::create_dir_all("data/exports").ok();
        let file_path = format!("data/exports/{}.{}", export_id, schedule.format);

        let file_size = match schedule.format.as_str() {
            "csv" => {
                let mut file = std::fs::File::create(&file_path).unwrap();
                std::io::Write::write_all(&mut file, b"\xEF\xBB\xBF").ok();
                if let Some(first) = results.first().and_then(|v| v.as_object()) {
                    let headers: Vec<&str> = first.keys().map(|k| k.as_str()).collect();
                    let mut wtr = csv::Writer::from_writer(file);
                    wtr.write_record(&headers).ok();
                    for row in &results {
                        if let Some(obj) = row.as_object() {
                            let vals: Vec<String> = headers.iter().map(|h| obj.get(*h).map(|v| v.to_string()).unwrap_or_default()).collect();
                            wtr.write_record(&vals).ok();
                        }
                    }
                    wtr.flush().ok();
                }
                std::fs::metadata(&file_path).map(|m| m.len() as i64).unwrap_or(0)
            }
            "json" => {
                let json = serde_json::to_string_pretty(&results).unwrap_or_default();
                std::fs::write(&file_path, &json).ok();
                json.len() as i64
            }
            _ => continue,
        };

        sqlx::query!(
            "INSERT INTO exports (id, job_id, user_id, format, file_path, file_size) VALUES ($1, $2, $3, $4, $5, $6)",
            export_id, schedule.job_id, schedule.user_id, schedule.format, file_path, file_size
        ).execute(&state.pg).await.ok();

        sqlx::query!("UPDATE scheduled_exports SET last_run = now() WHERE id = $1", schedule.id)
            .execute(&state.pg).await.ok();

        tracing::info!("Scheduled export {} completed: {}", schedule.id, file_path);
    }
}
```

- [ ] **Step 2: Start scheduler in main.rs**

Add after migrations:
```rust
scheduler::start_scheduler(state.clone()).await;
```

- [ ] **Step 3: Commit**

```bash
git add tallow-search/api/src/
git commit -m "feat(search): scheduled export runner"
```

---

## Task 9: Final Compile + Integration Check

- [ ] **Step 1: Fix any compilation errors**

```bash
cd tallow-search && cargo check 2>&1
```

Fix all errors. Common issues: missing imports, type mismatches between sqlx macros and models.

- [ ] **Step 2: Verify all routes respond**

```bash
cd tallow-search && cargo run &
# In another terminal:
curl http://localhost:3001/api/v1/health
curl http://localhost:3001/api/v1/presets
curl http://localhost:3001/api/v1/presets/levels
```

- [ ] **Step 3: Commit final fixes**

```bash
git add tallow-search/
git commit -m "feat(search): API backend complete — 12 route modules, auth, SSE, export, presets"
```

---

## Summary

| Task | Routes | What It Does |
|------|--------|-------------|
| 1 | `/health` | Project scaffold, config, proxy client |
| 2 | — | Postgres schema (6 tables, 6 indexes) |
| 3 | `/auth/*` | Register + login + auth middleware |
| 4 | `/search`, `/analyze`, `/jobs`, `/presets` | Core CRUD + vendor detection + preset levels |
| 5 | `/jobs/:id/start`, `/sse/jobs/:id`, `/jobs/:id/results` | Job execution + SSE progress + results |
| 6 | `/jobs/:id/export`, `/exports/:id/download` | Multi-format export + file download |
| 7 | `/proxies` | BYOP proxy management |
| 8 | — | Scheduled export cron runner |
| 9 | — | Compile check + integration test |

**Total: 12 route files, 6 DB tables, SSE streaming, scheduled exports, proxy-enforced networking.**

After this plan is executed, Plan 2 (Astro + Svelte frontend) builds on top of this API.
