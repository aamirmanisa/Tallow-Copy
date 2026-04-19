use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Utc};

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub token_hash: String,
    pub created_at: DateTime<Utc>,
}

#[allow(dead_code)]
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

#[allow(dead_code)]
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

#[allow(dead_code)]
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

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyEntry {
    pub id: Uuid,
    pub user_id: Uuid,
    pub url: String,
    pub proxy_type: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[allow(dead_code)]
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

#[allow(dead_code)]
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
