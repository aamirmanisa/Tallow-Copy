# Agent 03 — Browser Truth

## Summary

The browser subsystem has a real WebSocket CDP core, substantial Page/Element APIs, session persistence primitives, pool accounting, extraction helpers, and governance modules. It is **not** a fully production-complete “1000x browser scraper” yet: pipe transport is explicitly unimplemented, live browser verification is blocked by unrelated compile errors, and several high-end claims in `docs/browser-specs.md` / `stdlib/browser.tl` overstate current implementation depth or runtime wiring.

Most important truth points:

- **CDP core:** implemented for WebSocket with command IDs, pending-response routing, session-scoped commands, event broadcast, console capture, screencast frame capture, flat-session helpers, and mock-CDP integration tests.
- **Pipe transport:** explicitly **not implemented**. `BrowserConfig::use_pipe` is documented as reserved and `CdpClient::connect_pipe` returns a clear error on Unix/Windows.
- **Browser process launch:** real Chrome/Chromium launch via `--remote-debugging-port`, auto port discovery, profile/tempdir handling, proxy and stealth launch flags. `use_pipe=true` is rejected before launch.
- **Page APIs:** broad CDP-backed navigation/evaluation/query/extraction/screenshot/pdf/recording/resource-blocking/cookie-consent/pagination functions are present. Some helpers are heuristic JS-in-page, not browser-engine-level features.
- **Fallback / scraper engines:** `dual_mode.rs` implements HTTP-first → browser fallback. `turbo_crawler.rs` is honest that its “browser fallback” path currently uses stealth HTTP, reports `CrawlSource::Http`, and tells callers to use `BrowserPool` for real rendering.
- **Sessions:** cookie/localStorage/sessionStorage primitives and serialized `BrowserSession` state are present; session reuse is conceptually supported, but full end-to-end live verification was not possible because the crate does not compile.
- **Pool metrics:** `BrowserPool` has semaphore-gated lazy launch, states, recycling, health checks, proxy slots, and atomic stats (`active`, `idle`, `crashed`, `total_tasks`, `total_created`, `total_recycled`).
- **Extraction helpers:** structured data, smart product extraction, selector chains, schema drift, PII redaction, content fingerprinting are present. `SmartExtractor::extract_product(_page, html)` explicitly reserves the `Page` parameter for future live-DOM/AI strategies and only consumes HTML today.
- **Governance:** robots.txt cache/rate limiter, adaptive rate limiter/circuit breaker, privacy/PII/retention, compliance/takedown/image-policy modules exist, but several are fail-open or heuristic and not necessarily wired into every navigation path.
- **Verification blocker:** `cargo test --test browser_flow_runtime_integration -- --nocapture` failed at compile time from unrelated crate-wide errors: missing `libc` dependency usage in `src/browser/dpi_bypass.rs` and `src/browser/network_stealth.rs`, plus `xattr` iterator error in `src/stdlib/platform/unix/xattr.rs`.

## Evidence inspected

Scoped files inspected/read/searched:

- Browser core: `src/browser/mod.rs`, `src/browser/cdp.rs`, `src/browser/process.rs`, `src/browser/page.rs`
- Pool/session/fallback: `src/browser/pool.rs`, `src/browser/session.rs`, `src/browser/dual_mode.rs`
- Crawlers: `src/browser/adaptive_crawler.rs`, `src/browser/turbo_crawler.rs`
- Extraction: `src/browser/smart_extract.rs`, `src/browser/structured_data.rs`, `src/browser/selector_chain.rs`, `src/browser/schema_drift.rs`
- Observability/governance: `src/browser/observability.rs`, `src/browser/privacy.rs`, `src/browser/compliance.rs`, `src/browser/robots.rs`, `src/browser/ratelimit.rs`
- Surface/docs/tests: `stdlib/browser.tl`, `docs/browser-specs.md`, `tests/browser_codegen_integration.rs`, `tests/browser_flow_runtime_integration.rs`

Notable evidence snippets:

- `src/browser/process.rs:48-58` says `use_pipe` uses `--remote-debugging-pipe`, but notes pipe transport is not fully implemented and `CdpClient::connect_pipe` will return an error.
- `src/browser/process.rs:188-192` rejects `config.use_pipe` with `remote-debugging-pipe is configured, but pipe CDP transport is not yet implemented`.
- `src/browser/cdp.rs:1049-1079` documents Unix pipe requirements then returns `BrowserError::ConnectionFailed("CDP pipe transport (unix) not implemented...")`.
- `src/browser/cdp.rs:1146-1238` implements context/proxy/flat-session helpers: `create_browser_context_with_proxy`, `create_target_in_context`, `attach_flat`, `enable_auto_attach_flat`.
- `src/browser/page.rs:1874-1892` implements `evaluate_expression` through `Runtime.evaluate` with `returnByValue` and `awaitPromise`.
- `src/browser/page.rs:1955-2001` implements one-CDP-call `extract_all_text` and `extract_all_attrs`.
- `src/browser/page.rs:2003-2043` implements `DOMSnapshot.captureSnapshot` and structured-data extraction in page context.
- `src/browser/page.rs:2085-2168` enables `Fetch` resource blocking and spawns a `Fetch.requestPaused` handler to fail blocked requests.
- `src/browser/page.rs:2264-2388` implements screencast-based recording start/stop/status with encoder fallback handling.
- `src/browser/pool.rs:91-138` defines atomic `PoolStats` and `PoolSnapshot`.
- `src/browser/pool.rs:171-220` defines semaphore-gated lazy `BrowserPool` creation/acquire behavior.
- `src/browser/session.rs:1-5` declares cookie import/export, DOMStorage access, and encrypted SQLite save/restore goal; `session.rs:40-95` implements cookie get/set/clear; `session.rs:122+` implements local/session storage helpers; `session.rs:287+` defines `BrowserSession`.
- `src/browser/dual_mode.rs:141-244` starts browser and extracts state to switch to HTTP; `dual_mode.rs:353-388` implements HTTP-first fallback to browser.
- `src/browser/turbo_crawler.rs:439-446` explicitly states `crawl_with_stealth_http` uses reqwest, reports `CrawlSource::Http`, and real rendering should use `BrowserPool` directly.
- `src/browser/smart_extract.rs:96-101` explicitly says `Page` is reserved for future live-DOM/AI strategies and today only `html` is consumed.
- `src/browser/robots.rs:45-50` robots lookup fetches/caches `robots.txt`, but network errors/404 are treated as allow-all.
- `src/browser/ratelimit.rs` implements adaptive domain rates, in-flight caps, starvation credits, response classification, and circuit breaking.
- `docs/browser-specs.md:111` honestly says `use_pipe` is reserved/future and `docs/browser-specs.md:128-139` says pipe is not currently implemented.
- `docs/browser-specs.md` also claims broad system completeness (38 modules, 20+ evasions, 163 devices, recording, distributed pool, scheduler, auth/CAPTCHA/search engines), which should be treated as spec/roadmap unless each module is independently verified.
- `stdlib/browser.tl` exposes a much broader browser API surface than verified runtime/codegen binding coverage; many native bodies are comments/sentinels rather than executable stdlib implementations.
- `tests/browser_flow_runtime_integration.rs` uses mock WebSocket CDP tests and gates live browser launch behind `TALLOW_RUN_BROWSER_LIVE_TESTS`.
- `tests/browser_codegen_integration.rs:405-428` has an ignored Chrome-requiring parity test.

## Capability classifications

### CDP core

Classification: **Implemented for WebSocket; partially tested with mock CDP; live validation currently blocked.**

Evidence:

- `CdpClient::connect` / command send / session send / broadcast event loop are present in `src/browser/cdp.rs`.
- Integration tests cover mock WebSocket CDP happy path, timeout diagnostics, wrapped `Target.receivedMessageFromTarget`, and navigation fallback without `Page.navigate` response.
- Compile failure prevented actually running those tests in this workspace state.

### Pipe transport

Classification: **Not implemented / explicitly blocked.**

Evidence:

