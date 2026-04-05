use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// A connection obtained from an IPPool.
#[derive(Debug)]
pub struct PooledConnection {
    pub addr: SocketAddr,
    pub id: u64,
}

/// How many connections the pool should manage.
#[derive(Debug, Clone)]
pub enum PoolSize {
    /// Runtime determines capacity based on available resources.
    Auto,
    /// A fixed upper bound on connections.
    Fixed(usize),
    /// No hard limit (distributed mode).
    Unlimited,
}

/// Which I/O backend the pool should use.
#[derive(Debug, Clone)]
pub enum BackendType {
    /// Let the runtime pick the best available backend.
    Auto,
    /// Linux epoll-based backend.
    Epoll,
    /// Linux io_uring-based backend (not yet wired).
    IoUring,
    /// DPDK kernel-bypass backend (not yet available).
    Dpdk,
}

/// Strategy for rotating connections across requests.
#[derive(Debug, Clone)]
pub enum RotationType {
    /// Acquire a fresh connection for every request.
    PerRequest,
    /// Cycle through connections in order.
    RoundRobin,
    /// Pick a random connection each time.
    Random,
    /// No rotation; reuse the same connection.
    None,
}

/// Configuration for constructing an [`IPPool`].
#[derive(Debug, Clone)]
pub struct IPPoolConfig {
    pub size: PoolSize,
    pub backend: BackendType,
    pub rotation: RotationType,
}

impl Default for IPPoolConfig {
    fn default() -> Self {
        Self {
            size: PoolSize::Auto,
            backend: BackendType::Auto,
            rotation: RotationType::PerRequest,
        }
    }
}

// ---------------------------------------------------------------------------
// Trait
// ---------------------------------------------------------------------------

/// Backend-agnostic interface for connection pool implementations.
pub trait IpPoolBackend: Send + Sync {
    /// Acquire a connection from the pool.
    fn acquire_connection(&self) -> Result<PooledConnection, String>;
    /// Release a previously acquired connection back to the pool.
    fn release_connection(&self, conn: PooledConnection);
    /// Number of connections currently in use.
    fn active_count(&self) -> usize;
    /// Maximum number of connections this backend supports.
    fn capacity(&self) -> usize;
    /// Human-readable name of the backend (e.g. `"epoll"`).
    fn backend_name(&self) -> &'static str;
}

// ---------------------------------------------------------------------------
// EpollBackend
// ---------------------------------------------------------------------------

/// A simple counter-based epoll backend.
///
/// This does not yet perform real epoll I/O — it tracks connection slots so
/// the rest of the compiler and runtime can be built against a concrete type.
pub struct EpollBackend {
    capacity: usize,
    active: AtomicUsize,
    next_id: AtomicU64,
}

impl EpollBackend {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            active: AtomicUsize::new(0),
            next_id: AtomicU64::new(1),
        }
    }
}

impl IpPoolBackend for EpollBackend {
    fn acquire_connection(&self) -> Result<PooledConnection, String> {
        let prev = self.active.fetch_add(1, Ordering::SeqCst);
        if prev >= self.capacity {
            self.active.fetch_sub(1, Ordering::SeqCst);
            return Err(format!(
                "pool exhausted: all {} connections in use",
                self.capacity
            ));
        }
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        // Placeholder address — real implementation will bind actual sockets.
        let addr: SocketAddr = ([127, 0, 0, 1], 0).into();
        Ok(PooledConnection { addr, id })
    }

    fn release_connection(&self, _conn: PooledConnection) {
        self.active.fetch_sub(1, Ordering::SeqCst);
    }

    fn active_count(&self) -> usize {
        self.active.load(Ordering::SeqCst)
    }

    fn capacity(&self) -> usize {
        self.capacity
    }

    fn backend_name(&self) -> &'static str {
        "epoll"
    }
}

// ---------------------------------------------------------------------------
// DpdkConfig + StubDpdkBackend
// ---------------------------------------------------------------------------

/// Configuration for a future DPDK kernel-bypass backend.
///
/// Documents the requirements for a real implementation: hugepage allocation,
/// PCI NIC passthrough, queue counts, and memory channels.  Carrying this
/// config now lets callers express intent even before the backend ships.
#[derive(Debug, Clone)]
pub struct DpdkConfig {
    /// Number of hugepages to allocate (typically 1024 x 2MB = 2GB).
    pub hugepages: usize,
    /// PCI device address for NIC passthrough (e.g., `"0000:01:00.0"`).
    pub pci_device: String,
    /// Number of RX/TX queues per port.
    pub queue_count: u32,
    /// Number of memory channels on the platform.
    pub memory_channels: u32,
}

impl Default for DpdkConfig {
    fn default() -> Self {
        Self {
            hugepages: 1024,
            pci_device: String::new(),
            queue_count: 4,
            memory_channels: 4,
        }
    }
}

/// Placeholder for the DPDK kernel-bypass backend.
///
/// All operations return a descriptive error until the DPDK integration is
/// implemented.  The [`DpdkConfig`] carried inside documents what a real
/// backend would require.
pub struct StubDpdkBackend {
    config: DpdkConfig,
}

impl StubDpdkBackend {
    pub fn new(config: DpdkConfig) -> Self {
        Self { config }
    }
}

