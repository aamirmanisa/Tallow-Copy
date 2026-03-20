# Phase 4: Browser Sessions, Pools & Advanced - Research

**Researched:** 2026-03-03
**Domain:** Browser automation -- session persistence, pool management, accessibility, auth helpers, CAPTCHA handling, visual testing, trace debugging
**Confidence:** HIGH

## Summary

Phase 4 covers 7 distinct feature domains that extend Tallow's browser automation from single-page interaction to production-scale workflows. The critical insight is that ALL of these features are implemented via CDP commands we already have infrastructure for (`CdpClient.send_command_with_session`), plus a few new Rust crates for image processing and TOTP. No new CDP transport layer is needed -- every feature maps to documented CDP domain methods.

The heaviest engineering lifts are: (1) browser pool management with crash detection and IPPool proxy routing, (2) visual testing with pixel diff and baseline management, and (3) trace recording which requires coordinating screenshots, actions, and network events into a replayable format. The remaining features (sessions, accessibility, auth, CAPTCHA) are relatively straightforward CDP command wrappers plus SQLite/crypto operations using dependencies we already have.

**Primary recommendation:** Build features in dependency order -- sessions first (cookies/storage persistence is needed by auth helpers and pools), then pools (infrastructure for scale), then the remaining features which are largely independent of each other.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| BRSS-01 | Cookie import/export per browser context | CDP `Network.getCookies`/`Network.setCookie` + `Storage.getCookies`/`Storage.setCookies` -- direct CDP commands |
| BRSS-02 | Session persistence to SQLite with PQC encryption | rusqlite (already dep) + ml-kem (already dep) for encrypting serialized session data |
| BRSS-03 | Session restore from encrypted storage | Decrypt with ML-KEM shared secret, deserialize cookies/storage, inject via CDP |
| BRSS-04 | localStorage and sessionStorage accessible per context | CDP `DOMStorage.getDOMStorageItems`/`setDOMStorageItem`/`removeDOMStorageItem`/`clear` |
| BRPL-01 | Browser pool auto-creates instances up to configurable max | Pool manager struct wrapping `BrowserProcess::launch` + `CdpClient::connect` with semaphore |
| BRPL-02 | Browser pool recycles instances (clear cookies/storage between tasks) | `Storage.clearCookies` + `DOMStorage.clear` + `Network.clearBrowserCache` between task assignments |
| BRPL-03 | Crash detection and automatic instance replacement | Monitor CDP WebSocket disconnect + process exit signals, auto-respawn |
| BRPL-04 | Pool status (active, idle, crashed counts) observable | Atomic counters on pool state tracked per instance lifecycle |
| BRPL-05 | IPPool integration -- each browser instance routes through different proxy | `--proxy-server=socks5://...` Chrome launch flag per instance, allocated from IPPool |
| BRAC-01 | Full accessibility tree accessible per page | CDP `Accessibility.enable` + `Accessibility.getFullAXTree` |
| BRAC-02 | WCAG compliance checking (a11y audit) per page | Inject axe-core JS via `Runtime.evaluate`, parse JSON results |
| BRAC-03 | Cookie consent banner detection | DOM heuristics: query for high-z-index elements with consent keywords |
| BRAC-04 | Auto-accept consent if @legal annotation permits | Click detected accept button via existing element interaction |
| BRAC-05 | Reject tracking cookies while accepting functional cookies | Parse consent banner options, click granular controls |
| BRAT-01 | Session login persistence (save/restore authenticated state) | Built on BRSS-01/02/03 -- save post-login cookies+storage, restore before navigation |
| BRAT-02 | 2FA TOTP code generation from secret key | HMAC-SHA1 per RFC 6238 -- implement directly using existing `hmac`+`sha2` deps (avoid new totp-rs dep) |
| BRAT-03 | OAuth flow automation helpers (redirect handling, token capture) | Network interception to capture redirect URI tokens, or page URL monitoring |
| BRCA-01 | CAPTCHA detection (reCAPTCHA, hCaptcha, Cloudflare Turnstile) | DOM query for `.g-recaptcha`, `.h-captcha`, `.cf-turnstile` elements + iframe src patterns |
| BRCA-02 | External solver service integration (2Captcha, Anti-Captcha API) | HTTP POST to `https://api.2captcha.com/createTask`, poll `getTaskResult` -- use existing `ureq` |
| BRCA-03 | Pause-and-notify mode (alert user, wait for manual solve) | Switch to headful mode, log notification, poll for CAPTCHA element disappearance |
| BRVS-01 | Full-page screenshot capture | CDP `Page.captureScreenshot` with `captureBeyondViewport: true` |
| BRVS-02 | Element-level screenshot capture | Get element bounding box via `DOM.getBoxModel`, pass as `clip` to `Page.captureScreenshot` |
| BRVS-03 | PDF generation from page | CDP `Page.printToPDF` with configurable paper size, margins, headers |
| BRVS-04 | Screenshot comparison with pixel diff and threshold | `png` crate for decoding, manual per-pixel RGBA comparison with configurable threshold |
| BRVS-05 | Baseline management for visual regression testing | SHA-256 content hash (existing `sha2` dep) + file-based baseline storage with metadata JSON |
| BRTD-02 | Trace recording (actions, screenshots, network) for replay | Custom trace format: ZIP archive with actions.jsonl + screenshots/ + network.jsonl |
| BRTD-03 | Built-in trace viewer for debugging recorded sessions | Static HTML viewer embedded as const string, served via local HTTP server |
</phase_requirements>

