use std::sync::Arc;
use std::time::Duration;

use tokio::sync::broadcast;
use tokio::sync::Mutex;
use tokio::sync::watch;

use crate::config;
use crate::db;
use crate::queue::PriorityQueue;
use crate::sse::ProgressEvent;
use crate::throttle;

// ---------------------------------------------------------------------------
// Exponential backoff with jitter
// ---------------------------------------------------------------------------

/// Calculate retry delay in milliseconds: min(base_ms * 2^attempt, max_ms) + random(0..jitter_ms)
///
/// Attempt numbering: attempt 0 = first retry delay, attempt 1 = second, etc.
/// Formula: capped(base_ms * 2^attempt, max_ms) + random(0, jitter_ms)
pub fn backoff_delay(attempt: u32, cfg: &config::Config) -> u64 {
    use rand::Rng;
    let raw = cfg
        .retry_base_ms
        .saturating_mul(2u64.saturating_pow(attempt));
    let capped = raw.min(cfg.retry_max_ms);
    let jitter = if cfg.retry_jitter_ms > 0 {
        rand::rng().random_range(0..cfg.retry_jitter_ms)
    } else {
        0
    };
    capped.saturating_add(jitter)
}

// ---------------------------------------------------------------------------
// Job Executor
// ---------------------------------------------------------------------------

/// Executes jobs dequeued from the priority queue with retry logic,
/// bandwidth throttling, and graceful shutdown support.
pub struct JobExecutor {
    queue: Arc<PriorityQueue>,
    db: Arc<Mutex<rusqlite::Connection>>,
    progress_tx: broadcast::Sender<ProgressEvent>,
    shutdown_rx: watch::Receiver<bool>,
    config: config::Config,
    throttle: Option<Arc<throttle::ScheduledThrottle>>,
}

impl JobExecutor {
    /// Spawn the executor loop as a background tokio task (fire-and-forget).
    pub fn spawn_executor(
        queue: Arc<PriorityQueue>,
        db: Arc<Mutex<rusqlite::Connection>>,
        progress_tx: broadcast::Sender<ProgressEvent>,
        shutdown_rx: watch::Receiver<bool>,
        cfg: config::Config,
        throttle: Option<Arc<throttle::ScheduledThrottle>>,
    ) {
        let executor = Self {
            queue,
            db,
            progress_tx,
            shutdown_rx,
            config: cfg,
            throttle,
        };
        tokio::spawn(async move {
            executor.run_loop().await;
        });
    }

    /// The main executor loop: acquire permit, poll for shutdown, dequeue, spawn job task.
    async fn run_loop(self) {
        loop {
            // Acquire a concurrency slot
            let _permit = self.queue.acquire_permit().await;

            // Check for shutdown before dequeuing
            if self.shutdown_rx.has_changed().unwrap_or(false) {
                self.save_in_progress_jobs().await;
                tracing::info!("Executor shutting down after saving in-progress jobs");
                break;
            }

            // Dequeue next job
            let job = match self.queue.dequeue_next(&self.db).await {
                Some(j) => j,
                None => {
                    // No jobs ready — sleep briefly to avoid busy-looping
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    continue;
                }
            };

            // Clone Arcs for the spawned task
            let db = self.db.clone();
            let progress_tx = self.progress_tx.clone();
            let cfg = self.config.clone();
            let mut shutdown_rx = self.shutdown_rx.clone();

            tokio::spawn(async move {
                Self::execute_job_task(&db, &progress_tx, &cfg, job, &mut shutdown_rx).await;
                // Permit auto-releases when this async block drops
                drop(shutdown_rx);
            });
        }
    }