- `BrowserConfig::use_pipe` is documented as reserved/not fully implemented.
- `BrowserProcess::launch` immediately returns an error when `use_pipe=true`.
- `CdpClient::connect_pipe` on Unix/Windows returns `BrowserError::ConnectionFailed` with TODO text.

### Browser launch / process lifecycle

Classification: **Implemented, but unverified live in this run.**

Evidence:

- `BrowserProcess::launch` builds Chrome command with remote debugging port, headless mode, temp/user data dir, stealth flags, proxy flags, extra arg filtering, startup polling, and stale process cleanup.
- Live browser tests are opt-in with `TALLOW_RUN_BROWSER_LIVE_TESTS=1`; not run per task instruction and because crate compile failed before tests.

### Page abstraction and extraction

Classification: **Substantial implementation present; many helpers are CDP/JS heuristics.**

Capabilities present:

- Navigation with wait strategies and fallback from navigation events.
- `Runtime.evaluate` expression evaluation.
- Selector and XPath querying, element operations, screenshot, PDF, viewport/UA/geolocation/timezone/auth/init-script controls.
- Batch text/attribute extraction, DOM snapshot, structured data extraction.
- Resource blocking, pagination detection, cookie-consent heuristics.
- Screencast recording and encoder fallbacks.

Caveat:

- Some features are pragmatic JS snippets or CDP calls, not deeply hardened Playwright-grade implementations.

### Browser fallback / dual mode

Classification: **Dual-mode exists; turbo crawler “browser” path is intentionally stealth HTTP, not real rendering.**

Evidence:

- `dual_mode.rs` implements HTTP-first and browser fallback on blocked/small/JS-challenge responses.
- `turbo_crawler.rs` clearly documents `crawl_with_stealth_http` as reqwest + Chrome-like headers and says real browser rendering requires `BrowserPool` + CDP navigation directly.

Risk:

- Any roadmap/matrix claiming turbo crawler already uses real browser tabs for fallback is an overclaim.

### Session reuse / persistence

Classification: **Implemented primitives; end-to-end reuse not verified.**

Capabilities present:

- Cookie get/set/clear via CDP Network.
- DOMStorage local/session storage get/set/clear.
- `BrowserSession` structure for cookies + storage keyed by origin.
- Session extraction/import surfaces used by dual-mode switch.

Caveat:

- Crate compile failure blocked running session tests or live reuse validation.

### Pool metrics / pooling

Classification: **Implemented basic browser pool + stats; live pooling not verified.**

Capabilities present:

- Lazy launch up to `max_size`.
- Semaphore-gated acquire/release.
- Recycle-on-release cookie/cache clear.
- Crash replacement and health checks.
- Proxy assignment visibility.
- Atomic `active`, `idle`, `crashed`, `total_tasks`, `total_created`, `total_recycled`.

Caveat:

- High throughput claims like “1500+ pages/minute” in comments/spec should not be marked proven without benchmark output.

### Extraction helpers

Classification: **Implemented HTML/heuristic extraction; AI/live-DOM paths partially future-facing.**

Capabilities present:

- `structured_data.rs`: JSON-LD/OpenGraph/Microdata extraction.
- `smart_extract.rs`: product extraction tiered by JSON-LD, microdata, OpenGraph, CSS heuristics.
- `selector_chain.rs`: selector fallback chains.
- `schema_drift.rs`: schema drift detection/adaptation helpers.
- `privacy.rs`: PII detection/redaction, fingerprinting, retention registry.

Caveat:

- `SmartExtractor::extract_product(_page, html)` says `Page` is reserved for future live-DOM/AI strategies and only HTML is consumed today.

### Stealth / anti-detection

Classification: **Surfaces present; claims should be audited module-by-module before marking production-complete.**

Evidence:

- `process.rs` has launch-level stealth flags.
- `page.rs` has JS init-script surfaces and per-page UA/timezone/geolocation overrides.
- Docs mention V1/V2 evasion vectors and many anti-bot surfaces.

Risk:

