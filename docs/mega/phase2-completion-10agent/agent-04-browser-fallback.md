# Agent 04 - Browser fallback audit for Phase 2 request plans

Verdict: defer request-plan browser fallback execution to Phase 3.

Phase 2 can truthfully claim two narrower things only:

1. request-plan JSON preserves `browser_fallback` metadata from target-manifest v2; and
2. the Phase 2 request-plan runner fails closed before network I/O when `browser_fallback.mode` is anything other than absent/`never`.

It should not claim that request plans execute browser fallback in Phase 2. The browser/CDP runtime exists and has mock plus live data-URL coverage, but it is not wired into `scripts/run_tallow_request_plan.py`, not exposed by a Rust/Tallow-native request-plan subcommand, and not connected to request-plan artifact/report semantics.

## Inspected surface

- `schemas/tallow/target-manifest-v2.schema.json`
  - Target and defaults support `browser_fallback` via `$defs.browserFallback`.
  - The schema also supports `artifact_policy`, including fields that matter for browser proof boundaries such as screenshots/HAR.

- `scripts/build_tallow_request_plan.py`
  - `request_from_target()` copies inherited or target-level `browser_fallback`, `artifact_policy`, and `retry` into each request-plan request.
  - Legacy TL downgrade explicitly blocks non-`never` default browser fallback and per-target `browser_fallback`, because `http.batch` cannot represent it.
  - This is correct producer behavior: preserve metadata; do not silently downgrade browser-required targets into URL-only HTTP GET.

- `scripts/run_tallow_request_plan.py`
  - `validate_browser_fallback()` accepts only absent or `mode == "never"`.
  - Any other mode appends `unsupported_browser_fallback` with field `browser_fallback.mode` and reason `browser fallback runtime is not implemented in phase2 runner`.
  - The runner validates the whole plan before network I/O, writes a report, exits `2`, and performs no requests when unsupported fields are present.
  - Screenshot/HAR policies are also rejected: `artifact_policy.screenshots != "never"` and `artifact_policy.har != "never"` are unsupported because they require browser/network capture runtime.

- `docs/operations/tallow-request-plan-builder.md` and `docs/operations/tallow-request-plan-runner.md`
  - Builder docs already say request plans preserve full metadata but are not full runtime proof.
  - Runner docs already list `browser_fallback.mode` other than absent/`never` as unsupported and list browser fallback execution plus screenshot/HAR capture as pending.

- `src/browser/`
  - Real browser primitives exist: `BrowserProcess::launch`, `CdpClient`, `Page::navigate`, DOM/title APIs, browser process config, and tests.
  - `src/browser/page.rs` has navigation resilience for CDP setup/lifecycle/network event fallbacks and a `Page.navigate` missing-response event fallback.
  - `src/browser/process.rs` launches Chromium over WebSocket CDP by default. `use_pipe=true` is explicitly rejected because pipe transport is not implemented.
  - Some modules describe HTTP-first or fallback concepts, but those are browser-module/internal concepts, not request-plan runner integration.

- `src/runtime/browser.rs`
  - Compiled-runtime FFI wrappers exist for launch/new page/goto/title/url/query/etc.
  - This is useful future plumbing, but the Phase 2 Python request-plan runner does not call these wrappers.

- `src/main.rs`
  - Browser CLI commands exist (`tallow browser path`, `tallow browser open`, install/list/config/etc.).
  - No request-plan execution subcommand was found in the inspected surface. The Phase 2 runtime path is the Python runner.

- `stdlib/browser.tl`
  - Declares a broad browser API (`Browser.launch`, `Page.goto`, element APIs, screenshot/playwright-style surfaces later in the file).
  - No `src/stdlib/browser.rs` registration layer was found under `src/stdlib/`; this facade is not the current request-plan runtime path.
  - Therefore stdlib declarations should not be used as evidence that request-plan browser fallback is implemented.

- `tests/browser_flow_runtime_integration.rs`
  - Provides CDP mock tests for create page, navigate/title, wrapped target messages, timeout diagnostics, and `Page.navigate` missing-response event fallback.
  - Provides opt-in live browser launch/new page/goto/title proof behind `TALLOW_RUN_BROWSER_LIVE_TESTS=1`.
  - These prove browser runtime health, not request-plan fallback wiring.

- `tests/test_phase2_request_plan_runner.py`
  - `test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests` proves that a plan containing `browser_fallback: {"mode":"reasoned"}` is refused before any loopback request is made.

## Current blocker status

| Blocker | Status | Evidence | Phase 2 implication |
|---|---:|---|---|
| Request-plan browser fallback execution | Open / deferred | Runner rejects `browser_fallback.mode` other than absent/`never` with `unsupported_browser_fallback`. | Do not implement or claim in Phase 2. |
| Request-plan screenshot/HAR artifact capture | Open / deferred | Runner rejects non-`never` screenshots/HAR artifact policy values. | Screenshot/HAR proof belongs with browser fallback in Phase 3. |
| Request-plan auth-backed browser sessions | Open / deferred | Runner rejects `auth_ref`; no vault/session resolver in this slice. | Do not combine browser fallback with auth in Phase 2. |
| Live/external policy gates | Open / deferred | Runner allows only local network scope; non-loopback URLs are blocked unless rewritten to loopback with `--mock-base-url`. | Browser fallback proof must start loopback/local-only. |
| Rust/Tallow-native request-plan execution | Open / deferred | Current Phase 2 runner is `scripts/run_tallow_request_plan.py`; `src/main.rs` has browser CLI but no request-plan runner subcommand. | Keep Python local/mock runner as Phase 2 boundary. |
| Browser/CDP runtime core | Partial / available | `BrowserProcess`, `CdpClient`, `Page.navigate`, runtime FFI wrappers, and browser-flow tests exist. | Can be reused in Phase 3, but not a Phase 2 request-plan claim. |
| CDP pipe transport | Not implemented | `BrowserConfig::use_pipe` returns an explicit unsupported error before launch. | Use WebSocket CDP for any first browser fallback proof. |
| Stdlib browser facade parity | Incomplete | `stdlib/browser.tl` declares broad APIs; no `src/stdlib/browser.rs` registration layer found. | Do not route Phase 2 proof through stdlib/browser.tl. |

