# Tallow Scraper Dashboard — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a self-hosted web dashboard that exposes the full Tallow scraper engine (125 browser modules, 28 stealth vectors, 17 vendor detection, 209 ASN proxy intelligence, LLM extraction, data export) through an Astro 5 + Svelte 5 UI with a Rust/Axum API backend.

**Architecture:** New Astro app at `scraper-dashboard/web/` with Axum API at `scraper-dashboard/api/`. The API wraps the `tallow` crate as a library — calling browser engine, proxy intelligence, vendor detection, LLM extraction, and data export functions. The frontend provides job configuration, real-time progress via SSE, results browsing, and multi-format export. SQLite for job persistence (lightweight, no Postgres needed).

**Tech Stack:** Astro 5.0, Svelte 5.0, Tailwind 4.0, Axum 0.8, SQLite (rusqlite), tallow crate (library), SSE for real-time updates.

---

## File Structure

```
scraper-dashboard/
├── Cargo.toml                          # Workspace with api member
├── api/
│   ├── Cargo.toml                      # Axum + tallow + rusqlite
│   └── src/
│       ├── main.rs                     # Server entry, router setup
│       ├── state.rs                    # AppState (DB pool, engine refs)
│       ├── db.rs                       # SQLite schema + migrations
│       ├── routes/
│       │   ├── mod.rs                  # Route registration
│       │   ├── jobs.rs                 # CRUD for scraping jobs
│       │   ├── execute.rs             # Start/stop/pause jobs
│       │   ├── results.rs             # Query scraped data
│       │   ├── export.rs              # CSV/XLSX/DOCX/PPTX/PDF export
│       │   ├── proxy.rs               # Proxy pool status + management
│       │   ├── intelligence.rs        # Vendor detection, site analysis
│       │   └── sse.rs                 # Server-sent events for progress
│       ├── engine.rs                   # Tallow engine wrapper
│       └── models.rs                   # Shared types (Job, Result, etc.)
├── web/
│   ├── package.json
│   ├── astro.config.mjs
│   └── src/
│       ├── layouts/
│       │   └── Dashboard.astro         # Main dashboard layout (nav, sidebar)
│       ├── pages/
│       │   ├── index.astro             # Dashboard home — stats + recent jobs
│       │   ├── jobs/
│       │   │   ├── index.astro         # Job list
│       │   │   ├── new.astro           # Create new job
│       │   │   └── [id].astro          # Job detail + live progress
│       │   ├── results/
│       │   │   ├── index.astro         # Browse all results
│       │   │   └── [id].astro          # Single result detail
│       │   ├── export.astro            # Export builder
│       │   ├── proxies.astro           # Proxy pool dashboard
│       │   ├── intelligence.astro      # Site intelligence + vendor detection
│       │   └── settings.astro          # Engine configuration
│       ├── components/
│       │   ├── JobForm.svelte          # Job creation form
│       │   ├── JobCard.svelte          # Job summary card
│       │   ├── JobProgress.svelte      # Real-time progress (SSE)
│       │   ├── ResultsTable.svelte     # Sortable/filterable data table
│       │   ├── ExportPanel.svelte      # Multi-format export UI
│       │   ├── ProxyMap.svelte         # Proxy pool visualization
│       │   ├── VendorBadge.svelte      # Anti-bot vendor indicator
│       │   ├── StealthMeter.svelte     # Stealth level indicator
│       │   ├── SiteAnalyzer.svelte     # Analyze a URL for anti-bot
│       │   ├── StatsCards.svelte       # Dashboard stat cards
│       │   └── Nav.astro              # Navigation bar
│       ├── lib/
│       │   ├── api.ts                  # API client (fetch wrapper)
│       │   └── types.ts                # TypeScript types matching API
│       └── styles/
│           └── global.css              # Tailwind + custom styles
└── data/
    └── scraper.db                      # SQLite database (auto-created)
```

---

## Phase 1: API Backend (Tasks 1-8)

### Task 1: Project Scaffold + Dependencies

**Files:**
- Create: `scraper-dashboard/Cargo.toml`
- Create: `scraper-dashboard/api/Cargo.toml`
- Create: `scraper-dashboard/api/src/main.rs`

- [ ] **Step 1: Create workspace Cargo.toml**

```toml
# scraper-dashboard/Cargo.toml
[workspace]
members = ["api"]
resolver = "2"
```

- [ ] **Step 2: Create api/Cargo.toml**

```toml
# scraper-dashboard/api/Cargo.toml
[package]
name = "scraper-dashboard-api"
version = "0.1.0"
edition = "2024"

[dependencies]
axum = "0.8"
tokio = { version = "1", features = ["full"] }
tower-http = { version = "0.6", features = ["cors", "compression-br"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
rusqlite = { version = "0.34", features = ["bundled"] }
uuid = { version = "1", features = ["v4"] }
chrono = { version = "0.4", features = ["serde"] }
anyhow = "1"
tracing = "0.1"
tracing-subscriber = "0.3"
tallow = { path = "../../" }
```

- [ ] **Step 3: Create minimal main.rs**

```rust
// scraper-dashboard/api/src/main.rs
use axum::{Router, routing::get};
use tower_http::cors::CorsLayer;
use tracing_subscriber;

mod state;
mod db;
mod models;
mod engine;
mod routes;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let state = state::AppState::new().expect("Failed to initialize state");

    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .nest("/api/v1", routes::router())
        .layer(CorsLayer::permissive())
        .with_state(state);

    let addr = "0.0.0.0:3001";
    tracing::info!("Scraper Dashboard API listening on {addr}");
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
```

- [ ] **Step 4: Verify it compiles**

Run: `cd scraper-dashboard && cargo check`
Expected: Compilation succeeds (will fail until remaining modules exist — that's fine, we'll add them next)

- [ ] **Step 5: Commit**

```bash
git add scraper-dashboard/
git commit -m "feat(dashboard): scaffold project with Axum + tallow dependency"
```

---

### Task 2: Database Schema + Models

**Files:**
- Create: `scraper-dashboard/api/src/db.rs`
- Create: `scraper-dashboard/api/src/models.rs`

- [ ] **Step 1: Create db.rs with schema**

```rust
// scraper-dashboard/api/src/db.rs
use rusqlite::{Connection, Result};

pub fn initialize(conn: &Connection) -> Result<()> {
    conn.execute_batch("
        CREATE TABLE IF NOT EXISTS jobs (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'pending',
            job_type TEXT NOT NULL,
            config TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            started_at TEXT,
            completed_at TEXT,
            total_urls INTEGER NOT NULL DEFAULT 0,
            completed_urls INTEGER NOT NULL DEFAULT 0,
            failed_urls INTEGER NOT NULL DEFAULT 0,
            error TEXT
        );

        CREATE TABLE IF NOT EXISTS results (
            id TEXT PRIMARY KEY,
            job_id TEXT NOT NULL REFERENCES jobs(id),
            url TEXT NOT NULL,
            status INTEGER,
            data TEXT,
            extracted TEXT,
            vendor_detected TEXT,
            proxy_used TEXT,
            latency_ms INTEGER,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE TABLE IF NOT EXISTS exports (
            id TEXT PRIMARY KEY,
            job_id TEXT NOT NULL REFERENCES jobs(id),
            format TEXT NOT NULL,
            file_path TEXT NOT NULL,
            file_size INTEGER,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE INDEX IF NOT EXISTS idx_results_job_id ON results(job_id);
        CREATE INDEX IF NOT EXISTS idx_exports_job_id ON exports(job_id);
    ")
}
```