## Standard Stack

### Core (already in Cargo.toml -- no new dependencies needed for most features)

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| rusqlite | 0.34 (bundled) | Session storage SQLite database | Already a dependency, bundled SQLite means zero external deps |
| ml-kem | 0.2 | PQC encryption for session data | Already a dependency, Tallow's standard PQC primitive |
| sha2 | 0.10 | Content hashing for baselines, TOTP HMAC | Already a dependency |
| hmac | 0.12 | TOTP code generation (RFC 6238) | Already a dependency |
| serde_json | 1 | Cookie/storage serialization, trace format | Already a dependency |
| ureq | 3 | CAPTCHA solver API HTTP calls | Already a dependency |
| base64 | 0.22 | Screenshot data decoding from CDP | Already a dependency |
| chrono | 0.4 | Trace timestamps, cookie expiry | Already a dependency |
| tokio | 1 (full) | Async pool management, timers | Already a dependency |
| zip | 2 | Trace archive creation | Already a dependency |

### New Dependencies Required

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| png | 0.17 | PNG decode/encode for screenshot comparison | BRVS-04 pixel diff -- lighter than full `image` crate |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| png (17KB compile) | image (heavy, many formats) | image is overkill -- we only need PNG decode for base64 CDP screenshots |
| Manual TOTP impl | totp-rs 5.7 | totp-rs pulls in image+qrcode+base32 -- TOTP is 20 lines with hmac+sha2 we already have |
| axe-core JS injection | Custom WCAG rules | axe-core covers 57% of WCAG issues automatically, is MIT licensed, battle-tested |
| Manual pixel diff | image-compare crate | image-compare adds SSIM complexity we don't need -- simple per-pixel RGBA diff suffices |

**Installation:**
```bash
cargo add png@0.17
```

## Architecture Patterns

### Recommended Module Structure
```
src/browser/
    session.rs          # BRSS-01..04: Cookie/storage import/export, SQLite persistence, PQC encryption
    pool.rs             # BRPL-01..05: Browser pool manager, crash detection, IPPool proxy routing
    accessibility.rs    # BRAC-01..05: A11y tree, WCAG audit, consent banner detection
    auth.rs             # BRAT-01..03: Login persistence, TOTP, OAuth helpers
    captcha.rs          # BRCA-01..03: CAPTCHA detection, solver integration, manual mode
    visual.rs           # BRVS-01..05: Screenshots, PDF, pixel diff, baselines
    trace.rs            # BRTD-02..03: Trace recording, ZIP archive, HTML viewer
```

### Pattern 1: Session Persistence with PQC Encryption
**What:** Serialize cookies + localStorage to JSON, encrypt with ML-KEM derived AES key, store in SQLite
**When to use:** BRSS-02/03 session save/restore

```rust
// Session data structure
pub struct BrowserSession {
    pub id: String,
    pub cookies: Vec<CdpCookie>,
    pub local_storage: HashMap<String, Vec<(String, String)>>,  // origin -> items
    pub session_storage: HashMap<String, Vec<(String, String)>>,
    pub created_at: i64,
    pub user_agent: Option<String>,
}

// Encrypt session data before SQLite storage
pub fn save_session(db: &rusqlite::Connection, session: &BrowserSession, encryption_key: &[u8]) -> Result<(), BrowserError> {
    let json = serde_json::to_vec(session)?;
    let encrypted = encrypt_aes_gcm(&json, encryption_key)?;  // AES-GCM with ML-KEM derived key
    db.execute(
        "INSERT OR REPLACE INTO sessions (id, data, created_at) VALUES (?1, ?2, ?3)",
        rusqlite::params![session.id, encrypted, session.created_at],
    )?;
    Ok(())
}
```

