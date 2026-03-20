# Phase 3: Browser Stealth & Network - Research

**Researched:** 2026-03-03
**Domain:** Browser anti-detection stealth, CDP network interception, environment spoofing
**Confidence:** HIGH

## Summary

Phase 3 transforms Tallow's browser automation from a functional CDP client into an undetectable stealth automation platform with full network traffic control. This spans three distinct sub-domains: (1) stealth evasions that hide automation signals from anti-bot systems, (2) CDP Fetch-domain-based network interception for request/response manipulation and HAR recording, and (3) environment spoofing via CDP Emulation domain for viewport, timezone, locale, geolocation, and touch emulation.

The existing codebase is well-positioned for stealth work. Critically, our CDP client does NOT call `Runtime.enable` -- the primary detection signal used by modern anti-bot systems (Cloudflare, DataDome, PerimeterX). We use `Runtime.evaluate` directly with session IDs, which is the approach recommended by rebrowser-patches and Patchright. The main stealth work involves: (a) injecting JS evasion scripts via `Page.addScriptToEvaluateOnNewDocument` before any page loads, (b) adding stealth-focused Chrome launch flags to `BrowserConfig`, (c) implementing the CDP `Fetch` domain for request/response interception, and (d) wrapping CDP `Emulation` domain commands for environment spoofing.

The `@stealth` annotation is a NEW compiler annotation (not yet in the codebase) that follows the same pattern as `@legal` -- parsed in the AST as an `Annotation`, validated in a new `stealth_pass.rs` compiler pass, and enforced on functions that use browser automation. It ensures stealth configuration is declared and consistent.

**Primary recommendation:** Implement stealth as a layered system: Chrome launch flags (process.rs) + JS evasion injection (new stealth.rs module) + Fetch domain interception (new network.rs module) + Emulation domain wrappers (new emulation.rs module) + compiler @stealth annotation (new stealth_pass.rs).

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| BRST-01 | navigator.webdriver hidden from page JS | `Page.addScriptToEvaluateOnNewDocument` with `Object.defineProperty(navigator, 'webdriver', {get: () => undefined})` + `--disable-blink-features=AutomationControlled` launch flag |
| BRST-02 | Canvas/WebGL fingerprint randomization per context | JS injection via `Page.addScriptToEvaluateOnNewDocument` -- override `toDataURL`, `toBlob`, `getImageData` with Proxy-based noise injection; WebGL vendor/renderer override |
| BRST-03 | TLS JA3/JA4 fingerprint mimicry | Since we launch real Chrome, TLS fingerprints are authentic Chrome. No action needed for matching -- Chrome produces genuine JA3/JA4. JA3 is broken by Chrome 108+ extension randomization; JA4 sorts alphabetically. Document as "inherited from real Chrome" |
| BRST-04 | Human-like timing injection | Not stealth injection per se -- this is mouse/keyboard timing in interaction.rs. Add configurable delays with Bezier curve mouse movement and gaussian keystroke timing |
| BRST-05 | User-Agent rotation with consistent fingerprint profiles | `Network.setUserAgentOverride` + `Emulation.setUserAgentOverride` with matching platform, vendor, and hardware properties per profile |
| BRST-06 | @stealth annotation on browser functions | New `stealth_pass.rs` compiler pass following `legal_pass.rs` pattern. Error codes E04xx |
| BRNI-01 | HTTP request interception | CDP `Fetch.enable` with `RequestPattern` + `Fetch.requestPaused` event + `Fetch.continueRequest`/`Fetch.failRequest`/`Fetch.fulfillRequest` |
| BRNI-02 | HTTP response interception | CDP `Fetch.enable` with `requestStage: "Response"` + `Fetch.getResponseBody` + `Fetch.fulfillRequest` with modified body |
| BRNI-03 | HAR recording | Collect from `Network.requestWillBeSent`, `Network.responseReceived`, `Network.loadingFinished` events into HAR 1.2 JSON format |
| BRNI-04 | WebSocket interception | CDP `Network.webSocketCreated`, `Network.webSocketFrameSent`, `Network.webSocketFrameReceived` events. Monitor only -- CDP cannot modify WS frames |
| BRNI-05 | Request filtering by URL/method/type | `Fetch.enable` patterns parameter: `urlPattern` (glob), `resourceType` (Document, Script, XHR, etc.) |
| BREN-01 | Viewport/device scale factor | CDP `Emulation.setDeviceMetricsOverride` with width, height, deviceScaleFactor, mobile |
| BREN-02 | Touch event emulation | CDP `Emulation.setTouchEmulationEnabled` with maxTouchPoints |
| BREN-03 | Timezone/locale override | CDP `Emulation.setTimezoneOverride` + `Emulation.setLocaleOverride` |
| BREN-04 | Geolocation spoofing | CDP `Emulation.setGeolocationOverride` with latitude, longitude, accuracy |
| BREN-05 | User-Agent with consistent platform | CDP `Network.setUserAgentOverride` with `userAgent`, `platform`, `userAgentMetadata` (Sec-CH-UA headers) |
</phase_requirements>

