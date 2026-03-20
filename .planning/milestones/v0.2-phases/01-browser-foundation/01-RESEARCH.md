# Phase 1: Browser Foundation - Research

**Researched:** 2026-03-03
**Domain:** CDP protocol client in Rust, Chromium lifecycle management, browser download infrastructure, compiler pass extension for browser @legal enforcement
**Confidence:** HIGH

## Summary

Phase 1 requires building four interconnected subsystems: (1) a CDP (Chrome DevTools Protocol) client that communicates over WebSocket to control Chromium, (2) a managed Chromium download system using Chrome for Testing (CfT) infrastructure, (3) extensions to the existing @legal compiler pass and typeck network detection for browser operations, and (4) Result<T> error handling with retry/backoff for all browser operations.

The Rust ecosystem has two mature CDP crates: `chromiumoxide` (async/tokio, actively maintained, v0.9.1 Feb 2026) and `headless_chrome` (sync, v1.0.21 Feb 2026). However, **Tallow should build its own CDP layer** using `tokio-tungstenite` for WebSocket + `serde_json` for CDP message serialization. The rationale: (a) Tallow needs tight integration with its own error types, @legal audit logging, and retry semantics, (b) both existing crates carry large dependency trees and design choices (chromiumoxide generates ~60K lines of protocol bindings), (c) Tallow only needs a subset of CDP domains for Phase 1 (Page, Target, Runtime), and (d) full control enables compile-time enforcement patterns that bolted-on wrappers cannot provide. The CDP protocol itself is straightforward JSON-RPC over WebSocket -- the complexity is in browser process management, not protocol parsing.