    /// Execute a single job: mark running, execute, handle result.
    async fn execute_job_task(
        db: &Mutex<rusqlite::Connection>,
        progress_tx: &broadcast::Sender<ProgressEvent>,
        cfg: &config::Config,
        job: db::Job,
        _shutdown_rx: &mut watch::Receiver<bool>,
    ) {
        // SSE: job started
        Self::emit_job_update(progress_tx, &job.id, "running", None);

        // Attempt to execute
        match Self::execute_job(&job, cfg) {
            Ok(()) => {
                // Success
                let conn = db.lock().await;
                let _ = db::update_job_status(&conn, &job.id, "completed", None);
                // Clear transfer state
                let _ = db::save_transfer_state(&conn, &job.id, 0, "");
                Self::emit_job_update(progress_tx, &job.id, "completed", None);
            }
            Err(e) => {
                // Failure — check if we should retry
                let conn = db.lock().await;
                let retry_count = db::increment_retry_count(&conn, &job.id).unwrap_or(999);
                let max_retries = 3u32; // default; could be read from Job row in future

                if retry_count < max_retries {
                    // Transient: re-queue for retry
                    let delay = backoff_delay(retry_count, cfg);
                    let _ =
                        db::update_job_status(&conn, &job.id, "created", Some(&format!("retry {}/{} — waiting {}ms", retry_count, max_retries, delay)));
                    drop(conn);

                    Self::emit_job_update(
                        progress_tx,
                        &job.id,
                        "retrying",
                        Some(&format!("attempt {}/{}, delay {}ms", retry_count, max_retries, delay)),
                    );

                    tokio::time::sleep(Duration::from_millis(delay)).await;
                } else {
                    // Permanent failure
                    let _ = db::update_job_status(
                        &conn,
                        &job.id,
                        "failed",
                        Some(&format!("{}", e)),
                    );
                    Self::emit_job_update(
                        progress_tx,
                        &job.id,
                        "failed",
                        Some(&format!("{}", e)),
                    );
                }
            }
        }
    }

    /// Execute a job (stub — will be replaced with real file copy later).
    /// For now: parse config_json, validate it, simulate work, return Ok or Err.
    fn execute_job(job: &db::Job, _cfg: &config::Config) -> Result<(), String> {
        // Parse config — validate it's well-formed JSON
        let _config: serde_json::Value =
            serde_json::from_str(&job.config_json).map_err(|e| format!("invalid config: {}", e))?;

        // TODO: Wire throttle into actual file copy operations when copy engine is integrated

        // Simulate work
        std::thread::sleep(Duration::from_millis(10));

        // Simulated transient failure (for testing: job name "fail-once" fails first time)
        if job.name == "fail-once" {
            return Err("simulated transient failure".to_string());
        }

        Ok(())
    }

    /// Emit a ProgressEvent::JobUpdate via the broadcast channel.
    fn emit_job_update(
        tx: &broadcast::Sender<ProgressEvent>,
        job_id: &str,
        status: &str,
        detail: Option<&str>,
    ) {
        let event = ProgressEvent::JobUpdate {
            job_id: job_id.to_string(),
            status: status.to_string(),
            detail: detail.map(|s| s.to_string()),
            timestamp: chrono::Utc::now().to_rfc3339(),
        };
        let _ = tx.send(event);
    }