## Standard Stack

### Core (already in Cargo.toml -- no new dependencies needed)

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| tokio-tungstenite | 0.26 | CDP WebSocket transport | Already used for CDP client |
| serde_json | 1 | JSON serialization for CDP commands, HAR output | Already used everywhere |
| serde | 1 | Derive serialization for HAR structs | Already used |
| rand | 0.9 | Fingerprint noise generation, timing jitter | Already used |
| base64 | 0.22 | Response body encoding/decoding (HAR, Fetch domain) | Already used |
| chrono | NEW | HAR timestamps (ISO 8601 `startedDateTime`) | Standard for datetime formatting |

### Supporting (new additions)

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| chrono | 0.4 | ISO 8601 timestamps for HAR entries | HAR recording only |

**NOTE:** `chrono` is the only new dependency. Everything else leverages existing crates. The `uuid` crate is NOT needed -- we can use `rand` for generating context-unique fingerprint seeds.

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| chrono for HAR timestamps | Manual formatting | chrono is 1 dep but handles timezone, ISO 8601 correctly. Manual formatting is error-prone for edge cases |
| serde_json for HAR | Custom string builder | HAR has nested optional fields -- serde handles this cleanly |

**Installation:**
```bash
cargo add chrono@0.4
```

## Architecture Patterns

### Recommended Module Structure
```
src/browser/
  mod.rs            # Add: stealth, network, emulation modules
  cdp.rs            # Existing -- no changes needed
  page.rs           # Existing -- add stealth_context reference
  process.rs        # MODIFY: add stealth launch flags to BrowserConfig
  stealth.rs        # NEW: JS evasion injection, fingerprint profiles
  network.rs        # NEW: Fetch domain interception, HAR recording
  emulation.rs      # NEW: viewport, timezone, locale, geo, touch, UA
  error.rs          # MODIFY: add network interception error variants
  interaction.rs    # MODIFY: add human-like timing (Bezier curves)

src/
  stealth_pass.rs   # NEW: @stealth annotation compiler pass
  ast.rs            # No changes -- Annotation type already generic
  typeck.rs         # MODIFY: add stealth-browser method detection
  legal_pass.rs     # No changes
```

### Pattern 1: Stealth Evasion Injection via Page.addScriptToEvaluateOnNewDocument
**What:** Inject JavaScript evasion scripts BEFORE any page content loads, ensuring bot detection scripts see a "clean" browser environment.
**When to use:** Every time a new page or context is created.
**Why this works:** `Page.addScriptToEvaluateOnNewDocument` runs before any page JS, so detection scripts see the patched APIs from the start. Unlike `Runtime.evaluate`, this persists across navigations.
**Example (Rust implementing CDP call):**
```rust
// Source: CDP docs + puppeteer-extra-plugin-stealth pattern
async fn inject_stealth_scripts(page: &Page) -> Result<(), BrowserError> {
    // Script persists across navigations within this page/context
    page.client.send_command_with_session(
        "Page.addScriptToEvaluateOnNewDocument",
        Some(json!({
            "source": NAVIGATOR_WEBDRIVER_EVASION,
            "worldName": "tallow-stealth",  // isolated world
        })),
        &page.session_id,
    ).await?;
    Ok(())
}

const NAVIGATOR_WEBDRIVER_EVASION: &str = r#"
    Object.defineProperty(navigator, 'webdriver', {
        get: () => undefined,
        configurable: true,
    });
"#;
```