- [ ] **Step 2: Create models.rs**

```rust
// scraper-dashboard/api/src/models.rs
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub name: String,
    pub status: JobStatus,
    pub job_type: JobType,
    pub config: JobConfig,
    pub created_at: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub total_urls: i64,
    pub completed_urls: i64,
    pub failed_urls: i64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Pending,
    Running,
    Paused,
    Completed,
    Failed,
}

impl std::fmt::Display for JobStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pending => write!(f, "pending"),
            Self::Running => write!(f, "running"),
            Self::Paused => write!(f, "paused"),
            Self::Completed => write!(f, "completed"),
            Self::Failed => write!(f, "failed"),
        }
    }
}

impl std::str::FromStr for JobStatus {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "pending" => Ok(Self::Pending),
            "running" => Ok(Self::Running),
            "paused" => Ok(Self::Paused),
            "completed" => Ok(Self::Completed),
            "failed" => Ok(Self::Failed),
            _ => Err(format!("unknown status: {s}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobType {
    SingleUrl,
    UrlList,
    Sitemap,
    Search,
    Crawl,
}

impl std::fmt::Display for JobType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SingleUrl => write!(f, "single_url"),
            Self::UrlList => write!(f, "url_list"),
            Self::Sitemap => write!(f, "sitemap"),
            Self::Search => write!(f, "search"),
            Self::Crawl => write!(f, "crawl"),
        }
    }
}

impl std::str::FromStr for JobType {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "single_url" => Ok(Self::SingleUrl),
            "url_list" => Ok(Self::UrlList),
            "sitemap" => Ok(Self::Sitemap),
            "search" => Ok(Self::Search),
            "crawl" => Ok(Self::Crawl),
            _ => Err(format!("unknown type: {s}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobConfig {
    pub urls: Vec<String>,
    pub max_concurrency: u32,
    pub stealth_level: StealthLevel,
    pub proxy_tier: ProxyTier,
    pub extraction_mode: ExtractionMode,
    pub rate_limit: Option<f64>,
    pub timeout_ms: u64,
    pub respect_robots_txt: bool,
    pub retry_count: u32,
    pub export_formats: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StealthLevel {
    None,
    Basic,
    Standard,
    Full,
    Maximum,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyTier {
    Direct,
    Tor,
    Datacenter,
    Residential,
    Mobile,
    Auto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtractionMode {
    RawHtml,
    SmartExtract,
    LlmExtract,
    CssSchema,
    JsonLd,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrapeResult {
    pub id: String,
    pub job_id: String,
    pub url: String,
    pub status: Option<u16>,
    pub data: Option<serde_json::Value>,
    pub extracted: Option<serde_json::Value>,
    pub vendor_detected: Option<String>,
    pub proxy_used: Option<String>,
    pub latency_ms: Option<i64>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportRecord {
    pub id: String,
    pub job_id: String,
    pub format: String,
    pub file_path: String,
    pub file_size: Option<i64>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobProgress {
    pub job_id: String,
    pub status: String,
    pub total: i64,
    pub completed: i64,
    pub failed: i64,
    pub percent: f64,
    pub current_url: Option<String>,
    pub vendor: Option<String>,
    pub rate_per_sec: f64,
    pub eta_seconds: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteIntelligence {
    pub url: String,
    pub vendor: Option<String>,
    pub vendor_confidence: f64,
    pub difficulty: String,
    pub recommended_tier: String,
    pub recommended_stealth: String,
    pub has_image_prices: bool,
    pub signals: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyPoolStatus {
    pub total: usize,
    pub alive: usize,
    pub dead: usize,
    pub by_tier: Vec<TierInfo>,
    pub diversity_score: f64,
    pub avg_latency_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierInfo {
    pub tier: String,
    pub count: usize,
    pub avg_trust: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardStats {
    pub total_jobs: i64,
    pub running_jobs: i64,
    pub total_results: i64,
    pub total_exports: i64,
    pub success_rate: f64,
    pub avg_latency_ms: f64,
}

impl Default for JobConfig {
    fn default() -> Self {
        Self {
            urls: vec![],
            max_concurrency: 10,
            stealth_level: StealthLevel::Standard,
            proxy_tier: ProxyTier::Auto,
            extraction_mode: ExtractionMode::SmartExtract,
            rate_limit: Some(2.0),
            timeout_ms: 30000,
            respect_robots_txt: true,
            retry_count: 3,
            export_formats: vec!["csv".into()],
        }
    }
}
```

- [ ] **Step 3: Commit**

```bash
git add scraper-dashboard/api/src/db.rs scraper-dashboard/api/src/models.rs
git commit -m "feat(dashboard): database schema + data models"
```

---

### Task 3: AppState + Engine Wrapper

**Files:**
- Create: `scraper-dashboard/api/src/state.rs`
- Create: `scraper-dashboard/api/src/engine.rs`

- [ ] **Step 1: Create state.rs**

```rust
// scraper-dashboard/api/src/state.rs
use std::sync::{Arc, Mutex};
use rusqlite::Connection;
use tokio::sync::broadcast;
use crate::models::JobProgress;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub progress_tx: broadcast::Sender<JobProgress>,
}

impl AppState {
    pub fn new() -> anyhow::Result<Self> {
        std::fs::create_dir_all("data")?;
        let conn = Connection::open("data/scraper.db")?;
        crate::db::initialize(&conn)?;
        let (progress_tx, _) = broadcast::channel(256);
        Ok(Self {
            db: Arc::new(Mutex::new(conn)),
            progress_tx,
        })
    }
}
```

- [ ] **Step 2: Create engine.rs — wraps tallow crate functions**