impl IpPoolBackend for StubDpdkBackend {
    fn acquire_connection(&self) -> Result<PooledConnection, String> {
        Err(format!(
            "DPDK backend requires Linux with hugepages ({} x 2MB), NIC passthrough ({}), \
             and dpdk-sys crate. Not yet implemented.",
            self.config.hugepages,
            if self.config.pci_device.is_empty() {
                "no PCI device configured"
            } else {
                &self.config.pci_device
            }
        ))
    }

    fn release_connection(&self, _conn: PooledConnection) {
        // nothing to do
    }

    fn active_count(&self) -> usize {
        0
    }

    fn capacity(&self) -> usize {
        0
    }

    fn backend_name(&self) -> &'static str {
        "dpdk-stub"
    }
}

// ---------------------------------------------------------------------------
// IPPool
// ---------------------------------------------------------------------------

/// High-level connection pool that wraps a backend implementation.
///
/// Corresponds to the Tallow language `IPPool` primitive described in the spec.
pub struct IPPool {
    backend: Box<dyn IpPoolBackend>,
    pub config: IPPoolConfig,
}

impl IPPool {
    /// Create a new pool from the given config.
    ///
    /// The backend is auto-selected when `BackendType::Auto` is specified.
    /// For now both `Auto` and `IoUring` map to [`EpollBackend`] until the
    /// io_uring runtime is wired up.
    pub fn new(config: IPPoolConfig) -> Self {
        let default_capacity = match &config.size {
            PoolSize::Auto => 10_000,
            PoolSize::Fixed(n) => *n,
            PoolSize::Unlimited => usize::MAX,
        };

        let backend: Box<dyn IpPoolBackend> = match &config.backend {
            BackendType::Auto | BackendType::Epoll | BackendType::IoUring => {
                Box::new(EpollBackend::new(default_capacity))
            }
            BackendType::Dpdk => Box::new(StubDpdkBackend::new(DpdkConfig::default())),
        };

        Self { backend, config }
    }

    /// Acquire a connection from the underlying backend.
    pub fn acquire(&self) -> Result<PooledConnection, String> {
        self.backend.acquire_connection()
    }

    /// Release a connection back to the pool.
    pub fn release(&self, conn: PooledConnection) {
        self.backend.release_connection(conn);
    }

    /// Number of connections currently in use.
    pub fn active(&self) -> usize {
        self.backend.active_count()
    }

    /// Maximum capacity of the pool.
    pub fn capacity(&self) -> usize {
        self.backend.capacity()
    }

    /// Name of the active backend.
    pub fn backend_name(&self) -> &'static str {
        self.backend.backend_name()
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoll_backend_acquire_release() {
        let backend = EpollBackend::new(10);
        assert_eq!(backend.active_count(), 0);

        let conn = backend.acquire_connection().unwrap();
        assert_eq!(backend.active_count(), 1);

        let conn2 = backend.acquire_connection().unwrap();
        assert_eq!(backend.active_count(), 2);

        backend.release_connection(conn);
        assert_eq!(backend.active_count(), 1);

        backend.release_connection(conn2);
        assert_eq!(backend.active_count(), 0);
    }

    #[test]
    fn epoll_backend_exhaustion() {
        let backend = EpollBackend::new(2);

        let _c1 = backend.acquire_connection().unwrap();
        let _c2 = backend.acquire_connection().unwrap();

        let result = backend.acquire_connection();
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("pool exhausted"));
    }

    #[test]
    fn dpdk_stub_always_errors() {
        let backend = StubDpdkBackend::new(DpdkConfig::default());
        let result = backend.acquire_connection();
        assert!(result.is_err());
        let msg = result.unwrap_err();
        assert!(msg.contains("DPDK backend requires Linux"), "unexpected: {msg}");
        assert!(msg.contains("hugepages"), "should mention hugepages: {msg}");
        assert_eq!(backend.active_count(), 0);
        assert_eq!(backend.capacity(), 0);
    }

    #[test]
    fn dpdk_config_default() {
        let cfg = DpdkConfig::default();
        assert_eq!(cfg.hugepages, 1024);
        assert!(cfg.pci_device.is_empty());
        assert_eq!(cfg.queue_count, 4);
        assert_eq!(cfg.memory_channels, 4);
    }

    #[test]
    fn dpdk_stub_with_pci_device() {
        let cfg = DpdkConfig {
            pci_device: "0000:01:00.0".to_string(),
            ..DpdkConfig::default()
        };
        let backend = StubDpdkBackend::new(cfg);
        let msg = backend.acquire_connection().unwrap_err();
        assert!(msg.contains("0000:01:00.0"), "should include PCI addr: {msg}");
    }

    #[test]
    fn ippool_auto_selects_backend() {
        let pool = IPPool::new(IPPoolConfig::default());
        let name = pool.backend_name();
        assert!(
            name == "epoll" || name == "io_uring",
            "expected epoll or io_uring, got: {name}"
        );
    }

    #[test]
    fn ippool_acquire_and_release() {
        let pool = IPPool::new(IPPoolConfig {
            size: PoolSize::Fixed(100),
            backend: BackendType::Epoll,
            rotation: RotationType::PerRequest,
        });

        assert_eq!(pool.active(), 0);
        assert_eq!(pool.capacity(), 100);

        let conn = pool.acquire().unwrap();
        assert_eq!(pool.active(), 1);

        pool.release(conn);
        assert_eq!(pool.active(), 0);
    }
}