### Pattern 2: Fetch Domain Request Interception Pipeline
**What:** Enable CDP Fetch domain, listen for `Fetch.requestPaused` events, apply user-defined handlers, then continue/fail/fulfill.
**When to use:** Network interception (BRNI-01 through BRNI-05).
**Key insight:** The Fetch domain pauses requests until the client responds. This means our handler MUST respond to every paused request or the page hangs. Always have a default `continueRequest` fallback.
**Example:**
```rust
// Source: CDP Fetch domain docs
// Enable interception with URL pattern filter
page.client.send_command_with_session(
    "Fetch.enable",
    Some(json!({
        "patterns": [{
            "urlPattern": "*",
            "requestStage": "Request",  // or "Response" for response interception
        }],
        "handleAuthRequests": false,
    })),
    &page.session_id,
).await?;

// Handle Fetch.requestPaused events
// CRITICAL: must respond to EVERY paused request
match action {
    InterceptAction::Continue => {
        client.send_command_with_session(
            "Fetch.continueRequest",
            Some(json!({"requestId": request_id})),
            &session_id,
        ).await?;
    }
    InterceptAction::Block => {
        client.send_command_with_session(
            "Fetch.failRequest",
            Some(json!({
                "requestId": request_id,
                "errorReason": "BlockedByClient",
            })),
            &session_id,
        ).await?;
    }
    InterceptAction::Mock(response) => {
        client.send_command_with_session(
            "Fetch.fulfillRequest",
            Some(json!({
                "requestId": request_id,
                "responseCode": response.status,
                "responseHeaders": response.headers,
                "body": base64::encode(&response.body),
            })),
            &session_id,
        ).await?;
    }
}
```

### Pattern 3: Fingerprint Profile Consistency
**What:** A `StealthProfile` struct that bundles all spoofed values (UA, platform, viewport, languages, hardware concurrency, vendor, renderer) to ensure consistency across all evasion points.
**When to use:** Every browser context creation.
**Why critical:** Anti-bot systems cross-correlate User-Agent with navigator.platform, viewport size with device type, timezone with IP geolocation. Inconsistency = instant detection.
**Example:**
```rust
pub struct StealthProfile {
    pub user_agent: String,
    pub platform: String,           // "Win32", "MacIntel", "Linux x86_64"
    pub vendor: String,             // "Google Inc."
    pub languages: Vec<String>,     // ["en-US", "en"]
    pub hardware_concurrency: u32,  // 4, 8, 16
    pub device_memory: f64,         // 4.0, 8.0
    pub max_touch_points: u32,      // 0 for desktop, 5 for mobile
    pub viewport: (u32, u32),       // (1920, 1080)
    pub device_scale_factor: f64,   // 1.0, 2.0
    pub webgl_vendor: String,       // "Google Inc. (NVIDIA)"
    pub webgl_renderer: String,     // "ANGLE (NVIDIA, ...)"
    pub timezone: String,           // "America/New_York"
    pub locale: String,             // "en-US"
    pub canvas_noise_seed: u64,     // Per-context seed for deterministic noise
}

impl StealthProfile {
    pub fn chrome_windows() -> Self { /* preset */ }
    pub fn chrome_macos() -> Self { /* preset */ }
    pub fn chrome_linux() -> Self { /* preset */ }
    pub fn mobile_android() -> Self { /* preset */ }
    pub fn mobile_ios() -> Self { /* preset */ }
}
```

### Pattern 4: HAR Recording via Network Domain Events
**What:** Subscribe to `Network.requestWillBeSent`, `Network.responseReceived`, `Network.loadingFinished`, `Network.loadingFailed` events, correlate by `requestId`, build HAR 1.2 JSON.
**When to use:** BRNI-03 HAR recording.
**Key insight:** Use the Network domain (not Fetch) for passive recording -- Fetch domain pauses requests which impacts performance. Network domain events are passive observers.
**Example:**
```rust
// Enable Network domain for passive monitoring
page.client.send_command_with_session(
    "Network.enable",
    Some(json!({})),
    &page.session_id,
).await?;

// Collect events, correlate by requestId, build HAR entries
// Network.requestWillBeSent -> create HarEntry with request data
// Network.responseReceived -> fill in response data
// Network.loadingFinished -> mark entry complete, capture timing
```

### Pattern 5: @stealth Annotation Pass (Compiler)
**What:** New compiler pass `stealth_pass.rs` that validates `@stealth` annotations on browser functions, similar to how `legal_pass.rs` validates `@legal`.
**When to use:** BRST-06.
**Key insight:** The AST `Annotation` type is already generic -- it stores `name: String` and `args: Vec<AnnotationArg>`. The parser already handles arbitrary `@name(...)` annotations. We just need a new validation pass.
**Example annotation syntax:**
```nx
@stealth(
    profile: .chrome_windows,     // or .chrome_macos, .mobile_android
    evasions: .all,               // .all | .minimal | .custom([...])
    fingerprint: .randomize,      // .randomize | .fixed(seed)
    human_timing: true,           // inject realistic delays
)
@legal(basis: .public_data, purpose: "price monitoring")
fn scrape_prices(urls: []URL) -> Result<[]Price> {
    // ...
}
```