### Pattern 2: Browser Pool with Crash Detection
**What:** Manage N browser instances with semaphore-gated acquisition, health monitoring, and auto-replacement
**When to use:** BRPL-01..05

```rust
pub struct BrowserPool {
    max_size: usize,
    instances: Arc<Mutex<Vec<PooledBrowser>>>,
    semaphore: Arc<tokio::sync::Semaphore>,
    config: BrowserConfig,
    proxy_pool: Option<Vec<String>>,  // From IPPool
    stats: Arc<PoolStats>,
}

pub struct PooledBrowser {
    process: BrowserProcess,
    client: CdpClient,
    state: BrowserState,  // Idle, Active, Crashed
    tasks_completed: u32,
    max_tasks: u32,  // Recycle after N tasks
}

pub struct PoolStats {
    active: AtomicU32,
    idle: AtomicU32,
    crashed: AtomicU32,
    total_tasks: AtomicU64,
}
```

### Pattern 3: CDP Command Wrapper Pattern (used for most features)
**What:** Thin Rust wrapper around CDP JSON-RPC calls, used consistently across all new modules
**When to use:** Every CDP-based feature

```rust
// All new features follow this pattern:
pub async fn get_cookies(client: &CdpClient, session_id: &str) -> Result<Vec<CdpCookie>, BrowserError> {
    let result = client
        .send_command_with_session("Network.getCookies", None, session_id)
        .await?;
    let cookies = result.get("cookies")
        .and_then(|v| v.as_array())
        .ok_or_else(|| BrowserError::CdpError { code: -1, message: "missing cookies".into() })?;
    // Deserialize each cookie...
    Ok(parsed_cookies)
}
```

### Pattern 4: Trace Recording as Event Stream
**What:** Append actions/screenshots/network events to in-memory buffers, flush to ZIP on stop
**When to use:** BRTD-02/03

```rust
pub struct TraceRecorder {
    actions: Vec<TraceAction>,
    screenshots: Vec<(u64, Vec<u8>)>,  // (timestamp_ms, png_bytes)
    network_events: Vec<TraceNetworkEvent>,
    recording: bool,
    start_time: Instant,
}

pub struct TraceAction {
    pub timestamp_ms: u64,
    pub action_type: String,  // "navigate", "click", "type", etc.
    pub selector: Option<String>,
    pub value: Option<String>,
    pub screenshot_index: Option<usize>,
}
```

### Anti-Patterns to Avoid
- **Don't create one browser per task in pool mode:** Always recycle via cookie/storage clearing. Spawning processes is expensive (2-5 seconds each).
- **Don't store encryption keys alongside encrypted data:** The ML-KEM key for session encryption must be provided by the caller, never persisted in the same SQLite database.
- **Don't inject axe-core on every page load:** Only inject when explicitly running an accessibility audit. The script is ~500KB and adds latency.
- **Don't poll CAPTCHA solvers without backoff:** 2Captcha recommends 5-second intervals. Polling too fast wastes API calls and may get rate-limited.
- **Don't use `Tracing.start` for our trace format:** CDP Tracing records low-level Chrome internals (V8, compositor). Our trace format records user-visible actions/screenshots/network, which is a different abstraction level.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| WCAG compliance checking | Custom accessibility rules engine | axe-core JS (injected via CDP) | 100+ rules, maintained by Deque, covers WCAG 2.0/2.1/2.2 A/AA/AAA |
| TOTP code generation | Full TOTP library | 20-line HMAC-SHA1 impl with existing hmac+sha1 crates | RFC 6238 is trivial: HMAC(key, time_step), truncate to 6 digits |
| PNG image decoding | Manual pixel buffer parsing | `png` crate | Handles interlacing, bit depths, color spaces correctly |
| Cookie consent detection | ML classifier | DOM heuristics (z-index + keyword matching) | Cookie banners have predictable patterns, no training data needed |
| Screenshot comparison | SSIM or structural similarity | Simple per-pixel RGBA diff with threshold | Visual regression needs pixel accuracy, not perceptual similarity |

**Key insight:** Most Phase 4 features are integration work (wiring CDP commands to Rust structs + SQLite) rather than algorithmic work. The exception is pixel diff (needs careful threshold handling) and pool crash detection (needs robust state machine).

## Common Pitfalls