**Primary recommendation:** Build a focused CDP client module (`src/browser/`) using `tokio-tungstenite` + `serde_json` + `serde`. Use `chrome-for-testing` crate (v0.2.0) for version discovery and `ureq` (already a dependency) for binary downloads. Extend `typeck.rs` network detection to recognize browser builtins. Extend `legal_pass.rs` with browser-specific validation rules (robots.txt config, audit log entries for navigation).

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| BROW-01 | CDP connection to Chromium browser process | Custom CDP client over tokio-tungstenite WebSocket; connect to `ws://localhost:{port}/devtools/browser/{id}` |
| BROW-02 | CDP commands with <100ms latency | Direct WebSocket JSON-RPC messaging; no abstraction overhead; tokio async I/O |
| BROW-03 | Auto-waiting for elements (Playwright-style) | Implement actionability checks: Visible (non-empty bbox, not visibility:hidden), Stable (same bbox for 2 consecutive animation frames), Enabled (no disabled attr), Receives Events (hit-test target). Poll via CDP Runtime.evaluate + DOM.getBoxModel |
| BROW-04 | Page lifecycle events observable | CDP Page.setLifecycleEventsEnabled → Page.lifecycleEvent with names: init, DOMContentLoaded, load, networkAlmostIdle, networkIdle. Also Page.loadEventFired, Page.domContentEventFired |
| BROW-05 | Multiple browser contexts (isolated sessions) | CDP Target.createBrowserContext → returns browserContextId; Target.createTarget with browserContextId for isolated tabs; Target.disposeBrowserContext for cleanup |
| BROW-06 | Browser process lifecycle (launch, connect, close, crash recovery) | Spawn Chromium with --remote-debugging-port, --headless, --disable-gpu, --no-first-run, etc. Parse ws:// URL from stderr. TemporaryProcess with Drop for cleanup. Crash detection via process exit monitoring |
| BRDL-01 | `tallow browser install` downloads Chromium | Chrome for Testing JSON API: `last-known-good-versions-with-downloads.json` → download URL per platform. Binary: chrome-headless-shell (minimal) or chrome (full) |
| BRDL-02 | Version management (install, list, remove) | Store versions in `~/.tallow/browsers/chrome-{version}-{platform}/`. Manifest file tracks installed versions |
| BRDL-03 | Hybrid embedding (minimal ~30-50MB included, full downloadable) | chrome-headless-shell is the minimal binary (~30-50MB). Full Chrome is ~150MB. Download chrome-headless-shell by default, offer `tallow browser install --full` for complete Chrome |
| BRDL-04 | Cross-platform browser paths | CfT supports: linux64, mac-arm64, mac-x64, win32, win64. Executable paths: linux=chrome-linux64/chrome, mac=chrome-mac-{arch}/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing, win=chrome-win64/chrome.exe |
| BRLE-01 | @legal required on browser automation functions | Extend typeck `expr_touches_network` to detect browser builtins: browser.goto, browser.new_page, browser.new_context. Existing legal_pass rules apply |
| BRLE-02 | Browser audit log entries auto-generated | Add audit log emission for browser navigation events: URL visited, timestamp, @legal basis, domain, status code |
| BRLE-03 | robots.txt checking before navigation | Use `texting_robots` crate (well-tested, production-quality). Fetch and cache robots.txt per domain. Check before navigation based on @legal robots_txt setting |
| BRLE-04 | Rate limiting per domain from @legal | Parse `rate_limit` from @legal annotation. Implement per-domain token bucket in browser runtime. Block navigation if rate exceeded |
| BRLE-05 | Download operations require @legal with retain_for | Extend legal_pass to check for retain_for when browser save/download operations detected |
| BREH-01 | All browser ops return Result<T> | All CDP commands return Result<T, BrowserError>. BrowserError enum with variants: ConnectionFailed, NavigationFailed, Timeout, ElementNotFound, ContextClosed, ProcessCrashed |
| BREH-02 | .with_retry(max: N, backoff: .exponential) | Implement as method on Result<T>-returning browser operations. Use exponential backoff with jitter. Configurable max retries, initial interval, max interval |
| BREH-03 | Timeout configurable per operation (default 30s) | All CDP commands accept optional timeout parameter. Default 30s. Implemented via tokio::time::timeout wrapping the WebSocket send/receive cycle |
| BREH-04 | Navigation errors as typed variants | BrowserError::Navigation { kind: DnsFailure | SslError | Timeout | HttpError(u16) | ConnectionRefused } |
</phase_requirements>

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| tokio-tungstenite | 0.26+ | WebSocket client for CDP connection | Standard async WebSocket for Rust; already in tokio ecosystem; performant in recent versions |
| serde | 1.x | Serialization framework for CDP messages | Universal Rust serialization; already conceptually in project via serde_json |
| serde_json | 1.x | JSON parsing for CDP JSON-RPC messages | Already a project dependency |
| tokio | 1.x (full) | Async runtime for WebSocket + process mgmt | Already a project dependency (used for LSP) |
| chrome-for-testing | 0.2.0 | CfT JSON API client for version discovery | Type-safe API for Chrome version/download info; Platform::detect() built-in; maintained (Sep 2025) |
| texting_robots | latest | robots.txt parsing and checking | Thorough test suite across millions of real sites; production-quality; pure Rust |
| ureq | 3.x | HTTP client for Chromium binary download | Already a project dependency; blocking is fine for download CLI |
| zip | 2.x | Extract downloaded Chromium zip archives | Standard zip extraction; needed for CfT archives |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| serde_derive | 1.x | Derive macros for CDP type structs | Auto-derive Serialize/Deserialize on CDP message types |
| dirs | 5.x | Cross-platform user directory paths | For ~/.tallow/browsers/ path resolution on all platforms |
| regex | 1.x | Parse WebSocket URL from Chrome stderr | One-time use in process launch; may already be in dep tree |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Custom CDP client | chromiumoxide 0.9.1 | Full-featured but ~60K generated lines, heavy dep tree, less control over error types/audit integration |
| Custom CDP client | headless_chrome 1.0.21 | Sync-only (uses threads), no async, limited browser context support, less control |
| texting_robots | robotstxt (Google port) | Google's C++ port is faithful but less idiomatic Rust; texting_robots has better test coverage |
| chrome-for-testing crate | Manual JSON fetch | CfT crate gives type safety + platform detection for free; not worth hand-rolling |

**Installation (Cargo.toml additions):**
```toml
tokio-tungstenite = { version = "0.26", features = ["native-tls"] }
serde = { version = "1", features = ["derive"] }
chrome-for-testing = "0.2"
texting_robots = "0.2"
zip = "2"
dirs = "5"
```

Note: `serde_json` and `tokio` are already dependencies. `ureq` is already a dependency (used for fetch).

## Architecture Patterns