### Anti-Patterns to Avoid

- **Calling Runtime.enable:** Our codebase correctly avoids this. NEVER add Runtime.enable -- it's the #1 detection signal for Cloudflare, DataDome, and PerimeterX. Use Runtime.evaluate directly with session IDs instead.
- **Injecting scripts via Runtime.evaluate after page load:** Detection scripts run immediately on page load. Always use `Page.addScriptToEvaluateOnNewDocument` which runs BEFORE any page content.
- **Inconsistent fingerprint profiles:** Setting a mobile User-Agent but desktop viewport, or US timezone with German locale. Always use `StealthProfile` bundles.
- **Not responding to Fetch.requestPaused:** Every paused request MUST get a continue/fail/fulfill response or the page hangs indefinitely. Always have a default continue handler.
- **Using Network.setRequestInterception:** This is DEPRECATED. Use `Fetch.enable` + `Fetch.requestPaused` instead.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| JS evasion scripts | Custom browser patches | Proven evasion scripts from puppeteer-stealth (translated to static JS strings in Rust) | Battle-tested against real detection systems, continuously updated patterns |
| HAR format serialization | String concatenation | serde-derived HAR structs with `#[serde(skip_serializing_if = "Option::is_none")]` | HAR 1.2 has 20+ optional fields across nested objects -- manual serialization is error-prone |
| Bezier curve mouse movement | Linear interpolation | Cubic Bezier with randomized control points | Linear movement is trivially detected; Bezier curves match human hand movement |
| TLS fingerprint matching | Custom TLS stack | Chrome's built-in TLS (we launch real Chrome) | Chrome produces authentic JA3/JA4 fingerprints automatically. Trying to fake TLS from outside Chrome is practically impossible |
| Canvas noise injection | Per-pixel random noise | Deterministic noise from context seed | Random noise changes on every call for same input -- detection systems check for consistency. Seeded noise is deterministic per context |
| User-Agent parsing/generation | Regex-based UA strings | Predefined profile structs with all correlated properties | UA strings have complex version numbering and must correlate with Sec-CH-UA headers |

**Key insight:** Stealth is an adversarial domain -- detection systems are updated weekly. Use proven evasion patterns from the puppeteer-extra-plugin-stealth ecosystem (11 evasion modules, battle-tested since 2019) rather than inventing new approaches. Translate these JS patterns into static strings embedded in Rust, injected via `Page.addScriptToEvaluateOnNewDocument`.

## Common Pitfalls

### Pitfall 1: Runtime.enable Leak
**What goes wrong:** Calling `Runtime.enable` creates a detectable CDP signal. Anti-bot JS can detect this via `console.debug` side-effect timing or `Runtime.consoleAPICalled` event presence.
**Why it happens:** Many CDP automation tutorials recommend `Runtime.enable` for JS execution context discovery.
**How to avoid:** We already avoid this -- our code uses `Runtime.evaluate` directly. NEVER add `Runtime.enable` to the codebase. If ExecutionContext discovery is ever needed, use `Page.createIsolatedWorld` instead.
**Warning signs:** Any `Runtime.enable` string in the browser module.

### Pitfall 2: Fetch.requestPaused Deadlock
**What goes wrong:** Enabling `Fetch.enable` pauses ALL matching requests. If the event handler crashes, hangs, or misses an event, the browser page freezes -- no network activity possible.
**Why it happens:** CDP's Fetch domain is designed as a synchronous interception point. Every paused request blocks until resolved.
**How to avoid:** 1) Always wrap interception in a tokio task with timeout. 2) Always have a default `Fetch.continueRequest` fallback. 3) On handler error, continue the request rather than failing it. 4) Track outstanding request IDs and continue any unresolved on cleanup.
**Warning signs:** Page loads hang indefinitely after enabling interception.

### Pitfall 3: Stealth Script Ordering
**What goes wrong:** Evasion scripts injected AFTER the page starts loading are too late -- detection scripts have already fingerprinted the raw browser state.
**Why it happens:** `Runtime.evaluate` runs after page load. `Page.addScriptToEvaluateOnNewDocument` runs before.
**How to avoid:** Call `Page.addScriptToEvaluateOnNewDocument` IMMEDIATELY after page/context creation, BEFORE any navigation. Ideally in the `create_page` or `create_page_in_context` methods.
**Warning signs:** Detection sites occasionally catching the browser (race condition on fast pages).