### Pitfall 1: Cookie Serialization Mismatch
**What goes wrong:** CDP `Network.Cookie` returns `expires` as a float (seconds since epoch), but `Network.setCookie` expects it as `expires` (same format). However, session cookies have `expires: -1`, and setting `expires: -1` in setCookie creates a persistent cookie.
**Why it happens:** CDP's cookie model differs subtly from the HTTP Set-Cookie spec.
**How to avoid:** When saving cookies, skip the `expires` field for session cookies (expires <= 0). When restoring, omit `expires` to create session cookies, or set the explicit value for persistent cookies.
**Warning signs:** Cookies that should expire with the session persist after browser restart.

### Pitfall 2: DOMStorage SecurityOrigin Requirement
**What goes wrong:** `DOMStorage.getDOMStorageItems` requires a `StorageId` with the page's `securityOrigin`, not the URL.
**Why it happens:** Storage is origin-scoped (scheme + host + port), not URL-scoped.
**How to avoid:** Extract the security origin from the page URL via `url::Url::origin()` or from CDP's `Page.getFrameTree` response which includes the security origin.
**Warning signs:** Empty storage results despite data being visible in DevTools.

### Pitfall 3: Browser Pool Zombie Processes
**What goes wrong:** Pool instances that crash leave orphan Chrome processes consuming RAM.
**Why it happens:** Drop trait on BrowserProcess may not fire if the pool manager panics.
**How to avoid:** Write PID files (already implemented), run cleanup on pool creation and shutdown. Use RAII consistently -- the existing `BrowserProcess::drop` handles this.
**Warning signs:** Increasing memory usage over time, `tallow_browsers_dir()` accumulating stale PID files.

### Pitfall 4: Screenshot Base64 Size
**What goes wrong:** `Page.captureScreenshot` returns base64-encoded PNG. A full-page screenshot of a long page can be 10-50MB base64.
**Why it happens:** `captureBeyondViewport: true` captures the entire scrollable area.
**How to avoid:** Decode base64 immediately and store raw PNG bytes. For trace recording, capture viewport-only screenshots to keep trace files manageable. Set a configurable max height for full-page captures.
**Warning signs:** Out-of-memory errors on long pages, trace ZIP files exceeding 100MB.

### Pitfall 5: axe-core Injection Timing
**What goes wrong:** WCAG audit returns incomplete results because axe-core runs before dynamic content loads.
**Why it happens:** Page appears "loaded" but AJAX content hasn't rendered yet.
**How to avoid:** Wait for `networkIdle` before running axe-core audit. Provide an explicit `wait_for_selector` option to ensure specific content is present.
**Warning signs:** Inconsistent audit results between runs, missing violations that are visible in manual DevTools audit.

### Pitfall 6: CAPTCHA Solver Timeout
**What goes wrong:** External solver takes too long, blocking the automation pipeline.
**Why it happens:** Human solvers have variable response times (5-120 seconds).
**How to avoid:** Use configurable timeout (default 120s) with early cancellation. Return a typed error (`CaptchaSolveTimeout`) so callers can decide to retry or skip.
**Warning signs:** Tasks hanging indefinitely on CAPTCHA pages.

### Pitfall 7: Proxy Per-Instance Assignment
**What goes wrong:** All pool instances route through the same proxy.
**Why it happens:** Chrome's `--proxy-server` flag is set at launch time and cannot be changed.
**How to avoid:** Assign a unique proxy from the IPPool to each BrowserProcess at launch time. If the proxy pool is smaller than the browser pool, use modular assignment.
**Warning signs:** All requests from pool appearing with the same source IP.

## Code Examples

Verified patterns from CDP official documentation:

### Cookie Import/Export (BRSS-01)
```rust
// Source: https://chromedevtools.github.io/devtools-protocol/tot/Network/
// Get all cookies for the current page
pub async fn get_cookies(client: &CdpClient, session_id: &str) -> Result<Vec<Value>, BrowserError> {
    let result = client
        .send_command_with_session("Network.getCookies", None, session_id)
        .await?;
    Ok(result.get("cookies")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default())
}

// Set cookies (restore from saved session)
pub async fn set_cookies(client: &CdpClient, session_id: &str, cookies: &[Value]) -> Result<(), BrowserError> {
    for cookie in cookies {
        let mut params = serde_json::json!({
            "name": cookie["name"],
            "value": cookie["value"],
            "domain": cookie["domain"],
            "path": cookie["path"],
        });
        // Only set expires for persistent cookies
        if let Some(expires) = cookie.get("expires").and_then(|v| v.as_f64()) {
            if expires > 0.0 {
                params["expires"] = serde_json::json!(expires);
            }
        }
        if let Some(http_only) = cookie.get("httpOnly") {
            params["httpOnly"] = http_only.clone();
        }
        if let Some(secure) = cookie.get("secure") {
            params["secure"] = secure.clone();
        }
        if let Some(same_site) = cookie.get("sameSite") {
            params["sameSite"] = same_site.clone();
        }
        client.send_command_with_session("Network.setCookie", Some(params), session_id).await?;
    }
    Ok(())
}
```

