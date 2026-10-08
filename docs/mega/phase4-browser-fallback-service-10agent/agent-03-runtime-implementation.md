# Agent 03 — Runtime implementation audit for Phase 4 browser fallback service

Report-only scope: runtime definitions/usages for browser fallback, dual mode, process launch, CDP pipe, artifact capture, session/cookie, and budget-like concepts. No source implementation was performed.

## Verdict

The smallest safe Phase 4 runtime slice should be a **local/non-live browser fallback planner**, not an executor. Existing runtime has enough building blocks to emit reason-coded routing and budget metadata without launching Chrome or performing network I/O:

- Use `src/browser/route_model.rs` as the primary non-I/O substrate for depth/transport/budget/reason/fallback-chain metadata.
- Keep `src/browser/process.rs`, `src/browser/cdp.rs`, `src/browser/page.rs`, `src/browser/dual_mode.rs`, `src/browser/session.rs`, and artifact capture methods out of the first planner execution path because they either launch Chrome, open CDP, make HTTP requests, or capture live browser artifacts.
- Preserve Phase 3 fail-closed truth in `src/stdlib/browser.rs` / `stdlib/browser.tl`: pipe transport unsupported, live browser fallback not production-ready, browser launch/live scraping human-gated.

A Phase 4 planner can close part of BLK-008/BLK-011/BLK-012/BLK-015 by producing deterministic local decisions and hooks, but it must not claim live browser fallback execution, screenshot/HAR capture, credentialed sessions, external scraping, production budgets, or pipe CDP support.

## Inspected runtime surface

### Module topology

- `src/browser/mod.rs` exports many browser subsystems and re-exports the relevant Phase 4 candidates:
  - process/transport: `BrowserConfig`, `BrowserProcess`, `CdpClient`, `TransportMode`.
  - page/runtime: `Page`, `NavigationResult`, `WaitUntil`, `CookieConsentStrategy`.
  - planner-like: `route_model`, `router` helpers.
  - session/artifact-adjacent: `BrowserSession`, `CdpCookie`, `capture_session`, `get_cookies`, `recording`, `visual`, `trace`.
- The broad module export means adding a small planner under `src/browser/**` is straightforward, but care is needed not to accidentally pull live launch/CDP code into non-live tests.

### Browser process launch (`src/browser/process.rs`)

Current behavior is an executor path, not a planner path.

- `BrowserConfig` includes `chrome_path`, `headless`, optional debug `port`, `args`, `user_data_dir`, `timeout`, `stealth`, `proxy`, and `use_pipe`.
- `BrowserProcess::launch`:
  - cleans stale processes;
  - picks or finds a debug port;
  - rejects `use_pipe=true` before spawning Chrome;
  - builds a `Command` for Chrome/Chromium;
  - passes `--remote-debugging-port={port}` and headless/performance/stealth/proxy/user-data-dir flags;
  - spawns the process;
  - writes a PID file;
  - parses the `ws://` URL from stdout/stderr or polls `127.0.0.1:{port}/json/version`.
- Because `launch` creates a process, opens localhost debug transport, and can poll a DevTools HTTP endpoint, it should be excluded from the first Phase 4 planner slice.
- Useful policy fact: pipe fails closed before launch (`remote-debugging-pipe is configured, but pipe CDP transport is not yet implemented; set browser.use_pipe=false`).

### CDP transport (`src/browser/cdp.rs`)

- `TransportMode` has `WebSocket` and `Pipe` variants.
- `CdpWriter` has a WebSocket writer and a Unix-only pipe writer scaffold.
- `CdpClient::connect` is live WebSocket CDP: connects to a browser WebSocket URL, spawns a read loop, demultiplexes command responses/events, captures console messages, and collects screencast frames.
- `CdpClient::connect_pipe` exists on Unix/Windows/other platforms but returns a clear `BrowserError::ConnectionFailed` saying pipe transport is not implemented and to use `BrowserConfig::use_pipe=false`.
- This satisfies the fail-closed policy hook for Phase 4: planner output should be able to state `cdp_transport=websocket_only` and `pipe_status=unsupported_fail_closed`, without attempting `connect_pipe`.

