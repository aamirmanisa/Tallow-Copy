//! Browser pool manager for Tallow.
//!
//! Manages a pool of browser instances with semaphore-gated acquire/release,
//! crash detection and replacement, recycling between tasks, proxy rotation,
//! and observable stats.

use std::fmt;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

use tokio::sync::{Mutex, Semaphore, OwnedSemaphorePermit};

use super::cdp::CdpClient;
use super::error::BrowserError;
use super::process::{BrowserConfig, BrowserProcess};

/// State of a browser instance in the pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserState {
    /// Instance is available for use.
    Idle,
    /// Instance is currently in use by a task.
    Active,
    /// Instance has crashed and needs replacement.
    Crashed,
}

impl fmt::Display for BrowserState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BrowserState::Idle => write!(f, "idle"),
            BrowserState::Active => write!(f, "active"),
            BrowserState::Crashed => write!(f, "crashed"),
        }
    }
}

/// A browser instance managed by the pool.
pub struct PooledBrowser {
    /// The underlying browser process.
    pub process: BrowserProcess,
    /// CDP client connected to this browser.
    pub client: CdpClient,
    /// CDP session ID for this browser's default page.
    pub session_id: String,
    /// Current state of this instance.
    state: BrowserState,
    /// Number of tasks completed by this instance.
    tasks_completed: u32,
    /// Proxy URL assigned to this instance (if any).
    #[allow(dead_code)]
    proxy: Option<String>,
    /// Position in the pool's instance vector.
    #[allow(dead_code)]
    index: usize,
}

/// Configuration for a browser pool.
#[derive(Debug, Clone)]
pub struct PoolConfig {
    /// Maximum number of browser instances (default: 4).
    pub max_size: usize,
    /// Recycle instance after this many tasks (default: 100).
    pub max_tasks_per_instance: u32,
    /// Browser launch configuration.
    pub browser_config: BrowserConfig,
    /// Proxy URLs for IPPool-style routing (empty = no proxy).
    pub proxies: Vec<String>,
    /// Route browser traffic through Tor (default: false).
    pub tor_enabled: bool,
    /// Number of Tor instances to spawn for pool rotation (default: 1).
    pub tor_instances: usize,
    /// Clear cookies/storage on release (default: true).
    pub recycle_on_release: bool,
}

impl Default for PoolConfig {
    fn default() -> Self {
        Self {
            max_size: 4,
            max_tasks_per_instance: 100,
            browser_config: BrowserConfig::default(),
            proxies: Vec::new(),
            tor_enabled: false,
            tor_instances: 1,
            recycle_on_release: true,
        }
    }
}

/// Atomic counters for pool statistics.
pub struct PoolStats {
    /// Number of currently active (in-use) instances.
    pub active: AtomicU32,
    /// Number of currently idle (available) instances.
    pub idle: AtomicU32,
    /// Number of instances that have crashed and not yet been replaced.
    pub crashed: AtomicU32,
    /// Total tasks completed across all instances.
    pub total_tasks: AtomicU64,
    /// Total browser instances ever created.
    pub total_created: AtomicU64,
    /// Total recycle operations (cookie/storage clears).
    pub total_recycled: AtomicU64,
}

impl PoolStats {
    /// Create a new PoolStats with all zeroes.
    fn new() -> Self {
        Self {
            active: AtomicU32::new(0),
            idle: AtomicU32::new(0),
            crashed: AtomicU32::new(0),
            total_tasks: AtomicU64::new(0),
            total_created: AtomicU64::new(0),
            total_recycled: AtomicU64::new(0),
        }
    }
}

/// A snapshot of pool statistics at a point in time.
#[derive(Debug, Clone)]
pub struct PoolSnapshot {
    /// Number of currently active instances.
    pub active: u32,
    /// Number of currently idle instances.
    pub idle: u32,
    /// Number of crashed instances.
    pub crashed: u32,
    /// Total tasks completed.
    pub total_tasks: u64,
    /// Total instances ever created.
    pub total_created: u64,
    /// Total recycle operations.
    pub total_recycled: u64,
    /// Maximum pool size.
    pub max_size: usize,
}

impl fmt::Display for PoolSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Pool[{}/{} active, {} idle, {} crashed | tasks: {}, created: {}, recycled: {}]",
            self.active, self.max_size, self.idle, self.crashed,
            self.total_tasks, self.total_created, self.total_recycled
        )
    }
}