### localStorage/sessionStorage Access (BRSS-04)
```rust
// Source: https://chromedevtools.github.io/devtools-protocol/tot/DOMStorage/
pub async fn get_local_storage(
    client: &CdpClient,
    session_id: &str,
    security_origin: &str,
) -> Result<Vec<(String, String)>, BrowserError> {
    client.send_command_with_session("DOMStorage.enable", None, session_id).await?;
    let result = client.send_command_with_session(
        "DOMStorage.getDOMStorageItems",
        Some(serde_json::json!({
            "storageId": {
                "securityOrigin": security_origin,
                "isLocalStorage": true
            }
        })),
        session_id,
    ).await?;
    let entries = result.get("entries")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    Ok(entries.iter().filter_map(|e| {
        let arr = e.as_array()?;
        Some((arr.first()?.as_str()?.to_string(), arr.get(1)?.as_str()?.to_string()))
    }).collect())
}
```

### Full-Page Screenshot (BRVS-01)
```rust
// Source: https://chromedevtools.github.io/devtools-protocol/tot/Page/
pub async fn capture_full_page_screenshot(
    client: &CdpClient,
    session_id: &str,
) -> Result<Vec<u8>, BrowserError> {
    let result = client.send_command_with_session(
        "Page.captureScreenshot",
        Some(serde_json::json!({
            "format": "png",
            "captureBeyondViewport": true,
            "fromSurface": true,
        })),
        session_id,
    ).await?;
    let data_b64 = result.get("data")
        .and_then(|v| v.as_str())
        .ok_or_else(|| BrowserError::CdpError { code: -1, message: "missing screenshot data".into() })?;
    base64::engine::general_purpose::STANDARD
        .decode(data_b64)
        .map_err(|e| BrowserError::CdpError { code: -1, message: format!("base64 decode: {e}") })
}
```

### Element Screenshot (BRVS-02)
```rust
// Source: https://chromedevtools.github.io/devtools-protocol/tot/Page/
pub async fn capture_element_screenshot(
    client: &CdpClient,
    session_id: &str,
    element: &ElementHandle,
) -> Result<Vec<u8>, BrowserError> {
    // Get element bounding box
    let box_model = client.send_command_with_session(
        "DOM.getBoxModel",
        Some(serde_json::json!({"objectId": element.remote_object_id})),
        session_id,
    ).await?;
    let content = box_model.get("model").and_then(|m| m.get("content"))
        .and_then(|c| c.as_array())
        .ok_or_else(|| BrowserError::CdpError { code: -1, message: "no box model".into() })?;
    // content is [x1,y1, x2,y2, x3,y3, x4,y4] -- top-left to bottom-left clockwise
    let x = content[0].as_f64().unwrap_or(0.0);
    let y = content[1].as_f64().unwrap_or(0.0);
    let width = content[2].as_f64().unwrap_or(0.0) - x;
    let height = content[5].as_f64().unwrap_or(0.0) - y;

    let result = client.send_command_with_session(
        "Page.captureScreenshot",
        Some(serde_json::json!({
            "format": "png",
            "clip": { "x": x, "y": y, "width": width, "height": height, "scale": 1.0 }
        })),
        session_id,
    ).await?;
    let data_b64 = result.get("data").and_then(|v| v.as_str())
        .ok_or_else(|| BrowserError::CdpError { code: -1, message: "missing data".into() })?;
    base64::engine::general_purpose::STANDARD
        .decode(data_b64)
        .map_err(|e| BrowserError::CdpError { code: -1, message: format!("base64 decode: {e}") })
}
```

### PDF Generation (BRVS-03)
```rust
// Source: https://chromedevtools.github.io/devtools-protocol/tot/Page/
pub async fn print_to_pdf(
    client: &CdpClient,
    session_id: &str,
    landscape: bool,
    print_background: bool,
) -> Result<Vec<u8>, BrowserError> {
    let result = client.send_command_with_session(
        "Page.printToPDF",
        Some(serde_json::json!({
            "landscape": landscape,
            "printBackground": print_background,
            "paperWidth": 8.5,
            "paperHeight": 11.0,
            "marginTop": 0.4,
            "marginBottom": 0.4,
            "marginLeft": 0.4,
            "marginRight": 0.4,
            "transferMode": "ReturnAsBase64",
        })),
        session_id,
    ).await?;
    let data_b64 = result.get("data").and_then(|v| v.as_str())
        .ok_or_else(|| BrowserError::CdpError { code: -1, message: "missing PDF data".into() })?;
    base64::engine::general_purpose::STANDARD
        .decode(data_b64)
        .map_err(|e| BrowserError::CdpError { code: -1, message: format!("base64 decode: {e}") })
}
```