### Page navigation and fallback-in-CDP (`src/browser/page.rs`)

`Page::navigate` is a live CDP operation. It is resilient, but not non-I/O.

- It enables `Page`, lifecycle events, and `Network` best-effort with short setup timeouts.
- It sends `Page.navigate` and waits for lifecycle/network events.
- It can fall back when `Page.navigate` does not respond but frame/network/lifecycle events prove navigation happened.
- It records HTTP status from `Network.responseReceived` events.
- If lifecycle setup is unsupported/unresponsive, it falls back to polling `document.readyState` and tracking network activity.

This fallback is **within CDP navigation**, not an HTTP-to-browser fallback planner. The mock tests prove event-routing behavior but do not create a request-plan browser fallback service.

### Dual mode (`src/browser/dual_mode.rs`)

`DualModeEngine` is not safe as the first Phase 4 local planner slice.

- It implements `EngineMode::{Http, Browser, Auto}`.
- `start_browser(url)` launches Chrome via `BrowserProcess::launch`, connects CDP, attaches a target, enables `Page`/`Network`/`Runtime`, navigates, extracts UA, and returns page HTML.
- `switch_to_http()` extracts cookies and localStorage from a live browser session and builds a `reqwest::Client`.
- `fetch_http()` uses `reqwest` and performs network I/O.
- `fetch_auto()` tries HTTP first and falls back to browser when blocked heuristics trigger.

This is a useful future execution substrate, but it violates the Phase 4 proof constraints unless heavily wrapped by a non-live planner that never calls these methods.

### Artifact capture (`src/browser/page.rs`, `src/browser/recording.rs`, `stdlib/browser.tl`)

Artifact primitives exist but require live CDP/browser state:

- `Page::screenshot` calls `Page.captureScreenshot` and decodes base64 image bytes.
- `Page::pdf` calls `Page.printToPDF`.
- `Page::capture_dom_snapshot` calls `DOMSnapshot.captureSnapshot`.
- `Page::start_recording`/`stop_recording` uses `Page.startScreencast`, collects frames in the CDP read loop, then encodes frames using ffmpeg/AVI/JPEG-sequence fallbacks.
- `stdlib/browser.tl` declares screenshots, HAR recorder, trace recorder, and session-manager shapes, but many of those declarations are broader than the current non-live contract facade.

Phase 4 should add only **artifact policy hooks** in the planner output, such as `screenshot_policy=planned_not_captured`, `har_policy=planned_not_captured`, and reason codes for live capture being disallowed. It should not call screenshot/HAR/DOM/screencast methods.

### Sessions/cookies (`src/browser/session.rs`)

Session/cookie functionality exists but is live-CDP or persistence oriented:

- Cookies: `get_cookies`, `set_cookies`, and `clear_cookies` use CDP `Network.*` commands.
- DOM storage: local/session storage helpers use CDP `DOMStorage.*` commands.
- `BrowserSession` stores cookies, localStorage, sessionStorage, timestamp, and optional user-agent.
- `capture_session` gathers cookies/storage from live CDP origins.
- `save_session`/`load_session` persist encrypted session blobs in SQLite.

For Phase 4, planner output can expose `session_policy=not_used` / `auth_ref_unsupported_fail_closed` / `cookie_handoff=false`, but should not capture, restore, or persist real session data.

### Reason-coded routing and budgets (`src/browser/route_model.rs`, `src/browser/router.rs`)

This is the best existing non-I/O substrate.

- `RouteDepthClass` maps D1-D5 depth to minimum transport:
  - D1/D2 -> T1 API HTTP;
  - D3 -> T2 static HTTP;
  - D4 -> T3 rendered HTTP;
  - D5 -> T4 browser.