### Pitfall 4: Canvas Fingerprint Consistency Failure
**What goes wrong:** Canvas noise that changes on every `toDataURL` call for the same input. Detection systems call `toDataURL` multiple times and compare results -- inconsistency = detected.
**Why it happens:** Using `Math.random()` for noise instead of a seeded PRNG.
**How to avoid:** Use a deterministic noise function seeded per browser context. Same input + same seed = same output. Different contexts get different seeds.
**Warning signs:** `toDataURL` returning different values for identical canvas operations within the same page load.

### Pitfall 5: User-Agent / Platform Mismatch Detection
**What goes wrong:** Setting User-Agent to "Chrome/Windows" but navigator.platform returns "Linux" or viewport is mobile-sized.
**Why it happens:** Spoofing UA string without updating all correlated navigator properties.
**How to avoid:** Always use the `StealthProfile` pattern -- a single struct that bundles ALL correlated properties. Apply the entire profile atomically: UA + platform + vendor + languages + viewport + touch + hardware concurrency.
**Warning signs:** Anti-bot systems flagging "platform mismatch" or "fingerprint inconsistency".

### Pitfall 6: WebSocket "Interception" Expectations
**What goes wrong:** Expecting CDP to allow modifying WebSocket frames in-flight, like HTTP request interception.
**Why it happens:** The requirement says "interception (monitor, capture, modify)" but CDP's WebSocket support is monitor-only.
**How to avoid:** CDP provides `Network.webSocketCreated`, `Network.webSocketFrameSent`, `Network.webSocketFrameReceived` events for MONITORING. For modification, you'd need to inject a JS WebSocket proxy via `Page.addScriptToEvaluateOnNewDocument`. Implement monitoring first; JS-based modification is a separate layer.
**Warning signs:** Looking for non-existent `Fetch.webSocketPaused` events.

### Pitfall 7: HAR Body Capture Memory Explosion
**What goes wrong:** Recording ALL response bodies (images, videos, large downloads) into memory.
**Why it happens:** Naive HAR recording captures everything.
**How to avoid:** 1) Default to capturing headers only, opt-in for body capture. 2) Set a body size limit (e.g., 1MB default). 3) For large responses, record size + hash instead of full body. 4) Stream HAR entries to disk incrementally.
**Warning signs:** Memory usage growing linearly with page loads when HAR recording is enabled.

## Code Examples

### 1. Stealth Launch Flags for BrowserConfig
```rust
// Source: puppeteer-extra-plugin-stealth + Patchright analysis
// Add these to process.rs BrowserConfig launch
const STEALTH_FLAGS: &[&str] = &[
    "--disable-blink-features=AutomationControlled",
    "--disable-features=IsolateOrigins,site-per-process",
    "--disable-site-isolation-trials",
    // Exclude automation-related switches from navigator
    "--disable-infobars",
    // Avoid leaking automation via Chrome switches
    "--excludeSwitches=enable-automation",
];

// In BrowserProcess::launch, when config.stealth is true:
if config.stealth {
    for flag in STEALTH_FLAGS {
        cmd.arg(flag);
    }
}
```

### 2. Complete navigator.webdriver Evasion Script
```rust
// Source: puppeteer-extra-plugin-stealth/evasions/navigator.webdriver
const WEBDRIVER_EVASION: &str = r#"
    // Delete webdriver property
    Object.defineProperty(navigator, 'webdriver', {
        get: () => undefined,
        configurable: true,
    });
    // Remove automation-related Chrome properties
    if (window.chrome) {
        window.chrome.csi = function() { return {}; };
        window.chrome.loadTimes = function() { return {}; };
    }
    // Fix permissions query for notifications
    const originalQuery = window.navigator.permissions.query;
    window.navigator.permissions.query = (parameters) => (
        parameters.name === 'notifications'
            ? Promise.resolve({ state: Notification.permission })
            : originalQuery(parameters)
    );
"#;
```