### Recommended Project Structure
```
src/
├── browser/
│   ├── mod.rs           # Public API: Browser, BrowserContext, Page
│   ├── cdp.rs           # CDP WebSocket client, JSON-RPC message types
│   ├── process.rs       # Chromium process launch, lifecycle, crash detection
│   ├── download.rs      # CfT download, version management, platform detection
│   ├── page.rs          # Page handle: navigate, wait, lifecycle events
│   ├── element.rs       # Element handle: auto-wait, actionability checks
│   ├── error.rs         # BrowserError enum, typed navigation errors
│   └── robots.rs        # robots.txt fetching, caching, checking
├── legal_pass.rs        # Extended with browser-aware rules
├── typeck.rs            # Extended with browser builtin detection
├── interp.rs            # Extended with browser runtime builtins
└── ... (existing files)
```

### Pattern 1: CDP Client as JSON-RPC over WebSocket
**What:** All CDP communication is JSON-RPC messages sent over a single WebSocket connection per browser. Commands have integer IDs, responses match by ID, events are pushed without IDs.
**When to use:** Every browser operation.
**Example:**
```rust
// CDP message types
#[derive(Serialize)]
struct CdpCommand {
    id: u64,
    method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    params: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "sessionId")]
    session_id: Option<String>,
}

#[derive(Deserialize)]
struct CdpResponse {
    id: u64,
    result: Option<serde_json::Value>,
    error: Option<CdpError>,
}

#[derive(Deserialize)]
struct CdpEvent {
    method: String,
    params: Option<serde_json::Value>,
    #[serde(rename = "sessionId")]
    session_id: Option<String>,
}

// Command/response pattern
async fn send_command(&mut self, method: &str, params: Option<Value>) -> Result<Value, BrowserError> {
    let id = self.next_id();
    let msg = CdpCommand { id, method: method.to_string(), params, session_id: self.session_id.clone() };
    self.ws.send(Message::Text(serde_json::to_string(&msg)?)).await?;
    self.wait_for_response(id, self.timeout).await
}
```

### Pattern 2: Browser Process Lifecycle with Drop Cleanup
**What:** Spawn Chromium as child process, parse ws:// URL from stderr, cleanup on Drop.
**When to use:** Every browser launch.
**Example:**
```rust
struct BrowserProcess {
    child: std::process::Child,
    ws_url: String,
    temp_dir: Option<tempfile::TempDir>,
}

impl BrowserProcess {
    fn launch(config: &BrowserConfig) -> Result<Self, BrowserError> {
        let port = find_available_port(8000..9000)?;
        let mut cmd = std::process::Command::new(&config.chrome_path);
        cmd.args(&[
            "--remote-debugging-port", &port.to_string(),
            "--headless",
            "--disable-gpu",
            "--disable-background-networking",
            "--disable-extensions",
            "--no-first-run",
            "--disable-dev-shm-usage",
        ]);
        if let Some(ref dir) = config.user_data_dir {
            cmd.arg(format!("--user-data-dir={}", dir.display()));
        }
        cmd.stderr(std::process::Stdio::piped());
        let child = cmd.spawn()?;
        let ws_url = parse_ws_url_from_stderr(child.stderr.as_ref()?, Duration::from_secs(30))?;
        Ok(Self { child, ws_url, temp_dir: None })
    }
}

impl Drop for BrowserProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
```

### Pattern 3: Auto-Waiting Actionability (Playwright-style)
**What:** Before interacting with an element, poll CDP to verify the element passes actionability checks: visible, stable, enabled, receives events.
**When to use:** Every element interaction (click, type, select).
**Example:**
```rust
async fn wait_for_actionable(&self, selector: &str, timeout: Duration) -> Result<ElementHandle, BrowserError> {
    let deadline = Instant::now() + timeout;
    loop {
        if Instant::now() > deadline {
            return Err(BrowserError::Timeout { operation: "wait_for_actionable", selector: selector.to_string() });
        }
        // 1. Find element
        let node_id = match self.query_selector(selector).await? {
            Some(id) => id,
            None => { tokio::time::sleep(Duration::from_millis(50)).await; continue; }
        };
        // 2. Check visible (non-empty bounding box, not visibility:hidden)
        let bbox1 = self.get_box_model(node_id).await?;
        if bbox1.is_empty() { tokio::time::sleep(Duration::from_millis(50)).await; continue; }
        // 3. Check stable (same bbox for 2 consecutive frames)
        tokio::time::sleep(Duration::from_millis(32)).await; // ~2 animation frames at 60fps
        let bbox2 = self.get_box_model(node_id).await?;
        if bbox1 != bbox2 { continue; }
        // 4. Check enabled
        if !self.is_enabled(node_id).await? { continue; }
        // 5. Check receives events (hit-test)
        if !self.receives_events(node_id).await? { continue; }
        return Ok(ElementHandle { node_id, page: self.clone() });
    }
}
```

