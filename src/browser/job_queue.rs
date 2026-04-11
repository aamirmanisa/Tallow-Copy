//! Job queue and workflow orchestration system (T2.15).
//!
//! Lightweight Redis-stream-style queue for scrape jobs with:
//! - Priority ordering
//! - Visibility timeouts and reclaim of crashed workers
//! - Exponential backoff retries with jitter
//! - Dead letter queue for poison messages
//! - Backpressure to protect downstream systems
//! - Disk checkpointing for crash recovery
//! - Multi-step workflow engine with dependencies

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};
use std::fs;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub enum QueueError {
    BackpressureActive,
    JobNotFound,
    AlreadyAcked,
    IoError(String),
}

impl std::fmt::Display for QueueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QueueError::BackpressureActive => write!(f, "queue backpressure active"),
            QueueError::JobNotFound => write!(f, "job not found"),
            QueueError::AlreadyAcked => write!(f, "job already acked"),
            QueueError::IoError(msg) => write!(f, "io error: {}", msg),
        }
    }
}

impl std::error::Error for QueueError {}

// ---------------------------------------------------------------------------
// Job types
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JobType {
    ScrapePage,
    ExtractProduct,
    MatchProduct,
    ValidatePrice,
    SendAlert,
    RefreshCookies,
    WarmupProfile,
    ParseFlyer,
    SyncApi,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub job_type: JobType,
    pub priority: u8, // 0 = highest
    pub payload: serde_json::Value,
    pub created_at: i64,
    pub scheduled_for: i64, // not-before (unix seconds)
    pub attempts: u32,
    pub max_attempts: u32,
    pub backoff_ms: u64,
}

impl Job {
    pub fn new(job_type: JobType, payload: serde_json::Value) -> Self {
        let now = now_secs();
        let id = deterministic_id(&job_type, &payload, now);
        Self {
            id,
            job_type,
            priority: 5,
            payload,
            created_at: now,
            scheduled_for: now,
            attempts: 0,
            max_attempts: 5,
            backoff_ms: 1000,
        }
    }

    pub fn with_priority(mut self, priority: u8) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_max_attempts(mut self, max: u32) -> Self {
        self.max_attempts = max;
        self
    }

    pub fn scheduled_at(mut self, ts: i64) -> Self {
        self.scheduled_for = ts;
        self
    }
}

// BinaryHeap is a max-heap; we want lowest priority value first, then earliest scheduled.
impl PartialEq for Job {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl Eq for Job {}

impl Ord for Job {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reverse so smaller priority pops first.
        other
            .priority
            .cmp(&self.priority)
            .then_with(|| other.scheduled_for.cmp(&self.scheduled_for))
            .then_with(|| other.created_at.cmp(&self.created_at))
    }
}

impl PartialOrd for Job {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Debug)]
pub struct InFlightJob {
    pub job: Job,
    pub worker_id: String,
    pub started_at: Instant,
    pub visibility_timeout: Duration,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeadJob {
    pub job: Job,
    pub final_error: String,
    pub failed_at: i64,
    pub response_snapshot: Option<String>,
}

// ---------------------------------------------------------------------------
// Retry policy
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct RetryPolicy {
    pub initial_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub multiplier: f64,
    pub jitter: bool,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            initial_backoff_ms: 1000,
            max_backoff_ms: 3_600_000,
            multiplier: 2.0,
            jitter: true,
        }
    }
}

impl RetryPolicy {
    pub fn compute_backoff(&self, attempt: u32) -> u64 {
        let base = (self.initial_backoff_ms as f64) * self.multiplier.powi(attempt as i32);
        let capped = base.min(self.max_backoff_ms as f64);
        if self.jitter {
            let jitter_range = capped * 0.2;
            // Deterministic pseudo-random in [0,1)
            let r = ((attempt.wrapping_mul(2_654_435_761)) % 1000) as f64 / 1000.0;
            let signed = (r - 0.5) * 2.0 * jitter_range;
            (capped + signed).max(0.0) as u64
        } else {
            capped as u64
        }
    }
}

// ---------------------------------------------------------------------------
// QueueStats
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct QueueStats {
    pub pending_count: usize,
    pub in_flight_count: usize,
    pub dead_letter_count: usize,
    pub total_completed: u64,
    pub total_failed: u64,
    pub backpressure_active: bool,
}

