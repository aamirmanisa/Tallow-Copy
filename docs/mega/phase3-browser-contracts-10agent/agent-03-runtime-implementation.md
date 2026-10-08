# Agent 03 Runtime Implementation Audit — Phase 3 Browser Contracts

Repo: `/mnt/Personal/Nixe`  
Assigned scope: `src/browser/**`, `src/stdlib/**`, `stdlib/browser.tl`, `tests/browser_*.rs`, `tests/stdlib*.rs`, allowed Phase 3 docs/artifacts.  
Forbidden work observed: no live browser launch, no live external scraping, no secrets, no destructive/deploy/paid/Windows work.

## Verdict

**Pass for Phase 3 contract/fail-closed runtime boundaries, with non-claims preserved.**

The implementation supports a **non-live browser stdlib facade** and **fail-closed CDP pipe boundary**. It does **not** establish live browser readiness, production fallback readiness, or lower-latency pipe readiness. BLK-011/BLK-012 should be treated as **closed/reclassified only at the contract-boundary level**, not as production/live capability completion.

## Key findings

### 1. `src/stdlib/browser.rs` exists and is non-live/pure metadata

Evidence:

- `src/stdlib/browser.rs:1-6` explicitly says the module is a contract boundary, not a second browser runtime, and that live operations remain in interpreter/codegen FFI/`src/browser/**`.
- `src/stdlib/browser.rs:18-27` routes only `surface_manifest`, `pipe_transport_status`, and `fallback_boundary` aliases.
- `src/stdlib/browser.rs:48-158` constructs static `Value::Struct` metadata. There is no process launch, CDP connect, HTTP fetch, filesystem write, or external network path in this file.
- `src/stdlib/browser.rs:57-59`, `143-155` explicitly set live/production readiness claims to false and state the human gate.
- `src/stdlib/browser.rs:199-247` includes local unit tests for non-live manifest and pipe fail-closed status.

Conclusion: **Pure/non-live facade exists and is appropriate for Phase 3 contract introspection.**

### 2. `src/stdlib/mod.rs` routes the browser facade

Evidence:

- `src/stdlib/mod.rs:11` declares `pub mod browser;`.
- `src/stdlib/mod.rs:46-49` routes module `"browser"` to `browser::dispatch`.
- `src/stdlib/mod.rs:116-123` routes `BrowserSurfaceManifest`, `BrowserSurfaceEntry`, `BrowserPipeTransportStatus`, and `BrowserFallbackBoundary` method/field access to `browser::dispatch_method`.

Conclusion: **The facade is reachable through stdlib dispatch and struct field method reads.**

### 3. `stdlib/browser.tl` declares the facade and states the non-live boundary

Evidence:

- `stdlib/browser.tl:13-17` documents that Phase 3 contract/facade functions are implemented by `src/stdlib/browser.rs` and do not launch Chrome, open CDP, or perform network I/O.
- `stdlib/browser.tl:19-57` declares `BrowserSurfaceEntry`, `BrowserSurfaceManifest`, `BrowserPipeTransportStatus`, and `BrowserFallbackBoundary`.
- `stdlib/browser.tl:59-61` declares `browser_surface_manifest`, `browser_pipe_transport_status`, and `browser_fallback_boundary`.

Conclusion: **The `.tl` facade declarations match the Rust facade boundary.**

### 4. `use_pipe=true` fails before Chrome is spawned

Evidence:

- `src/browser/process.rs:48-56` documents `use_pipe` as unsupported/fail-closed and says `true` returns an error before Chrome is spawned.
- `src/browser/process.rs:143-155` defaults `use_pipe` to `false`.
- `src/browser/process.rs:175-191` rejects `config.use_pipe` with `BrowserError::ConnectionFailed("remote-debugging-pipe is configured, but pipe CDP transport is not yet implemented; set browser.use_pipe=false")` before `Command::new`, `cmd.spawn`, PID file write, or WebSocket URL parsing.
- `src/browser/process.rs:193-250` shows command construction and `cmd.spawn()` happen after the `use_pipe` rejection.
- `tests/browser_contracts.rs:109-134` constructs a config with an impossible Chrome path and `use_pipe: true`; the test asserts the pipe rejection message appears and the invalid Chrome-path launch failure does not appear.