### Pattern 4: Event Multiplexing on Single WebSocket
**What:** A single WebSocket connection carries interleaved command responses and push events. Demux by checking for `id` field (response) vs `method` field (event).
**When to use:** CDP client read loop.
**Example:**
```rust
// Background task reads all WebSocket messages
async fn read_loop(ws_reader: WsReader, responses: ResponseMap, events: EventBroadcast) {
    while let Some(Ok(msg)) = ws_reader.next().await {
        if let Message::Text(text) = msg {
            let raw: serde_json::Value = serde_json::from_str(&text)?;
            if raw.get("id").is_some() {
                // Command response — route to waiting sender
                let id = raw["id"].as_u64().unwrap();
                if let Some(tx) = responses.remove(&id) {
                    let _ = tx.send(raw);
                }
            } else if raw.get("method").is_some() {
                // Event — broadcast to subscribers
                let method = raw["method"].as_str().unwrap().to_string();
                events.broadcast(method, raw);
            }
        }
    }
}
```

### Pattern 5: Browser Builtin Detection in Type Checker
**What:** Extend `expr_touches_network()` in typeck.rs to recognize browser method calls as network-touching operations that require @legal.
**When to use:** Type checking phase.
**Example (extending existing Rust code):**
```rust
// In typeck.rs, extend expr_touches_network:
fn expr_touches_network(&self, expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::MethodCall { object, method, .. } => {
            // Existing pool.map checks ...

            // Browser operations that touch the network
            let browser_network_methods = [
                "goto", "navigate", "new_page", "new_context",
                "reload", "go_back", "go_forward",
            ];
            if browser_network_methods.contains(&method.as_str()) {
                return true;
            }
            // browser.launch() also touches network (downloads, connects)
            if method == "launch" || method == "connect" {
                return true;
            }
            // ... rest of existing logic
        }
        // Also catch direct browser builtins
        ExprKind::Call { callee, .. } => {
            if let ExprKind::Ident(name) = &callee.kind {
                if name == "fetch" { return true; }
                // No new global builtins for browser — it's all method calls
            }
            // ...
        }
        // ...
    }
}
```