// ---------------------------------------------------------------------------
// Checkpoint format
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    pending: Vec<Job>,
    dead_letter: Vec<DeadJob>,
    completed_count: u64,
    failed_count: u64,
    backpressure_threshold: usize,
}

// ---------------------------------------------------------------------------
// JobQueue
// ---------------------------------------------------------------------------

pub struct JobQueue {
    pending: Arc<Mutex<BinaryHeap<Job>>>,
    in_flight: Arc<RwLock<HashMap<String, InFlightJob>>>,
    dead_letter: Arc<Mutex<VecDeque<DeadJob>>>,
    backpressure_threshold: usize,
    completed_count: Arc<Mutex<u64>>,
    failed_count: Arc<Mutex<u64>>,
    retry_policy: RetryPolicy,
    default_visibility: Duration,
}

impl JobQueue {
    pub fn new(backpressure_threshold: usize) -> Self {
        Self {
            pending: Arc::new(Mutex::new(BinaryHeap::new())),
            in_flight: Arc::new(RwLock::new(HashMap::new())),
            dead_letter: Arc::new(Mutex::new(VecDeque::new())),
            backpressure_threshold,
            completed_count: Arc::new(Mutex::new(0)),
            failed_count: Arc::new(Mutex::new(0)),
            retry_policy: RetryPolicy::default(),
            default_visibility: Duration::from_secs(60),
        }
    }

    pub fn with_retry_policy(mut self, policy: RetryPolicy) -> Self {
        self.retry_policy = policy;
        self
    }

    pub fn with_visibility_timeout(mut self, timeout: Duration) -> Self {
        self.default_visibility = timeout;
        self
    }

    pub fn enqueue(&self, job: Job) -> Result<(), QueueError> {
        let mut pending = self.pending.lock().unwrap();
        let in_flight_len = self.in_flight.read().unwrap().len();
        if pending.len() + in_flight_len >= self.backpressure_threshold {
            return Err(QueueError::BackpressureActive);
        }
        pending.push(job);
        Ok(())
    }

    pub fn dequeue(&self, worker_id: &str) -> Option<Job> {
        let now = now_secs();
        let mut pending = self.pending.lock().unwrap();

        // Pop highest priority that is ready (scheduled_for <= now).
        // For not-ready jobs, hold them aside and reinsert after.
        let mut deferred: Vec<Job> = Vec::new();
        let chosen = loop {
            match pending.pop() {
                Some(job) => {
                    if job.scheduled_for <= now {
                        break Some(job);
                    } else {
                        deferred.push(job);
                    }
                }
                None => break None,
            }
        };
        for d in deferred {
            pending.push(d);
        }
        drop(pending);

        if let Some(job) = chosen {
            let mut in_flight = self.in_flight.write().unwrap();
            in_flight.insert(
                job.id.clone(),
                InFlightJob {
                    job: job.clone(),
                    worker_id: worker_id.to_string(),
                    started_at: Instant::now(),
                    visibility_timeout: self.default_visibility,
                },
            );
            Some(job)
        } else {
            None
        }
    }

    pub fn ack(&self, job_id: &str) -> Result<(), QueueError> {
        let mut in_flight = self.in_flight.write().unwrap();
        if in_flight.remove(job_id).is_none() {
            return Err(QueueError::JobNotFound);
        }
        *self.completed_count.lock().unwrap() += 1;
        Ok(())
    }

    pub fn nack(
        &self,
        job_id: &str,
        error: &str,
        snapshot: Option<String>,
    ) -> Result<(), QueueError> {
        let mut in_flight = self.in_flight.write().unwrap();
        let entry = in_flight.remove(job_id).ok_or(QueueError::JobNotFound)?;
        drop(in_flight);

        let mut job = entry.job;
        job.attempts += 1;

        if job.attempts >= job.max_attempts {
            *self.failed_count.lock().unwrap() += 1;
            self.dead_letter.lock().unwrap().push_back(DeadJob {
                job,
                final_error: error.to_string(),
                failed_at: now_secs(),
                response_snapshot: snapshot,
            });
            return Ok(());
        }

        let backoff_ms = self.retry_policy.compute_backoff(job.attempts);
        job.backoff_ms = backoff_ms;
        job.scheduled_for = now_secs() + (backoff_ms / 1000) as i64 + 1;
        self.pending.lock().unwrap().push(job);
        Ok(())
    }

