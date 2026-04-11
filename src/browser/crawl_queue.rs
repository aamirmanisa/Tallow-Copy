//! Persistent URL queue with deduplication for crawl job scheduling.
//!
//! Provides a priority-based job queue that deduplicates URLs and supports
//! checkpoint save/load for crash recovery via JSON serialization.

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// A single crawl job with URL, priority, retry tracking, and domain info.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrawlJob {
    /// The URL to crawl.
    pub url: String,
    /// Priority (0 = highest, 255 = lowest).
    pub priority: u8,
    /// Number of times this job has been retried.
    pub retries: u8,
    /// Maximum number of retries before the job is dropped.
    pub max_retries: u8,
    /// The domain extracted from the URL.
    pub domain: String,
    /// Depth in the crawl tree (0 = seed URL).
    pub depth: u32,
}

impl CrawlJob {
    /// Create a new crawl job from a URL with the given priority.
    pub fn new(url: &str, priority: u8) -> Self {
        let domain = extract_domain(url);
        Self {
            url: url.to_string(),
            priority,
            retries: 0,
            max_retries: 3,
            domain,
            depth: 0,
        }
    }

    /// Create a crawl job with depth information (for discovered links).
    pub fn with_depth(url: &str, priority: u8, depth: u32) -> Self {
        let domain = extract_domain(url);
        Self {
            url: url.to_string(),
            priority,
            retries: 0,
            max_retries: 3,
            domain,
            depth,
        }
    }

    /// Whether this job can be retried.
    pub fn can_retry(&self) -> bool {
        self.retries < self.max_retries
    }

    /// Increment the retry counter and return a clone for re-queuing.
    pub fn retried(&self) -> Self {
        let mut job = self.clone();
        job.retries += 1;
        // Lower priority on retry
        job.priority = job.priority.saturating_add(10);
        job
    }
}

/// Checkpoint format for serialization.
#[derive(Serialize, Deserialize)]
struct QueueCheckpoint {
    seen: Vec<String>,
    queue: Vec<CrawlJob>,
}

/// Persistent URL queue with deduplication and priority ordering.
///
/// Jobs are ordered by priority (lower number = higher priority).
/// URLs that have already been seen are rejected on push.
pub struct CrawlQueue {
    /// Set of all URLs seen (for deduplication).
    seen: HashSet<String>,
    /// The priority queue implemented as a sorted VecDeque.
    queue: VecDeque<CrawlJob>,
    /// Maximum queue size (0 = unlimited).
    max_size: usize,
}

impl CrawlQueue {
    /// Create a new empty crawl queue.
    pub fn new() -> Self {
        Self {
            seen: HashSet::new(),
            queue: VecDeque::new(),
            max_size: 0,
        }
    }

    /// Create a queue with a maximum size limit.
    pub fn with_max_size(max_size: usize) -> Self {
        Self {
            seen: HashSet::new(),
            queue: VecDeque::new(),
            max_size,
        }
    }

    /// Push a URL into the queue with the given priority.
    ///
    /// Returns `false` if the URL has already been seen (duplicate).
    /// The URL is normalized before deduplication (trailing slash, fragment removal).
    pub fn push(&mut self, url: &str, priority: u8) -> bool {
        let normalized = normalize_url(url);
        if self.seen.contains(&normalized) {
            return false;
        }
        if self.max_size > 0 && self.queue.len() >= self.max_size {
            return false;
        }
        self.seen.insert(normalized);
        let job = CrawlJob::new(url, priority);
        self.insert_by_priority(job);
        true
    }

    /// Push a pre-built CrawlJob into the queue.
    ///
    /// Returns `false` if the URL has already been seen.
    pub fn push_job(&mut self, job: CrawlJob) -> bool {
        let normalized = normalize_url(&job.url);
        if self.seen.contains(&normalized) {
            return false;
        }
        if self.max_size > 0 && self.queue.len() >= self.max_size {
            return false;
        }
        self.seen.insert(normalized);
        self.insert_by_priority(job);
        true
    }

    /// Re-queue a failed job for retry (bypasses deduplication).
    ///
    /// Returns `false` if the job has exhausted its retries.
    pub fn retry(&mut self, job: &CrawlJob) -> bool {
        if !job.can_retry() {
            return false;
        }
        let retried = job.retried();
        self.insert_by_priority(retried);
        true
    }

    /// Pop the highest-priority job from the queue.
    pub fn pop(&mut self) -> Option<CrawlJob> {
        self.queue.pop_front()
    }