### Accessibility Tree (BRAC-01)
```rust
// Source: https://chromedevtools.github.io/devtools-protocol/tot/Accessibility/
pub async fn get_accessibility_tree(
    client: &CdpClient,
    session_id: &str,
) -> Result<Vec<Value>, BrowserError> {
    client.send_command_with_session("Accessibility.enable", None, session_id).await?;
    let result = client.send_command_with_session(
        "Accessibility.getFullAXTree",
        None,
        session_id,
    ).await?;
    Ok(result.get("nodes")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default())
}
```

### WCAG Audit via axe-core (BRAC-02)
```rust
// Source: https://github.com/dequelabs/axe-core (MIT license)
const AXE_CORE_JS: &str = include_str!("../../vendor/axe-core/axe.min.js");

pub async fn run_wcag_audit(
    client: &CdpClient,
    session_id: &str,
) -> Result<Value, BrowserError> {
    // Inject axe-core
    client.send_command_with_session(
        "Runtime.evaluate",
        Some(serde_json::json!({
            "expression": AXE_CORE_JS,
            "returnByValue": true,
        })),
        session_id,
    ).await?;
    // Run audit and get results
    let result = client.send_command_with_session(
        "Runtime.evaluate",
        Some(serde_json::json!({
            "expression": "axe.run().then(r => JSON.stringify(r))",
            "awaitPromise": true,
            "returnByValue": true,
        })),
        session_id,
    ).await?;
    let json_str = result.get("result")
        .and_then(|r| r.get("value"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| BrowserError::CdpError { code: -1, message: "axe-core returned no results".into() })?;
    serde_json::from_str(json_str).map_err(|e| BrowserError::JsonError(e.to_string()))
}
```

### CAPTCHA Detection (BRCA-01)
```rust
// Detect CAPTCHA type by querying known DOM selectors
pub async fn detect_captcha(page: &Page) -> Result<Option<CaptchaType>, BrowserError> {
    // reCAPTCHA v2
    if page.query_selector(".g-recaptcha").await?.is_some() {
        return Ok(Some(CaptchaType::ReCaptchaV2));
    }
    // reCAPTCHA v3 (invisible, check for script src)
    if page.query_selector("script[src*='recaptcha/api.js']").await?.is_some() {
        return Ok(Some(CaptchaType::ReCaptchaV3));
    }
    // hCaptcha
    if page.query_selector(".h-captcha").await?.is_some() {
        return Ok(Some(CaptchaType::HCaptcha));
    }
    // Cloudflare Turnstile
    if page.query_selector(".cf-turnstile").await?.is_some() {
        return Ok(Some(CaptchaType::Turnstile));
    }
    // Check iframes
    if page.query_selector("iframe[src*='recaptcha']").await?.is_some() {
        return Ok(Some(CaptchaType::ReCaptchaV2));
    }
    if page.query_selector("iframe[src*='hcaptcha']").await?.is_some() {
        return Ok(Some(CaptchaType::HCaptcha));
    }
    Ok(None)
}
```

### TOTP Code Generation (BRAT-02)
```rust
// RFC 6238 TOTP -- implemented with existing hmac + sha2 deps
use hmac::{Hmac, Mac};
use sha2::Sha256;

pub fn generate_totp(secret: &[u8], time_step: u64, digits: u32) -> String {
    let counter = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() / time_step;
    let counter_bytes = counter.to_be_bytes();

    // HMAC-SHA256 (SHA1 is standard but SHA256 is more common in modern implementations)
    let mut mac = Hmac::<Sha256>::new_from_slice(secret).expect("HMAC accepts any key size");
    mac.update(&counter_bytes);
    let result = mac.finalize().into_bytes();

    // Dynamic truncation (RFC 4226 section 5.4)
    let offset = (result[result.len() - 1] & 0x0F) as usize;
    let code = ((result[offset] as u32 & 0x7F) << 24)
        | ((result[offset + 1] as u32) << 16)
        | ((result[offset + 2] as u32) << 8)
        | (result[offset + 3] as u32);
    let code = code % 10u32.pow(digits);
    format!("{:0>width$}", code, width = digits as usize)
}
```