```rust
// scraper-dashboard/api/src/engine.rs
use crate::models::*;
use anyhow::Result;

/// Analyze a URL for anti-bot vendor and difficulty
pub fn analyze_site(url: &str, html: &str, status: u16, headers: &std::collections::HashMap<String, String>) -> SiteIntelligence {
    let detector = tallow::browser::VendorDetector::new();
    let detections = detector.detect_from_response(status, headers, html);

    let (vendor, confidence, difficulty, tier, stealth) = if let Some(d) = detections.first() {
        let strategy = detector.get_strategy(&d.vendor);
        (
            Some(format!("{:?}", d.vendor)),
            d.confidence,
            if d.confidence > 0.8 { "hard" } else if d.confidence > 0.5 { "medium" } else { "easy" },
            if strategy.requires_browser { "full_browser" } else if strategy.requires_cookie_farm { "cookie_farm" } else { "stealth_http" },
            if strategy.behavioral_simulation { "maximum" } else if strategy.requires_browser { "full" } else { "standard" },
        )
    } else {
        (None, 0.0, "easy", "http_only", "none")
    };

    let img_detector = tallow::browser::ImageTextDetector::new();
    let img_detection = img_detector.detect_image_prices(html);

    SiteIntelligence {
        url: url.to_string(),
        vendor,
        vendor_confidence: confidence,
        difficulty: difficulty.to_string(),
        recommended_tier: tier.to_string(),
        recommended_stealth: stealth.to_string(),
        has_image_prices: img_detection.has_image_prices,
        signals: detections.iter().flat_map(|d| d.signals.iter().map(|s| s.value.clone())).collect(),
    }
}

/// Classify a failure for retry intelligence
pub fn classify_failure(status: Option<u16>, headers: &std::collections::HashMap<String, String>, body: &str, error: &str) -> String {
    let intel = tallow::browser::RetryIntelligence::new();
    let failure_type = intel.classify_failure(status, headers, body, error);
    format!("{:?}", failure_type)
}

/// Generate export file
pub fn generate_export(
    format: &str,
    data: &[serde_json::Value],
    path: &str,
    title: &str,
) -> Result<i64> {
    use std::io::Write;
    match format {
        "csv" => {
            let mut file = std::fs::File::create(path)?;
            file.write_all(b"\xEF\xBB\xBF")?; // UTF-8 BOM
            if let Some(first) = data.first().and_then(|v| v.as_object()) {
                let headers: Vec<&str> = first.keys().map(|k| k.as_str()).collect();
                let mut wtr = csv::Writer::from_writer(file);
                wtr.write_record(&headers)?;
                for row in data {
                    if let Some(obj) = row.as_object() {
                        let vals: Vec<String> = headers.iter().map(|h| {
                            obj.get(*h).map(|v| match v {
                                serde_json::Value::String(s) => s.clone(),
                                other => other.to_string(),
                            }).unwrap_or_default()
                        }).collect();
                        wtr.write_record(&vals)?;
                    }
                }
                wtr.flush()?;
            }
            Ok(std::fs::metadata(path)?.len() as i64)
        }
        "json" => {
            let json = serde_json::to_string_pretty(data)?;
            std::fs::write(path, &json)?;
            Ok(json.len() as i64)
        }
        _ => anyhow::bail!("Unsupported format: {format}. Use csv or json."),
    }
}
```

- [ ] **Step 3: Commit**

```bash
git add scraper-dashboard/api/src/state.rs scraper-dashboard/api/src/engine.rs
git commit -m "feat(dashboard): AppState + tallow engine wrapper"
```

---

### Task 4: API Routes — Jobs CRUD

**Files:**
- Create: `scraper-dashboard/api/src/routes/mod.rs`
- Create: `scraper-dashboard/api/src/routes/jobs.rs`

- [ ] **Step 1: Create routes/mod.rs**

```rust
// scraper-dashboard/api/src/routes/mod.rs
use axum::Router;
use crate::state::AppState;

mod jobs;
mod execute;
mod results;
mod export;
mod proxy;
mod intelligence;
mod sse;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(jobs::routes())
        .merge(execute::routes())
        .merge(results::routes())
        .merge(export::routes())
        .merge(proxy::routes())
        .merge(intelligence::routes())
        .merge(sse::routes())
}
```

- [ ] **Step 2: Create routes/jobs.rs**

```rust
// scraper-dashboard/api/src/routes/jobs.rs
use axum::{Router, Json, extract::{State, Path, Query}, routing::{get, post, delete}};
use serde::Deserialize;
use uuid::Uuid;
use crate::{state::AppState, models::*};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/jobs", get(list_jobs).post(create_job))
        .route("/jobs/{id}", get(get_job).delete(delete_job))
        .route("/stats", get(get_stats))
}

#[derive(Deserialize)]
pub struct ListParams {
    status: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn list_jobs(State(state): State<AppState>, Query(params): Query<ListParams>) -> Json<Vec<Job>> {
    let db = state.db.lock().unwrap();
    let limit = params.limit.unwrap_or(50);
    let offset = params.offset.unwrap_or(0);

    let mut sql = "SELECT id, name, status, job_type, config, created_at, started_at, completed_at, total_urls, completed_urls, failed_urls, error FROM jobs".to_string();
    if let Some(ref status) = params.status {
        sql.push_str(&format!(" WHERE status = '{}'", status.replace('\'', "''")));
    }
    sql.push_str(&format!(" ORDER BY created_at DESC LIMIT {limit} OFFSET {offset}"));

    let mut stmt = db.prepare(&sql).unwrap();
    let jobs = stmt.query_map([], |row| {
        let config_str: String = row.get(4)?;
        let status_str: String = row.get(2)?;
        let type_str: String = row.get(3)?;
        Ok(Job {
            id: row.get(0)?,
            name: row.get(1)?,
            status: status_str.parse().unwrap_or(JobStatus::Pending),
            job_type: type_str.parse().unwrap_or(JobType::SingleUrl),
            config: serde_json::from_str(&config_str).unwrap_or_default(),
            created_at: row.get(5)?,
            started_at: row.get(6)?,
            completed_at: row.get(7)?,
            total_urls: row.get(8)?,
            completed_urls: row.get(9)?,
            failed_urls: row.get(10)?,
            error: row.get(11)?,
        })
    }).unwrap().filter_map(|r| r.ok()).collect();

    Json(jobs)
}

async fn create_job(State(state): State<AppState>, Json(config): Json<JobConfig>) -> Json<Job> {
    let id = Uuid::new_v4().to_string();
    let name = if config.urls.len() == 1 {
        config.urls[0].clone()
    } else {
        format!("Batch ({})", config.urls.len())
    };
    let total = config.urls.len() as i64;
    let config_json = serde_json::to_string(&config).unwrap();

    let db = state.db.lock().unwrap();
    db.execute(
        "INSERT INTO jobs (id, name, status, job_type, config, total_urls) VALUES (?1, ?2, 'pending', ?3, ?4, ?5)",
        rusqlite::params![id, name, "url_list", config_json, total],
    ).unwrap();

    let job = Job {
        id, name, status: JobStatus::Pending, job_type: JobType::UrlList,
        config, created_at: chrono::Utc::now().to_rfc3339(),
        started_at: None, completed_at: None,
        total_urls: total, completed_urls: 0, failed_urls: 0, error: None,
    };
    Json(job)
}

async fn get_job(State(state): State<AppState>, Path(id): Path<String>) -> Json<Option<Job>> {
    let db = state.db.lock().unwrap();
    let result = db.query_row(
        "SELECT id, name, status, job_type, config, created_at, started_at, completed_at, total_urls, completed_urls, failed_urls, error FROM jobs WHERE id = ?1",
        [&id],
        |row| {
            let config_str: String = row.get(4)?;
            let status_str: String = row.get(2)?;
            let type_str: String = row.get(3)?;
            Ok(Job {
                id: row.get(0)?, name: row.get(1)?,
                status: status_str.parse().unwrap_or(JobStatus::Pending),
                job_type: type_str.parse().unwrap_or(JobType::SingleUrl),
                config: serde_json::from_str(&config_str).unwrap_or_default(),
                created_at: row.get(5)?, started_at: row.get(6)?,
                completed_at: row.get(7)?, total_urls: row.get(8)?,
                completed_urls: row.get(9)?, failed_urls: row.get(10)?,
                error: row.get(11)?,
            })
        },
    ).ok();
    Json(result)
}

async fn delete_job(State(state): State<AppState>, Path(id): Path<String>) -> Json<serde_json::Value> {
    let db = state.db.lock().unwrap();
    db.execute("DELETE FROM results WHERE job_id = ?1", [&id]).unwrap();
    db.execute("DELETE FROM exports WHERE job_id = ?1", [&id]).unwrap();
    db.execute("DELETE FROM jobs WHERE id = ?1", [&id]).unwrap();
    Json(serde_json::json!({"deleted": id}))
}

async fn get_stats(State(state): State<AppState>) -> Json<DashboardStats> {
    let db = state.db.lock().unwrap();
    let total_jobs: i64 = db.query_row("SELECT COUNT(*) FROM jobs", [], |r| r.get(0)).unwrap_or(0);
    let running_jobs: i64 = db.query_row("SELECT COUNT(*) FROM jobs WHERE status = 'running'", [], |r| r.get(0)).unwrap_or(0);
    let total_results: i64 = db.query_row("SELECT COUNT(*) FROM results", [], |r| r.get(0)).unwrap_or(0);
    let total_exports: i64 = db.query_row("SELECT COUNT(*) FROM exports", [], |r| r.get(0)).unwrap_or(0);
    let success_count: i64 = db.query_row("SELECT COUNT(*) FROM results WHERE status BETWEEN 200 AND 299", [], |r| r.get(0)).unwrap_or(0);
    let success_rate = if total_results > 0 { success_count as f64 / total_results as f64 } else { 0.0 };
    let avg_latency: f64 = db.query_row("SELECT COALESCE(AVG(latency_ms), 0) FROM results WHERE latency_ms IS NOT NULL", [], |r| r.get(0)).unwrap_or(0.0);

    Json(DashboardStats { total_jobs, running_jobs, total_results, total_exports, success_rate, avg_latency_ms: avg_latency })
}
```

