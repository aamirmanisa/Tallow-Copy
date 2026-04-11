# Browser System Gaps, Tor, Distributed Pool & io_uring — Design Spec

> Date: 2026-04-04
> Status: Approved
> Scope: Four sub-projects across two parallel tracks

---

## 1. Project Decomposition

Two parallel tracks, four sub-projects:

```
FAST TRACK (surgical fixes)            MAIN TRACK (sequential features)
───────────────────────────            ────────────────────────────────
SP-1: Security & Quality Gaps          SP-2: Tor Circuit Rotation
                                       SP-3: Distributed Browser Pool
                                       SP-4: io_uring + IPPool Interface
```

**Dependencies:** SP-1 is independent. SP-2 is independent. SP-3 depends on existing QUIC/mDNS crates. SP-4 is independent. SP-2 and SP-3 can overlap once SP-2 is ~70% done.

**Estimated scope:** SP-1 (~2K LOC), SP-2 (~4K LOC), SP-3 (~6K LOC), SP-4 (~3K LOC). Total ~15K LOC.

---

## 2. SP-1: Security & Quality Gaps

Six targeted fixes, no architectural changes.

### 2.1 Chrome Download SHA Verification

**File:** `src/browser/download.rs`

- Fetch `checksums.json` from Chrome for Testing API alongside the ZIP
- SHA-256 verify after download, before extraction
- Hard fail if mismatch — no `--skip-verify` flag (security is not optional in Tallow)
- Add BLAKE3 integrity check on extracted binary for subsequent launches
- Store hash in `~/.local/share/tallow/browsers/<version>/checksum.blake3`

### 2.2 CDP Pipe Transport

**File:** `src/browser/cdp.rs` (replaces TODO at lines 697-709)

- Unix: fd 3 (read) / fd 4 (write) via `std::os::unix::io::FromRawFd`
- Windows: named pipe `\\.\pipe\chromium-browser-*` via `tokio::net::windows::named_pipe`
- ~1.5x lower latency than WebSocket for local CDP
- Feature-gated: `#[cfg(unix)]` / `#[cfg(windows)]` with WebSocket fallback
- Chrome launch flag: `--remote-debugging-pipe` instead of `--remote-debugging-port`

### 2.3 axe-core Upgrade

**File:** `vendor/axe-core/axe.min.js`

- Replace the 17.5KB stub with production axe-core (~800KB minified)
- Download during build via build script, or bundle in binary as `include_str!`
- Add WCAG 2.1 AA/AAA level selection to `run_wcag_audit(level: WcagLevel)`
- Add `WcagLevel` enum: `A`, `AA`, `AAA`

### 2.4 CAPTCHA Vendor Expansion

**File:** `src/browser/captcha.rs`

- Add solver backends: AntiCaptcha, CapSolver, CapMonster (all 2Captcha-compatible API with minor URL/field differences)
- Add CAPTCHA types: AWS WAF, Arkose Labs/FunCaptcha, DataDome
- `CaptchaSolverConfig { backend: CaptchaBackend, api_key: String }`
- `CaptchaBackend` enum: `TwoCaptcha`, `AntiCaptcha`, `CapSolver`, `CapMonster`, `Custom(String)`

### 2.5 robots.txt Hardening

**File:** `src/browser/robots.rs`

- Add strict mode: fail-closed on 404 (configurable via `RobotsPolicy::Strict | ::Permissive`)
- Implement `Crawl-delay` directive support
- Add `Request-rate` header parsing (RFC 9309)
- Replace `std::thread::sleep` with `tokio::time::sleep` in rate limiter

### 2.6 Video Recording Audio

**File:** `src/browser/recording.rs`

- Capture tab audio via CDP `WebAudio` domain
- Mux audio into ffmpeg pipeline alongside MJPEG frames
- Add codec selection: `RecordingCodec::H264 | VP9 | AV1`
- Configurable CRF/bitrate via `RecordingConfig`

---

## 3. SP-2: Tor Circuit Rotation

Four new modules, two modified.

### 3.1 Tor Control Port Client

**New file:** `crates/tallow-net/src/privacy/tor_control.rs` (~600 LOC)