- `RouteTransportClass` maps T1/T2/T3/T4 to names and estimated costs:
  - T1 `api_http` = 1,500 microusd;
  - T2 `static_http` = 4,500 microusd;
  - T3 `rendered_http` = 12,000 microusd;
  - T4 `browser` = 32,000 microusd.
- `RouteBudgetClass` provides caps:
  - cheap = 60,000 microusd;
  - standard = 180,000 microusd;
  - expensive = 400,000 microusd.
- `RouteRequestPolicy` already includes `allow_browser`, support flags for each transport tier, an optional preferred transport, and a budget class.
- `RouteDecision` already includes:
  - depth;
  - selected transport;
  - reason;
  - fallback chain;
  - budget class/cap/estimated cost/within-cap flag/guardrail;
  - stable `RouteObservabilityTags` including route domain, route reason, fallback chain, route ladder, route signature, and budget metadata.
- `router.rs` adds KPI helpers and normalizes missing observability tags.

This can support a deterministic local planner without calling network, browser, CDP, artifacts, sessions, or secrets.

### Stdlib browser facade (`src/stdlib/browser.rs`, `stdlib/browser.tl`)

The existing facade is intentionally non-live and useful as the Phase 4 truth boundary.

- `src/stdlib/browser.rs` says it is a contract boundary, not a second browser runtime.
- Dispatches:
  - `surface_manifest` / `browser_surface_manifest`;
  - `pipe_transport_status` / `browser_pipe_transport_status`;
  - `fallback_boundary` / `browser_fallback_boundary`.
- The manifest currently states:
  - `claims_live_browser_ready=false`;
  - `claims_production_fallback_ready=false`;
  - `cdp.pipe` is `unsupported_fail_closed`;
  - `request_plan.browser_fallback` is `unsupported_fail_closed_for_live_execution`.
- `stdlib/browser.tl` declares matching non-live facade structs/functions and then a broad browser API. The broad API must not be treated as proof that the fallback service exists.

For Phase 4, this facade is the right place to expose planner status/contract metadata after implementation, while preserving the distinction between planning and execution.

## Smallest runtime slice to add

Recommended minimal implementation boundary for a later integrator:

1. Add a small non-live planner type under `src/browser/**` (for example `src/browser/fallback_plan.rs`, or narrowly extend `route_model.rs` if no new module is desired).
2. Inputs should be plain data only:
   - request id / target id;
   - URL or domain string;
   - target fields or fallback reasons;
   - `browser_fallback.mode` equivalent (`never`, `reasoned`, maybe `always` if contract allows);
   - artifact policy values (`screenshots`, `har`, body/snippet policy) as data only;
   - budget class/cap;
   - local-only/live-disallowed policy flag;
   - transport policy (`websocket_only`, pipe disallowed).
3. Output should be plain serializable data only:
   - selected route decision or blocked decision;
   - reason code, e.g. `browser_fallback_reason_requires_javascript`, `browser_fallback_mode_never`, `browser_disallowed_by_local_non_live_policy`, `cdp_pipe_unsupported_fail_closed`, `artifact_capture_planned_not_captured`, `budget_guardrail_depth_floor_exceeds_budget_cap`;
   - transport class (`T1`..`T4`) and `cdp_transport_policy=websocket_only` when browser would be needed;
   - budget estimate/cap/within-cap/guardrail copied from `RouteDecision`;
   - artifact hooks, not artifact bytes;
   - `would_launch_browser=false`, `performed_network_io=false`, `captured_artifacts=false` for proof.
4. Internals should call only pure helpers such as:
   - `infer_route_depth`;
   - `route`;
   - `build_route_observability_tags_with_budget`;
   - `normalize_route_tags`.