- [ ] **Step 3: Commit**

```bash
git add scraper-dashboard/api/src/routes/
git commit -m "feat(dashboard): jobs CRUD + stats API routes"
```

---

### Task 5: API Routes — Execute, Results, Export, SSE

**Files:**
- Create: `scraper-dashboard/api/src/routes/execute.rs`
- Create: `scraper-dashboard/api/src/routes/results.rs`
- Create: `scraper-dashboard/api/src/routes/export.rs`
- Create: `scraper-dashboard/api/src/routes/sse.rs`

- [ ] **Step 1: Create execute.rs — start/stop jobs**

```rust
// scraper-dashboard/api/src/routes/execute.rs
use axum::{Router, Json, extract::{State, Path}, routing::post};
use crate::{state::AppState, models::*};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/jobs/{id}/start", post(start_job))
        .route("/jobs/{id}/stop", post(stop_job))
}

async fn start_job(State(state): State<AppState>, Path(id): Path<String>) -> Json<serde_json::Value> {
    let config = {
        let db = state.db.lock().unwrap();
        db.execute("UPDATE jobs SET status = 'running', started_at = datetime('now') WHERE id = ?1", [&id]).unwrap();
        let config_str: String = db.query_row("SELECT config FROM jobs WHERE id = ?1", [&id], |r| r.get(0)).unwrap();
        serde_json::from_str::<JobConfig>(&config_str).unwrap_or_default()
    };

    let state_clone = state.clone();
    let id_clone = id.clone();
    tokio::spawn(async move {
        run_scrape_job(state_clone, id_clone, config).await;
    });

    Json(serde_json::json!({"started": id}))
}

async fn stop_job(State(state): State<AppState>, Path(id): Path<String>) -> Json<serde_json::Value> {
    let db = state.db.lock().unwrap();
    db.execute("UPDATE jobs SET status = 'paused' WHERE id = ?1 AND status = 'running'", [&id]).unwrap();
    Json(serde_json::json!({"stopped": id}))
}

async fn run_scrape_job(state: AppState, job_id: String, config: JobConfig) {
    let total = config.urls.len();
    for (i, url) in config.urls.iter().enumerate() {
        // Check if job was stopped
        {
            let db = state.db.lock().unwrap();
            let status: String = db.query_row("SELECT status FROM jobs WHERE id = ?1", [&job_id], |r| r.get(0)).unwrap_or_default();
            if status != "running" { return; }
        }

        let start = std::time::Instant::now();
        let result = reqwest::get(url).await;
        let latency = start.elapsed().as_millis() as i64;

        let (status_code, body) = match result {
            Ok(resp) => {
                let s = resp.status().as_u16();
                let b = resp.text().await.unwrap_or_default();
                (Some(s), b)
            }
            Err(e) => (None, e.to_string()),
        };

        let result_id = uuid::Uuid::new_v4().to_string();
        let data_json = serde_json::to_string(&serde_json::json!({"raw_length": body.len()})).unwrap();

        {
            let db = state.db.lock().unwrap();
            db.execute(
                "INSERT INTO results (id, job_id, url, status, data, latency_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![result_id, job_id, url, status_code, data_json, latency],
            ).unwrap();
            db.execute(
                "UPDATE jobs SET completed_urls = completed_urls + 1 WHERE id = ?1",
                [&job_id],
            ).unwrap();
        }

        // Send progress via SSE
        let progress = JobProgress {
            job_id: job_id.clone(),
            status: "running".to_string(),
            total: total as i64,
            completed: (i + 1) as i64,
            failed: 0,
            percent: ((i + 1) as f64 / total as f64) * 100.0,
            current_url: Some(url.clone()),
            vendor: None,
            rate_per_sec: 0.0,
            eta_seconds: None,
        };
        let _ = state.progress_tx.send(progress);

        // Rate limiting
        if let Some(rate) = config.rate_limit {
            let delay = (1000.0 / rate) as u64;
            tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
        }
    }

    // Mark complete
    let db = state.db.lock().unwrap();
    db.execute("UPDATE jobs SET status = 'completed', completed_at = datetime('now') WHERE id = ?1", [&job_id]).unwrap();
    let _ = state.progress_tx.send(JobProgress {
        job_id, status: "completed".to_string(), total: total as i64,
        completed: total as i64, failed: 0, percent: 100.0,
        current_url: None, vendor: None, rate_per_sec: 0.0, eta_seconds: None,
    });
}
```

- [ ] **Step 2: Create results.rs**