/// Handle returned by `BrowserPool::acquire()`.
///
/// Holds a reference to the acquired browser's CdpClient and session,
/// plus the semaphore permit that is automatically released on drop.
pub struct PoolHandle {
    /// CDP client for the acquired browser instance.
    pub client: CdpClient,
    /// CDP session ID for the acquired browser.
    pub session_id: String,
    /// Index of this instance in the pool.
    pub index: usize,
    /// Semaphore permit -- released on drop.
    _permit: OwnedSemaphorePermit,
}

/// Browser pool manager.
///
/// Lazily creates browser instances up to `max_size`, gates concurrent
/// access with a semaphore, and recycles/replaces instances as needed.
pub struct BrowserPool {
    config: PoolConfig,
    instances: Arc<Mutex<Vec<Option<PooledBrowser>>>>,
    semaphore: Arc<Semaphore>,
    stats: Arc<PoolStats>,
}

impl fmt::Debug for BrowserPool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BrowserPool")
            .field("config", &self.config)
            .field("max_size", &self.config.max_size)
            .finish_non_exhaustive()
    }
}

impl BrowserPool {
    /// Create a new browser pool with the given configuration.
    ///
    /// Instances are created lazily on first `acquire()` -- no browsers
    /// are launched at construction time.
    pub async fn new(config: PoolConfig) -> Result<Self, BrowserError> {
        let max_size = config.max_size;
        if max_size == 0 {
            return Err(BrowserError::PoolError(
                "max_size must be at least 1".to_string(),
            ));
        }

        let mut instances = Vec::with_capacity(max_size);
        for _ in 0..max_size {
            instances.push(None);
        }

        Ok(Self {
            config,
            instances: Arc::new(Mutex::new(instances)),
            semaphore: Arc::new(Semaphore::new(max_size)),
            stats: Arc::new(PoolStats::new()),
        })
    }

    /// Acquire a browser instance from the pool.
    ///
    /// Blocks until a semaphore permit is available (i.e., pool is not full).
    /// Finds an idle instance or launches a new one in an empty slot.
    /// Health-checks idle instances before returning them.
    pub async fn acquire(&self) -> Result<PoolHandle, BrowserError> {
        // Acquire semaphore permit (blocks if all slots are busy)
        let permit = Arc::clone(&self.semaphore)
            .acquire_owned()
            .await
            .map_err(|_| BrowserError::PoolExhausted)?;

        let mut instances = self.instances.lock().await;

        // First: try to find an Idle instance
        let mut idle_index = None;
        for (i, slot) in instances.iter().enumerate() {
            if let Some(inst) = slot {
                if inst.state == BrowserState::Idle {
                    idle_index = Some(i);
                    break;
                }
            }
        }

        if let Some(idx) = idle_index {
            // Health-check the idle instance
            let healthy = {
                let inst = instances[idx].as_ref().unwrap();
                Self::check_health(inst).await
            };

            if healthy {
                // Mark as Active and return
                let inst = instances[idx].as_mut().unwrap();
                inst.state = BrowserState::Active;
                self.stats.active.fetch_add(1, Ordering::Relaxed);
                self.stats.idle.fetch_sub(1, Ordering::Relaxed);

                return Ok(PoolHandle {
                    client: inst.client.clone(),
                    session_id: inst.session_id.clone(),
                    index: idx,
                    _permit: permit,
                });
            } else {
                // Instance is dead -- mark as crashed and replace
                let inst = instances[idx].as_mut().unwrap();
                inst.state = BrowserState::Crashed;
                self.stats.idle.fetch_sub(1, Ordering::Relaxed);
                self.stats.crashed.fetch_add(1, Ordering::Relaxed);

                // Kill and clear the slot
                instances[idx].as_mut().unwrap().process.kill();
                instances[idx] = None;
                self.stats.crashed.fetch_sub(1, Ordering::Relaxed);

                // Launch replacement
                let new_inst = self.launch_instance(idx).await?;
                let handle = PoolHandle {
                    client: new_inst.client.clone(),
                    session_id: new_inst.session_id.clone(),
                    index: idx,
                    _permit: permit,
                };
                instances[idx] = Some(new_inst);
                self.stats.active.fetch_add(1, Ordering::Relaxed);
                return Ok(handle);
            }
        }

        // No idle instance found -- find an empty slot and launch a new browser
        let empty_index = instances.iter().position(|slot| slot.is_none());
        if let Some(idx) = empty_index {
            let new_inst = self.launch_instance(idx).await?;
            let handle = PoolHandle {
                client: new_inst.client.clone(),
                session_id: new_inst.session_id.clone(),
                index: idx,
                _permit: permit,
            };
            instances[idx] = Some(new_inst);
            self.stats.active.fetch_add(1, Ordering::Relaxed);
            return Ok(handle);
        }

        // Should not reach here (semaphore guarantees a slot), but be safe
        drop(instances);
        Err(BrowserError::PoolExhausted)
    }