Important nuance: `BrowserProcess::launch` performs `cleanup_stale_processes()` and an ephemeral `find_available_port()` bind/drop before the `use_pipe` rejection (`src/browser/process.rs:176-184`, `610-615`). Therefore the guarantee is **no Chrome/browser spawn and no managed debug port**, not a completely zero-local-side-effect preflight.

Conclusion: **`use_pipe=true` is fail-closed before browser launch.**

### 5. User-supplied `--remote-debugging-pipe` is also blocked

Evidence:

- `src/browser/process.rs:59-66` reserves `--remote-debugging-pipe` and other launch flags.
- `src/browser/process.rs:577-600` returns an error explaining that `--remote-debugging-pipe` enables an unimplemented transport and should be removed.
- `src/browser/process.rs:1214-1220` tests rejection of `--remote-debugging-pipe` in extra args.
- `src/browser/config/browser_conf.rs:43-45` documents reserved extra args.

Conclusion: **Operators cannot smuggle pipe mode through extra Chrome args without triggering runtime validation.**

### 6. `CdpClient::connect_pipe` is unsupported/fail-closed

Evidence:

- `src/browser/cdp.rs:32-40` defines `TransportMode::Pipe`, but only as a transport mode enum variant.
- `src/browser/cdp.rs:208-247` has a `CdpWriter::Pipe` variant and null-delimited write framing, but that is only an abstraction; it does not wire process fd inheritance/read-loop setup.
- `src/browser/cdp.rs:1053-1085` Unix `connect_pipe` prints a warning and returns `BrowserError::ConnectionFailed` explaining fd 3/4 inheritance and Tokio `AsyncFd` wiring are TODO.
- `src/browser/cdp.rs:1087-1102` Windows `connect_pipe` also returns `ConnectionFailed` and says named-pipe client setup is TODO.
- `src/browser/cdp.rs:1104-1135` non-Unix/non-Windows path returns `ConnectionFailed` for platform-specific pipe setup not implemented.
- `src/browser/cdp.rs:1495-1509` unit test asserts `CdpClient::connect_pipe` returns an error.

Conclusion: **CDP pipe transport is explicitly unsupported/fail-closed.** Partial type scaffolding exists, but there is no working connector path.

### 7. Non-live/mock tests protect the boundary

Evidence:

- `tests/browser_contracts.rs:30-85` validates stdlib browser manifest routing and pipe status metadata.
- `tests/browser_contracts.rs:109-134` validates `use_pipe=true` failure before Chrome spawn.
- `tests/browser_contracts.rs:136-149` validates `stdlib/browser.tl` declares the Phase 3 facade.
- `tests/browser_flow_runtime_integration.rs:47-249` starts a local mock CDP WebSocket server using `127.0.0.1:0`; it does not launch Chrome or scrape external sites.
- `tests/browser_flow_runtime_integration.rs:251-422` tests CDP new-page/navigation/title, timeout diagnostics, wrapped target messages, and navigation-event fallback against the mock server.
- `tests/browser_flow_runtime_integration.rs:424-439` gates the only live browser test behind `TALLOW_RUN_BROWSER_LIVE_TESTS`; when unset, it prints a skip message and returns.
- `tests/browser_codegen_integration.rs:1-5` states it exercises lex/parse/typecheck/codegen/interpret without Chrome or network access.
- `tests/browser_codegen_integration.rs:405-428` keeps a Chrome-dependent parity test `#[ignore]`.

Conclusion: **The tested Phase 3 path is non-live/mock/contract-only.**

### 8. Browser fallback boundary is contract-only in audited runtime files

Evidence:

- `src/stdlib/browser.rs:90-98` classifies `request_plan.browser_fallback` as `unsupported_fail_closed_for_live_execution`.
- `src/stdlib/browser.rs:138-158` exposes `BrowserFallbackBoundary` with `http_to_live_browser_fallback_ready = false` and `claims_production_fallback_ready = false`.
- `tests/browser_flow_runtime_integration.rs:379-422` validates a **mock CDP navigation-event fallback** when `Page.navigate` response is missing.