### 3. Canvas Fingerprint Noise Injection
```rust
// Source: puppeteer-extra-plugin-stealth + canvas fingerprint research
fn canvas_evasion_script(seed: u64) -> String {
    format!(r#"
        (function() {{
            // Deterministic PRNG from seed
            let s = {seed}n;
            function prng() {{
                s = (s * 6364136223846793005n + 1442695040888963407n) & 0xFFFFFFFFFFFFFFFFn;
                return Number((s >> 33n) & 0xFFn) / 255.0;
            }}

            // Proxy toDataURL to add subtle noise
            const origToDataURL = HTMLCanvasElement.prototype.toDataURL;
            HTMLCanvasElement.prototype.toDataURL = function(type, quality) {{
                const ctx = this.getContext('2d');
                if (ctx) {{
                    const imageData = ctx.getImageData(0, 0, this.width, this.height);
                    const data = imageData.data;
                    // Add subtle noise to a subset of pixels
                    for (let i = 0; i < data.length; i += 40) {{
                        data[i] = Math.max(0, Math.min(255, data[i] + (prng() * 2 - 1)));
                    }}
                    ctx.putImageData(imageData, 0, 0);
                }}
                return origToDataURL.call(this, type, quality);
            }};
        }})();
    "#)
}
```

### 4. Fetch Domain Interception Handler (Rust)
```rust
// Source: CDP Fetch domain spec
pub struct NetworkInterceptor {
    client: CdpClient,
    session_id: String,
    handlers: Vec<InterceptRule>,
}

pub struct InterceptRule {
    pub url_pattern: Option<String>,       // glob pattern
    pub resource_type: Option<String>,     // "Document", "Script", "XHR", etc.
    pub method: Option<String>,            // "GET", "POST", etc.
    pub action: InterceptAction,
}

pub enum InterceptAction {
    Continue,
    ContinueModified { headers: Option<Vec<(String, String)>>, url: Option<String> },
    Block,
    Mock(MockResponse),
}

pub struct MockResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl NetworkInterceptor {
    pub async fn enable(&self) -> Result<(), BrowserError> {
        let patterns: Vec<Value> = self.handlers.iter().map(|rule| {
            let mut pattern = json!({});
            if let Some(ref url) = rule.url_pattern {
                pattern["urlPattern"] = json!(url);
            }
            if let Some(ref rt) = rule.resource_type {
                pattern["resourceType"] = json!(rt);
            }
            pattern
        }).collect();

        self.client.send_command_with_session(
            "Fetch.enable",
            Some(json!({"patterns": patterns})),
            &self.session_id,
        ).await?;
        Ok(())
    }
}
```

### 5. HAR 1.2 Entry Structure (Rust)
```rust
// Source: HAR 1.2 specification (softwareishard.com)
use serde::Serialize;

#[derive(Serialize)]
pub struct HarLog {
    pub log: HarLogInner,
}

#[derive(Serialize)]
pub struct HarLogInner {
    pub version: String,       // "1.2"
    pub creator: HarCreator,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<HarPage>,
    pub entries: Vec<HarEntry>,
}

#[derive(Serialize)]
pub struct HarCreator {
    pub name: String,          // "Tallow"
    pub version: String,       // "0.1.0"
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarEntry {
    pub started_date_time: String,  // ISO 8601
    pub time: f64,                  // Total elapsed time in ms
    pub request: HarRequest,
    pub response: HarResponse,
    pub timings: HarTimings,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_ip_address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connection: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarRequest {
    pub method: String,
    pub url: String,
    pub http_version: String,
    pub headers: Vec<HarNameValue>,
    pub query_string: Vec<HarNameValue>,
    pub body_size: i64,
    pub headers_size: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarResponse {
    pub status: u16,
    pub status_text: String,
    pub http_version: String,
    pub headers: Vec<HarNameValue>,
    pub content: HarContent,
    pub redirect_url: String,
    pub body_size: i64,
    pub headers_size: i64,
}

#[derive(Serialize)]
pub struct HarContent {
    pub size: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compression: Option<i64>,
    #[serde(rename = "mimeType")]
    pub mime_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
}

#[derive(Serialize)]
pub struct HarTimings {
    pub blocked: f64,
    pub dns: f64,
    pub connect: f64,
    pub send: f64,
    pub wait: f64,
    pub receive: f64,
    pub ssl: f64,
}

#[derive(Serialize)]
pub struct HarNameValue {
    pub name: String,
    pub value: String,
}
```