    /// Release a browser instance back to the pool.
    ///
    /// If `recycle_on_release` is enabled, clears cookies and cache.
    /// If the instance has completed `max_tasks_per_instance` tasks,
    /// the instance is retired (killed) and the slot is cleared for
    /// a fresh browser on next acquire.
    pub async fn release(&self, index: usize) -> Result<(), BrowserError> {
        let mut instances = self.instances.lock().await;

        let slot = instances.get_mut(index).ok_or_else(|| {
            BrowserError::PoolError(format!("invalid pool index: {index}"))
        })?;

        let inst = match slot {
            Some(inst) => inst,
            None => return Ok(()), // Already cleared
        };

        // Increment tasks completed
        inst.tasks_completed += 1;
        self.stats.total_tasks.fetch_add(1, Ordering::Relaxed);

        // Recycle: clear cookies and cache
        if self.config.recycle_on_release {
            // Best-effort: don't fail release if recycling fails
            let _ = inst
                .client
                .send_command("Network.clearBrowserCookies", None)
                .await;
            let _ = inst
                .client
                .send_command("Network.clearBrowserCache", None)
                .await;
            self.stats.total_recycled.fetch_add(1, Ordering::Relaxed);
        }

        // Check if instance should be retired
        if inst.tasks_completed >= self.config.max_tasks_per_instance {
            inst.process.kill();
            *slot = None;
            self.stats.active.fetch_sub(1, Ordering::Relaxed);
            // Slot is now empty -- next acquire will create a fresh instance
            return Ok(());
        }

        // Mark as idle
        inst.state = BrowserState::Idle;
        self.stats.active.fetch_sub(1, Ordering::Relaxed);
        self.stats.idle.fetch_add(1, Ordering::Relaxed);

        Ok(())
    }

    /// Check if a pooled browser instance is still alive.
    ///
    /// Sends `Browser.getVersion` with a 2-second timeout.
    async fn check_health(instance: &PooledBrowser) -> bool {
        let client = instance.client.clone();
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            client.send_command("Browser.getVersion", None),
        )
        .await;