5. It must not call:
   - `BrowserProcess::launch`;
   - `CdpClient::connect` or `connect_pipe`;
   - `Page::navigate` / `screenshot` / `pdf` / `capture_dom_snapshot` / recording;
   - `DualModeEngine::fetch_http`, `fetch_auto`, `start_browser`, or `switch_to_http`;
   - session/cookie capture/restore helpers.

This gives Phase 4 a proofable local planner/service boundary without live browser launch or external scraping.

## Sibling paths likely affected by a later implementation

Within allowed Phase 4 runtime/docs/test scope:

- `src/browser/mod.rs` — export new planner structs/functions if a new module is added.
- `src/browser/route_model.rs` / `src/browser/router.rs` — likely reuse or small additions for reason codes/budget tags.
- `src/stdlib/browser.rs` and `stdlib/browser.tl` — expose non-live planner/fallback service contract metadata, not live execution.
- `tests/browser_contracts.rs` — verify stdlib facade truth and fail-closed status.
- `tests/browser_flow_runtime_integration.rs` — only for mock CDP regression; do not turn on live browser tests for planner proof.
- new `tests/browser_*fallback*.rs` — best place for pure planner decisions, budget guardrails, artifact hooks, and pipe fail-closed assertions.
- `docs/browser-specs.md` and `docs/mega/**` — update status wording after implementation.

Outside current Agent 03 implementation scope but likely affected by full integration later:

- `src/runtime/browser.rs` — compiled FFI executor path already launches Chrome; only touched if adding executor APIs, not needed for planner.
- `src/typeck.rs`, `src/legal_pass.rs`, `src/stealth_pass.rs`, `src/codegen.rs`, `src/interp.rs` — only if a new Tallow language-level planner function is introduced.
- request-plan runner/schema paths — eventual BLK-008 integration will need request-plan consumption, but this report did not implement or modify those paths.

## Blocker implications

- `BLK-008`: Runtime has route/budget primitives, but no browser fallback request-plan/service executor in this scoped runtime. A local planner can advance semantics without executing browser fallback.
- `BLK-011`: Browser contract facade exists and should remain source of truth; Phase 4 should extend it with planner status rather than bypass it.
- `BLK-012`: Pipe must remain unsupported/fail-closed. Current code and tests prove rejection before browser spawn and `connect_pipe` error behavior.
- `BLK-015`: Session/cookie/artifact/live execution paths must remain disabled in the local planner; output should include compliance-friendly hooks and explicit `no_secret/no_live/no_capture` facts.

## Verification performed

All verification was local and non-live. `TALLOW_RUN_BROWSER_LIVE_TESTS=0` was set. No browser was launched by these commands.

### Command 1

```bash
RUSTFLAGS=-Awarnings TALLOW_RUN_BROWSER_LIVE_TESTS=0 cargo test --test browser_contracts -- --nocapture
```

Output:

```text
Compiling rustls v0.23.37
   Compiling pqcrypto-sphincsplus v0.7.2
   Compiling pqcrypto-classicmceliece v0.2.1
   Compiling tokio-rustls v0.26.4
   Compiling rustls-platform-verifier v0.6.2
   Compiling ureq v3.2.0
   Compiling quinn-proto v0.11.13
   Compiling hickory-proto v0.25.2
   Compiling hyper-rustls v0.27.7
   Compiling reqwest v0.12.28
   Compiling quinn v0.11.9
   Compiling hickory-resolver v0.25.2
   Compiling h3-quinn v0.0.10
   Compiling tallow-net v0.1.0 (/mnt/Personal/Nixe/crates/tallow-net)
   Compiling tallow v0.4.0 (/mnt/Personal/Nixe)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 2m 27s
     Running tests/browser_contracts.rs (target/debug/deps/browser_contracts-55a50f53f603cd0a)

running 4 tests
test stdlib_browser_facade_reports_pipe_fail_closed ... ok
test stdlib_browser_facade_routes_contract_status ... ok
test browser_process_rejects_pipe_before_spawning_chrome ... ok
test stdlib_browser_tl_declares_phase3_contract_facade ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### Command 2

```bash
RUSTFLAGS=-Awarnings TALLOW_RUN_BROWSER_LIVE_TESTS=0 cargo test --lib browser::route_model::tests -- --nocapture
```

Output:

```text
Compiling tallow v0.4.0 (/mnt/Personal/Nixe)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1m 43s
     Running unittests src/lib.rs (target/debug/deps/tallow-e13ece01d503b492)