    pub fn reclaim_expired(&self) -> usize {
        let now = Instant::now();
        let mut in_flight = self.in_flight.write().unwrap();
        let expired: Vec<String> = in_flight
            .iter()
            .filter(|(_, j)| now.duration_since(j.started_at) > j.visibility_timeout)
            .map(|(id, _)| id.clone())
            .collect();

        let count = expired.len();
        let mut pending = self.pending.lock().unwrap();
        for id in expired {
            if let Some(entry) = in_flight.remove(&id) {
                let mut job = entry.job;
                job.attempts += 1;
                pending.push(job);
            }
        }
        count
    }

    pub fn dead_letters(&self, limit: usize) -> Vec<DeadJob> {
        self.dead_letter
            .lock()
            .unwrap()
            .iter()
            .take(limit)
            .cloned()
            .collect()
    }

    pub fn requeue_dead(&self, job_id: &str) -> Result<(), QueueError> {
        let mut dlq = self.dead_letter.lock().unwrap();
        let pos = dlq
            .iter()
            .position(|d| d.job.id == job_id)
            .ok_or(QueueError::JobNotFound)?;
        let dead = dlq.remove(pos).unwrap();
        drop(dlq);
        let mut job = dead.job;
        job.attempts = 0;
        job.scheduled_for = now_secs();
        self.pending.lock().unwrap().push(job);
        Ok(())
    }

    pub fn checkpoint(&self, path: &str) -> Result<(), QueueError> {
        let pending: Vec<Job> = self.pending.lock().unwrap().iter().cloned().collect();
        let dlq: Vec<DeadJob> = self.dead_letter.lock().unwrap().iter().cloned().collect();
        let cp = Checkpoint {
            pending,
            dead_letter: dlq,
            completed_count: *self.completed_count.lock().unwrap(),
            failed_count: *self.failed_count.lock().unwrap(),
            backpressure_threshold: self.backpressure_threshold,
        };
        let bytes =
            serde_json::to_vec(&cp).map_err(|e| QueueError::IoError(e.to_string()))?;
        fs::write(path, bytes).map_err(|e| QueueError::IoError(e.to_string()))?;
        Ok(())
    }

    pub fn load_checkpoint(path: &str) -> Result<Self, QueueError> {
        let bytes = fs::read(path).map_err(|e| QueueError::IoError(e.to_string()))?;
        let cp: Checkpoint =
            serde_json::from_slice(&bytes).map_err(|e| QueueError::IoError(e.to_string()))?;
        let mut heap = BinaryHeap::new();
        for j in cp.pending {
            heap.push(j);
        }
        Ok(Self {
            pending: Arc::new(Mutex::new(heap)),
            in_flight: Arc::new(RwLock::new(HashMap::new())),
            dead_letter: Arc::new(Mutex::new(VecDeque::from(cp.dead_letter))),
            backpressure_threshold: cp.backpressure_threshold,
            completed_count: Arc::new(Mutex::new(cp.completed_count)),
            failed_count: Arc::new(Mutex::new(cp.failed_count)),
            retry_policy: RetryPolicy::default(),
            default_visibility: Duration::from_secs(60),
        })
    }

    pub fn stats(&self) -> QueueStats {
        let pending_count = self.pending.lock().unwrap().len();
        let in_flight_count = self.in_flight.read().unwrap().len();
        let dead_letter_count = self.dead_letter.lock().unwrap().len();
        QueueStats {
            pending_count,
            in_flight_count,
            dead_letter_count,
            total_completed: *self.completed_count.lock().unwrap(),
            total_failed: *self.failed_count.lock().unwrap(),
            backpressure_active: (pending_count + in_flight_count) >= self.backpressure_threshold,
        }
    }
}

// ---------------------------------------------------------------------------
// Workflow engine
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum WorkflowAction {
    Continue,
    Stop,
    Retry,
    Skip,
}

#[derive(Clone, Debug)]
pub enum WorkflowState {
    Pending,
    Running,
    Completed,
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct WorkflowStep {
    pub step_id: String,
    pub job_type: JobType,
    pub depends_on: Vec<String>,
    pub on_success: WorkflowAction,
    pub on_failure: WorkflowAction,
}

#[derive(Clone, Debug)]
pub struct Workflow {
    pub id: String,
    pub name: String,
    pub steps: Vec<WorkflowStep>,
    pub state: WorkflowState,
    completed_steps: HashSet<String>,
    failed_steps: HashSet<String>,
}

impl Workflow {
    pub fn new(id: impl Into<String>, name: impl Into<String>, steps: Vec<WorkflowStep>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            steps,
            state: WorkflowState::Pending,
            completed_steps: HashSet::new(),
            failed_steps: HashSet::new(),
        }
    }