        matches!(result, Ok(Ok(_)))
    }

    /// Replace a crashed browser instance at the given index.
    ///
    /// Kills the old process, launches a new browser in the same slot
    /// with the same proxy assignment.
    pub async fn replace_crashed(&self, index: usize) -> Result<(), BrowserError> {
        let mut instances = self.instances.lock().await;

        let slot = instances.get_mut(index).ok_or_else(|| {
            BrowserError::PoolError(format!("invalid pool index: {index}"))
        })?;

        // Kill old process if present
        if let Some(inst) = slot {
            inst.process.kill();
            if inst.state == BrowserState::Crashed {
                self.stats.crashed.fetch_sub(1, Ordering::Relaxed);
            } else {
                // Adjust whatever state it was in
                match inst.state {
                    BrowserState::Idle => {
                        self.stats.idle.fetch_sub(1, Ordering::Relaxed);
                    }
                    BrowserState::Active => {
                        self.stats.active.fetch_sub(1, Ordering::Relaxed);
                    }
                    _ => {}
                }
            }
        }

        // Clear slot and launch fresh instance
        *slot = None;
        let new_inst = self.launch_instance(index).await?;
        *slot = Some(new_inst);
        self.stats.idle.fetch_add(1, Ordering::Relaxed);

        Ok(())
    }

    /// Return a snapshot of current pool statistics.
    pub fn stats(&self) -> PoolSnapshot {
        PoolSnapshot {
            active: self.stats.active.load(Ordering::Relaxed),
            idle: self.stats.idle.load(Ordering::Relaxed),
            crashed: self.stats.crashed.load(Ordering::Relaxed),
            total_tasks: self.stats.total_tasks.load(Ordering::Relaxed),
            total_created: self.stats.total_created.load(Ordering::Relaxed),
            total_recycled: self.stats.total_recycled.load(Ordering::Relaxed),
            max_size: self.config.max_size,
        }
    }

    /// Shut down the pool, killing all browser processes.
    pub async fn shutdown(&self) -> Result<(), BrowserError> {
        let mut instances = self.instances.lock().await;
        for slot in instances.iter_mut() {
            if let Some(inst) = slot {
                inst.process.kill();
            }
            *slot = None;
        }
        self.stats.active.store(0, Ordering::Relaxed);
        self.stats.idle.store(0, Ordering::Relaxed);
        self.stats.crashed.store(0, Ordering::Relaxed);
        Ok(())
    }

    /// Check health of all non-empty instances.
    ///
    /// Returns a list of `(index, healthy)` pairs.
    pub async fn health_check_all(&self) -> Vec<(usize, bool)> {
        let instances = self.instances.lock().await;
        let mut results = Vec::new();

        for (i, slot) in instances.iter().enumerate() {
            if let Some(inst) = slot {
                let healthy = Self::check_health(inst).await;
                results.push((i, healthy));
            }
        }

        results
    }

    /// Get the proxy assigned to a given pool index.
    ///
    /// Returns `None` if no proxies are configured.
    /// Uses round-robin: `proxies[index % proxies.len()]`.
    pub fn proxy_for_index(&self, index: usize) -> Option<String> {
        if self.config.proxies.is_empty() {
            None
        } else {
            Some(self.config.proxies[index % self.config.proxies.len()].clone())
        }
    }

    /// Return the proxy assignment for each occupied instance slot.
    pub async fn instance_proxies(&self) -> Vec<(usize, Option<String>)> {
        let instances = self.instances.lock().await;
        let mut result = Vec::new();
        for (i, slot) in instances.iter().enumerate() {
            if slot.is_some() {
                result.push((i, self.proxy_for_index(i)));
            }
        }
        result
    }

    // -----------------------------------------------------------------------
    // Flat session management (Phase 48-01)
    // -----------------------------------------------------------------------

    /// Create multiple tabs (flat sessions) within a single browser instance.
    ///
    /// Instead of launching N browser processes, creates N targets within
    /// a single browser. Each target gets its own flat CDP session multiplexed
    /// over one WebSocket connection. Supports 50+ tabs per browser.
    ///
    /// Returns a Vec of `(session_id, target_id)` pairs.
    pub async fn create_flat_sessions(
        &self,
        count: usize,
        context_id: Option<&str>,
    ) -> Result<Vec<(String, String)>, BrowserError> {
        if count == 0 {
            return Ok(Vec::new());
        }

        let instances = self.instances.lock().await;
        let active_inst = instances
            .iter()
            .find_map(|slot| slot.as_ref())
            .ok_or_else(|| {
                BrowserError::PoolError(
                    "no browser instances available for flat sessions".to_string(),
                )
            })?;

        let client = active_inst.client.clone();
        drop(instances);

        client.enable_auto_attach_flat().await?;

        let mut sessions = Vec::with_capacity(count);
        for _ in 0..count {
            let target_id = if let Some(ctx) = context_id {
                client
                    .create_target_in_context("about:blank", ctx)
                    .await?
            } else {
                let result = client
                    .send_command(
                        "Target.createTarget",
                        Some(serde_json::json!({"url": "about:blank"})),
                    )
                    .await?;
                result
                    .get("targetId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string()
            };

            let session_id = client.attach_flat(&target_id).await?;
            sessions.push((session_id, target_id));
        }

        Ok(sessions)
    }

    /// Create an isolated browser context with optional proxy for flat sessions.
    ///
    /// This combines `create_browser_context_with_proxy` with the pool's
    /// first available browser instance.
    pub async fn create_isolated_context(
        &self,
        proxy_server: Option<&str>,
    ) -> Result<String, BrowserError> {
        let instances = self.instances.lock().await;
        let active_inst = instances
            .iter()
            .find_map(|slot| slot.as_ref())
            .ok_or_else(|| {
                BrowserError::PoolError(
                    "no browser instances available for context creation".to_string(),
                )
            })?;
        let client = active_inst.client.clone();
        drop(instances);

        client.create_browser_context_with_proxy(proxy_server).await
    }

    /// Launch a new browser instance for the given pool index.
    ///
    /// Applies proxy routing if proxies are configured.
    async fn launch_instance(&self, index: usize) -> Result<PooledBrowser, BrowserError> {
        let mut config = self.config.browser_config.clone();

        // Apply proxy if configured
        let proxy = self.proxy_for_index(index);
        if let Some(proxy_url) = &proxy {
            config.args.push(format!("--proxy-server={proxy_url}"));
        }

        // Launch browser process
        let process = BrowserProcess::launch(&config)?;

        // Connect CDP client
        let client = CdpClient::connect(&process.ws_url).await?;

        // Create a default page and get session
        let page = client.create_page(None).await?;
        let session_id = page.session_id.clone();

        self.stats.total_created.fetch_add(1, Ordering::Relaxed);

        Ok(PooledBrowser {
            process,
            client,
            session_id,
            state: BrowserState::Active,
            tasks_completed: 0,
            proxy,
            index,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pool_config_defaults() {
        let config = PoolConfig::default();
        assert_eq!(config.max_size, 4);
        assert_eq!(config.max_tasks_per_instance, 100);
        assert!(config.recycle_on_release);
        assert!(config.proxies.is_empty());
    }

    #[test]
    fn test_pool_stats_initial_values() {
        let stats = PoolStats::new();
        assert_eq!(stats.active.load(Ordering::Relaxed), 0);
        assert_eq!(stats.idle.load(Ordering::Relaxed), 0);
        assert_eq!(stats.crashed.load(Ordering::Relaxed), 0);
        assert_eq!(stats.total_tasks.load(Ordering::Relaxed), 0);
        assert_eq!(stats.total_created.load(Ordering::Relaxed), 0);
        assert_eq!(stats.total_recycled.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn test_pool_snapshot_display() {
        let snap = PoolSnapshot {
            active: 2,
            idle: 1,
            crashed: 0,
            total_tasks: 42,
            total_created: 5,
            total_recycled: 3,
            max_size: 4,
        };
        let display = format!("{snap}");
        assert!(display.contains("2/4 active"));
        assert!(display.contains("1 idle"));
        assert!(display.contains("0 crashed"));
        assert!(display.contains("tasks: 42"));
        assert!(display.contains("created: 5"));
        assert!(display.contains("recycled: 3"));
    }

    #[test]
    fn test_proxy_assignment_round_robin() {
        let config = PoolConfig {
            proxies: vec![
                "socks5://proxy-a:1080".to_string(),
                "socks5://proxy-b:1080".to_string(),
                "socks5://proxy-c:1080".to_string(),
            ],
            ..PoolConfig::default()
        };

        // Create a pool config and test proxy_for_index logic directly
        // proxy_for_index uses: proxies[index % proxies.len()]
        let proxies = &config.proxies;
        assert_eq!(proxies[0 % 3], "socks5://proxy-a:1080");
        assert_eq!(proxies[1 % 3], "socks5://proxy-b:1080");
        assert_eq!(proxies[2 % 3], "socks5://proxy-c:1080");
        assert_eq!(proxies[3 % 3], "socks5://proxy-a:1080"); // wraps
        assert_eq!(proxies[4 % 3], "socks5://proxy-b:1080"); // wraps
        assert_eq!(proxies[5 % 3], "socks5://proxy-c:1080"); // wraps
    }

    #[test]
    fn test_browser_state_display() {
        assert_eq!(format!("{}", BrowserState::Idle), "idle");
        assert_eq!(format!("{}", BrowserState::Active), "active");
        assert_eq!(format!("{}", BrowserState::Crashed), "crashed");
    }

    #[test]
    fn test_browser_state_equality() {
        assert_eq!(BrowserState::Idle, BrowserState::Idle);
        assert_ne!(BrowserState::Idle, BrowserState::Active);
        assert_ne!(BrowserState::Active, BrowserState::Crashed);
    }

    #[test]
    fn test_pool_snapshot_all_zeroes() {
        let snap = PoolSnapshot {
            active: 0,
            idle: 0,
            crashed: 0,
            total_tasks: 0,
            total_created: 0,
            total_recycled: 0,
            max_size: 8,
        };
        let display = format!("{snap}");
        assert!(display.contains("0/8 active"));
        assert!(display.contains("0 idle"));
        assert!(display.contains("0 crashed"));
    }

    #[test]
    fn test_pool_config_custom() {
        let config = PoolConfig {
            max_size: 16,
            max_tasks_per_instance: 50,
            browser_config: BrowserConfig::default(),
            proxies: vec!["http://proxy:8080".to_string()],
            tor_enabled: false,
            tor_instances: 0,
            recycle_on_release: false,
        };
        assert_eq!(config.max_size, 16);
        assert_eq!(config.max_tasks_per_instance, 50);
        assert!(!config.recycle_on_release);
        assert_eq!(config.proxies.len(), 1);
    }

    #[tokio::test]
    async fn test_pool_new_zero_size_errors() {
        let config = PoolConfig {
            max_size: 0,
            ..PoolConfig::default()
        };
        let result = BrowserPool::new(config).await;
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.to_string().contains("max_size must be at least 1"));
    }

    #[tokio::test]
    async fn test_pool_new_initializes_empty_slots() {
        let config = PoolConfig {
            max_size: 3,
            ..PoolConfig::default()
        };
        let pool = BrowserPool::new(config).await.unwrap();
        let instances = pool.instances.lock().await;
        assert_eq!(instances.len(), 3);
        assert!(instances.iter().all(|slot| slot.is_none()));
    }

    #[tokio::test]
    async fn test_pool_stats_snapshot() {
        let config = PoolConfig::default();
        let pool = BrowserPool::new(config).await.unwrap();
        let snap = pool.stats();
        assert_eq!(snap.active, 0);
        assert_eq!(snap.idle, 0);
        assert_eq!(snap.crashed, 0);
        assert_eq!(snap.total_tasks, 0);
        assert_eq!(snap.total_created, 0);
        assert_eq!(snap.total_recycled, 0);
        assert_eq!(snap.max_size, 4);
    }

    #[tokio::test]
    async fn test_pool_proxy_for_index_no_proxies() {
        let config = PoolConfig::default();
        let pool = BrowserPool::new(config).await.unwrap();
        assert_eq!(pool.proxy_for_index(0), None);
        assert_eq!(pool.proxy_for_index(5), None);
    }

    #[tokio::test]
    async fn test_pool_proxy_for_index_with_proxies() {
        let config = PoolConfig {
            proxies: vec![
                "http://a:8080".to_string(),
                "http://b:8080".to_string(),
                "http://c:8080".to_string(),
            ],
            ..PoolConfig::default()
        };
        let pool = BrowserPool::new(config).await.unwrap();
        assert_eq!(pool.proxy_for_index(0), Some("http://a:8080".to_string()));
        assert_eq!(pool.proxy_for_index(1), Some("http://b:8080".to_string()));
        assert_eq!(pool.proxy_for_index(2), Some("http://c:8080".to_string()));
        assert_eq!(pool.proxy_for_index(3), Some("http://a:8080".to_string())); // wraps
        assert_eq!(pool.proxy_for_index(4), Some("http://b:8080".to_string())); // wraps
        assert_eq!(pool.proxy_for_index(5), Some("http://c:8080".to_string())); // wraps
    }

    #[tokio::test]
    async fn test_pool_shutdown_clears_stats() {
        let config = PoolConfig::default();
        let pool = BrowserPool::new(config).await.unwrap();
        pool.shutdown().await.unwrap();
        let snap = pool.stats();
        assert_eq!(snap.active, 0);
        assert_eq!(snap.idle, 0);
        assert_eq!(snap.crashed, 0);
    }

    #[tokio::test]
    async fn test_pool_instance_proxies_empty() {
        let config = PoolConfig::default();
        let pool = BrowserPool::new(config).await.unwrap();
        let proxies = pool.instance_proxies().await;
        assert!(proxies.is_empty());
    }

    #[test]
    fn test_pool_snapshot_max_size_visible() {
        let snap = PoolSnapshot {
            active: 4,
            idle: 0,
            crashed: 0,
            total_tasks: 100,
            total_created: 8,
            total_recycled: 6,
            max_size: 4,
        };
        // All slots active
        assert_eq!(snap.active, snap.max_size as u32);
        assert_eq!(snap.idle, 0);
        let display = format!("{snap}");
        assert!(display.contains("4/4 active"));
    }

    #[test]
    fn test_pool_config_max_tasks_per_instance() {
        // Verify the default and custom max_tasks_per_instance values
        let default_config = PoolConfig::default();
        assert_eq!(default_config.max_tasks_per_instance, 100);

        let custom_config = PoolConfig {
            max_tasks_per_instance: 2,
            ..PoolConfig::default()
        };
        assert_eq!(custom_config.max_tasks_per_instance, 2);
    }

    #[test]
    fn test_pool_config_recycle_flag() {
        let config_on = PoolConfig {
            recycle_on_release: true,
            ..PoolConfig::default()
        };
        assert!(config_on.recycle_on_release);

        let config_off = PoolConfig {
            recycle_on_release: false,
            ..PoolConfig::default()
        };
        assert!(!config_off.recycle_on_release);
    }

    #[tokio::test]
    async fn test_pool_health_check_all_empty() {
        let config = PoolConfig::default();
        let pool = BrowserPool::new(config).await.unwrap();
        let results = pool.health_check_all().await;
        // No instances launched yet, should be empty
        assert!(results.is_empty());
    }

    #[tokio::test]
    async fn test_pool_release_invalid_index() {
        let config = PoolConfig {
            max_size: 2,
            ..PoolConfig::default()
        };
        let pool = BrowserPool::new(config).await.unwrap();
        // Release index that's out of bounds
        let result = pool.release(10).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("invalid pool index"));
    }

    #[tokio::test]
    async fn test_pool_release_empty_slot_is_ok() {
        let config = PoolConfig {
            max_size: 2,
            ..PoolConfig::default()
        };
        let pool = BrowserPool::new(config).await.unwrap();
        // Releasing an empty slot is a no-op, not an error
        let result = pool.release(0).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_pool_replace_crashed_invalid_index() {
        let config = PoolConfig {
            max_size: 2,
            ..PoolConfig::default()
        };
        let pool = BrowserPool::new(config).await.unwrap();
        let result = pool.replace_crashed(10).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("invalid pool index"));
    }

    #[test]
    fn test_browser_state_copy_clone() {
        let state = BrowserState::Active;
        let copied = state;
        let cloned = state.clone();
        assert_eq!(copied, BrowserState::Active);
        assert_eq!(cloned, BrowserState::Active);
    }

    #[test]
    fn test_pool_snapshot_clone() {
        let snap = PoolSnapshot {
            active: 1,
            idle: 2,
            crashed: 0,
            total_tasks: 10,
            total_created: 3,
            total_recycled: 2,
            max_size: 4,
        };
        let snap2 = snap.clone();
        assert_eq!(snap.active, snap2.active);
        assert_eq!(snap.idle, snap2.idle);
        assert_eq!(snap.max_size, snap2.max_size);
    }

    #[test]
    fn test_proxy_for_index_single_proxy() {
        let config = PoolConfig {
            proxies: vec!["http://only:8080".to_string()],
            ..PoolConfig::default()
        };
        // With single proxy, all indices map to it
        let proxies = &config.proxies;
        assert_eq!(proxies[0 % 1], "http://only:8080");
        assert_eq!(proxies[1 % 1], "http://only:8080");
        assert_eq!(proxies[99 % 1], "http://only:8080");
    }

    // -----------------------------------------------------------------------
    // Phase 48-01: Flat session management tests
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_create_flat_sessions_zero_count() {
        let config = PoolConfig::default();
        let pool = BrowserPool::new(config).await.unwrap();
        let result = pool.create_flat_sessions(0, None).await;
        assert!(result.is_ok());
        assert!(result.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_create_flat_sessions_no_instances_errors() {
        let config = PoolConfig::default();
        let pool = BrowserPool::new(config).await.unwrap();
        let result = pool.create_flat_sessions(5, None).await;
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("no browser instances available"));
    }

    #[tokio::test]
    async fn test_create_isolated_context_no_instances_errors() {
        let config = PoolConfig::default();
        let pool = BrowserPool::new(config).await.unwrap();
        let result = pool.create_isolated_context(None).await;
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("no browser instances available"));
    }

    #[tokio::test]
    async fn test_create_isolated_context_with_proxy_no_instances() {
        let config = PoolConfig::default();
        let pool = BrowserPool::new(config).await.unwrap();
        let result = pool
            .create_isolated_context(Some("socks5://proxy:1080"))
            .await;
        assert!(result.is_err());
    }
}
