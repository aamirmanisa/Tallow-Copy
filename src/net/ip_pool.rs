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
// StubDpdkBackend
// ---------------------------------------------------------------------------

/// Placeholder for the DPDK kernel-bypass backend.
///
/// All operations return an error until the DPDK integration is implemented.
pub struct StubDpdkBackend;

impl IpPoolBackend for StubDpdkBackend {
    fn acquire_connection(&self) -> Result<PooledConnection, String> {
        Err("DPDK not yet available".to_string())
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
            BackendType::Dpdk => Box::new(StubDpdkBackend),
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
        let backend = StubDpdkBackend;
        let result = backend.acquire_connection();
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("DPDK not yet available"));
        assert_eq!(backend.active_count(), 0);
        assert_eq!(backend.capacity(), 0);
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
