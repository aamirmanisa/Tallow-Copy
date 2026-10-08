# Tallow Browser Backend Architecture Audit — Camoufox/Firefox Stealth Backend Assessment

**Scope:** `src/browser/process.rs`, `src/browser/cdp.rs`, `src/browser/mod.rs`, `src/browser/download.rs`, plus launch call-sites and the TOML config bridge.
**Date:** 2026-08-13
**Status:** READ-ONLY audit. No files modified, no build, no git touched.

---

## 1. How the browser engine is hard-coded to Chromium

Tallow's browser engine is **Chromium-only at every layer** — path discovery, launch args, debug-URL discovery, and the wire protocol (CDP). There is no `backend`/`engine` field anywhere; "browser" is assumed to mean Chrome/Chromium.

### 1.1 Executable path (`process.rs`, `download.rs`)

- `BrowserConfig.chrome_path: PathBuf` — the field is literally named `chrome_path`, documented "Path to the Chromium/Chrome executable." (`src/browser/process.rs:24-25`).
- `find_chrome_path()` returns a hard-coded Chrome/Chromium candidate list per OS: `google-chrome`, `google-chrome-stable`, `chromium`, `chromium-browser` on Linux; `chrome.exe` paths on Windows; `.app` paths on macOS. (`process.rs:544-605`). Fallback string is `"google-chrome"` (`process.rs:599`).
- Managed-download path is **Chrome for Testing only**: `CFT_LAST_KNOWN_GOOD_URL` (`download.rs:17`), `BrowserPlatform` enum (`download.rs:24`), `chrome_executable()` / `chrome_full_executable()` returning `chrome-headless-shell`/`chrome` names (`download.rs:93-132`), `find_installed_chrome()` (`download.rs:622`) and `ensure_browser_available()` (`download.rs:736`). `install_browser()` (`download.rs:675`) can only fetch CfT Chromium.

### 1.2 Launch arguments (`process.rs`)

`BrowserProcess::launch()` (`process.rs:141`) builds the `Command` with Chromium-only flags, unconditionally:

- Debug transport: `--remote-debugging-pipe` or `--remote-debugging-port={port}` (`process.rs:157-161`).
- Headless: `--headless=new`, `--disable-gpu`, `--window-size=1920,1080` (`process.rs:164-167`).
- Non-headless: `--ozone-platform=wayland`, `--no-sandbox` (`process.rs:170-171`).
- Stealth: `--disable-blink-features=AutomationControlled`, `--disable-infobars`, plus ~24 more Blink/Chrome-specific flags including `--use-gl=swiftshader`, `--use-angle=swiftshader`, `--enable-features=NetworkService,NetworkServiceInProcess` (`process.rs:198-226`). `--disable-blink-features` and `--use-angle` are Blink/Chromium concepts with no Firefox equivalent.
- Proxy: `--proxy-server={proxy}` and `--proxy-bypass-list=localhost;127.0.0.1` (`process.rs:229-233`). Firefox takes a different flag (`--pref` / profile `network.proxy.*`), so this wiring is Chromium-specific.
- Profile dir: `--user-data-dir={temp_dir}` with prefix `tallow-chrome-` (`process.rs:236-241`). Firefox uses `--profile` / `-profile`.

`BrowserConfig::performance_flags()` (`process.rs:66`) and `max_performance_flags()` (`process.rs:98`) return 22–25 Chrome flags (`--disable-features=...site-per-process`, `--renderer-process-limit=5`, `--js-flags=--max-old-space-size=512`, etc.).

### 1.3 Debug-URL discovery (`process.rs`)

Both discovery paths are Chrome-specific:

- `parse_ws_url_from_stderr()` greps stderr/stdout for the literal `DevTools listening on ws://…` line (`process.rs:380-453`). Firefox/geckodriver print a different format (BiDi over `webSocketDebuggerUrl`, or Marionette on a fixed port).
- `discover_ws_url_via_http()` polls `http://127.0.0.1:{port}/json/version` and reads `webSocketDebuggerUrl` (`process.rs:324-378`). This is Chrome's `/json/version` HTTP endpoint; Firefox's remote-debugging HTTP surface is different and its automation protocol is WebDriver BiDi, not raw CDP.