### 2Captcha Solver Integration (BRCA-02)
```rust
// Source: https://2captcha.com/api-docs
pub struct CaptchaSolver {
    api_key: String,
    api_url: String,  // "https://api.2captcha.com"
}

impl CaptchaSolver {
    pub fn solve_recaptcha_v2(&self, site_key: &str, page_url: &str, timeout_secs: u64) -> Result<String, BrowserError> {
        // Step 1: Submit task
        let body = serde_json::json!({
            "clientKey": self.api_key,
            "task": {
                "type": "RecaptchaV2TaskProxyless",
                "websiteURL": page_url,
                "websiteKey": site_key,
            }
        });
        let resp: Value = ureq::post(&format!("{}/createTask", self.api_url))
            .send_json(&body)?
            .into_json()?;
        let task_id = resp["taskId"].as_u64().ok_or_else(|| BrowserError::CdpError {
            code: -1, message: "no taskId from solver".into()
        })?;

        // Step 2: Poll for result (5s intervals per API docs)
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(timeout_secs);
        loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            if std::time::Instant::now() > deadline {
                return Err(BrowserError::Timeout { operation: "captcha_solve", detail: "solver timeout".into() });
            }
            let poll_body = serde_json::json!({"clientKey": self.api_key, "taskId": task_id});
            let poll_resp: Value = ureq::post(&format!("{}/getTaskResult", self.api_url))
                .send_json(&poll_body)?
                .into_json()?;
            if poll_resp["status"].as_str() == Some("ready") {
                return Ok(poll_resp["solution"]["gRecaptchaResponse"].as_str()
                    .unwrap_or("").to_string());
            }
        }
    }
}
```