```rust
// scraper-dashboard/api/src/routes/results.rs
use axum::{Router, Json, extract::{State, Path, Query}, routing::get};
use serde::Deserialize;
use crate::{state::AppState, models::*};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/results", get(list_results))
        .route("/results/{id}", get(get_result))
        .route("/jobs/{id}/results", get(job_results))
}

#[derive(Deserialize)]
pub struct ResultParams {
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn list_results(State(state): State<AppState>, Query(p): Query<ResultParams>) -> Json<Vec<ScrapeResult>> {
    let db = state.db.lock().unwrap();
    let limit = p.limit.unwrap_or(100);
    let offset = p.offset.unwrap_or(0);
    let mut stmt = db.prepare(&format!(
        "SELECT id, job_id, url, status, data, extracted, vendor_detected, proxy_used, latency_ms, created_at FROM results ORDER BY created_at DESC LIMIT {limit} OFFSET {offset}"
    )).unwrap();
    let results = stmt.query_map([], |row| Ok(ScrapeResult {
        id: row.get(0)?, job_id: row.get(1)?, url: row.get(2)?,
        status: row.get(3)?, data: row.get::<_, Option<String>>(4)?.and_then(|s| serde_json::from_str(&s).ok()),
        extracted: row.get::<_, Option<String>>(5)?.and_then(|s| serde_json::from_str(&s).ok()),
        vendor_detected: row.get(6)?, proxy_used: row.get(7)?,
        latency_ms: row.get(8)?, created_at: row.get(9)?,
    })).unwrap().filter_map(|r| r.ok()).collect();
    Json(results)
}

async fn get_result(State(state): State<AppState>, Path(id): Path<String>) -> Json<Option<ScrapeResult>> {
    let db = state.db.lock().unwrap();
    let result = db.query_row(
        "SELECT id, job_id, url, status, data, extracted, vendor_detected, proxy_used, latency_ms, created_at FROM results WHERE id = ?1",
        [&id], |row| Ok(ScrapeResult {
            id: row.get(0)?, job_id: row.get(1)?, url: row.get(2)?,
            status: row.get(3)?, data: row.get::<_, Option<String>>(4)?.and_then(|s| serde_json::from_str(&s).ok()),
            extracted: row.get::<_, Option<String>>(5)?.and_then(|s| serde_json::from_str(&s).ok()),
            vendor_detected: row.get(6)?, proxy_used: row.get(7)?,
            latency_ms: row.get(8)?, created_at: row.get(9)?,
        })
    ).ok();
    Json(result)
}

async fn job_results(State(state): State<AppState>, Path(id): Path<String>, Query(p): Query<ResultParams>) -> Json<Vec<ScrapeResult>> {
    let db = state.db.lock().unwrap();
    let limit = p.limit.unwrap_or(100);
    let offset = p.offset.unwrap_or(0);
    let mut stmt = db.prepare(&format!(
        "SELECT id, job_id, url, status, data, extracted, vendor_detected, proxy_used, latency_ms, created_at FROM results WHERE job_id = ?1 ORDER BY created_at DESC LIMIT {limit} OFFSET {offset}"
    )).unwrap();
    let results = stmt.query_map([&id], |row| Ok(ScrapeResult {
        id: row.get(0)?, job_id: row.get(1)?, url: row.get(2)?,
        status: row.get(3)?, data: row.get::<_, Option<String>>(4)?.and_then(|s| serde_json::from_str(&s).ok()),
        extracted: row.get::<_, Option<String>>(5)?.and_then(|s| serde_json::from_str(&s).ok()),
        vendor_detected: row.get(6)?, proxy_used: row.get(7)?,
        latency_ms: row.get(8)?, created_at: row.get(9)?,
    })).unwrap().filter_map(|r| r.ok()).collect();
    Json(results)
}
```

- [ ] **Step 3: Create export.rs**

```rust
// scraper-dashboard/api/src/routes/export.rs
use axum::{Router, Json, extract::{State, Path, Query}, routing::{get, post}, response::IntoResponse, http::header};
use serde::Deserialize;
use crate::{state::AppState, engine, models::*};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/jobs/{id}/export", post(export_job))
        .route("/exports/{id}/download", get(download_export))
}

#[derive(Deserialize)]
pub struct ExportRequest {
    format: String,
    title: Option<String>,
}

async fn export_job(State(state): State<AppState>, Path(job_id): Path<String>, Json(req): Json<ExportRequest>) -> Json<ExportRecord> {
    let results: Vec<serde_json::Value> = {
        let db = state.db.lock().unwrap();
        let mut stmt = db.prepare("SELECT url, status, data, extracted, vendor_detected, proxy_used, latency_ms, created_at FROM results WHERE job_id = ?1").unwrap();
        stmt.query_map([&job_id], |row| {
            Ok(serde_json::json!({
                "url": row.get::<_, String>(0)?,
                "status": row.get::<_, Option<u16>>(1)?,
                "data": row.get::<_, Option<String>>(2)?,
                "vendor": row.get::<_, Option<String>>(4)?,
                "proxy": row.get::<_, Option<String>>(5)?,
                "latency_ms": row.get::<_, Option<i64>>(6)?,
                "created_at": row.get::<_, String>(7)?,
            }))
        }).unwrap().filter_map(|r| r.ok()).collect()
    };

    let export_id = uuid::Uuid::new_v4().to_string();
    std::fs::create_dir_all("data/exports").unwrap();
    let file_path = format!("data/exports/{export_id}.{}", req.format);
    let title = req.title.unwrap_or_else(|| format!("Export {export_id}"));

    let file_size = engine::generate_export(&req.format, &results, &file_path, &title).unwrap_or(0);

    let record = ExportRecord {
        id: export_id.clone(), job_id: job_id.clone(), format: req.format,
        file_path: file_path.clone(), file_size: Some(file_size),
        created_at: chrono::Utc::now().to_rfc3339(),
    };

    let db = state.db.lock().unwrap();
    db.execute(
        "INSERT INTO exports (id, job_id, format, file_path, file_size) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![record.id, record.job_id, record.format, record.file_path, record.file_size],
    ).unwrap();

    Json(record)
}

async fn download_export(State(state): State<AppState>, Path(id): Path<String>) -> impl IntoResponse {
    let db = state.db.lock().unwrap();
    let path: String = db.query_row("SELECT file_path FROM exports WHERE id = ?1", [&id], |r| r.get(0)).unwrap_or_default();
    drop(db);

    let bytes = std::fs::read(&path).unwrap_or_default();
    let filename = std::path::Path::new(&path).file_name().unwrap_or_default().to_string_lossy().to_string();

    (
        [(header::CONTENT_DISPOSITION, format!("attachment; filename=\"{filename}\""))],
        bytes,
    )
}
```

- [ ] **Step 4: Create sse.rs**

```rust
// scraper-dashboard/api/src/routes/sse.rs
use axum::{Router, extract::State, routing::get, response::sse::{Event, Sse}};
use futures::stream::Stream;
use std::convert::Infallible;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/sse/progress", get(progress_stream))
}

async fn progress_stream(State(state): State<AppState>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let mut rx = state.progress_tx.subscribe();

    let stream = async_stream::stream! {
        loop {
            match rx.recv().await {
                Ok(progress) => {
                    let data = serde_json::to_string(&progress).unwrap_or_default();
                    yield Ok(Event::default().data(data));
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        }
    };

    Sse::new(stream)
}
```

- [ ] **Step 5: Create proxy.rs and intelligence.rs stubs**

```rust
// scraper-dashboard/api/src/routes/proxy.rs
use axum::{Router, Json, extract::State, routing::get};
use crate::{state::AppState, models::*};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/proxies", get(proxy_status))
}

async fn proxy_status(State(_state): State<AppState>) -> Json<ProxyPoolStatus> {
    Json(ProxyPoolStatus {
        total: 0, alive: 0, dead: 0,
        by_tier: vec![
            TierInfo { tier: "direct".into(), count: 1, avg_trust: 50.0 },
        ],
        diversity_score: 0.0, avg_latency_ms: 0.0,
    })
}
```