### 6. Emulation Domain Wrapper (Rust)
```rust
// Source: CDP Emulation domain spec
impl Page {
    pub async fn set_viewport(&self, width: u32, height: u32, scale: f64, mobile: bool)
        -> Result<(), BrowserError>
    {
        self.client.send_command_with_session(
            "Emulation.setDeviceMetricsOverride",
            Some(json!({
                "width": width,
                "height": height,
                "deviceScaleFactor": scale,
                "mobile": mobile,
            })),
            &self.session_id,
        ).await?;
        Ok(())
    }

    pub async fn set_timezone(&self, timezone_id: &str) -> Result<(), BrowserError> {
        self.client.send_command_with_session(
            "Emulation.setTimezoneOverride",
            Some(json!({"timezoneId": timezone_id})),
            &self.session_id,
        ).await?;
        Ok(())
    }

    pub async fn set_geolocation(&self, lat: f64, lon: f64, accuracy: f64)
        -> Result<(), BrowserError>
    {
        self.client.send_command_with_session(
            "Emulation.setGeolocationOverride",
            Some(json!({
                "latitude": lat,
                "longitude": lon,
                "accuracy": accuracy,
            })),
            &self.session_id,
        ).await?;
        Ok(())
    }

    pub async fn set_locale(&self, locale: &str) -> Result<(), BrowserError> {
        self.client.send_command_with_session(
            "Emulation.setLocaleOverride",
            Some(json!({"locale": locale})),
            &self.session_id,
        ).await?;
        Ok(())
    }

    pub async fn set_touch_emulation(&self, enabled: bool, max_touch_points: u32)
        -> Result<(), BrowserError>
    {
        self.client.send_command_with_session(
            "Emulation.setTouchEmulationEnabled",
            Some(json!({
                "enabled": enabled,
                "maxTouchPoints": max_touch_points,
            })),
            &self.session_id,
        ).await?;
        Ok(())
    }

    pub async fn set_user_agent(&self, ua: &str, platform: &str, languages: &str)
        -> Result<(), BrowserError>
    {
        self.client.send_command_with_session(
            "Network.setUserAgentOverride",
            Some(json!({
                "userAgent": ua,
                "platform": platform,
                "acceptLanguage": languages,
            })),
            &self.session_id,
        ).await?;
        Ok(())
    }
}
```