### Pixel Diff Comparison (BRVS-04)
```rust
// Simple per-pixel RGBA comparison
pub struct DiffResult {
    pub total_pixels: u64,
    pub different_pixels: u64,
    pub diff_percentage: f64,
    pub diff_image: Option<Vec<u8>>,  // PNG-encoded diff visualization
}

pub fn compare_screenshots(
    baseline: &[u8],   // PNG bytes
    current: &[u8],    // PNG bytes
    threshold: u8,     // Per-channel tolerance (0 = exact, 10 = lenient)
) -> Result<DiffResult, BrowserError> {
    let base_decoder = png::Decoder::new(std::io::Cursor::new(baseline));
    let mut base_reader = base_decoder.read_info().map_err(|e| BrowserError::CdpError {
        code: -1, message: format!("PNG decode error: {e}"),
    })?;
    let mut base_buf = vec![0u8; base_reader.output_buffer_size()];
    let base_info = base_reader.next_frame(&mut base_buf).map_err(|e| BrowserError::CdpError {
        code: -1, message: format!("PNG frame error: {e}"),
    })?;
    // ... similar for current ...
    // Per-pixel comparison with threshold
    let mut different = 0u64;
    let total = (base_info.width as u64) * (base_info.height as u64);
    for i in (0..base_buf.len()).step_by(4) {
        let dr = (base_buf[i] as i16 - current_buf[i] as i16).unsigned_abs() as u8;
        let dg = (base_buf[i+1] as i16 - current_buf[i+1] as i16).unsigned_abs() as u8;
        let db = (base_buf[i+2] as i16 - current_buf[i+2] as i16).unsigned_abs() as u8;
        if dr > threshold || dg > threshold || db > threshold {
            different += 1;
        }
    }
    Ok(DiffResult {
        total_pixels: total,
        different_pixels: different,
        diff_percentage: (different as f64 / total as f64) * 100.0,
        diff_image: None,  // Generate magenta-highlighted diff image if needed
    })
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Network.getAllCookies | Storage.getCookies | CDP stable spec | Use Storage.getCookies for browser-context-scoped cookie retrieval |
| Page.captureScreenshot viewport only | captureBeyondViewport param | Chrome 91+ | Full-page screenshots without scroll-stitch hacks |
| Manual a11y tree parsing | Accessibility.getFullAXTree | Chrome 89+ | Complete tree in one CDP call instead of recursive traversal |
| axe-core 4.x | axe-core 4.10+ | 2025 | WCAG 2.2 rules added, AAA coverage improved |
| sha1 for TOTP | sha256 or sha1 | RFC 6238 allows both | Most modern TOTP implementations use SHA-256, but some services still require SHA-1 |

**Deprecated/outdated:**
- `Network.getAllCookies`: Deprecated, use `Storage.getCookies` for context-scoped access
- `Page.captureScreenshot` without `captureBeyondViewport`: Still works but only captures viewport

## Open Questions

1. **axe-core JS bundling strategy**
   - What we know: axe-core minified is ~500KB JS. We need to inject it via `Runtime.evaluate`.
   - What's unclear: Should we `include_str!` it into the binary (adds ~500KB to binary size) or download it on first use?
   - Recommendation: `include_str!` from `vendor/axe-core/axe.min.js`. 500KB is acceptable for a compiler binary that's already 4.9MB, and it avoids network dependency. Download the minified file during development, commit it as a vendored asset.

2. **Trace viewer implementation complexity**
   - What we know: Playwright's trace viewer is a sophisticated React app. We need something simpler.
   - What's unclear: How complex should the viewer be? Timeline? Filmstrip? Network waterfall?
   - Recommendation: Start with a single static HTML file with embedded JS that reads the trace ZIP. Show: action list with timestamps, clickable screenshots, network request table. No React -- vanilla JS + CSS. Embed as `const TRACE_VIEWER_HTML: &str = include_str!(...)` and serve via a temporary local HTTP server (`tallow trace view trace.zip`).

3. **Pool size limits and memory**
   - What we know: Each Chrome instance uses ~100-300MB RAM. Pool of 10 = 1-3GB.
   - What's unclear: Should we enforce a hard memory limit or let the OS handle it?
   - Recommendation: Default max pool size of 4, configurable up to 32. Log a warning above 8. Don't enforce memory limits -- let the OS OOM killer handle extreme cases.

## Sources

### Primary (HIGH confidence)
- [CDP Network domain](https://chromedevtools.github.io/devtools-protocol/tot/Network/) -- Cookie get/set/clear commands, Cookie type structure
- [CDP Storage domain](https://chromedevtools.github.io/devtools-protocol/tot/Storage/) -- getCookies, setCookies, clearCookies (context-scoped)
- [CDP DOMStorage domain](https://chromedevtools.github.io/devtools-protocol/tot/DOMStorage/) -- getDOMStorageItems, setDOMStorageItem, StorageId type
- [CDP Page domain](https://chromedevtools.github.io/devtools-protocol/tot/Page/) -- captureScreenshot (format, clip, captureBeyondViewport), printToPDF
- [CDP Accessibility domain](https://chromedevtools.github.io/devtools-protocol/tot/Accessibility/) -- getFullAXTree, queryAXTree, AXNode structure
- [CDP Tracing domain](https://chromedevtools.github.io/devtools-protocol/tot/Tracing/) -- start/end/dataCollected (reference, NOT used for our trace format)
- [axe-core GitHub](https://github.com/dequelabs/axe-core) -- MIT license, WCAG 2.0/2.1/2.2 rule engine
- [2Captcha API docs](https://2captcha.com/api-docs) -- createTask/getTaskResult endpoints, RecaptchaV2TaskProxyless
- [RFC 6238](https://datatracker.ietf.org/doc/html/rfc6238) -- TOTP algorithm specification
- [Playwright Tracing API](https://playwright.dev/docs/api/class-tracing) -- Trace format reference (ZIP with actions/screenshots/network)

### Secondary (MEDIUM confidence)
- [image crate 0.25.9](https://crates.io/crates/image) -- PNG decode/encode, but `png` crate alone is lighter
- [png crate 0.17](https://crates.io/crates/png) -- Pure Rust PNG decoder/encoder, good performance
- [puppeteer-cluster](https://github.com/thomasdondorf/puppeteer-cluster) -- Pool architecture reference (max concurrency, recycling, crash retry)
- [Apify browser-pool](https://github.com/apify/browser-pool) -- Pool manager patterns (retirement after N tasks, health checks)
- [totp-rs 5.7.0](https://crates.io/crates/totp-rs) -- Evaluated but NOT recommended (pulls in heavy deps, TOTP is trivial to implement)
- [dify](https://github.com/jihchi/dify) -- Pixel diff reference implementation in Rust (anti-aliasing, blockout areas)

### Tertiary (LOW confidence)
- Cookie consent banner heuristics -- based on academic paper patterns (z-index detection, keyword matching), needs validation against real sites

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all core libraries are already in Cargo.toml, only `png` crate is new
- Architecture: HIGH -- all features map directly to documented CDP commands we know how to call
- Pitfalls: HIGH -- based on CDP documentation quirks and real Puppeteer/Playwright community issues
- Visual testing: MEDIUM -- pixel diff approach is straightforward but threshold tuning may need iteration
- Trace viewer: MEDIUM -- static HTML approach is clear but complexity of a useful viewer is hard to predict
- Cookie consent detection: LOW -- DOM heuristics may need tuning per real-world consent banner implementations

**Research date:** 2026-03-03
**Valid until:** 2026-04-03 (CDP protocol is stable, axe-core updates quarterly)