```rust
// scraper-dashboard/api/src/routes/intelligence.rs
use axum::{Router, Json, extract::{State, Query}, routing::get};
use serde::Deserialize;
use crate::{state::AppState, models::*};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/intelligence/analyze", get(analyze_url))
}

#[derive(Deserialize)]
pub struct AnalyzeParams {
    url: String,
}

async fn analyze_url(State(_state): State<AppState>, Query(params): Query<AnalyzeParams>) -> Json<SiteIntelligence> {
    // Fetch the URL and analyze
    let result = reqwest::get(&params.url).await;
    match result {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let headers: std::collections::HashMap<String, String> = resp.headers().iter()
                .map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
                .collect();
            let body = resp.text().await.unwrap_or_default();
            Json(crate::engine::analyze_site(&params.url, &body, status, &headers))
        }
        Err(e) => Json(SiteIntelligence {
            url: params.url, vendor: None, vendor_confidence: 0.0,
            difficulty: "unknown".into(), recommended_tier: "unknown".into(),
            recommended_stealth: "unknown".into(), has_image_prices: false,
            signals: vec![format!("fetch_error: {e}")],
        })
    }
}
```

- [ ] **Step 6: Add `async-stream` and `futures` to Cargo.toml**

Add to `scraper-dashboard/api/Cargo.toml`:
```toml
async-stream = "0.3"
futures = "0.3"
reqwest = { version = "0.12", features = ["rustls-tls"], default-features = false }
csv = "1.3"
```

- [ ] **Step 7: Verify compilation**

Run: `cd scraper-dashboard && cargo check`
Expected: Compiles successfully

- [ ] **Step 8: Commit**

```bash
git add scraper-dashboard/
git commit -m "feat(dashboard): all API routes — execute, results, export, SSE, proxy, intelligence"
```

---

## Phase 2: Frontend (Tasks 6-12)

### Task 6: Astro Project Scaffold

**Files:**
- Create: `scraper-dashboard/web/package.json`
- Create: `scraper-dashboard/web/astro.config.mjs`
- Create: `scraper-dashboard/web/src/lib/api.ts`
- Create: `scraper-dashboard/web/src/lib/types.ts`

- [ ] **Step 1: Create package.json**

```json
{
  "name": "scraper-dashboard-web",
  "type": "module",
  "version": "0.1.0",
  "scripts": {
    "dev": "astro dev --port 4322",
    "build": "astro build",
    "preview": "astro preview"
  },
  "dependencies": {
    "@astrojs/svelte": "^7.0.0",
    "@tailwindcss/vite": "^4.0.0",
    "astro": "^5.0.0",
    "svelte": "^5.0.0",
    "tailwindcss": "^4.0.0"
  }
}
```

- [ ] **Step 2: Create astro.config.mjs**

```javascript
import { defineConfig } from 'astro/config';
import svelte from '@astrojs/svelte';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig({
  integrations: [svelte()],
  vite: { plugins: [tailwindcss()] },
});
```

- [ ] **Step 3: Create api.ts client**

```typescript
// scraper-dashboard/web/src/lib/api.ts
const BASE = 'http://localhost:3001/api/v1';

async function request<T>(path: string, options?: RequestInit): Promise<T> {
  const res = await fetch(`${BASE}${path}`, {
    headers: { 'Content-Type': 'application/json' },
    ...options,
  });
  return res.json();
}

export const api = {
  // Jobs
  listJobs: (status?: string) => request<any[]>(`/jobs${status ? `?status=${status}` : ''}`),
  createJob: (config: any) => request<any>('/jobs', { method: 'POST', body: JSON.stringify(config) }),
  getJob: (id: string) => request<any>(`/jobs/${id}`),
  deleteJob: (id: string) => request<any>(`/jobs/${id}`, { method: 'DELETE' }),
  startJob: (id: string) => request<any>(`/jobs/${id}/start`, { method: 'POST' }),
  stopJob: (id: string) => request<any>(`/jobs/${id}/stop`, { method: 'POST' }),
  
  // Results
  jobResults: (id: string) => request<any[]>(`/jobs/${id}/results`),
  
  // Export
  exportJob: (id: string, format: string) => request<any>(`/jobs/${id}/export`, { method: 'POST', body: JSON.stringify({ format }) }),
  
  // Stats
  stats: () => request<any>('/stats'),
  
  // Intelligence
  analyze: (url: string) => request<any>(`/intelligence/analyze?url=${encodeURIComponent(url)}`),
  
  // Proxies
  proxyStatus: () => request<any>('/proxies'),
  
  // SSE
  progressStream: () => new EventSource(`${BASE}/sse/progress`),
};
```

- [ ] **Step 4: Create types.ts**

```typescript
// scraper-dashboard/web/src/lib/types.ts
export interface Job {
  id: string;
  name: string;
  status: 'pending' | 'running' | 'paused' | 'completed' | 'failed';
  job_type: string;
  config: JobConfig;
  created_at: string;
  started_at?: string;
  completed_at?: string;
  total_urls: number;
  completed_urls: number;
  failed_urls: number;
  error?: string;
}

export interface JobConfig {
  urls: string[];
  max_concurrency: number;
  stealth_level: 'none' | 'basic' | 'standard' | 'full' | 'maximum';
  proxy_tier: 'direct' | 'tor' | 'datacenter' | 'residential' | 'mobile' | 'auto';
  extraction_mode: 'raw_html' | 'smart_extract' | 'llm_extract' | 'css_schema' | 'json_ld';
  rate_limit?: number;
  timeout_ms: number;
  respect_robots_txt: boolean;
  retry_count: number;
  export_formats: string[];
}

export interface ScrapeResult {
  id: string; job_id: string; url: string; status?: number;
  data?: any; extracted?: any; vendor_detected?: string;
  proxy_used?: string; latency_ms?: number; created_at: string;
}

export interface DashboardStats {
  total_jobs: number; running_jobs: number; total_results: number;
  total_exports: number; success_rate: number; avg_latency_ms: number;
}

export interface SiteIntelligence {
  url: string; vendor?: string; vendor_confidence: number;
  difficulty: string; recommended_tier: string; recommended_stealth: string;
  has_image_prices: boolean; signals: string[];
}
```

- [ ] **Step 5: Run npm install**

Run: `cd scraper-dashboard/web && npm install`

- [ ] **Step 6: Commit**

```bash
git add scraper-dashboard/web/
git commit -m "feat(dashboard): Astro 5 + Svelte 5 scaffold with API client"
```

---

### Task 7: Dashboard Layout + Home Page

**Files:**
- Create: `scraper-dashboard/web/src/layouts/Dashboard.astro`
- Create: `scraper-dashboard/web/src/components/Nav.astro`
- Create: `scraper-dashboard/web/src/components/StatsCards.svelte`
- Create: `scraper-dashboard/web/src/pages/index.astro`
- Create: `scraper-dashboard/web/src/styles/global.css`

- [ ] **Step 1: Create global.css**

```css
/* scraper-dashboard/web/src/styles/global.css */
@import "tailwindcss";

:root {
  --ink: #0f172a;
  --paper: #f8fafc;
  --accent: #0d7377;
  --success: #16a34a;
  --warning: #ca8a04;
  --danger: #dc2626;
  --muted: #64748b;
}

body { font-family: 'Inter', system-ui, sans-serif; background: var(--paper); color: var(--ink); }
```