running 21 tests
test browser::route_model::tests::depth_validation_rejects_values_above_the_cap ... ok
test browser::route_model::tests::depth_dt_code_round_trip ... ok
test browser::route_model::tests::depth_validation_rejects_zero ... ok
test browser::route_model::tests::infer_route_depth_defaults_to_d1_without_fields ... ok
test browser::route_model::tests::depth_policy_round_trip_serialization ... ok
test browser::route_model::tests::build_route_observability_tags_normalizes_domain ... ok
test browser::route_model::tests::infer_route_depth_marks_d5_for_full_capture_markers ... ok
test browser::route_model::tests::route_budget_guardrail_downgrades_expensive_preference ... ok
test browser::route_model::tests::route_budget_guardrail_reports_when_depth_floor_exceeds_budget ... ok
test browser::route_model::tests::route_decision_includes_observability_tags ... ok
test browser::route_model::tests::route_policy_defaults_are_valid ... ok
test browser::route_model::tests::route_policy_dt_style_rejects_invalid_payloads ... ok
test browser::route_model::tests::route_policy_dt_style_round_trip ... ok
test browser::route_model::tests::route_policy_rejects_unknown_fields ... ok
test browser::route_model::tests::route_policy_round_trip_serialization ... ok
test browser::route_model::tests::route_prefers_low_cost_api_when_depth_allows ... ok
test browser::route_model::tests::route_skips_disallowed_transports_in_fallback_chain ... ok
test browser::route_model::tests::route_uses_preferred_transport_when_valid_for_depth ... ok
test browser::route_model::tests::transport_dt_code_round_trip ... ok
test browser::route_model::tests::transport_policy_helpers_reflect_permissions ... ok
test browser::route_model::tests::unlimited_depth_serializes_cleanly ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 6006 filtered out; finished in 0.00s
```

### Command 3

```bash
RUSTFLAGS=-Awarnings TALLOW_RUN_BROWSER_LIVE_TESTS=0 cargo test --test browser_flow_runtime_integration -- --nocapture --test-threads=1
```

Output:

```text
Compiling tallow v0.4.0 (/mnt/Personal/Nixe)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 4.95s
     Running tests/browser_flow_runtime_integration.rs (target/debug/deps/browser_flow_runtime_integration-ebcc3efbf758417a)

running 5 tests
test cdp_navigate_without_response_uses_event_fallback ... ok
test cdp_new_page_navigate_title_flow_tracks_goto_path ... ok
test cdp_timeout_diagnostics_include_method_session_and_id ... ok
test cdp_wrapped_target_message_flow_handles_nested_responses ... ok
test live_browser_launch_new_page_goto_title_data_url ... skipping live browser test; set TALLOW_RUN_BROWSER_LIVE_TESTS=1 to enable
ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.42s
```

### Command 4

```bash
git status --short -- docs/mega/phase4-browser-fallback-service-10agent/agent-03-runtime-implementation.md && wc -l docs/mega/phase4-browser-fallback-service-10agent/agent-03-runtime-implementation.md
```

Output:

```text
?? docs/mega/phase4-browser-fallback-service-10agent/agent-03-runtime-implementation.md
314 docs/mega/phase4-browser-fallback-service-10agent/agent-03-runtime-implementation.md
```

## Files created or modified

- Created this report only: `docs/mega/phase4-browser-fallback-service-10agent/agent-03-runtime-implementation.md`.

No shared source, test, script, artifact, or operations documentation files were edited.