```rust
pub struct TorControlPort {
    stream: tokio::net::TcpStream,
    authenticated: bool,
    last_newnym: Instant,
}

impl TorControlPort {
    pub async fn connect(addr: SocketAddr) -> Result<Self, TorError>;
    pub async fn authenticate(&mut self, method: AuthMethod) -> Result<(), TorError>;
    pub async fn signal_newnym(&mut self) -> Result<(), TorError>;
    pub async fn get_info(&mut self, key: &str) -> Result<String, TorError>;
    pub async fn get_exit_ip(&mut self) -> Result<IpAddr, TorError>;
    pub async fn get_circuit_status(&mut self) -> Result<Vec<CircuitInfo>, TorError>;
}

pub enum AuthMethod {
    None,
    Cookie(PathBuf),       // /var/run/tor/control.authcookie
    Password(String),
    AutoDetect,            // try cookie, then none
}
```

- Circuit freshness tracking: timestamp of last NEWNYM, enforce min 10s gap (Tor rate limit)
- `signal_newnym()` waits if called within 10s of previous call

### 3.2 Tor Daemon Manager

**New file:** `src/tor/manager.rs` (~800 LOC)

```rust
pub struct TorManager {
    instances: Vec<TorInstance>,
    install_dir: PathBuf,
}

pub struct TorInstance {
    pid: u32,
    socks_port: u16,
    control_port: u16,
    data_dir: PathBuf,
    control: TorControlPort,
}

impl TorManager {
    pub async fn detect_system_tor() -> Option<TorInstance>;
    pub async fn install() -> Result<PathBuf, TorError>;
    pub async fn start(count: usize) -> Result<Self, TorError>;
    pub async fn stop(&mut self) -> Result<(), TorError>;
    pub async fn health_check(&self) -> Vec<(usize, bool)>;
}
```

- `tallow tor install`: download Tor Expert Bundle from torproject.org, verify GPG signature
- `tallow tor start --instances N`: spawn N processes on ports 9050+i, control 9051+i
- Auto-generate `torrc` per instance: `SocksPort`, `ControlPort`, `DataDirectory`, `CookieAuthentication 1`
- System Tor detection: check port 9050 first, fall back to managed instances
- PID tracking + cleanup on exit via drop guard

### 3.3 Tor Pool

**New file:** `src/tor/pool.rs` (~500 LOC)

```rust
pub struct TorPool {
    manager: TorManager,
    rotation: RotationPolicy,
    exit_ips: Arc<Mutex<HashMap<usize, IpAddr>>>,
    request_counter: AtomicU64,
}

pub enum RotationPolicy {
    PerRequest,                // NEWNYM before each request
    PerBatch(u32),             // NEWNYM every N requests
    PerDuration(Duration),     // NEWNYM every T seconds
    Manual,                    // user calls new_circuit() explicitly
}

impl TorPool {
    pub async fn new(instances: usize, rotation: RotationPolicy) -> Result<Self>;
    pub async fn fresh_circuit(&self) -> Result<ProxyConfig, TorError>;
    pub async fn current_exit_ip(&self, instance: usize) -> Result<IpAddr, TorError>;
    pub async fn isolate(&self, stream_id: &str) -> ProxyConfig;
}
```