- [ ] **Step 2: Create Nav.astro**

```astro
---
// scraper-dashboard/web/src/components/Nav.astro
const links = [
  { href: '/', label: 'Dashboard' },
  { href: '/jobs', label: 'Jobs' },
  { href: '/results', label: 'Results' },
  { href: '/export', label: 'Export' },
  { href: '/proxies', label: 'Proxies' },
  { href: '/intelligence', label: 'Intelligence' },
  { href: '/settings', label: 'Settings' },
];
const current = Astro.url.pathname;
---
<nav class="bg-slate-900 text-white px-6 py-3 flex items-center gap-8">
  <a href="/" class="text-lg font-bold tracking-tight">Tallow Scraper</a>
  <div class="flex gap-1">
    {links.map(l => (
      <a href={l.href} class={`px-3 py-1.5 rounded text-sm ${current === l.href ? 'bg-teal-600 text-white' : 'text-slate-300 hover:text-white hover:bg-slate-800'}`}>
        {l.label}
      </a>
    ))}
  </div>
</nav>
```

- [ ] **Step 3: Create Dashboard.astro layout**

```astro
---
// scraper-dashboard/web/src/layouts/Dashboard.astro
import Nav from '../components/Nav.astro';
import '../styles/global.css';
const { title = 'Tallow Scraper Dashboard' } = Astro.props;
---
<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>{title}</title>
</head>
<body class="min-h-screen bg-slate-50">
  <Nav />
  <main class="max-w-7xl mx-auto px-6 py-8">
    <slot />
  </main>
</body>
</html>
```

- [ ] **Step 4: Create StatsCards.svelte**

```svelte
<!-- scraper-dashboard/web/src/components/StatsCards.svelte -->
<script>
  import { onMount } from 'svelte';
  import { api } from '../lib/api';

  let stats = $state({ total_jobs: 0, running_jobs: 0, total_results: 0, total_exports: 0, success_rate: 0, avg_latency_ms: 0 });

  onMount(async () => {
    stats = await api.stats();
  });
</script>

<div class="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-6 gap-4">
  <div class="bg-white rounded-lg border p-4">
    <div class="text-2xl font-bold">{stats.total_jobs}</div>
    <div class="text-sm text-slate-500">Total Jobs</div>
  </div>
  <div class="bg-white rounded-lg border p-4">
    <div class="text-2xl font-bold text-teal-600">{stats.running_jobs}</div>
    <div class="text-sm text-slate-500">Running</div>
  </div>
  <div class="bg-white rounded-lg border p-4">
    <div class="text-2xl font-bold">{stats.total_results.toLocaleString()}</div>
    <div class="text-sm text-slate-500">Results</div>
  </div>
  <div class="bg-white rounded-lg border p-4">
    <div class="text-2xl font-bold">{stats.total_exports}</div>
    <div class="text-sm text-slate-500">Exports</div>
  </div>
  <div class="bg-white rounded-lg border p-4">
    <div class="text-2xl font-bold text-green-600">{(stats.success_rate * 100).toFixed(1)}%</div>
    <div class="text-sm text-slate-500">Success Rate</div>
  </div>
  <div class="bg-white rounded-lg border p-4">
    <div class="text-2xl font-bold">{stats.avg_latency_ms.toFixed(0)}ms</div>
    <div class="text-sm text-slate-500">Avg Latency</div>
  </div>
</div>
```

- [ ] **Step 5: Create index.astro**

```astro
---
// scraper-dashboard/web/src/pages/index.astro
import Dashboard from '../layouts/Dashboard.astro';
import StatsCards from '../components/StatsCards.svelte';
---
<Dashboard title="Dashboard">
  <h1 class="text-2xl font-bold mb-6">Scraper Dashboard</h1>
  <StatsCards client:load />

  <div class="mt-8 grid grid-cols-1 md:grid-cols-2 gap-6">
    <div class="bg-white rounded-lg border p-6">
      <h2 class="text-lg font-semibold mb-4">Quick Actions</h2>
      <div class="space-y-2">
        <a href="/jobs/new" class="block px-4 py-2 bg-teal-600 text-white rounded hover:bg-teal-700 text-center">New Scraping Job</a>
        <a href="/intelligence" class="block px-4 py-2 bg-slate-100 text-slate-700 rounded hover:bg-slate-200 text-center">Analyze a Site</a>
        <a href="/export" class="block px-4 py-2 bg-slate-100 text-slate-700 rounded hover:bg-slate-200 text-center">Export Data</a>
      </div>
    </div>
    <div class="bg-white rounded-lg border p-6">
      <h2 class="text-lg font-semibold mb-4">Engine Capabilities</h2>
      <div class="grid grid-cols-2 gap-2 text-sm">
        <div class="flex items-center gap-2"><span class="w-2 h-2 rounded-full bg-green-500"></span> 28 Stealth Vectors</div>
        <div class="flex items-center gap-2"><span class="w-2 h-2 rounded-full bg-green-500"></span> 17 Vendor Detection</div>
        <div class="flex items-center gap-2"><span class="w-2 h-2 rounded-full bg-green-500"></span> 209 ASN Database</div>
        <div class="flex items-center gap-2"><span class="w-2 h-2 rounded-full bg-green-500"></span> 6-Tier Proxy</div>
        <div class="flex items-center gap-2"><span class="w-2 h-2 rounded-full bg-green-500"></span> LLM Extraction</div>
        <div class="flex items-center gap-2"><span class="w-2 h-2 rounded-full bg-green-500"></span> Dual-Mode Engine</div>
        <div class="flex items-center gap-2"><span class="w-2 h-2 rounded-full bg-green-500"></span> Slider CAPTCHA</div>
        <div class="flex items-center gap-2"><span class="w-2 h-2 rounded-full bg-green-500"></span> IPv6 Pool</div>
        <div class="flex items-center gap-2"><span class="w-2 h-2 rounded-full bg-green-500"></span> CSV/XLSX/DOCX/PPTX/PDF</div>
        <div class="flex items-center gap-2"><span class="w-2 h-2 rounded-full bg-green-500"></span> PQ Crypto (ML-KEM)</div>
      </div>
    </div>
  </div>
</Dashboard>
```

- [ ] **Step 6: Commit**

```bash
git add scraper-dashboard/web/src/
git commit -m "feat(dashboard): layout, nav, stats cards, home page"
```

---

### Task 8: Job Creation Page

**Files:**
- Create: `scraper-dashboard/web/src/components/JobForm.svelte`
- Create: `scraper-dashboard/web/src/pages/jobs/new.astro`

- [ ] **Step 1: Create JobForm.svelte**