- The requested scoped audit did not validate all 20+ evasion vectors, device profile counts, Tor/I2P, CAPTCHA, auth, search cascade, plugin, distributed pool, or kernel/IP pool claims. Treat broad stealth counts as docs/spec claims, not truth status.

### Governance / observability

Classification: **Implemented modules; wiring/enforcement varies.**

Capabilities present:

- `robots.rs`: robots cache and token-bucket rate limiter.
- `ratelimit.rs`: adaptive per-domain limiter, in-flight caps, circuit breaker, response classification.
- `privacy.rs`: PII redaction and retention registry.
- `compliance.rs`: authorization boundary heuristics, takedown queue, image-hosting policy.
- `observability.rs`: metrics/tracing surfaces were inspected.

Caveats:

- `RobotsCache::is_allowed` is fail-open on 404/network/parse errors.
- Enforcement is not automatically proven on every `Page::navigate` / crawler path by this audit.

### Tests

Classification: **Good intent, but currently blocked by compile errors.**

Evidence:

- Mock CDP integration tests exist and avoid live browser by default.
- Browser codegen/typecheck tests exist.
- Live browser test is gated behind `TALLOW_RUN_BROWSER_LIVE_TESTS`.
- Running the mock-flow test target failed before tests executed due crate-wide compile errors.

## Stub/TODO/not-implemented evidence

Clear not-implemented / future evidence:

- `src/browser/process.rs:54-57`: pipe transport note says CDP client pipe path will error until write abstraction is in place.
- `src/browser/process.rs:188-192`: `use_pipe` returns `ConnectionFailed` immediately.
- `src/browser/cdp.rs:1049-1079`: Unix `connect_pipe` returns “not implemented”; fd 3/4 inheritance and `AsyncFd` wiring are TODO.
- `src/browser/cdp.rs:1082-1096`: Windows `connect_pipe` returns “not implemented”; named-pipe setup is TODO.
- `src/browser/cdp.rs:1099-1129`: non-Unix/Windows fallback says platform-specific pipe setup and read loop are TODO.
- `src/browser/smart_extract.rs:99-101`: `page` parameter reserved for future live-DOM/AI strategies; today only HTML is consumed.
- `tests/browser_codegen_integration.rs:407-428`: parity test requiring Chrome is `#[ignore]`.

Potential overclaim / not necessarily wired evidence:

- `stdlib/browser.tl` has many functions whose bodies are native comments or empty sentinels, e.g. `Keyboard`, `Mouse`, and many advanced APIs. That file is an API/spec surface, not proof of runtime implementation.
- `docs/browser-specs.md` contains broad capability counts and advanced modules. Some are true in scoped files, but many were not verified and should be treated as aspirational unless backed by tests/builds.

## Blockers / risks

1. **Build/test blocker:** browser integration tests cannot run because the crate currently fails to compile:
   - unresolved `libc` in `src/browser/dpi_bypass.rs` and `src/browser/network_stealth.rs`
   - `&XAttrs` not iterable in `src/stdlib/platform/unix/xattr.rs`

2. **Pipe transport is a hard “not implemented”:** any upgrade matrix should mark it as blocked/not implemented, not partial/complete.

3. **Turbo crawler naming risk:** `crawl_with_stealth_http` lives under the browser/turbo crawler path but is honest HTTP. Do not count it as real browser rendering.

4. **Docs overclaim risk:** `docs/browser-specs.md` reads like a complete product spec. The audited code supports many features, but not all claimed high-end systems are verified or wired.

5. **Governance enforcement risk:** robots/rate/compliance modules exist, but this audit did not prove mandatory enforcement on every navigation/fetch/crawl path.

6. **Live-browser truth missing:** no live Chrome/full scrape was run per task constraints; live launch/navigation/pool/session behavior remains unverified in this pass.

7. **Workspace dirty:** many scoped files were already modified/untracked before this report. I did not revert or normalize them.

## Recommended matrix/blocker updates

Recommended status matrix entries:

- **CDP WebSocket core:** `Implemented / needs compile-green + live smoke`
- **CDP pipe transport:** `Not implemented / blocker`
- **Browser process launch:** `Implemented / live test gated and currently blocked by compile errors`
- **Page navigation/evaluate/selectors:** `Implemented / mock-tested intent; compile blocked`
- **Batch extraction / DOM snapshot / structured data:** `Implemented heuristic/CDP helpers`
- **Screenshot/PDF/recording:** `Implemented APIs / live validation needed`
- **Session cookies/storage persistence:** `Implemented primitives / end-to-end validation needed`
- **BrowserPool metrics/recycling:** `Implemented basic pool / benchmark and live stress needed`
- **Dual mode HTTP→browser fallback:** `Implemented in dual_mode / live validation needed`
- **Turbo crawler real-browser fallback:** `Not implemented; uses stealth HTTP and reports HTTP honestly`
- **Smart product extraction:** `Implemented HTML tiers; live-DOM/AI future-facing`
- **Robots/rate/compliance/privacy:** `Implemented modules / enforcement audit needed`
- **Stealth V1/V2 claims:** `Surfaces present / verify vector-by-vector before claiming 20+ complete`
- **Docs/spec accuracy:** `Overclaim risk; align docs to implemented/tested status`
- **Current build health:** `Blocked by unrelated compile errors before browser tests execute`

Recommended blockers:

1. Add/repair `libc` dependency/imports or gate Unix-specific socket code so test targets compile.
2. Fix `src/stdlib/platform/unix/xattr.rs` iterator usage.
3. Decide whether pipe transport is in-scope for 1000x; if not, keep disabled and document as unavailable.
4. Add a no-live mock test for session export/import and pool state transitions if not already covered outside scoped tests.
5. Add an explicit “turbo crawler does not render JS” note wherever crawler capability is summarized.
6. Add a governance enforcement test showing robots/rate/compliance checks are invoked before crawler navigation/fetch paths.

## Commands run and exact outputs

### Scoped status + file summary

Command:

```bash
git status --short -- docs/mega/phase0-agent-reports/agent-03-browser-truth.md src/browser/mod.rs src/browser/cdp.rs src/browser/process.rs src/browser/page.rs src/browser/pool.rs src/browser/session.rs src/browser/dual_mode.rs src/browser/adaptive_crawler.rs src/browser/turbo_crawler.rs src/browser/smart_extract.rs src/browser/structured_data.rs src/browser/selector_chain.rs src/browser/schema_drift.rs src/browser/observability.rs src/browser/privacy.rs src/browser/compliance.rs src/browser/robots.rs src/browser/ratelimit.rs stdlib/browser.tl docs/browser-specs.md tests/browser_codegen_integration.rs tests/browser_flow_runtime_integration.rs && python3 - <<'PY'
from pathlib import Path
files = [
'src/browser/mod.rs','src/browser/cdp.rs','src/browser/process.rs','src/browser/page.rs','src/browser/pool.rs','src/browser/session.rs','src/browser/dual_mode.rs','src/browser/adaptive_crawler.rs','src/browser/turbo_crawler.rs','src/browser/smart_extract.rs','src/browser/structured_data.rs','src/browser/selector_chain.rs','src/browser/schema_drift.rs','src/browser/observability.rs','src/browser/privacy.rs','src/browser/compliance.rs','src/browser/robots.rs','src/browser/ratelimit.rs','stdlib/browser.tl','docs/browser-specs.md','tests/browser_codegen_integration.rs','tests/browser_flow_runtime_integration.rs']
root=Path('.')
print('scoped file summary:')
for f in files:
    p=root/f
    text=p.read_text(errors='ignore')
    lines=text.count('\n')+1
    markers=[]
    for i,line in enumerate(text.splitlines(),1):
        lo=line.lower()
        if any(x in lo for x in ['todo','not implemented','reserved for future','fake ok','stub','simulated','requires chrome']):
            markers.append(i)
    print(f'{f}: {lines} lines; markers={markers[:8]}{"..." if len(markers)>8 else ""}')
PY
```

Output:

```text
M docs/browser-specs.md
 M src/browser/adaptive_crawler.rs
 M src/browser/cdp.rs
 M src/browser/compliance.rs
 M src/browser/mod.rs
 M src/browser/page.rs
 M src/browser/pool.rs
 M src/browser/privacy.rs
 M src/browser/process.rs
 M src/browser/ratelimit.rs
 M src/browser/robots.rs
 M src/browser/schema_drift.rs
 M src/browser/selector_chain.rs
 M src/browser/session.rs
 M src/browser/smart_extract.rs
 M src/browser/structured_data.rs
 M tests/browser_codegen_integration.rs
?? src/browser/dual_mode.rs
?? src/browser/turbo_crawler.rs
?? tests/browser_flow_runtime_integration.rs
scoped file summary:
src/browser/mod.rs: 266 lines; markers=[]
src/browser/cdp.rs: 1624 lines; markers=[353, 1075, 1076, 1092, 1093, 1105, 1114, 1125]...
src/browser/process.rs: 1247 lines; markers=[585]
src/browser/page.rs: 3523 lines; markers=[]
src/browser/pool.rs: 1082 lines; markers=[]
src/browser/session.rs: 1012 lines; markers=[]
src/browser/dual_mode.rs: 1511 lines; markers=[]
src/browser/adaptive_crawler.rs: 344 lines; markers=[]
src/browser/turbo_crawler.rs: 869 lines; markers=[]
src/browser/smart_extract.rs: 718 lines; markers=[99]
src/browser/structured_data.rs: 777 lines; markers=[]
src/browser/selector_chain.rs: 504 lines; markers=[]
src/browser/schema_drift.rs: 248 lines; markers=[]
src/browser/observability.rs: 445 lines; markers=[]
src/browser/privacy.rs: 1188 lines; markers=[]
src/browser/compliance.rs: 423 lines; markers=[]
src/browser/robots.rs: 495 lines; markers=[]
src/browser/ratelimit.rs: 686 lines; markers=[]
stdlib/browser.tl: 1857 lines; markers=[1263]
docs/browser-specs.md: 1776 lines; markers=[111, 1489]
tests/browser_codegen_integration.rs: 429 lines; markers=[405, 408]
tests/browser_flow_runtime_integration.rs: 473 lines; markers=[]
```

### Browser mock-CDP integration test target

Command:

```bash
cargo test --test browser_flow_runtime_integration -- --nocapture
```

Output:

```text
Blocking waiting for file lock on build directory
warning: unused import: `warn`
 --> crates/tallow-net/src/transport/fallback.rs:8:21
  |
8 | use tracing::{info, warn};
  |                     ^^^^
  |
  = note: `#[warn(unused_imports)]` (part of `#[warn(unused)]`) on by default

warning: `tallow-net` (lib) generated 1 warning (run `cargo fix --lib -p tallow-net` to apply 1 suggestion)
   Compiling tallow v0.4.0 (/mnt/Personal/Nixe)
warning: unused import: `ChallengeType`
  --> src/browser/autonomous.rs:17:48
   |
17 | use super::dpi_bypass::{ChallengeDeobfuscator, ChallengeType};
   |                                                ^^^^^^^^^^^^^
   |
   = note: `#[warn(unused_imports)]` (part of `#[warn(unused)]`) on by default

warning: unused import: `std::path::Path`
 --> src/browser/crawl_queue.rs:8:5
  |
8 | use std::path::Path;
  |     ^^^^^^^^^^^^^^^

warning: unexpected `cfg` condition value: `real-ml`
  --> src/browser/ml/embeddings.rs:60:15
   |
60 |         #[cfg(feature = "real-ml")]
   |               ^^^^^^^^^^^^^^^^^^^
   |
   = note: expected values for `feature` are: `default`, `io-uring-backend`, `packet-capture`, `stealth-http`, `tor`, and `wireguard`
   = help: consider adding `real-ml` as a feature in `Cargo.toml`
   = note: see <https://doc.rust-lang.org/nightly/rustc/check-cfg/cargo-specifics.html> for more information about checking conditional configuration
   = note: `#[warn(unexpected_cfgs)]` on by default

warning: unexpected `cfg` condition value: `real-ml`
  --> src/browser/ml/embeddings.rs:67:19
   |