## Verification run in this audit

Command:

```bash
python3 -B -m unittest tests.test_phase2_request_plan_runner -v
```

Result:

```text
Ran 5 tests in 2.691s
OK
```

This includes the fail-closed browser fallback test and confirms the local/mock request-plan runner still executes only the supported HTTP slice.

Command:

```bash
TALLOW_RUN_BROWSER_LIVE_TESTS=0 cargo test --locked --test browser_flow_runtime_integration -- --nocapture --test-threads=1
```

Result:

```text
running 5 tests
test cdp_navigate_without_response_uses_event_fallback ... ok
test cdp_new_page_navigate_title_flow_tracks_goto_path ... ok
test cdp_timeout_diagnostics_include_method_session_and_id ... ok
test cdp_wrapped_target_message_flow_handles_nested_responses ... ok
test live_browser_launch_new_page_goto_title_data_url ... skipping live browser test; set TALLOW_RUN_BROWSER_LIVE_TESTS=1 to enable
ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.42s
```

Command:

```bash
TALLOW_RUN_BROWSER_LIVE_TESTS=1 cargo test --locked --test browser_flow_runtime_integration live_browser_launch_new_page_goto_title_data_url -- --nocapture --test-threads=1
```

Result:

```text
running 1 test
test live_browser_launch_new_page_goto_title_data_url ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.55s
```

The live proof used the existing data-URL test and did not prove request-plan browser fallback.

## Smallest truthful Phase 2 proof path

For Phase 2 completion, the smallest truthful proof is not browser execution. It is fail-closed handling of browser fallback metadata:

1. Build or use a `tallow.request_plan.v1` fixture containing one local/loopback GET with:
   - `browser_fallback: {"mode":"reasoned", "reasons":["requires_javascript"]}`
   - no auth requirement;
   - screenshots/HAR set to `never` if `artifact_policy` is present.
2. Run `scripts/run_tallow_request_plan.py` against it.
3. Assert:
   - exit code is `2`;
   - report schema is `tallow.request_plan_run_report.v1`;
   - `passed == false`;
   - `summary.executed == 0`;
   - `unsupported[].field` includes `browser_fallback.mode`;
   - the loopback server observed zero requests.

This is already represented by `tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests` and covered by the full runner test command above.

## Smallest truthful Phase 3 runtime proof path

When Phase 3 implements the feature, keep the first proof deliberately narrow:

1. Input contract
   - One `tallow.request_plan.v1` request.
   - `method == "GET"`.
   - URL is loopback or rewritten via `--mock-base-url` to loopback.
   - `browser_fallback.mode == "reasoned"` with reason `requires_javascript`.
   - No `auth_ref`.
   - `artifact_policy.screenshots == "never"` and `artifact_policy.har == "never"` for the first proof.
   - WebSocket CDP only; do not enable pipe transport.

2. Runtime behavior
   - Runner validates the plan first.
   - Runner launches headless Chromium through existing `BrowserProcess::launch`/`CdpClient` or a Rust helper around those primitives.
   - Runner creates one page and calls `Page::navigate(..., WaitUntil::DomContentLoaded)`.
   - Runner extracts a minimal rendered signal, such as page title or DOM text, from a local HTML fixture.
   - Runner closes/kills the browser process on success and failure.

3. Report/artifact behavior
   - Execution report explicitly records that browser fallback was executed.
   - Report records original URL, executed URL, final URL, status code if available, CDP transport `websocket`, and the rendered signal hash or redacted snippet.
   - Artifact manifest includes request-plan/report/request artifacts but no screenshot/HAR until those are separately implemented.

4. Acceptance checks
   - Loopback server saw exactly the expected document request(s).
   - Runner exit code is `0`.
   - `passed == true`.
   - `summary.executed == 1`, `summary.succeeded == 1`, `summary.blocked == 0`.
   - No external network was used.
   - Browser process is cleaned up.

Only after that should Phase 3 expand to screenshot capture, HAR/network capture, auth/session restore, external allowlist/robots/rate-limit gates, and policy-governed live targets.

## Recommendation

Do not implement browser fallback in Phase 2. Close Phase 2 with the current, honest boundary:

- request plans preserve browser fallback intent;
- legacy TL downgrade blocks browser-required semantics;
- local/mock runner refuses browser fallback before network I/O;
- browser/CDP core is independently healthy enough to serve as Phase 3 substrate.

Move actual request-plan browser fallback execution, screenshot/HAR artifacts, auth-backed browser sessions, and live/external gates into Phase 3.