### 1.4 Wire protocol (`cdp.rs`)

`CdpClient` is a **pure Chrome DevTools Protocol client over WebSocket** (`tokio_tungstenite`) — module doc: "communicates with Chromium via the CDP protocol" (`cdp.rs:1-3`). `CdpClient::connect()` (`cdp.rs:180`) hard-wires `CdpWriter::WebSocket` (`cdp.rs:201`) and the entire command/event model (`CdpCommand`, `CdpResponse`, `CdpEvent`, `send_command`, session-multiplexing via `Target.attachToTarget`/`flatten:true` at `cdp.rs:594-601`) assumes Chrome's CDP domain set. `create_browser_context_with_proxy()` uses the Chrome-specific `Target.createBrowserContext` with `proxyServer` param (`cdp.rs:848-867`).

The `CdpWriter` enum already has a Pipe variant (`cdp.rs:98-104`) and `connect_pipe()` exists but is a **STUB** — returns `Err` on every platform with "not implemented … TODO" (`cdp.rs:757-828`). `BrowserConfig.use_pipe` is documented as "not yet fully implemented" (`process.rs:54-57`).

### 1.5 Config bridge & call-sites

- `BrowserToml` (browser.toml) has `chrome_path`, `headless`, `port`, `stealth`, `proxy`, `use_pipe`, `performance`, `extra_args`, `user_data_dir` — no engine selector (`src/browser/config/browser_conf.rs:24-45`). `to_browser_config()` (`browser_conf.rs:66`) maps TOML → `BrowserConfig`.
- `BrowserFullConfig::to_launch_config()` (`config/mod.rs:141`) overlays performance flags, viewport, stealth UA, and pool proxy onto `BrowserConfig`.
- Direct `BrowserConfig { … }` construction + `BrowserProcess::launch` + `CdpClient::connect` is repeated at **at least 12 call-sites**: `runtime/browser.rs:42-50`, `stdlib/frame.rs:58-63`, `stdlib/warmup.rs:98-107`, `stdlib/turnstile.rs:146-153`, `stdlib/csrf.rs:59-65`, `stdlib/deals.rs:768`, `browser/pool.rs:859-862`, `browser/dual_mode.rs:145-148`, `main.rs:5733-5741`, `interp.rs:9758-9769`, `stdlib/browser.rs:155`. All use `..Default::default()`, so adding a new field is source-compatible.

---

## 2. The exact abstraction seam for a second engine

The engine is **not** behind a trait today. There are two candidate seams, and the right answer is to introduce a backend enum at `BrowserConfig` and branch at launch/discovery, then abstract the *client* separately.

### 2.1 The natural seam: `BrowserConfig` → `BrowserProcess::launch`

`BrowserConfig` (`process.rs:23-59`) is already the single config object every call-site fills and passes to `BrowserProcess::launch`. It is the correct place to add a `backend: BrowserBackend` field. `BrowserProcess::launch` (`process.rs:141`) is the single choke point that turns config into a `Command` + discovered `ws_url`. Everything upstream (TOML, pool, stdlib, interpreter, runtime FFI) funnels through these two symbols, so:

1. Add `backend` to `BrowserConfig` (with `#[default] Chromium`).
2. Refactor `launch()` into: (a) `build_command(config)` → per-backend args; (b) `discover_debug_url(child, config)` → per-backend strategy (Chrome stderr/`/json/version` vs. geckodriver/Marionette port or Camoufox's BiDi endpoint). The current arg block (`process.rs:154-246`) and URL discovery (`process.rs:280-289`, `324-453`) are the two functions to split.
3. `BrowserProcess.ws_url` (`process.rs:129`) currently assumes a CDP WebSocket. For Camoufox/geckodriver the "url" is the BiDi/WebDriver endpoint; keep the field but generalize its meaning (or add an `endpoint` enum).

### 2.2 The client seam: `CdpClient` vs. a `BrowserTransport` trait

`CdpClient` (`cdp.rs:139`) is a concrete CDP-over-WebSocket client. Firefox/Camoufox speak **WebDriver BiDi** (or Marionette), not raw CDP. The clean seam is a `BrowserTransport` trait exposing `send_command(&self, method, params) -> Result<Value>` and `subscribe()` / event stream, implemented by:

- `CdpClient` (existing, WebSocket CDP) — Chromium.
- A new `BiDiClient` (WebSocket BiDi) — stock Firefox via geckodriver, and Camoufox.

Then `BrowserHandle` (`runtime/browser.rs:25-28`) and every call-site hold `Box<dyn BrowserTransport>` instead of the concrete `CdpClient`. The 12 call-sites listed in §1.5 are the consumers that must switch to the trait object (or a new `Browser::launch(config) -> (process, transport)` convenience function to hide the branch).

Note: Camoufox ships a **CDP-compatible endpoint** (it exposes a subset of CDP in addition to BiDi), which would let Tallow reuse `CdpClient` nearly unchanged for a first cut — at the cost of losing the CDP domains Camoufox doesn't implement. Recommend BiDi as the long-term target for spec-compliance.

### 2.3 Config plumbing

- Add `engine = "chromium" | "camoufox" | "firefox"` (or `backend`) to `BrowserToml` (`browser_conf.rs:24-45`), default `"chromium"`.
- Thread it through `to_browser_config()` (`browser_conf.rs:66`) and `to_launch_config()` (`config/mod.rs:141`).
- Add a parallel managed-download path in `download.rs`: `BrowserPlatform`/`CfTDownload` are Chromium-specific (`download.rs:24-156`); a Camoufox backend needs its own downloader (Camoufox publishes per-OS builds; Firefox uses Mozilla's archive/geckodriver releases). Generalize `install_browser()`/`ensure_browser_available()` (`download.rs:675`, `736`) to take a backend discriminator.

---

## 3. What Camoufox provides at the C++ level that Chromium JS-spoofing cannot match

Tallow's current stealth is **entirely JavaScript-level injection**, not native. `Page::apply_stealth_evasions()` (`page.rs:2545`) injects `Object.defineProperty` overrides for `navigator.webdriver`, `navigator.plugins`, `navigator.languages`, `navigator.hardwareConcurrency` (→8), `navigator.deviceMemory` (→8), `WebGLRenderingContext.getParameter` (returns hard-coded `'Intel Inc.'` / `'Intel Iris OpenGL Engine'`), and `document.hidden`. `plugins.rs` does the same for `WebGLRenderingContext.getParameter`, `AudioContext.prototype.createOscillator`, `navigator.hardwareConcurrency`, `navigator.deviceMemory` (`plugins.rs:759-788`). `stealth_v3.rs` enumerates the same overridable properties (`stealth_v3.rs:357-358`).

These are detectable precisely because they are **post-hoc JS shims layered on a real Chromium engine whose native behavior still leaks**:

1. **WebGL** — overriding `getParameter(VENDOR/RENDERER)` (`page.rs:2592-2597`) changes the reported strings but not the underlying GL context. A site can cross-check `WEBGL_debug_renderer_info` against `gl.getSupportedExtensions()`, `gl.getParameter(gl.RENDERER)` vs. the actual shader/extension capability tier, or canvas-rendered pixels (the real GPU still draws). `fingerprint_validator.rs` already warns that mismatched WebGL vendor/renderer pairs flag a session (`fingerprint_validator.rs:208-251`).

2. **AudioContext** — patching `createOscillator` (`plugins.rs:770-772`) fakes one API surface, but `AudioContext.baseLatency`/`outputLatency`, `sampleRate`, `getChannelData()` buffers, and the actual audio graph still reflect real hardware. Native-level patching (Camoufox) alters the *generated output*, so the fake is internally consistent.

3. **hardwareConcurrency** — `Object.defineProperty(navigator, 'hardwareConcurrency', {get: () => 8})` (`page.rs:2572`) is trivially detectable via `Object.getOwnPropertyDescriptor` (a getter with no native backing), and the browser still spins up the real number of renderer/worker threads. Sites measure real concurrency via `Worker` spawn timing. Camoufox changes the value at the C++ DOM binding so it reads as a native property and matches actual thread behavior.

4. **WebRTC / IP leak** — the most severe gap. Chromium leaks the real local IP via ICE host candidates; Tallow routes traffic via `--proxy-server` (`process.rs:230`) but does **not** set `--force-webrtc-ip-handling-policy=disable_non_proxied_udp`, so WebRTC can bypass the proxy and expose the true egress IP. Camoufox strips/forges host candidates at the C++ networking layer (no real IP in `RTCIceCandidate`), which JS cannot do.

**Camoufox = a from-source Firefox ESR rebuild with native (C++) stealth patches**, so the spoofed values are generated by the engine itself rather than overridden afterward: patched `navigator.webdriver` (removed at the DOM layer), native `hardwareConcurrency`, forged WebGL vendor/renderer/unmasked-* strings, patched AudioContext, per-fingerprint CanvasRenderingContext2D noise, WebRTC host-candidate suppression, font-list spoofing, timezone/screen spoofing — all internally consistent and resistant to `getOwnPropertyDescriptor` / native-vs-shim checks. It exposes both WebDriver BiDi and a CDP subset, and is designed for exactly the anti-bot evasion Tallow targets.

### Bonus synergy: HTTP/TLS-layer Firefox emulation already exists

Tallow already emulates Firefox at the HTTP/TLS layer — the missing piece is only the *engine*. `http2_fingerprint.rs` has `firefox_header_order` (`mod.rs:171`), `stdlib/net.rs` ships a `firefox_121` fingerprint profile (`net.rs:97`), `stdlib/stealth_http.rs` maps `firefox_139/136/128` to `wreq` BoringSSL emulations (`stealth_http.rs:22-24`), and `stdlib/tls_profile.rs` defines `firefox_132/128` profiles (`tls_profile.rs:15,74`). Adding a real Firefox-based backend would align the *engine* fingerprint with the *HTTP/TLS* fingerprint Tallow already emits — closing a currently-visible mismatch (Chromium engine sending Firefox-style headers/HTTP2 settings).

---

## 4. Concrete recommendation: a selectable `BrowserBackend` enum

### 4.1 The enum (new module `src/browser/backend.rs`, or inline in `process.rs`)

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrowserBackend {
    /// Current engine: Chromium via CDP over --remote-debugging-port (or pipe).
    #[default]
    Chromium,
    /// Camoufox (Firefox ESR + native stealth patches) — WebDriver BiDi (CDP subset available).
    Camoufox,
    /// Stock Firefox via geckodriver / Marionette — WebDriver BiDi.
    Firefox,
}

impl BrowserBackend {
    /// Build the launch args for this backend from a BrowserConfig.
    pub fn build_command(&self, config: &BrowserConfig) -> Command;
    /// Discover the debug/automation endpoint (CDP ws:// for Chromium,
    /// BiDi ws:// for Camoufox/Firefox) from the child's stderr/port.
    pub async fn discover_endpoint(&self, child: &mut Child, port: u16, timeout: Duration) -> Result<String, BrowserError>;
    /// Whether this backend speaks raw CDP (true) or WebDriver BiDi (false).
    pub fn speaks_cdp(&self) -> bool;
}
```

### 4.2 Wiring plan

1. **`BrowserConfig`** (`process.rs:23`): add `pub backend: BrowserBackend`. Default `Chromium` keeps all 12 existing `..Default::default()` call-sites compiling unchanged.
2. **`BrowserProcess::launch`** (`process.rs:141`): replace the monolithic arg block (`process.rs:154-246`) and discovery block (`process.rs:280-289`) with `config.backend.build_command()` / `discover_endpoint()`. Chromium backend = the exact current flags; Camoufox/Firefox backend = `-marionette`/BiDi port + Firefox prefs (`network.proxy.*`, `media.navigator.enabled`, `webdriver` removal via Camoufox build flags) instead of `--proxy-server`/`--disable-blink-features`.
3. **Client abstraction**: introduce `trait BrowserTransport { async fn send_command(...); fn subscribe(...); }`, implement for `CdpClient` (`cdp.rs:139`) and a new `BiDiClient`. Update `BrowserHandle` (`runtime/browser.rs:25`) and the 12 call-sites to hold the trait object. Shortcut for Camoufox first-cut: point `CdpClient::connect` at Camoufox's CDP-subset endpoint (zero new protocol code), then migrate to BiDi.
4. **Config**: add `engine`/`backend` to `BrowserToml` (`browser_conf.rs:24`) → `to_browser_config` (`browser_conf.rs:66`) → `to_launch_config` (`config/mod.rs:141`). Add the key to `save_defaults`/`set_value`/`show` (`config/mod.rs:228-344`).
5. **Managed download**: generalize `download.rs` — `BrowserPlatform` (`download.rs:24`) and `install_browser`/`ensure_browser_available` (`download.rs:675,736`) gain a backend parameter; add Camoufox release-fetch and geckodriver fetch beside the CfT path (`download.rs:17`).

### 4.3 Effort estimate / risk

- Enum + config plumbing: low, backward-compatible.
- Splitting `launch()` arg/discovery: low–medium (pure refactor, no behavior change for Chromium).
- `BiDiClient`: medium–high — BiDi has a different command/event model than CDP (no `Target.attachToTarget` flat sessions; uses `browsingContext`), so `create_page`/`create_page_in_context`/`create_browser_context_with_proxy` (`cdp.rs:534-918`) need a BiDi twin.
- **Do not** rely on `CdpClient::connect_pipe` for any backend until it is implemented — it is currently a STUB (`cdp.rs:757-828`); WebSocket is the only working transport.

---

## Appendix: key file:line index

| Concern | Location |
|---|---|
| `BrowserConfig` struct / `chrome_path` | `process.rs:23-59` / `:24-25` |
| `find_chrome_path()` | `process.rs:544` |
| `BrowserProcess::launch()` | `process.rs:141` |
| headless / wayland flags | `process.rs:164-175` |
| stealth Blink flags | `process.rs:198-226` |
| `--proxy-server` / bypass-list | `process.rs:229-233` |
| `--user-data-dir` | `process.rs:236-241` |
| stderr ws:// parse | `process.rs:380-453` |
| HTTP `/json/version` discovery | `process.rs:324-378` |
| `CdpClient` / `connect` / `CdpWriter` | `cdp.rs:139` / `:180` / `:98` |
| CDP context/proxy create | `cdp.rs:534-918` |
| `connect_pipe` STUB | `cdp.rs:757-828` |
| CfT download / platform | `download.rs:17` / `:24-156` |
| `install_browser` / `ensure_browser_available` | `download.rs:675` / `:736` |
| `BrowserToml` / `to_browser_config` | `browser_conf.rs:24` / `:66` |
| `to_launch_config` | `config/mod.rs:141` |
| JS stealth shims | `page.rs:2545-2598`, `plugins.rs:759-788` |
| WebGL/vendor fingerprint validator | `fingerprint_validator.rs:208-251` |
| Firefox HTTP/TLS emulation (already present) | `http2_fingerprint.rs` (`mod.rs:171`), `stdlib/net.rs:97`, `stdlib/stealth_http.rs:22`, `stdlib/tls_profile.rs:74` |
| 12 direct launch call-sites | `runtime/browser.rs:42`, `stdlib/frame.rs:58`, `stdlib/warmup.rs:98`, `stdlib/turnstile.rs:146`, `stdlib/csrf.rs:59`, `stdlib/deals.rs:768`, `browser/pool.rs:859`, `browser/dual_mode.rs:145`, `main.rs:5733`, `interp.rs:9758` |