Caveat: within this assigned runtime scope, I did **not** find implementation evidence for a live HTTP-to-browser request-plan fallback runner. The stdlib manifest references a Phase 2 runner rejection, but the audited files only prove the Phase 3 metadata/non-claim and mock CDP fallback behavior. That is acceptable for the selected phase only if the claim remains **contract/fail-closed**, not production fallback.

## Commands and observed outputs

### Workdir/status check

Command:

```bash
pwd && git status --short
```

Observed output began:

```text
/mnt/Personal/Nixe
 M .claude/commands/baseline-ui.md
 M .claude/commands/fixing-accessibility.md
 M .claude/commands/fixing-motion-performance.md
 M .claude/settings.json
 M .claude/settings.local.json
 M .github/workflows/hackthecart-ci.yml
 M .github/workflows/release.yml
 M .gitignore
 D .playwright-mcp/page-2026-04-04T23-58-07-832Z.yml
...
```

The tool output was truncated by the harness after a very large pre-existing worktree status. I treated all existing changes as pre-existing and edited only this report file.

### Non-live browser/stdout integration tests

Command:

```bash
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --quiet --test browser_contracts --test browser_flow_runtime_integration --test browser_codegen_integration --test stdlib_dispatch
```

Observed output included pre-existing compiler warnings, then the exact test-result lines:

```text
running 20 tests
............i.......
test result: ok. 19 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s


running 4 tests
....
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


running 5 tests
.....
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.17s


running 17 tests
.................
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

The earlier `--nocapture` run of `tests/browser_flow_runtime_integration.rs` also printed:

```text
skipping live browser test; set TALLOW_RUN_BROWSER_LIVE_TESTS=1 to enable
```

confirming the live browser test stayed gated with `TALLOW_RUN_BROWSER_LIVE_TESTS` unset.

### Stdlib browser unit tests

Command:

```bash
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test stdlib::browser --lib -- --nocapture
```

Observed output ended:

```text
running 2 tests
test stdlib::browser::tests::surface_manifest_is_non_live_boundary ... ok
test stdlib::browser::tests::pipe_status_is_fail_closed ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 6025 filtered out; finished in 0.00s
```

### Focused pipe fail-closed unit tests

Command:

```bash
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test browser::cdp::tests::test_connect_pipe_returns_error --lib -- --nocapture && env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test browser::process::tests::test_normalize_user_args_rejects_remote_debugging_pipe --lib -- --nocapture && env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test browser::config::tests::set_value_rejects_non_bool_use_pipe --lib -- --nocapture
```

Observed output included the CDP pipe warning and all three target tests passing:

```text
running 1 test
[tallow] warning: CDP pipe transport not yet implemented on unix; use WebSocket transport (BrowserConfig::use_pipe = false)
test browser::cdp::tests::test_connect_pipe_returns_error ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6026 filtered out; finished in 0.00s
...
running 1 test
test browser::process::tests::test_normalize_user_args_rejects_remote_debugging_pipe ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6026 filtered out; finished in 0.00s
...
running 1 test
test browser::config::tests::set_value_rejects_non_bool_use_pipe ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6026 filtered out; finished in 0.00s
```

### Accidental broad filter issue encountered

Command:

```bash
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test stdlib::browser --lib -- --nocapture && env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test pipe --lib -- --nocapture
```

Observed result:

- First half passed `stdlib::browser` unit tests.
- Second half used broad filter `pipe`, which also selected unrelated interpreter tests; it failed on unrelated `interp::tests::test_phase54_sentinel_screenshot_full_pipeline` with:

```text
thread 'interp::tests::test_phase54_sentinel_screenshot_full_pipeline' ... panicked at src/interp.rs:29442:43:
called `Result::unwrap()` on an `Err` value: TypeError("unknown method: .passed() on Err")
...
test result: FAILED. 17 passed; 1 failed; 0 ignored; 0 measured; 6009 filtered out; finished in 0.03s
```

This was not a browser-contract failure; the focused pipe tests above passed afterward.

## Non-claims

This audit does **not** claim:

- live Chrome/browser launch readiness;
- live external scraping readiness;
- production HTTP-to-browser fallback readiness;
- working CDP pipe transport;
- pipe latency improvement;
- Windows pipe behavior beyond Rust source fail-closed inspection.

## Files modified

Only this report was written:

- `docs/mega/phase3-browser-contracts-10agent/agent-03-runtime-implementation.md`