    /// Returns step IDs whose dependencies are satisfied and not yet run.
    pub fn ready_steps(&self) -> Vec<&WorkflowStep> {
        self.steps
            .iter()
            .filter(|s| {
                !self.completed_steps.contains(&s.step_id)
                    && !self.failed_steps.contains(&s.step_id)
                    && s.depends_on.iter().all(|d| self.completed_steps.contains(d))
            })
            .collect()
    }

    pub fn mark_completed(&mut self, step_id: &str) {
        self.completed_steps.insert(step_id.to_string());
        if self.completed_steps.len() == self.steps.len() {
            self.state = WorkflowState::Completed;
        } else {
            self.state = WorkflowState::Running;
        }
    }

    pub fn mark_failed(&mut self, step_id: &str, error: &str) {
        self.failed_steps.insert(step_id.to_string());
        self.state = WorkflowState::Failed(format!("step {} failed: {}", step_id, error));
    }

    pub fn is_done(&self) -> bool {
        matches!(self.state, WorkflowState::Completed | WorkflowState::Failed(_))
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn deterministic_id(job_type: &JobType, payload: &serde_json::Value, ts: i64) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let bucket = ts / 60; // 1-minute buckets for idempotency
    let mut h = DefaultHasher::new();
    format!("{:?}", job_type).hash(&mut h);
    payload.to_string().hash(&mut h);
    bucket.hash(&mut h);
    format!("job_{:016x}", h.finish())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn mk(jt: JobType, prio: u8) -> Job {
        let mut j = Job::new(jt, json!({"x": prio}));
        j.priority = prio;
        // unique id per call
        j.id = format!("j_{}_{}", prio, rand_suffix());
        j
    }

    fn rand_suffix() -> String {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        N.fetch_add(1, Ordering::SeqCst).to_string()
    }

    #[test]
    fn enqueue_dequeue_basic() {
        let q = JobQueue::new(100);
        let j = mk(JobType::ScrapePage, 5);
        let id = j.id.clone();
        q.enqueue(j).unwrap();
        let got = q.dequeue("w1").unwrap();
        assert_eq!(got.id, id);
        assert_eq!(q.stats().in_flight_count, 1);
    }

    #[test]
    fn priority_ordering() {
        let q = JobQueue::new(100);
        q.enqueue(mk(JobType::ScrapePage, 9)).unwrap();
        q.enqueue(mk(JobType::ScrapePage, 1)).unwrap();
        q.enqueue(mk(JobType::ScrapePage, 5)).unwrap();
        assert_eq!(q.dequeue("w").unwrap().priority, 1);
        assert_eq!(q.dequeue("w").unwrap().priority, 5);
        assert_eq!(q.dequeue("w").unwrap().priority, 9);
    }

    #[test]
    fn ack_removes_in_flight() {
        let q = JobQueue::new(10);
        let j = mk(JobType::ScrapePage, 5);
        let id = j.id.clone();
        q.enqueue(j).unwrap();
        q.dequeue("w").unwrap();
        q.ack(&id).unwrap();
        assert_eq!(q.stats().in_flight_count, 0);
        assert_eq!(q.stats().total_completed, 1);
    }

    #[test]
    fn nack_retries_with_backoff() {
        let q = JobQueue::new(10);
        let mut j = mk(JobType::ScrapePage, 5);
        j.max_attempts = 3;
        let id = j.id.clone();
        q.enqueue(j).unwrap();
        q.dequeue("w").unwrap();
        q.nack(&id, "boom", None).unwrap();
        assert_eq!(q.stats().in_flight_count, 0);
        assert_eq!(q.stats().pending_count, 1);
    }

    #[test]
    fn nack_exceeds_max_attempts_to_dlq() {
        let q = JobQueue::new(10);
        let mut j = mk(JobType::ScrapePage, 5);
        j.max_attempts = 2;
        j.attempts = 1; // next nack pushes to DLQ
        let id = j.id.clone();
        q.enqueue(j).unwrap();
        q.dequeue("w").unwrap();
        q.nack(&id, "fatal", Some("<html/>".into())).unwrap();
        assert_eq!(q.stats().dead_letter_count, 1);
        assert_eq!(q.stats().total_failed, 1);
        let dl = q.dead_letters(10);
        assert_eq!(dl[0].final_error, "fatal");
    }

    #[test]
    fn reclaim_expired_jobs() {
        let q = JobQueue::new(10).with_visibility_timeout(Duration::from_millis(10));
        let j = mk(JobType::ScrapePage, 5);
        q.enqueue(j).unwrap();
        q.dequeue("worker_dead").unwrap();
        std::thread::sleep(Duration::from_millis(30));
        let n = q.reclaim_expired();
        assert_eq!(n, 1);
        assert_eq!(q.stats().pending_count, 1);
    }

    #[test]
    fn backpressure_rejects_new_jobs() {
        let q = JobQueue::new(2);
        q.enqueue(mk(JobType::ScrapePage, 5)).unwrap();
        q.enqueue(mk(JobType::ScrapePage, 5)).unwrap();
        let r = q.enqueue(mk(JobType::ScrapePage, 5));
        assert!(matches!(r, Err(QueueError::BackpressureActive)));
        assert!(q.stats().backpressure_active);
    }

    #[test]
    fn checkpoint_save_load() {
        let dir = std::env::temp_dir().join(format!("tallow_jq_{}", rand_suffix()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cp.json");
        let path_s = path.to_string_lossy().to_string();

        let q = JobQueue::new(50);
        q.enqueue(mk(JobType::ScrapePage, 3)).unwrap();
        q.enqueue(mk(JobType::ExtractProduct, 7)).unwrap();
        q.checkpoint(&path_s).unwrap();

        let q2 = JobQueue::load_checkpoint(&path_s).unwrap();
        assert_eq!(q2.stats().pending_count, 2);
        let first = q2.dequeue("w").unwrap();
        assert_eq!(first.priority, 3);
    }

    #[test]
    fn retry_policy_backoff_and_jitter() {
        let p = RetryPolicy::default();
        let b1 = p.compute_backoff(1);
        let b2 = p.compute_backoff(2);
        let b3 = p.compute_backoff(3);
        // Generally increasing (jitter ±20% allows minor noise)
        assert!(b2 > b1 / 2);
        assert!(b3 > b1);
        // Capped
        let huge = p.compute_backoff(50);
        assert!(huge <= p.max_backoff_ms + (p.max_backoff_ms / 5));

        let no_jitter = RetryPolicy {
            jitter: false,
            ..RetryPolicy::default()
        };
        assert_eq!(no_jitter.compute_backoff(0), 1000);
        assert_eq!(no_jitter.compute_backoff(1), 2000);
        assert_eq!(no_jitter.compute_backoff(2), 4000);
    }

    #[test]
    fn workflow_with_step_dependencies() {
        let steps = vec![
            WorkflowStep {
                step_id: "scrape".into(),
                job_type: JobType::ScrapePage,
                depends_on: vec![],
                on_success: WorkflowAction::Continue,
                on_failure: WorkflowAction::Retry,
            },
            WorkflowStep {
                step_id: "extract".into(),
                job_type: JobType::ExtractProduct,
                depends_on: vec!["scrape".into()],
                on_success: WorkflowAction::Continue,
                on_failure: WorkflowAction::Stop,
            },
            WorkflowStep {
                step_id: "match".into(),
                job_type: JobType::MatchProduct,
                depends_on: vec!["extract".into()],
                on_success: WorkflowAction::Continue,
                on_failure: WorkflowAction::Skip,
            },
            WorkflowStep {
                step_id: "alert".into(),
                job_type: JobType::SendAlert,
                depends_on: vec!["match".into()],
                on_success: WorkflowAction::Stop,
                on_failure: WorkflowAction::Stop,
            },
        ];

        let mut wf = Workflow::new("wf1", "price-pipeline", steps);
        let ready: Vec<String> = wf.ready_steps().iter().map(|s| s.step_id.clone()).collect();
        assert_eq!(ready, vec!["scrape"]);

        wf.mark_completed("scrape");
        let ready: Vec<String> = wf.ready_steps().iter().map(|s| s.step_id.clone()).collect();
        assert_eq!(ready, vec!["extract"]);

        wf.mark_completed("extract");
        wf.mark_completed("match");
        wf.mark_completed("alert");
        assert!(wf.is_done());
        assert!(matches!(wf.state, WorkflowState::Completed));
    }
}