    /// Peek at the next job without removing it.
    pub fn peek(&self) -> Option<&CrawlJob> {
        self.queue.front()
    }

    /// Number of jobs currently in the queue.
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// Whether the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Total number of unique URLs seen (including already-processed ones).
    pub fn seen_count(&self) -> usize {
        self.seen.len()
    }

    /// Check if a URL has been seen before.
    pub fn has_seen(&self, url: &str) -> bool {
        self.seen.contains(&normalize_url(url))
    }

    /// Mark a URL as seen without adding it to the queue.
    /// Useful for pre-seeding the dedup set (e.g., with previously crawled URLs).
    pub fn mark_seen(&mut self, url: &str) {
        self.seen.insert(normalize_url(url));
    }

    /// Drain all jobs for a specific domain.
    pub fn drain_domain(&mut self, domain: &str) -> Vec<CrawlJob> {
        let mut domain_jobs = Vec::new();
        let mut remaining = VecDeque::new();
        for job in self.queue.drain(..) {
            if job.domain == domain {
                domain_jobs.push(job);
            } else {
                remaining.push_back(job);
            }
        }
        self.queue = remaining;
        domain_jobs
    }

    /// Clear the queue and the seen set.
    pub fn clear(&mut self) {
        self.queue.clear();
        self.seen.clear();
    }

    /// Save the current queue state to a JSON checkpoint file.
    pub fn save_checkpoint(&self, path: &str) -> Result<(), std::io::Error> {
        let checkpoint = QueueCheckpoint {
            seen: self.seen.iter().cloned().collect(),
            queue: self.queue.iter().cloned().collect(),
        };
        let json = serde_json::to_string_pretty(&checkpoint)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        // Write atomically: write to temp file, then rename
        let tmp_path = format!("{path}.tmp");
        fs::write(&tmp_path, &json)?;
        fs::rename(&tmp_path, path)?;
        Ok(())
    }

    /// Load a queue from a JSON checkpoint file.
    pub fn load_checkpoint(path: &str) -> Result<Self, std::io::Error> {
        let data = fs::read_to_string(path)?;
        let checkpoint: QueueCheckpoint = serde_json::from_str(&data)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let seen: HashSet<String> = checkpoint.seen.into_iter().collect();
        let queue: VecDeque<CrawlJob> = checkpoint.queue.into_iter().collect();
        Ok(Self {
            seen,
            queue,
            max_size: 0,
        })
    }

    /// Insert a job maintaining priority order (lower priority number = front).
    fn insert_by_priority(&mut self, job: CrawlJob) {
        let pos = self
            .queue
            .iter()
            .position(|j| j.priority > job.priority)
            .unwrap_or(self.queue.len());
        self.queue.insert(pos, job);
    }
}

impl Default for CrawlQueue {
    fn default() -> Self {
        Self::new()
    }
}

/// Normalize a URL for deduplication: remove fragment, trailing slash,
/// and lowercase the scheme+host.
fn normalize_url(url: &str) -> String {
    let mut s = url.to_string();
    // Remove fragment
    if let Some(idx) = s.find('#') {
        s.truncate(idx);
    }
    // Remove trailing slash (but keep root "/")
    if s.ends_with('/') && s.len() > 1 {
        let path_start = s.find("://").map(|i| i + 3).unwrap_or(0);
        // Only strip if there's a path component (not just "https://example.com/")
        if s[path_start..].contains('/') && s.len() > path_start + s[path_start..].find('/').unwrap_or(0) + 1 {
            // Keep the trailing slash for root paths like "https://example.com/"
            let after_host = &s[path_start..];
            let slash_pos = after_host.find('/').unwrap_or(after_host.len());
            let path_part = &after_host[slash_pos..];
            if path_part != "/" {
                s.truncate(s.len() - 1);
            }
        }
    }
    // Lowercase scheme and host
    if let Some(scheme_end) = s.find("://") {
        let host_start = scheme_end + 3;
        let host_end = s[host_start..]
            .find('/')
            .map(|i| host_start + i)
            .unwrap_or(s.len());
        let lowered = format!(
            "{}{}{}",
            s[..host_start].to_lowercase(),
            s[host_start..host_end].to_lowercase(),
            &s[host_end..]
        );
        return lowered;
    }
    s
}