67 |         #[cfg(not(feature = "real-ml"))]
   |                   ^^^^^^^^^^^^^^^^^^^
   |
   = note: expected values for `feature` are: `default`, `io-uring-backend`, `packet-capture`, `stealth-http`, `tor`, and `wireguard`
   = help: consider adding `real-ml` as a feature in `Cargo.toml`
   = note: see <https://doc.rust-lang.org/nightly/rustc/check-cfg/cargo-specifics.html> for more information about checking conditional configuration

warning: unused import: `std::os::unix::io::FromRawFd`
  --> src/browser/network_stealth.rs:67:9
   |
67 |     use std::os::unix::io::FromRawFd;
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `ProxyEntry`
  --> src/browser/proxy_intelligence.rs:12:20
   |
12 | use super::proxy::{ProxyEntry, ProxyHealth, ProxyPool, ProxyTier};
   |                    ^^^^^^^^^^

warning: unused import: `FailureCategory`
  --> src/browser/retry_intelligence.rs:11:39
   |
11 | use crate::browser::dlq::{DeadLetter, FailureCategory};
   |                                       ^^^^^^^^^^^^^^^

warning: unused import: `VecDeque`
 --> src/interp.rs:8:33
  |
8 | use std::collections::{HashMap, VecDeque};
  |                                 ^^^^^^^^

warning: unused imports: `Arc` and `Mutex`
  --> src/interp.rs:11:17
   |
11 | use std::sync::{Arc, Mutex};
   |                 ^^^  ^^^^^

warning: unused import: `std::os::unix::fs::PermissionsExt`
   --> src/stdlib/copy.rs:232:17
    |
232 |             use std::os::unix::fs::PermissionsExt;
    |                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: unused import: `std::os::unix::fs::PermissionsExt`
    --> src/stdlib/transfer.rs:2626:17
     |
2626 |             use std::os::unix::fs::PermissionsExt;
     |                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0433]: cannot find module or crate `libc` in this scope
   --> src/browser/dpi_bypass.rs:232:25
    |
232 |                         libc::send(fd, buf.as_ptr() as *const libc::c_void, 1, libc::MSG_OOB)
    |                         ^^^^ use of unresolved module or unlinked crate `libc`
    |
    = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
   --> src/browser/dpi_bypass.rs:232:80
    |
232 |                         libc::send(fd, buf.as_ptr() as *const libc::c_void, 1, libc::MSG_OOB)
    |                                                                                ^^^^ use of unresolved module or unlinked crate `libc`
    |
    = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:71:9
   |