    /// Save all currently 'running' jobs to transfer_resume and reset them to 'created'.
    async fn save_in_progress_jobs(&self) {
        let conn = self.db.lock().await;
        let running_jobs = db::list_jobs(&conn, Some("running")).unwrap_or_default();
        for job in &running_jobs {
            let _ = db::save_transfer_state(&conn, &job.id, 0, "");
            let _ = db::update_job_status(&conn, &job.id, "created", Some("daemon shutdown"));
        }
        tracing::info!(
            "Saved {} in-progress jobs before shutdown",
            running_jobs.len()
        );
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> config::Config {
        config::Config {
            bind_addr: String::new(),
            port: 0,
            token: String::new(),
            data_dir: std::path::PathBuf::new(),
            token_path: std::path::PathBuf::new(),
            port_file: std::path::PathBuf::new(),
            db_path: std::path::PathBuf::new(),
            concurrency_limit: 4,
            retry_base_ms: 1000,
            retry_max_ms: 60000,
            retry_jitter_ms: 500,
            bandwidth_limit_bytes_per_sec: 0,
            bandwidth_schedule: Vec::new(),
            watch_dirs: Vec::new(),
            debounce_delay_ms: 2000,
            debounce_large_file_ms: 10000,
            large_file_threshold_bytes: 10485760,
        }
    }

    #[test]
    fn test_backoff_delay_attempt_0() {
        let cfg = test_config();
        let delay = backoff_delay(0, &cfg);
        // 1000 * 2^0 = 1000, capped at 60000, jitter 0..500
        // So delay is in [1000, 1500)
        assert!(
            delay >= 1000 && delay < 1500,
            "attempt 0 delay should be in [1000, 1500), got {}",
            delay
        );
    }

    #[test]
    fn test_backoff_delay_attempt_1() {
        let cfg = test_config();
        let delay = backoff_delay(1, &cfg);
        // 1000 * 2^1 = 2000, jitter 0..500 -> [2000, 2500)
        assert!(
            delay >= 2000 && delay < 2500,
            "attempt 1 delay should be in [2000, 2500), got {}",
            delay
        );
    }

    #[test]
    fn test_backoff_delay_attempt_2() {
        let cfg = test_config();
        let delay = backoff_delay(2, &cfg);
        // 1000 * 2^2 = 4000, jitter 0..500 -> [4000, 4500)
        assert!(
            delay >= 4000 && delay < 4500,
            "attempt 2 delay should be in [4000, 4500), got {}",
            delay
        );
    }

    #[test]
    fn test_backoff_delay_capped_at_max() {
        let mut cfg = test_config();
        cfg.retry_base_ms = 1000;
        cfg.retry_max_ms = 3000; // low cap for testing
        cfg.retry_jitter_ms = 0; // no jitter for deterministic test

        let delay = backoff_delay(10, &cfg);
        // 1000 * 2^10 = 1,024,000, capped at 3000, no jitter
        assert_eq!(delay, 3000, "should be capped at max_ms");
    }

    #[test]
    fn test_backoff_delay_with_jitter_range() {
        let cfg = test_config();
        // Run many times to ensure jitter varies (probabilistic)
        let mut values = Vec::new();
        for _ in 0..50 {
            values.push(backoff_delay(0, &cfg));
        }
        // Should see at least 2 different values with 50 samples (extremely likely)
        let unique: std::collections::HashSet<u64> = values.into_iter().collect();
        assert!(
            unique.len() > 1,
            "jitter should produce varied delays, got only {} unique values",
            unique.len()
        );
    }

    #[test]
    fn test_execute_job_success() {
        let cfg = test_config();
        let job = db::Job {
            id: "test-1".to_string(),
            name: "test-copy".to_string(),
            status: "running".to_string(),
            config_json: r#"{"source": "/tmp/a", "dest": "/tmp/b"}"#.to_string(),
            error_message: None,
            created_at: String::new(),
            updated_at: String::new(),
        };

        let result = JobExecutor::execute_job(&job, &cfg);
        assert!(
            result.is_ok(),
            "valid config should execute successfully, got: {:?}",
            result
        );
    }

    #[test]
    fn test_execute_job_invalid_config() {
        let cfg = test_config();
        let job = db::Job {
            id: "test-2".to_string(),
            name: "bad-copy".to_string(),
            status: "running".to_string(),
            config_json: "not valid json".to_string(),
            error_message: None,
            created_at: String::new(),
            updated_at: String::new(),
        };

        let result = JobExecutor::execute_job(&job, &cfg);
        assert!(
            result.is_err(),
            "invalid config should return error, got: {:?}",
            result
        );
    }

    #[test]
    fn test_backoff_delay_formula_exponential() {
        let cfg = test_config();
        // Without jitter, delay = min(base * 2^attempt, max)
        let d0 = backoff_delay(0, &cfg); // ~1000-1499
        let d1 = backoff_delay(1, &cfg); // ~2000-2499
        let d2 = backoff_delay(2, &cfg); // ~4000-4499

        // d1 should be roughly 2x d0 (allowing for jitter overlap)
        assert!(d1 > d0, "d1 ({}) should be > d0 ({})", d1, d0);
        assert!(d2 > d1, "d2 ({}) should be > d1 ({})", d2, d1);
    }
}