### Anti-Patterns to Avoid
- **Generating full CDP protocol bindings:** chromiumoxide generates ~60K lines from PDL files. Tallow only needs Page, Target, Runtime, DOM, Network (subset). Hand-write the ~20 command/event types needed.
- **Synchronous browser operations:** Browser commands are inherently async (WebSocket round-trip). Using blocking I/O would prevent concurrent page operations and event handling.
- **Shared mutable state for browser handles:** Each Page/Context should own its session_id and route through the shared WebSocket. Use message passing, not shared mutexes.
- **Hardcoding Chrome paths:** Always use platform detection. Chrome executable names and locations differ per OS.
- **Polling for lifecycle events:** Use event subscription (CDP push events), not repeated command queries.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| WebSocket protocol | Raw TCP + frame parsing | tokio-tungstenite | WebSocket framing, masking, ping/pong, close handshake are complex |
| robots.txt parsing | Simple string matching | texting_robots crate | Edge cases across millions of real-world robots.txt files; wildcard patterns, crawl-delay, sitemaps |
| Chrome version discovery | Manual HTTP + JSON parsing | chrome-for-testing crate | Type-safe platform detection, channel enumeration, URL construction |
| Zip extraction | Manual deflate | zip crate | Zip format has many variants; CfT archives are standard zip |
| User directory paths | Env var checking | dirs crate | Cross-platform (~/.local/share, ~/Library, %LOCALAPPDATA%) |
| Exponential backoff | Manual sleep/multiply | Built-in (simple enough for Tallow's own impl) | Tallow's .with_retry() is a language-level feature, not a Rust library pattern. Implement directly with configurable params |

**Key insight:** The CDP protocol itself (JSON-RPC over WebSocket) is simple enough to implement directly -- the value of existing crates is in browser process management and full protocol coverage, neither of which Tallow needs wholesale. But the supporting infrastructure (WebSocket, robots.txt, zip, platform dirs) has genuine complexity that should not be re-implemented.

## Common Pitfalls

### Pitfall 1: WebSocket Connection Race on Chrome Startup
**What goes wrong:** Chrome takes variable time to start and bind its debugging port. Connecting too early gets ECONNREFUSED. Connecting to port before Chrome outputs the ws:// URL means you're guessing.
**Why it happens:** Chrome startup involves profile creation, GPU process, network service. On first run or cold cache, can take 2-5 seconds.
**How to avoid:** Parse the ws:// URL from Chrome's stderr output (line matching `DevTools listening on ws://...`). This guarantees Chrome is ready. Set a 30-second timeout on stderr parsing. If Chrome crashes during startup, detect via process exit.
**Warning signs:** Intermittent "connection refused" errors; tests passing on fast machines but failing on CI.

### Pitfall 2: Zombie Chrome Processes
**What goes wrong:** If the Tallow process crashes or is killed (SIGKILL), Chrome continues running. Multiple orphaned Chrome instances consume memory and ports.
**Why it happens:** Drop destructors don't run on SIGKILL/process abort. Child processes inherit lifetime from parent but aren't always auto-killed on Windows.
**How to avoid:** (1) Write Chrome PID to a lockfile at `~/.tallow/browsers/.pid`. (2) On next launch, check for stale PIDs and kill them. (3) Use `--user-data-dir` with temp directories so each run is isolated. (4) On Windows, create a Job Object that auto-kills children when parent exits.
**Warning signs:** Port 9222 already in use; multiple chrome.exe in task manager after Tallow exits.

### Pitfall 3: CDP Session vs Browser Context Confusion
**What goes wrong:** Developers confuse CDP sessions (protocol-level multiplexing) with browser contexts (isolation units). Creating a new target without a browser context shares cookies/storage with the default context.
**Why it happens:** CDP uses `sessionId` for routing messages to targets, but `browserContextId` for actual isolation. They're independent concepts.
**How to avoid:** Always call `Target.createBrowserContext` first, then `Target.createTarget` with that `browserContextId`. Expose these as separate Tallow types: `BrowserContext` (isolation) and `Page` (target within a context).
**Warning signs:** Cookies leaking between "isolated" pages; login state shared unexpectedly.

### Pitfall 4: networkIdle Event Not Firing
**What goes wrong:** Waiting for `networkIdle` lifecycle event hangs indefinitely on pages with long-polling, WebSocket connections, or periodic XHR requests.
**Why it happens:** `networkIdle` requires zero active network connections for 500ms. Long-lived connections (WebSocket, SSE, polling) prevent this.
**How to avoid:** (1) Default wait strategy should be `load` or `DOMContentLoaded`, not `networkIdle`. (2) Expose wait strategies as an enum: `WaitUntil::Load | DOMContentLoaded | NetworkIdle | NetworkAlmostIdle`. (3) Always pair with a timeout. (4) Document that `networkIdle` is not suitable for SPAs with persistent connections.
**Warning signs:** Navigation hanging on specific sites; timeouts only on sites with WebSocket features.

### Pitfall 5: Chrome for Testing Platform Mismatch
**What goes wrong:** Downloading wrong binary for the platform. Especially tricky: macOS arm64 vs x64 (Rosetta can mask issues), Windows 32-bit vs 64-bit.
**Why it happens:** Platform detection based on compile-time target triple may differ from runtime OS. Cross-compilation scenarios.
**How to avoid:** Use `chrome-for-testing` crate's `Platform::detect()` which does runtime detection. Map to CfT platform strings: linux64, mac-arm64, mac-x64, win32, win64. Verify downloaded binary is executable before storing.
**Warning signs:** "exec format error" on macOS; binary exists but won't launch.

### Pitfall 6: @legal Annotation Not Catching Indirect Browser Use
**What goes wrong:** A function calls a helper that calls browser.goto(). The outer function has no @legal annotation. The legal pass misses it because it only checks direct calls.
**Why it happens:** The current typeck `body_touches_network` walk checks for `fetch` by name and specific method calls. If browser operations are wrapped in user functions, transitive analysis is needed.
**How to avoid:** The existing pass already does transitive analysis for `fetch` -- when the inner function is flagged as network-touching, the outer function inherits that flag. Ensure browser method detection follows the same transitive flow. The `network_functions` set in TypeEnv propagates correctly.
**Warning signs:** Missing compile errors when browser ops are in helper functions.

## Code Examples

### CDP Connection Setup
```rust
use tokio_tungstenite::connect_async;
use futures_util::{SinkExt, StreamExt};

async fn connect_to_browser(ws_url: &str) -> Result<CdpClient, BrowserError> {
    let (ws_stream, _) = connect_async(ws_url)
        .await
        .map_err(|e| BrowserError::ConnectionFailed(e.to_string()))?;

    let (write, read) = ws_stream.split();

    // Spawn read loop in background
    let (event_tx, event_rx) = tokio::sync::broadcast::channel(256);
    let responses: Arc<DashMap<u64, tokio::sync::oneshot::Sender<Value>>> = Arc::new(DashMap::new());

    let responses_clone = responses.clone();
    tokio::spawn(async move {
        read_loop(read, responses_clone, event_tx).await;
    });

    Ok(CdpClient {
        write: Arc::new(Mutex::new(write)),
        responses,
        events: event_rx,
        next_id: AtomicU64::new(1),
        timeout: Duration::from_secs(30),
    })
}
```

### Navigate with Lifecycle Waiting
```rust
async fn navigate(&self, url: &str, wait_until: WaitUntil) -> Result<NavigationResult, BrowserError> {
    // Enable lifecycle events
    self.send_command("Page.setLifecycleEventsEnabled", json!({"enabled": true})).await?;

    // Subscribe to lifecycle events before navigating
    let mut events = self.subscribe("Page.lifecycleEvent");

    // Navigate
    let result = self.send_command("Page.navigate", json!({"url": url})).await?;
    let frame_id = result["frameId"].as_str().unwrap_or_default().to_string();

    // Wait for target lifecycle event
    let target_event = match wait_until {
        WaitUntil::Load => "load",
        WaitUntil::DomContentLoaded => "DOMContentLoaded",
        WaitUntil::NetworkIdle => "networkIdle",
        WaitUntil::NetworkAlmostIdle => "networkAlmostIdle",
    };

    let deadline = Instant::now() + self.timeout;
    while let Ok(event) = tokio::time::timeout_at(deadline.into(), events.recv()).await {
        if let Ok(evt) = event {
            if evt["params"]["name"].as_str() == Some(target_event)
                && evt["params"]["frameId"].as_str() == Some(&frame_id) {
                return Ok(NavigationResult { url: url.to_string(), frame_id });
            }
        }
    }
    Err(BrowserError::Timeout { operation: "navigate", detail: format!("waiting for {target_event}") })
}
```

### Browser Download via CfT
```rust
use chrome_for_testing::{LastKnownGoodVersions, Platform, Channel};

async fn download_chrome(version: Option<&str>) -> Result<PathBuf, BrowserError> {
    let platform = Platform::detect()
        .map_err(|e| BrowserError::DownloadFailed(format!("platform detection: {e}")))?;

    let client = reqwest::Client::new();
    let versions = LastKnownGoodVersions::fetch(&client).await
        .map_err(|e| BrowserError::DownloadFailed(e.to_string()))?;

    let stable = versions.channels.get(&Channel::Stable)
        .ok_or_else(|| BrowserError::DownloadFailed("no stable channel".into()))?;

    let download_url = stable.downloads.chrome_headless_shell
        .iter()
        .find(|d| d.platform == platform)
        .map(|d| &d.url)
        .ok_or_else(|| BrowserError::DownloadFailed(format!("no binary for {platform:?}")))?;

    let install_dir = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("tallow")
        .join("browsers")
        .join(format!("chrome-{}", stable.version));

    // Download and extract
    download_and_extract(download_url, &install_dir).await?;

    Ok(resolve_chrome_executable(&install_dir, &platform))
}
```

### robots.txt Checking
```rust
use texting_robots::Robot;
use std::collections::HashMap;

struct RobotsCache {
    cache: HashMap<String, (Robot, Instant)>,
    ttl: Duration,
}

impl RobotsCache {
    async fn is_allowed(&mut self, url: &str, user_agent: &str) -> Result<bool, BrowserError> {
        let parsed = url::Url::parse(url)?;
        let origin = format!("{}://{}", parsed.scheme(), parsed.host_str().unwrap_or(""));
        let robots_url = format!("{}/robots.txt", origin);

        // Check cache
        if let Some((robot, fetched_at)) = self.cache.get(&origin) {
            if fetched_at.elapsed() < self.ttl {
                return Ok(robot.allowed(&url));
            }
        }

        // Fetch robots.txt
        let body = match ureq::get(&robots_url).call() {
            Ok(resp) => resp.into_body().read_to_string().unwrap_or_default(),
            Err(_) => return Ok(true), // No robots.txt = everything allowed
        };

        let robot = Robot::new(user_agent, body.as_bytes())
            .map_err(|e| BrowserError::RobotsTxt(e.to_string()))?;
        let allowed = robot.allowed(url);
        self.cache.insert(origin, (robot, Instant::now()));
        Ok(allowed)
    }
}
```

### BrowserError Type
```rust
#[derive(Debug, thiserror::Error)]
pub enum BrowserError {
    #[error("connection failed: {0}")]
    ConnectionFailed(String),

    #[error("navigation failed: {0}")]
    NavigationFailed(NavigationError),

    #[error("timeout: {operation} ({detail})")]
    Timeout { operation: &'static str, detail: String },

    #[error("element not found: {selector}")]
    ElementNotFound { selector: String },

    #[error("browser context closed")]
    ContextClosed,

    #[error("browser process crashed: {0}")]
    ProcessCrashed(String),

    #[error("CDP protocol error: {code} {message}")]
    CdpError { code: i64, message: String },

    #[error("download failed: {0}")]
    DownloadFailed(String),

    #[error("robots.txt disallowed: {0}")]
    RobotsTxtDisallowed(String),

    #[error("robots.txt parse error: {0}")]
    RobotsTxt(String),

    #[error("rate limit exceeded for domain: {0}")]
    RateLimitExceeded(String),
}

#[derive(Debug, thiserror::Error)]
pub enum NavigationError {
    #[error("DNS resolution failed: {0}")]
    DnsFailure(String),

    #[error("SSL/TLS error: {0}")]
    SslError(String),

    #[error("connection timed out")]
    Timeout,

    #[error("HTTP error: {0}")]
    HttpError(u16),

    #[error("connection refused")]
    ConnectionRefused,

    #[error("net::ERR_{0}")]
    ChromeNetError(String),
}
```

### .with_retry() Pattern (Tallow Language Level)
```rust
// In interp.rs, implement .with_retry() as a method on Result-returning browser operations
// Tallow syntax:
//   let page = browser.new_page(url).with_retry(max: 3, backoff: .exponential)
//
// Desugars to:
//   retry_with_backoff(|| browser.new_page(url), RetryConfig { max: 3, backoff: Exponential { initial: 100ms, multiplier: 2.0, max: 5000ms } })

struct RetryConfig {
    max_retries: u32,
    backoff: BackoffStrategy,
}

enum BackoffStrategy {
    Exponential { initial_ms: u64, multiplier: f64, max_ms: u64 },
    Linear { interval_ms: u64 },
    Fixed { interval_ms: u64 },
}

async fn retry_with_backoff<F, Fut, T>(mut f: F, config: RetryConfig) -> Result<T, BrowserError>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, BrowserError>>,
{
    let mut attempt = 0;
    loop {
        match f().await {
            Ok(v) => return Ok(v),
            Err(e) if attempt >= config.max_retries => return Err(e),
            Err(_) => {
                let delay = config.backoff.delay_for(attempt);
                tokio::time::sleep(Duration::from_millis(delay)).await;
                attempt += 1;
            }
        }
    }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Chrome --headless flag | Chrome --headless=new (unified headless) | Chrome 112 (2023) | New headless mode is the same Chrome codebase, not a separate binary |
| Download from chromium-browser-snapshots | Chrome for Testing (CfT) JSON API | Chrome 113 (2023) | Reliable, versioned, officially supported download infrastructure |
| Single headless binary | chrome-headless-shell (separate binary) | Chrome 120 (2023) | Minimal binary without UI deps (~30-50MB). Available via CfT |
| RSA/ECDH key exchange | ML-KEM-768 PQC hybrid (Tallow default) | 2024 (NIST PQC) | Tallow already implements this; browser TLS is Chrome's responsibility |
| Puppeteer-style auto-download by revision | CfT by version number | Chrome 115 (2023) | No more hunting for compatible revisions; versions match release channels |

**Deprecated/outdated:**
- Old `--headless` flag (without `=new`): Behavior changed in Chrome 112. Still works but invokes old headless mode which is now `chrome-headless-shell`
- Chromium download snapshots API (chromium-browser-snapshots): Replaced by Chrome for Testing. Old API still works but is unmaintained.
- chromiumoxide BrowserFetcher: Uses old Chromium revision download URLs, not CfT. Feature flags are "messy" per maintainer.

## Open Questions

1. **chrome-headless-shell size on disk per platform**
   - What we know: CfT provides it as a separate binary. Described as "lightweight" with fewer deps.
   - What's unclear: Exact sizes per platform (need to download and measure). Whether it supports all CDP commands needed (it should, as it's the same Content layer).
   - Recommendation: Download one during implementation and verify. Fallback to full Chrome binary if any CDP commands are missing.

2. **tokio-tungstenite version compatibility with Tallow's tokio 1.x**
   - What we know: tokio-tungstenite 0.26+ is latest, depends on tokio 1.x.
   - What's unclear: Exact version pin needed. Features needed (native-tls vs rustls).
   - Recommendation: Use `native-tls` feature to match existing ureq TLS behavior. Verify no version conflicts with tower-lsp's tokio dep.

3. **Windows Job Object for child process cleanup**
   - What we know: On Linux, child processes can be cleaned up via process groups. On Windows, Job Objects auto-kill children when parent exits.
   - What's unclear: Whether Rust's `std::process::Command` or a crate handles this transparently.
   - Recommendation: Research `win32job` or `job_object` crate. May need conditional compilation for Windows.

## Sources

### Primary (HIGH confidence)
- [Chrome DevTools Protocol - Page domain](https://chromedevtools.github.io/devtools-protocol/tot/Page/) - Full Page domain commands and events
- [Chrome DevTools Protocol - Target domain](https://chromedevtools.github.io/devtools-protocol/tot/Target/) - createBrowserContext, createTarget, attachToTarget
- [Chrome for Testing JSON API](https://googlechromelabs.github.io/chrome-for-testing/) - Download endpoints, latest stable v146.0.7680.31
- [Chrome for Testing GitHub](https://github.com/GoogleChromeLabs/chrome-for-testing) - 8 JSON API endpoints, URL patterns, platform list
- [Playwright Actionability](https://playwright.dev/docs/actionability) - Visible, Stable, Enabled, Receives Events checks
- [chromiumoxide GitHub](https://github.com/mattsse/chromiumoxide) - v0.9.1, async CDP architecture, WebSocket pattern
- [rust-headless-chrome GitHub](https://github.com/rust-headless-chrome/rust-headless-chrome) - v1.0.21, process.rs browser launch pattern, 23 Chrome flags
- [chrome-for-testing crate](https://github.com/lpotthast/chrome-for-testing) - v0.2.0, Platform::detect(), typed API

### Secondary (MEDIUM confidence)
- [Chrome Headless Shell docs](https://developer.chrome.com/docs/chromium/headless) - New vs old headless mode, chrome-headless-shell binary
- [tokio-tungstenite GitHub](https://github.com/snapview/tokio-tungstenite) - v0.26+, connect_async API, TLS features
- [texting_robots GitHub](https://github.com/Smerity/texting_robots) - robots.txt parser with thorough test suite
- [headless_chrome process.rs](https://github.com/rust-headless-chrome/rust-headless-chrome/blob/main/src/browser/process.rs) - Process launch pattern, WS URL regex, port selection
- [backoff crate](https://github.com/ihrwein/backoff) - Exponential backoff patterns for Rust

### Tertiary (LOW confidence)
- Chrome-headless-shell exact binary sizes per platform: not verified, described as "minimal" (~30-50MB estimated from CfT zip sizes)
- tokio-tungstenite exact latest version number: Web search says >0.26.2, needs cargo verification

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - All recommended crates verified via official repos with recent release dates (2025-2026). tokio/serde_json already in project.
- Architecture: HIGH - CDP protocol is well-documented, JSON-RPC over WebSocket is standard. Browser launch pattern verified from two production Rust crates (chromiumoxide, headless_chrome).
- Pitfalls: HIGH - Pitfalls sourced from real issues in chromiumoxide, headless_chrome, and Playwright issue trackers. CDP lifecycle event behavior verified against official protocol spec.

**Research date:** 2026-03-03
**Valid until:** 2026-04-03 (stable domain; CfT API is versioned; CDP protocol changes are additive)