### 7. @stealth Compiler Pass Structure
```rust
// Source: follows legal_pass.rs pattern exactly
// New file: src/stealth_pass.rs
// Error codes: E0400-E0408

struct StealthInfo {
    profile: Option<String>,        // .chrome_windows, .chrome_macos, etc.
    evasions: Option<String>,       // .all, .minimal, .custom
    fingerprint: Option<String>,    // .randomize, .fixed
    human_timing: Option<bool>,
    span: Span,
}

// Validation rules:
// E0400: Browser function missing @stealth (if using browser context methods)
// E0401: Unknown stealth profile
// E0402: Invalid evasions value
// E0403: @stealth without @legal (stealth requires legal basis)
// E0404: Inconsistent profile (mobile profile + desktop viewport)
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `navigator.webdriver = false` | `Object.defineProperty` with getter | 2023 | Old assignment was detectable via `Object.getOwnPropertyDescriptor` |
| JA3 TLS fingerprint | JA4+ (sorted extensions) | Chrome 108 (2022) | JA3 broken by Chrome extension randomization; JA4 is order-independent |
| Network.setRequestInterception | Fetch.enable + Fetch.requestPaused | CDP ~2020 | Old API deprecated; Fetch domain is the current standard |
| Runtime.enable for JS execution | Direct Runtime.evaluate | 2024-2025 | Runtime.enable is now the #1 CDP detection signal |
| Simple UA spoofing | Sec-CH-UA Client Hints matching | Chrome 100+ (2022) | Modern Chrome sends structured Client Hints headers that must match UA |
| `Page.addScriptToEvaluateOnNewDocument` alone | + isolated worlds (`worldName`) | CDP 2023 | Isolated worlds prevent detection scripts from seeing injected code |

**Deprecated/outdated:**
- `Network.setRequestInterception` / `Network.continueInterceptedRequest`: Deprecated in CDP. Use `Fetch.enable` / `Fetch.requestPaused` / `Fetch.continueRequest`.
- `navigator.webdriver = false` direct assignment: Detectable. Use `Object.defineProperty` with getter returning `undefined`.
- JA3 as sole TLS fingerprint: Broken by Chrome 108+ extension order randomization. JA4 is now the standard.

## Open Questions

1. **WebSocket frame modification via CDP**
   - What we know: CDP provides WebSocket monitoring events (`webSocketFrameSent`, `webSocketFrameReceived`) but NO modification/interception API
   - What's unclear: Whether a JS-level WebSocket proxy (overriding `WebSocket` constructor) is robust enough for production use
   - Recommendation: Implement monitoring first (BRNI-04 MVP). Add JS-based modification as an experimental extension. Document the limitation clearly.

2. **@stealth annotation enforcement granularity**
   - What we know: @legal is required on ALL network-touching functions. @stealth could follow the same pattern.
   - What's unclear: Should @stealth be required on ALL browser functions, or only those that navigate/interact with external pages? Internal page manipulation (scroll, click) doesn't need stealth.
   - Recommendation: Require @stealth on functions that call browser `goto`/`navigate`/`new_context`. Don't require it for pure element interaction within an already-stealthed context.

3. **Human-like timing implementation depth**
   - What we know: BRST-04 requires "mouse movement curves, keystroke delays"
   - What's unclear: How sophisticated the timing model needs to be (simple random delays vs. full Bezier curves with acceleration)
   - Recommendation: Implement Bezier curve mouse movement (3 control points, randomized) and gaussian keystroke timing (mean 50ms, stddev 15ms) as the MVP. This matches what Playwright and puppeteer-extra use.

4. **Stealth test suite target (BRST-06 related)**
   - What we know: Need to pass "common bot detection checks"
   - What's unclear: Which specific detection sites to target (creepjs.com, bot.sannysoft.com, browserleaks.com/canvas, etc.)
   - Recommendation: Use `bot.sannysoft.com` as the primary test target (most commonly referenced in stealth testing). Add `browserleaks.com/canvas` for canvas-specific validation. These are freely accessible and well-documented.

## Sources

### Primary (HIGH confidence)
- [CDP Fetch Domain Spec](https://chromedevtools.github.io/devtools-protocol/tot/Fetch/) - All Fetch methods, events, types verified
- [CDP Network Domain Spec](https://chromedevtools.github.io/devtools-protocol/tot/Network/) - WebSocket events, setUserAgentOverride verified
- [CDP Emulation Domain Spec](https://chromedevtools.github.io/devtools-protocol/tot/Emulation/) - All emulation methods and parameters verified
- Existing Tallow codebase (`src/browser/`, `src/legal_pass.rs`, `src/ast.rs`) - Architecture patterns, annotation system verified

### Secondary (MEDIUM confidence)
- [puppeteer-extra-plugin-stealth](https://github.com/berstend/puppeteer-extra/tree/master/packages/puppeteer-extra-plugin-stealth) - 11 evasion modules, battle-tested patterns
- [rebrowser.net Runtime.enable analysis](https://rebrowser.net/blog/how-to-fix-runtime-enable-cdp-detection-of-puppeteer-playwright-and-other-automation-libraries) - Runtime.enable detection mechanism and fixes
- [DataDome CDP Signal research](https://datadome.co/threat-research/how-new-headless-chrome-the-cdp-signal-are-impacting-bot-detection/) - CDP detection landscape 2025
- [Castle.io anti-detect evolution](https://blog.castle.io/from-puppeteer-stealth-to-nodriver-how-anti-detect-frameworks-evolved-to-evade-bot-detection/) - Current state of anti-detect frameworks
- [Playwright Emulation docs](https://playwright.dev/docs/emulation) - Environment spoofing patterns
- [Cloudflare JA3/JA4 docs](https://developers.cloudflare.com/bots/additional-configurations/ja3-ja4-fingerprint/) - JA4 fingerprinting details
- [browserless.io TLS fingerprinting](https://www.browserless.io/blog/tls-fingerprinting-explanation-detection-and-bypassing-it-in-playwright-and-puppeteer) - TLS fingerprint bypass analysis

### Tertiary (LOW confidence)
- HAR 1.2 specification (softwareishard.com) - SSL cert expired, spec content verified via multiple secondary sources
- Canvas fingerprint noise injection patterns - Aggregated from multiple blog sources, needs testing against real detection

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - CDP protocol docs are authoritative and stable; existing codebase patterns verified via source
- Architecture: HIGH - Module structure follows existing patterns; CDP commands verified against official spec
- Stealth evasions: MEDIUM - Evasion techniques are well-documented but adversarial field evolves; patterns from 2024-2025 puppeteer-stealth are current
- Network interception: HIGH - CDP Fetch domain is stable and well-documented
- @stealth annotation: HIGH - Follows exact same pattern as @legal in our codebase
- Pitfalls: HIGH - Multiple sources agree on key issues (Runtime.enable, Fetch deadlock, fingerprint consistency)

**Research date:** 2026-03-03
**Valid until:** 2026-04-03 (stealth evasions evolve -- revalidate monthly against detection sites)