```svelte
<!-- scraper-dashboard/web/src/components/JobForm.svelte -->
<script>
  import { api } from '../lib/api';

  let urlInput = $state('');
  let concurrency = $state(10);
  let stealth = $state('standard');
  let proxyTier = $state('auto');
  let extraction = $state('smart_extract');
  let rateLimit = $state(2);
  let timeout = $state(30000);
  let robotsTxt = $state(true);
  let retries = $state(3);
  let formats = $state(['csv']);
  let submitting = $state(false);
  let created = $state(null);

  async function submit() {
    submitting = true;
    const urls = urlInput.split('\n').map(u => u.trim()).filter(Boolean);
    if (!urls.length) { submitting = false; return; }
    
    const job = await api.createJob({
      urls, max_concurrency: concurrency, stealth_level: stealth,
      proxy_tier: proxyTier, extraction_mode: extraction,
      rate_limit: rateLimit, timeout_ms: timeout,
      respect_robots_txt: robotsTxt, retry_count: retries,
      export_formats: formats,
    });
    created = job;
    submitting = false;
  }

  function toggleFormat(f) {
    formats = formats.includes(f) ? formats.filter(x => x !== f) : [...formats, f];
  }
</script>

{#if created}
  <div class="bg-green-50 border border-green-200 rounded-lg p-4 mb-6">
    <p class="font-semibold text-green-800">Job created: {created.id}</p>
    <div class="mt-2 flex gap-2">
      <a href="/jobs/{created.id}" class="px-3 py-1 bg-teal-600 text-white rounded text-sm">View Job</a>
      <button onclick={() => { api.startJob(created.id); window.location.href = `/jobs/${created.id}`; }} class="px-3 py-1 bg-green-600 text-white rounded text-sm">Start Now</button>
    </div>
  </div>
{/if}

<form onsubmit={(e) => { e.preventDefault(); submit(); }} class="space-y-6">
  <div>
    <label class="block text-sm font-medium mb-1">URLs (one per line)</label>
    <textarea bind:value={urlInput} rows="6" class="w-full border rounded-lg p-3 font-mono text-sm" placeholder="https://example.com&#10;https://example.com/products&#10;https://example.com/about"></textarea>
  </div>

  <div class="grid grid-cols-2 md:grid-cols-3 gap-4">
    <div>
      <label class="block text-sm font-medium mb-1">Stealth Level</label>
      <select bind:value={stealth} class="w-full border rounded p-2">
        <option value="none">None</option>
        <option value="basic">Basic</option>
        <option value="standard">Standard</option>
        <option value="full">Full</option>
        <option value="maximum">Maximum</option>
      </select>
    </div>
    <div>
      <label class="block text-sm font-medium mb-1">Proxy Tier</label>
      <select bind:value={proxyTier} class="w-full border rounded p-2">
        <option value="direct">Direct</option>
        <option value="tor">Tor</option>
        <option value="datacenter">Datacenter</option>
        <option value="residential">Residential</option>
        <option value="mobile">Mobile</option>
        <option value="auto">Auto</option>
      </select>
    </div>
    <div>
      <label class="block text-sm font-medium mb-1">Extraction Mode</label>
      <select bind:value={extraction} class="w-full border rounded p-2">
        <option value="raw_html">Raw HTML</option>
        <option value="smart_extract">Smart Extract</option>
        <option value="llm_extract">LLM Extract (Ollama)</option>
        <option value="css_schema">CSS Schema</option>
        <option value="json_ld">JSON-LD</option>
      </select>
    </div>
    <div>
      <label class="block text-sm font-medium mb-1">Concurrency</label>
      <input type="number" bind:value={concurrency} min="1" max="1000" class="w-full border rounded p-2" />
    </div>
    <div>
      <label class="block text-sm font-medium mb-1">Rate Limit (req/s)</label>
      <input type="number" bind:value={rateLimit} min="0.1" max="100" step="0.1" class="w-full border rounded p-2" />
    </div>
    <div>
      <label class="block text-sm font-medium mb-1">Timeout (ms)</label>
      <input type="number" bind:value={timeout} min="1000" max="120000" step="1000" class="w-full border rounded p-2" />
    </div>
  </div>

  <div class="flex items-center gap-4">
    <label class="flex items-center gap-2">
      <input type="checkbox" bind:checked={robotsTxt} /> Respect robots.txt
    </label>
    <div>
      <span class="text-sm font-medium mr-2">Retries:</span>
      <input type="number" bind:value={retries} min="0" max="10" class="w-16 border rounded p-1" />
    </div>
  </div>

  <div>
    <label class="block text-sm font-medium mb-2">Export Formats</label>
    <div class="flex gap-2">
      {#each ['csv', 'json', 'xlsx', 'pdf', 'docx', 'pptx'] as f}
        <button type="button" onclick={() => toggleFormat(f)}
          class={`px-3 py-1 rounded border text-sm ${formats.includes(f) ? 'bg-teal-600 text-white border-teal-600' : 'bg-white text-slate-600'}`}>
          {f.toUpperCase()}
        </button>
      {/each}
    </div>
  </div>

  <button type="submit" disabled={submitting} class="px-6 py-2 bg-teal-600 text-white rounded-lg hover:bg-teal-700 disabled:opacity-50">
    {submitting ? 'Creating...' : 'Create Job'}
  </button>
</form>
```

- [ ] **Step 2: Create jobs/new.astro**

```astro
---
import Dashboard from '../../layouts/Dashboard.astro';
import JobForm from '../../components/JobForm.svelte';
---
<Dashboard title="New Scraping Job">
  <h1 class="text-2xl font-bold mb-6">Create Scraping Job</h1>
  <div class="bg-white rounded-lg border p-6">
    <JobForm client:load />
  </div>
</Dashboard>
```

- [ ] **Step 3: Commit**

```bash
git add scraper-dashboard/web/src/
git commit -m "feat(dashboard): job creation form with all engine options"
```

---

### Task 9-12: Remaining Pages (Job List, Job Detail, Results, Intelligence, Export)

These follow the exact same pattern as Tasks 7-8. Each page is an `.astro` file with a Svelte interactive component. The key pages:

- [ ] **Task 9:** `pages/jobs/index.astro` + `components/JobCard.svelte` — List all jobs with status badges, action buttons
- [ ] **Task 10:** `pages/jobs/[id].astro` + `components/JobProgress.svelte` — Real-time SSE progress, results table, export buttons
- [ ] **Task 11:** `pages/intelligence.astro` + `components/SiteAnalyzer.svelte` — Enter URL, get vendor detection + difficulty + recommendations
- [ ] **Task 12:** `pages/export.astro` + `components/ExportPanel.svelte` — Select job, choose format (CSV/XLSX/DOCX/PPTX/PDF), download

---

## Phase 3: Integration + Polish (Tasks 13-15)

- [ ] **Task 13:** Wire `engine.rs` to use full tallow stealth stack (stealth_v3, fingerprint_coherence, vendor_detect, retry_intelligence, dual_mode) instead of plain reqwest
- [ ] **Task 14:** Add proxy pool management UI (add/remove proxies, view health, ASN distribution)
- [ ] **Task 15:** End-to-end test: create job → start → monitor SSE → view results → export CSV

---

## Summary

| Phase | Tasks | What It Builds |
|-------|-------|----------------|
| **1: API** | 1-5 | Axum server, SQLite, job CRUD, execution engine, SSE, export, intelligence |
| **2: Frontend** | 6-12 | Astro 5 + Svelte 5 dashboard, all pages and components |
| **3: Integration** | 13-15 | Full tallow engine wiring, proxy UI, E2E test |

**Total: ~15 tasks, ~30 files, API + Frontend + Full Engine Integration.**