71 |         libc::setsockopt(
   |         ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:73:13
   |
73 |             libc::IPPROTO_IP,
   |             ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:74:13
   |
74 |             libc::IP_TTL,
   |             ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:81:9
   |
81 |         libc::setsockopt(
   |         ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:83:13
   |
83 |             libc::IPPROTO_TCP,
   |             ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0277]: `&XAttrs` is not an iterator
  --> src/stdlib/platform/unix/xattr.rs:21:17
   |
21 |     for attr in &attrs {
   |                 ^^^^^^ `&XAttrs` is not an iterator
   |
   = help: the trait `std::iter::Iterator` is not implemented for `&XAttrs`
   = note: `std::iter::Iterator` is implemented for `&mut XAttrs`, but not for `&XAttrs`
   = note: required for `&XAttrs` to implement `IntoIterator`
help: consider removing the leading `&`-reference
   |
21 -     for attr in &attrs {
21 +     for attr in attrs {
   |

warning: value assigned to `frame_id_confirmed` is never read
   --> src/browser/page.rs:174:38
    |
174 |         let mut frame_id_confirmed = false;
    |                                      ^^^^^ this value is reassigned later and never used
...
196 |                 frame_id_confirmed = !frame_id.is_empty();
    |                 ----------------------------------------- `frame_id_confirmed` is overwritten here before the previous value is read
    |
    = note: `#[warn(unused_assignments)]` (part of `#[warn(unused)]`) on by default

warning: unused variable: `elapsed`
  --> src/browser/advanced_stealth.rs:92:13
   |
92 |         let elapsed = start.elapsed().as_millis() as u64;
   |             ^^^^^^^ help: if this is intentional, prefix it with an underscore: `_elapsed`
   |

warning: value assigned to `state` is never read
   --> src/browser/autonomous.rs:292:17
    |
292 |                 state = ScraperState::Fetching;
   |                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ this value is reassigned later and never used
...
306 |                 state = classify_response(last_status, &last_body);
    |                 -------------------------------------------------- `state` is overwritten here before the previous value is read

warning: unused variable: `path`
   --> src/browser/dpi_bypass.rs:508:42
    |
508 |             ProtocolMimicry::WebSocket { path } => vec![
    |                                          ^^^^ help: try ignoring the field: `path: _`

warning: unused variable: `service`
   --> src/browser/dpi_bypass.rs:514:37
    |
514 |             ProtocolMimicry::Grpc { service } => vec![
    |                                     ^^^^^^^ help: try ignoring the field: `service: _`

warning: unused variable: `headless`
   --> src/browser/process.rs:708:34
    |
708 | pub fn find_chrome_path_for_mode(headless: bool) -> PathBuf {
    |                                  ^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_headless`

warning: unused variable: `domain`
   --> src/browser/proxy_intelligence.rs:609:9
    |
609 |         domain: Option<&str>,
    |         ^^^^^^ help: if this is intentional, prefix it with an underscore: `_domain`

warning: unused variable: `proxy`
    --> src/browser/proxy_intelligence.rs:1156:17
     |
1156 |         for (i, proxy) in pool.proxies.iter().enumerate() {
     |                 ^^^^^ help: if this is intentional, prefix it with an underscore: `_proxy`

warning: unused variable: `compliance`
    --> src/browser/scheduler.rs:1462:9
     |
1462 |     let compliance = resolve_compliance_policy(job);
     |         ^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_compliance`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:86:51
   |
86 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                                   ^^^^ use of unresolved module or unlinked crate `libc`

error[E0433]: cannot find module or crate `libc` in this scope
   --> src/browser/dpi_bypass.rs:232:63
    |
232 |                         libc::send(fd, buf.as_ptr() as *const libc::c_void, 1, libc::MSG_OOB)
    |                                                               ^^^^ use of unresolved module or unlinked crate `libc`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:86:33
   |
86 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                 ^^^^ use of unresolved module or unlinked crate `libc`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:70:18
   |
70 |         let ttl: libc::c_int = profile.ttl() as libc::c_int;
   |                  ^^^^ use of unresolved module or unlinked crate `libc`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:70:49
   |
70 |         let ttl: libc::c_int = profile.ttl() as libc::c_int;
   |                                                 ^^^^ use of unresolved module or unlinked crate `libc`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:85:40
   |
85 |             &tfo as *const _ as *const libc::c_void,
   |                                        ^^^^ use of unresolved module or unlinked crate `libc`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:76:51
   |
76 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                                   ^^^^ use of unresolved module or unlinked crate `libc`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:80:18
   |
80 |         let tfo: libc::c_int = 1;
   |                  ^^^^ use of unresolved module or unlinked crate `libc`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:75:40
   |
75 |             &ttl as *const _ as *const libc::c_void,
   |                                        ^^^^ use of unresolved module or unlinked crate `libc`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:76:33
   |
76 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                 ^^^^ use of unresolved module or unlinked crate `libc`

Some errors have detailed explanations: E0277, E0433.
For more information, try `rustc --explain E0277`.
warning: `tallow` (lib) generated 20 warnings
error: could not compile `tallow` (lib) due to 18 previous errors; 20 warnings emitted
```

Exit code: `101`.

## Files changed

Created/modified only this report:

- `/mnt/Personal/Nixe/docs/mega/phase0-agent-reports/agent-03-browser-truth.md`

No shared docs or source files were edited. The workspace was already dirty before this report, including modified scoped source/docs/test files and untracked `dual_mode.rs`, `turbo_crawler.rs`, and `tests/browser_flow_runtime_integration.rs`.