- Stream isolation via unique SOCKS auth per-request (Tor's `IsolateSOCKSAuth`)
- `isolate(id)` returns `ProxyConfig` with `auth: Some(ProxyAuth { user: id, pass: random })`
- Round-robin across instances for parallel circuits
- `fresh_circuit()` selects least-recently-rotated instance, calls NEWNYM, returns its proxy config

### 3.4 Tor-Aware Stealth

**New file:** `src/browser/tor_stealth.rs` (~300 LOC)

```rust
pub fn tor_browser_profile() -> StealthProfile {
    StealthProfile {
        user_agent: "Mozilla/5.0 (Windows NT 10.0; rv:128.0) Gecko/20100101 Firefox/128.0",
        platform: "Win32",
        viewport: (1000, 900),       // Tor Browser default
        timezone: "UTC",
        locale: "en-US",
        hardware_concurrency: 2,
        device_memory: 8.0,
        max_touch_points: 0,
        // Canvas/WebGL blocked entirely, not noised
        ...
    }
}

pub fn is_tor_proxy(proxy: &str) -> bool;
pub fn adjust_stealth_for_tor(profile: &mut StealthProfile);
```

- Detect when traffic routes through Tor (check if proxy matches known Tor ports)
- Override `StealthProfile` to match Tor Browser fingerprint exactly
- Suppress canvas/WebGL fingerprinting entirely (block, not noise)
- Match `navigator.userAgent` to current Tor Browser release string

### 3.5 Browser Pool Integration

**Modified file:** `src/browser/pool.rs`

- New field on `PoolConfig`: `tor_pool: Option<TorPool>`
- `proxy_for_index()` upgraded: if `TorPool` present, call `fresh_circuit()` per-request
- Per-browser-context isolation: each `BrowserContext` gets unique SOCKS auth credentials
- Auto-apply `tor_browser_profile()` stealth when Tor is active

### 3.6 Interpreter + CLI

**Modified files:** `src/interp.rs`, `src/main.rs`

**Transparent API (auto mode):**
```nx
let pool = BrowserPool.new(PoolConfig { tor: true, tor_instances: 3 })
pool.map(urls) { url -> fetch(url) }  // auto-rotates circuits per request
```

**Explicit API (manual control):**
```nx
let tor = TorPool.new(3)
tor.new_circuit()
let ip = tor.exit_ip()
tor.isolate("session-abc")
```

**CLI commands:**
```bash
tallow tor install              # download + verify Tor binary
tallow tor start                # start with defaults (1 instance)
tallow tor start --instances 3  # start 3 instances
tallow tor stop                 # stop all managed instances
tallow tor status               # show instances, ports, exit IPs, circuit count
```

---

## 4. SP-3: Distributed Browser Pool

Five new modules, three modified.

### 4.1 CDP Relay Server

**New file:** `src/browser/distributed/relay.rs` (~900 LOC)

```rust
pub struct CdpRelay {
    local_pool: Arc<BrowserPool>,
    listener: quinn::Endpoint,        // QUIC primary
    tcp_listener: Option<TcpListener>, // TCP+TLS fallback
    session_registry: Arc<SessionRegistry>,
}

impl CdpRelay {
    pub async fn start(pool: Arc<BrowserPool>, port: u16) -> Result<Self>;
    pub async fn handle_command(&self, cmd: CdpCommand) -> Result<CdpResponse>;
}
```

- Listens on QUIC (primary) + TCP+TLS (fallback)
- Accepts CDP commands as postcard-encoded `CdpCommand { session_id, rpc_id, method, params }`
- Routes to local `BrowserPool` based on session registry
- Streams responses back to requester
- One QUIC connection per node pair, many sessions multiplexed over it

### 4.2 Node Coordinator

**New file:** `src/browser/distributed/coordinator.rs` (~700 LOC)

```rust
pub struct NodeCoordinator {
    node_id: String,
    mesh: MeshNode,
    cluster_state: Arc<Mutex<ClusterState>>,
    heartbeat_interval: Duration,     // 5 seconds
    dead_threshold: u32,              // 3 missed = 15 seconds
}

pub struct ClusterState {
    nodes: HashMap<String, NodeInfo>,
    last_heartbeat: HashMap<String, Instant>,
}

pub struct NodeInfo {
    addr: SocketAddr,
    active_browsers: u32,
    idle_slots: u32,
    max_browsers: u32,
    cpu_load: f32,
}
```

- Gossip protocol over MeshNode: heartbeat every 5s
- Member join: new node broadcasts `pool.node_up`, existing nodes respond
- Member leave: 3 missed heartbeats → mark dead, drop sessions
- Leader-free: pure gossip, each node schedules locally based on cluster state

### 4.3 Discovery Layer

**New file:** `src/browser/distributed/discovery.rs` (~400 LOC)

```rust
pub struct PoolDiscovery {
    mdns: Option<MdnsDiscovery>,       // LAN auto-discovery
    explicit_nodes: Vec<SocketAddr>,    // WAN manual config
    tls_identity: Ed25519KeyPair,       // mutual auth
}

impl PoolDiscovery {
    pub async fn auto() -> Result<Self>;           // mDNS
    pub async fn manual(nodes: &[&str]) -> Result<Self>;  // explicit
    pub async fn hybrid(nodes: &[&str]) -> Result<Self>;  // both
    pub async fn discover_peers(&self) -> Vec<DiscoveredNode>;
}
```

- LAN: mDNS service `_tallow-pool._tcp.local.` with TXT record (node fingerprint + capacity)
- WAN: explicit node list from config file or code
- Hybrid: mDNS auto-discovers LAN peers, merges with explicit WAN list
- TLS mutual auth: nodes verify each other via Ed25519 keypair (generated on first run, stored in config dir)

### 4.4 Work Distributor

**New file:** `src/browser/distributed/scheduler.rs` (~600 LOC)

```rust
pub struct WorkDistributor {
    coordinator: Arc<NodeCoordinator>,
    relay_conns: Arc<Mutex<HashMap<String, QuicConnection>>>,
}

impl WorkDistributor {
    pub async fn acquire_best_node(&self) -> Result<(String, PoolHandle)>;
    pub async fn distribute_map<F>(&self, urls: Vec<String>, f: F) -> Vec<Result<Value>>;
    pub async fn release(&self, node_id: &str, session_id: &str);
}
```

- Pull-based: idle nodes query DHT for pending work
- `pool.map(urls)` shards URL list across nodes proportional to idle slots
- Sticky sessions: session created on node N → all commands route to N
- Failover: if session's node dies, requester gets error + can retry
- Back-pressure: all nodes full → `acquire()` blocks until gossip reports availability

### 4.5 Session Registry

**New file:** `src/browser/distributed/registry.rs` (~400 LOC)

```rust
pub struct SessionRegistry {
    sessions: Arc<Mutex<HashMap<String, SessionEntry>>>,
    mesh_dht: Arc<MeshNode>,
}

pub struct SessionEntry {
    node_id: String,
    internal_session_id: String,
    created_at: Instant,
    last_command: Instant,
    ttl: Duration,                    // default 5 minutes
}
```

- Maps `session_id → (node_id, internal_session_id, created_at)`
- Stored in MeshNode DHT (replicated via gossip)
- TTL: sessions expire after 5 minutes of no commands (configurable)
- No session migration in v1 — if node dies, sessions are lost. v2 adds state replication.

### 4.6 Wire Protocol Extension

**Modified file:** `crates/tallow-protocol/src/wire/messages.rs`

New message variants:
```rust
PoolAcquireRequest { requester_node: String, session_id_prefix: String },
PoolAcquireResponse { session_id: String, internal_session_id: String },
PoolReleaseRequest { session_id: String },
CdpCommand { session_id: String, rpc_id: u64, method: String, params: Option<Vec<u8>> },
CdpResponse { rpc_id: u64, result: Option<Vec<u8>>, error: Option<String> },
PoolHealthReport { node_id: String, active: u32, idle: u32, max: u32, timestamp: u64 },
SessionExpired { session_id: String },
```

Backward compatible: new variant IDs, old nodes ignore unknown messages.

### 4.7 BrowserPool API

**Modified file:** `src/browser/pool.rs`

- New constructor: `BrowserPool::distributed(nodes, config)` → wraps `DistributedBrowserPool`
- Same `acquire() → PoolHandle` interface — transparent to callers
- `PoolHandle` enum: `Local(Page)` or `Remote { node_id, session_id, relay_conn }`
- `pool.map()` distributes work across all nodes, collects results in order

### 4.8 Interpreter + CLI

**Modified files:** `src/interp.rs`, `src/main.rs`

```nx
// Auto-discover LAN
let pool = BrowserPool.distributed(.auto)

// Explicit WAN nodes
let pool = BrowserPool.distributed(["10.0.0.1", "10.0.0.2"])

// Use exactly like local pool
pool.map(urls) { url -> fetch(url) }
```

**CLI:**
```bash
tallow browser pool --distributed              # start as distributed node (mDNS)
tallow browser pool --nodes ip1,ip2            # explicit peers
tallow browser pool --status                   # show cluster state
```

---

## 5. SP-4: io_uring + IPPool Interface

Three new modules, two modified.

### 5.1 io_uring Backend

**New file:** `src/runtime/io_uring.rs` (~800 LOC)

```rust
#[cfg(target_os = "linux")]
pub struct IoUringRuntime {
    ring: io_uring::IoUring,
    ring_size: u32,
}

impl IoUringRuntime {
    pub fn new() -> Result<Self, IoUringError>;   // auto-detect kernel support
    pub async fn read_file(&self, path: &Path) -> Result<Vec<u8>>;
    pub async fn write_file(&self, path: &Path, data: &[u8]) -> Result<()>;
    pub async fn tcp_connect(&self, addr: SocketAddr) -> Result<TcpStream>;
    pub async fn send(&self, fd: RawFd, data: &[u8]) -> Result<usize>;
    pub async fn recv(&self, fd: RawFd, buf: &mut [u8]) -> Result<usize>;
    pub fn is_available() -> bool;
}

#[cfg(not(target_os = "linux"))]
pub struct IoUringRuntime;  // no-op stub, all methods fall back to tokio
```

- Feature-gated: `#[cfg(target_os = "linux")]` with `io-uring` crate
- Ring size: auto-tuned (default 256, max 4096)
- Graceful fallback: runtime kernel version check (≥5.6 for full feature set)
- Zero-copy where possible: `IORING_OP_SPLICE`, `IORING_OP_SEND_ZC`

### 5.2 IPPool Trait

**New file:** `src/net/ip_pool.rs` (~400 LOC)

```rust
pub trait IpPoolBackend: Send + Sync {
    async fn acquire_connection(&self) -> Result<PooledConnection>;
    async fn release_connection(&self, conn: PooledConnection);
    fn active_count(&self) -> usize;
    fn capacity(&self) -> usize;
    fn backend_name(&self) -> &'static str;
}

pub struct EpollBackend { /* tokio default, all platforms, 10K-100K */ }
pub struct IoUringBackend { /* Linux ≥5.6, 100K-1M */ }
pub struct StubDpdkBackend; // returns Err("DPDK not yet available")

pub struct IPPool {
    backend: Box<dyn IpPoolBackend>,
    rotation: RotationPolicy,
    size: PoolSize,
}

pub enum PoolSize {
    Auto,
    Fixed(usize),
    Unlimited,          // distributed only
}

impl IPPool {
    pub fn new(config: IPPoolConfig) -> Result<Self>;  // auto-selects backend
    pub async fn map<F>(&self, urls: &[String], f: F) -> Vec<Result<Value>>;
}
```

- `.auto` backend selection: io_uring on Linux ≥5.6, epoll everywhere else
- `StubDpdkBackend` locks the interface so future DPDK slots in without API change

### 5.3 Kernel Tuner

**New file:** `src/runtime/kernel_tune.rs` (~300 LOC)

```rust
pub struct KernelTuner {
    original_values: Vec<(String, String)>,  // for rollback
    log_path: PathBuf,
}

impl KernelTuner {
    pub fn apply_high_scale() -> Result<Self, TuneError>;
    pub fn rollback(&self) -> Result<()>;
}

impl Drop for KernelTuner {
    fn drop(&mut self) { let _ = self.rollback(); }
}
```

- Implements `@requires_scale(.high)` from the language spec
- Linux: sets `fs.file-max`, `net.ipv4.ip_local_port_range`, `net.core.somaxconn`, `tcp_tw_reuse`
- All changes logged to `$TMPDIR/tallow-kernel-changes.log`
- Reverted on drop (program exit)
- No-op on macOS/Windows with warning log
- Requires CAP_NET_ADMIN or root — fails gracefully if unprivileged

### 5.4 Browser Support I/O

**Modified files:** `src/runtime/browser.rs`, `src/browser/recording.rs`, `src/browser/visual.rs`

- Screenshot/PDF saves: route through `IoUringRuntime::write_file()` when available
- HAR recording: io_uring append writes
- Session save/load: io_uring for encrypted SQLite file I/O
- Chrome download extraction: io_uring for ZIP I/O
- All behind runtime feature check — no behavior change on non-Linux

### 5.5 Interpreter + Codegen

**Modified files:** `src/interp.rs`, `src/codegen.rs`

- IPPool interpreter dispatch: `IPPool.new()` selects backend, `pool.map()` uses it
- Codegen FFI: `tallow_ippool_create(backend)`, `tallow_ippool_acquire()`, `tallow_ippool_release()`
- `@requires_scale(.high)` annotation triggers `KernelTuner::apply_high_scale()` at program start
- LLVM IR declarations for all new FFI functions

---

## 6. Cross-Cutting Concerns

### 6.1 Testing Strategy

| Sub-project | Test type | CI gating | External deps |
|-------------|-----------|-----------|---------------|
| SP-1 | Unit tests | All platforms | None |
| SP-2 | Integration | `#[cfg(feature = "tor-integration-tests")]` | Tor binary |
| SP-3 | Integration | All platforms (localhost loopback) | None |
| SP-4 | Feature-gated | `#[cfg(target_os = "linux")]` | Linux ≥5.6 |

- SP-2: `tallow tor start --test` spins up throwaway instance on random port
- SP-3: 3 nodes on `127.0.0.1` with different ports, chaos test kills node mid-op
- SP-4: epoll fallback tested on macOS/Windows CI runners

### 6.2 Error Types

```rust
// SP-2
pub enum TorError {
    ControlPortRefused,
    AuthFailed(String),
    NewnymTooFast { wait_ms: u64 },
    CircuitBuildFailed,
    DaemonCrashed { pid: u32 },
    NotInstalled,
}

// SP-3
pub enum DistributedError {
    NodeUnreachable(String),
    SessionExpired(String),
    AllNodesFull,
    RelayTimeout,
    AuthRejected,
}

// SP-4
pub enum IoUringError {
    KernelTooOld { required: &'static str, actual: String },
    RingFull,
    SubmissionFailed(std::io::Error),
    NotAvailable,
}
```

All new modules return `Result<T>`. No panics, no unwraps.

### 6.3 Configuration

All features configurable via `tallow.toml`:

```toml
[tor]
enabled = true
instances = 3
rotation = "per_request"        # per_request | per_batch | manual
batch_size = 10                 # only if rotation = "per_batch"

[distributed]
enabled = false
nodes = []                      # empty = mDNS auto-discover
discovery = "auto"              # auto | mdns | manual
heartbeat_interval_secs = 5
dead_threshold = 3              # missed heartbeats before marking dead
session_ttl_secs = 300

[performance]
backend = "auto"                # auto | epoll | io_uring
kernel_tune = false             # requires root/CAP_NET_ADMIN
ring_size = 256                 # io_uring ring entries
```

Language API takes precedence over config file.

### 6.4 New Dependencies

| Crate | Version | Sub-project | Purpose |
|-------|---------|-------------|---------|
| `io-uring` | `0.6` | SP-4 | Linux io_uring syscalls |
| (none for Tor) | — | SP-2 | Control port is raw TCP, no crate needed |

Tor daemon binary is downloaded at runtime, not a Cargo dependency.

---

## 7. File Map

### New Files (17 total)

```
SP-1:
  (no new files — modifications only)

SP-2:
  crates/tallow-net/src/privacy/tor_control.rs    (~600 LOC)
  src/tor/mod.rs                                   (~20 LOC)
  src/tor/manager.rs                               (~800 LOC)
  src/tor/pool.rs                                  (~500 LOC)
  src/browser/tor_stealth.rs                       (~300 LOC)

SP-3:
  src/browser/distributed/mod.rs                   (~30 LOC)
  src/browser/distributed/relay.rs                 (~900 LOC)
  src/browser/distributed/coordinator.rs           (~700 LOC)
  src/browser/distributed/discovery.rs             (~400 LOC)
  src/browser/distributed/scheduler.rs             (~600 LOC)
  src/browser/distributed/registry.rs              (~400 LOC)

SP-4:
  src/runtime/io_uring.rs                          (~800 LOC)
  src/net/mod.rs                                   (~20 LOC)
  src/net/ip_pool.rs                               (~400 LOC)
  src/runtime/kernel_tune.rs                       (~300 LOC)
```

### Modified Files (14 unique, some touched by multiple SPs)

```
SP-1:
  src/browser/download.rs          SHA verification
  src/browser/cdp.rs               Pipe transport
  vendor/axe-core/axe.min.js       Production axe-core
  src/browser/captcha.rs           Vendor expansion
  src/browser/robots.rs            Hardening
  src/browser/recording.rs         Audio + codecs

SP-2:
  src/browser/pool.rs              Add tor_pool field to PoolConfig
  src/interp.rs                    Add Tor dispatch section (new match arms)
  src/main.rs                      Add `tallow tor` subcommand

SP-3:
  crates/tallow-protocol/src/wire/messages.rs   New message enum variants
  src/browser/pool.rs              Add distributed() constructor + PoolHandle enum
  src/interp.rs                    Add distributed dispatch section (new match arms)
  src/main.rs                      Add `tallow browser pool --distributed` flags

SP-4:
  src/runtime/browser.rs           Route file I/O through io_uring when available
  src/browser/recording.rs         io_uring async writes for frames
  src/browser/visual.rs            io_uring screenshot/PDF saves
  src/interp.rs                    Add IPPool dispatch section (new match arms)
  src/codegen.rs                   Add IPPool + io_uring FFI declarations

Note: src/interp.rs, src/main.rs, and src/browser/pool.rs are touched by
multiple SPs. Each SP adds to DIFFERENT sections (new match arms, new fields,
new subcommands). No conflicting edits — changes are additive.
```