/// Extract the domain from a URL string.
fn extract_domain(url: &str) -> String {
    let without_scheme = url
        .find("://")
        .map(|i| &url[i + 3..])
        .unwrap_or(url);
    let host = without_scheme
        .find('/')
        .map(|i| &without_scheme[..i])
        .unwrap_or(without_scheme);
    // Strip port
    let domain = host
        .rfind(':')
        .and_then(|i| {
            // Make sure it's a port, not part of IPv6
            if host[i + 1..].chars().all(|c| c.is_ascii_digit()) {
                Some(&host[..i])
            } else {
                None
            }
        })
        .unwrap_or(host);
    domain.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_push_and_pop() {
        let mut q = CrawlQueue::new();
        assert!(q.push("https://example.com/a", 5));
        assert!(q.push("https://example.com/b", 1));
        assert!(q.push("https://example.com/c", 3));
        assert_eq!(q.len(), 3);

        // Should pop in priority order
        let j1 = q.pop().unwrap();
        assert_eq!(j1.priority, 1);
        assert!(j1.url.contains("/b"));

        let j2 = q.pop().unwrap();
        assert_eq!(j2.priority, 3);

        let j3 = q.pop().unwrap();
        assert_eq!(j3.priority, 5);

        assert!(q.pop().is_none());
    }

    #[test]
    fn test_deduplication() {
        let mut q = CrawlQueue::new();
        assert!(q.push("https://example.com/page", 1));
        assert!(!q.push("https://example.com/page", 2)); // duplicate
        assert_eq!(q.len(), 1);
    }

    #[test]
    fn test_dedup_with_fragment() {
        let mut q = CrawlQueue::new();
        assert!(q.push("https://example.com/page#section1", 1));
        assert!(!q.push("https://example.com/page#section2", 2)); // same after normalization
        assert_eq!(q.len(), 1);
    }

    #[test]
    fn test_max_size() {
        let mut q = CrawlQueue::with_max_size(2);
        assert!(q.push("https://a.com", 1));
        assert!(q.push("https://b.com", 1));
        assert!(!q.push("https://c.com", 1)); // queue full
        assert_eq!(q.len(), 2);
    }

    #[test]
    fn test_retry() {
        let mut q = CrawlQueue::new();
        q.push("https://example.com/fail", 5);
        let job = q.pop().unwrap();
        assert_eq!(job.retries, 0);

        assert!(q.retry(&job));
        let retried = q.pop().unwrap();
        assert_eq!(retried.retries, 1);
        assert_eq!(retried.priority, 15); // priority degraded
    }

    #[test]
    fn test_retry_exhausted() {
        let mut q = CrawlQueue::new();
        let mut job = CrawlJob::new("https://example.com", 1);
        job.retries = 3;
        job.max_retries = 3;
        assert!(!q.retry(&job));
    }

    #[test]
    fn test_extract_domain() {
        assert_eq!(extract_domain("https://example.com/path"), "example.com");
        assert_eq!(extract_domain("https://example.com:8080/path"), "example.com");
        assert_eq!(extract_domain("http://SUB.Example.COM/"), "sub.example.com");
    }

    #[test]
    fn test_normalize_url() {
        assert_eq!(
            normalize_url("HTTPS://Example.COM/Page#frag"),
            "https://example.com/Page"
        );
    }

    #[test]
    fn test_has_seen() {
        let mut q = CrawlQueue::new();
        q.push("https://example.com/a", 1);
        assert!(q.has_seen("https://example.com/a"));
        assert!(!q.has_seen("https://example.com/b"));
    }

    #[test]
    fn test_drain_domain() {
        let mut q = CrawlQueue::new();
        q.push("https://a.com/1", 1);
        q.push("https://b.com/1", 1);
        q.push("https://a.com/2", 1);
        let drained = q.drain_domain("a.com");
        assert_eq!(drained.len(), 2);
        assert_eq!(q.len(), 1);
    }

    #[test]
    fn test_checkpoint_roundtrip() {
        let mut q = CrawlQueue::new();
        q.push("https://example.com/a", 1);
        q.push("https://example.com/b", 5);
        q.push("https://example.com/c", 3);

        let tmp = std::env::temp_dir().join("tallow_queue_test.json");
        let path = tmp.to_str().unwrap();
        q.save_checkpoint(path).unwrap();

        let loaded = CrawlQueue::load_checkpoint(path).unwrap();
        assert_eq!(loaded.len(), 3);
        assert_eq!(loaded.seen_count(), 3);

        // Clean up
        let _ = fs::remove_file(path);
    }
}
