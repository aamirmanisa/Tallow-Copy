# Agent 04 — Phase 3 TDD Test Plan and Regression Design

Repo: `/mnt/Personal/Nixe`  
Phase: `phase3-browser-contracts`  
Role: Agent 04, report-only TDD/regression coverage review  
Verdict: **PASS for the scoped Phase 3 browser contract/facade/fail-closed boundary**

## Scope and safety

I inspected the current browser/stdlib tests, Phase 3 artifacts, and relevant contract/facade source surfaces. I did not edit shared source/docs. I did not run a live browser launch, did not set `TALLOW_RUN_BROWSER_LIVE_TESTS=1`, and did not scrape/crawl any external site.

This report updates only:

- `docs/mega/phase3-browser-contracts-10agent/agent-04-test-plan.md`

## Coverage verdict

The current TDD/regression coverage is sufficient to accept Phase 3 **only within the declared boundary**:

- explicit non-live browser stdlib facade metadata;
- `stdlib/browser.tl` Phase 3 contract declarations;
- stdlib router wiring for `browser` and browser contract structs;
- WebSocket CDP behavior covered by mock/non-live tests;
- CDP pipe transport explicitly unsupported and fail-closed before browser spawn;
- fallback boundary explicitly non-production/non-live and fail-closed;
- artifacts encode the same non-claims.

No missing **blocking** tests remain for Phase 3 acceptance. Remaining gaps are intentional non-claims or later-phase work, listed below.

## Current test and artifact coverage map

| Phase 3 requirement | Current coverage | Result |
|---|---|---:|
| Browser stdlib facade exists and is routable | `src/stdlib/browser.rs`; `src/stdlib/mod.rs` routes `"browser"`; `tests/browser_contracts.rs::stdlib_browser_facade_routes_contract_status`; `src/stdlib/browser.rs` unit tests | PASS |
| Facade does not overclaim live/prod readiness | `BrowserSurfaceManifest` fields assert `claims_live_browser_ready == false`, `claims_production_fallback_ready == false`; artifacts carry same fields | PASS |
| `stdlib/browser.tl` declares Phase 3 contract facade | `tests/browser_contracts.rs::stdlib_browser_tl_declares_phase3_contract_facade` checks `browser_surface_manifest`, `browser_pipe_transport_status`, `browser_fallback_boundary` | PASS |
| CDP pipe is not silently considered implemented | `tests/browser_contracts.rs::stdlib_browser_facade_reports_pipe_fail_closed`; `browser::cdp::tests::test_connect_pipe_returns_error`; artifact status `unsupported_fail_closed` | PASS |
| `BrowserConfig.use_pipe=true` fails before Chrome spawn | `tests/browser_contracts.rs::browser_process_rejects_pipe_before_spawning_chrome` uses a fake browser path and asserts the error is pipe-specific, not a spawn failure | PASS |
| Reserved `--remote-debugging-pipe` user arg is rejected | `browser::process::tests::test_normalize_user_args_rejects_remote_debugging_pipe` | PASS |
| Mock WebSocket CDP navigation/title flow works without Chrome | `tests/browser_flow_runtime_integration.rs` mock server scenarios: happy flow, wrapped session transport, timeout diagnostics, missing navigate response fallback | PASS |
| Live browser test is gated off by default | `tests/browser_flow_runtime_integration.rs::live_browser_launch_new_page_goto_title_data_url` prints skip message unless `TALLOW_RUN_BROWSER_LIVE_TESTS` is set | PASS |
| Browser/fetch typeck and codegen paths remain distinct | `tests/browser_codegen_integration.rs` full run: 19 passed, 1 ignored | PASS |
| Artifact integrity and semantic non-claim state | `artifacts/phase3/artifact_manifest.json` hash/JSON check; semantic artifact probe | PASS |
| Repo builds/checks for current phase gate | `cargo check`; smoke ladder with skip flags | PASS |

## Commands run and observed outputs

All commands were run from `/mnt/Personal/Nixe`.

Cargo emitted existing warning noise during Rust commands. I recorded the exact command, exit code, and exact pass/fail test-harness output below; the warnings were non-fatal and did not change any verdict.

### 1. Browser contract integration tests

Command:

```bash
cargo test --test browser_contracts -- --nocapture
```

Exit code: `0`

Observed test output:

```text
Running tests/browser_contracts.rs (target/debug/deps/browser_contracts-2f7a036f448e9d74)

running 4 tests
test stdlib_browser_facade_reports_pipe_fail_closed ... ok
test browser_process_rejects_pipe_before_spawning_chrome ... ok
test stdlib_browser_facade_routes_contract_status ... ok
test stdlib_browser_tl_declares_phase3_contract_facade ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Coverage meaning: this is the main Phase 3 TDD closure gate for BLK-011 and BLK-012. It proves facade routing, non-live surface status, pipe fail-closed status, pre-spawn pipe rejection, and TL declaration presence.

### 2. CDP pipe API fail-closed unit test

Command:

```bash
cargo test test_connect_pipe_returns_error --lib -- --nocapture
```

Exit code: `0`

Observed test output:

```text
Running unittests src/lib.rs (target/debug/deps/tallow-2588f87a2704d35a)

running 1 test
[tallow] warning: CDP pipe transport not yet implemented on unix; use WebSocket transport (BrowserConfig::use_pipe = false)
test browser::cdp::tests::test_connect_pipe_returns_error ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6026 filtered out; finished in 0.01s
```

Coverage meaning: `CdpClient::connect_pipe` is explicitly unsupported/fail-closed rather than quietly present as a usable pipe transport.

### 3. Reserved remote-debugging pipe launch arg unit test

Command:

```bash
cargo test test_normalize_user_args_rejects_remote_debugging_pipe --lib -- --nocapture
```

Exit code: `0`

Observed test output:

```text
Running unittests src/lib.rs (target/debug/deps/tallow-2588f87a2704d35a)

running 1 test
test browser::process::tests::test_normalize_user_args_rejects_remote_debugging_pipe ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6026 filtered out; finished in 0.03s
```

Coverage meaning: user-supplied `--remote-debugging-pipe` cannot bypass the managed fail-closed pipe boundary.

### 4. Browser stdlib facade unit tests

Command:

```bash
cargo test stdlib::browser::tests --lib -- --nocapture
```

Exit code: `0`

Observed test output:

```text
Running unittests src/lib.rs (target/debug/deps/tallow-2588f87a2704d35a)

running 2 tests
test stdlib::browser::tests::surface_manifest_is_non_live_boundary ... ok
test stdlib::browser::tests::pipe_status_is_fail_closed ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 6025 filtered out; finished in 0.01s
```

Coverage meaning: the facade module's own unit tests lock the non-live boundary and pipe fail-closed fields.

### 5. Non-live/mock CDP runtime integration tests

Command:

```bash
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture
```

Exit code: `0`

Observed test output:

```text
Running tests/browser_flow_runtime_integration.rs (target/debug/deps/browser_flow_runtime_integration-b56494589e67b158)

running 5 tests
skipping live browser test; set TALLOW_RUN_BROWSER_LIVE_TESTS=1 to enable
test live_browser_launch_new_page_goto_title_data_url ... ok
test cdp_new_page_navigate_title_flow_tracks_goto_path ... ok
test cdp_wrapped_target_message_flow_handles_nested_responses ... ok
test cdp_timeout_diagnostics_include_method_session_and_id ... ok
test cdp_navigate_without_response_uses_event_fallback ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.17s
```

Coverage meaning: runtime CDP flow is tested only against a local mock WebSocket server. The live browser test is present but skipped by default, so this output does **not** prove live browser readiness.

### 6. Browser codegen/typeck/interpreter regression tests

Command:

```bash
cargo test --test browser_codegen_integration -- --nocapture
```

Exit code: `0`

Observed test output:

```text
Running tests/browser_codegen_integration.rs (target/debug/deps/browser_codegen_integration-a5c3cff743730279)

running 20 tests
test browser_object_display_browser ... ok
test browser_object_clone_independence ... ok
test browser_object_display_element ... ok
test browser_goto_typechecks_as_browser_nav_function ... ok
test browser_launch_program_typechecks ... ok
test browser_handle_debug_format ... ok
test browser_object_display_page ... ok
[tallow] compile error: function `main` makes network calls but has no @legal annotation
         All network-touching functions require @legal(basis: ..., purpose: "...").
[tallow] compile error: function `main` makes network calls but has no @legal annotation
         All network-touching functions require @legal(basis: ..., purpose: "...").
[tallow] compile error: function `main` makes network calls but has no @legal annotation
         All network-touching functions require @legal(basis: ..., purpose: "...").
[tallow] compile error: function `main` makes network calls but has no @legal annotation
         All network-touching functions require @legal(basis: ..., purpose: "...").
[tallow] compile error: function `main` makes network calls but has no @legal annotation
         All network-touching functions require @legal(basis: ..., purpose: "...").
[tallow] compile error: function `main` makes network calls but has no @legal annotation
         All network-touching functions require @legal(basis: ..., purpose: "...").
test fetch_and_browser_are_distinct_code_paths ... ok
test codegen_browser_page_reload ... ok
test codegen_browser_element_attribute ... ok
test codegen_emits_page_goto_and_query_selector ... ok
test codegen_emits_fetch_declaration ... ok
test interpreter_codegen_parity ... ignored
test fetch_without_legal_produces_e0100 ... [tallow] compile error: function `main` makes network calls but has no @legal annotation
         All network-touching functions require @legal(basis: ..., purpose: "...").
ok
test fetch_typechecks_as_network_function ... ok
test codegen_browser_element_click ... ok
test codegen_emits_browser_launch_declaration ... ok
test w0100_not_emitted_with_browser_goto ... ok
test w0100_warning_integration_fetch_personal_data ... ok
test codegen_fetch_and_browser_coexist ... ok

test result: ok. 19 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

Coverage meaning: fetch/browser typeck classification, network/legal warning behavior, browser FFI symbol emission, and browser object display/regression paths remain green. The ignored parity test remains a non-claim because it requires Chrome/live execution.

### 7. Cargo check phase gate

Command:

```bash
cargo check
```

Exit code: `0`

Observed final output:

```text
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.87s
```

Coverage meaning: the current repo state type-checks/build-checks despite pre-existing warnings.

### 8. Phase smoke ladder phase gate

Command:

```bash
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Exit code: `0`

Observed output:

```text
Tallow Phase 1 smoke ladder — Linux/CachyOS
Repo: /mnt/Personal/Nixe
Binary: /mnt/Personal/Nixe/target/debug/tallow
[PASS] platform:uname: command completed
[PASS] tool:cargo: command completed
[PASS] tool:rustc: command completed
[PASS] tool:git: command completed
[PASS] tool:node: command completed
[PASS] tool:npm: command completed
[PASS] cargo-check: command completed
[PASS] tallow-binary-present: found executable: /mnt/Personal/Nixe/target/debug/tallow
[PASS] tallow---version: command completed
[PASS] tallow-version: command completed
[PASS] tallow-doctor: command completed
[PASS] tallow-check-hello: command completed
[PASS] tallow-run-hello: command completed
[PASS] tallow-browser-path: command completed

Summary: pass=14 warn=0 fail=0
Report: /mnt/Personal/Nixe/artifacts/phase1/phase1_smoke_ladder_report.json
```

Coverage meaning: the broader non-live smoke ladder still passes. This command did not launch a browser or crawl external sites.

### 9. Phase 3 artifact manifest/hash/JSON check

Command:

```bash
python3 - <<'PY'
import json, hashlib, pathlib, sys
repo=pathlib.Path('/mnt/Personal/Nixe')
manifest_path=repo/'artifacts/phase3/artifact_manifest.json'
manifest=json.loads(manifest_path.read_text())
print(f"manifest_schema={manifest.get('schema_version')} phase={manifest.get('phase')} items={len(manifest.get('items', []))}")
ok=True
for item in manifest.get('items', []):
    path=repo/item['path']
    data=path.read_bytes()
    sha=hashlib.sha256(data).hexdigest()
    try:
        json.loads(data.decode('utf-8'))
        json_status='valid'
    except Exception as exc:
        json_status=f'invalid:{exc}'
        ok=False
    bytes_match=len(data)==item['bytes']
    sha_match=sha==item['sha256']
    print(f"{item['path']} bytes={len(data)} bytes_match={bytes_match} sha256={sha} sha_match={sha_match} json={json_status}")
    ok = ok and bytes_match and sha_match
sys.exit(0 if ok else 1)
PY
```

Exit code: `0`

Observed output:

```text
manifest_schema=tallow.phase3_artifact_manifest.v1 phase=phase3-browser-contracts items=5
artifacts/phase3/browser_surface_manifest.json bytes=2570 bytes_match=True sha256=34d5279113203dd5241abdce582915db69ca0ef5a33d83a7fdfcaab7f47b8525 sha_match=True json=valid
artifacts/phase3/browser_contract_validation_report.json bytes=1627 bytes_match=True sha256=500c0c7f2d87241a5c93991968722d83d0e6a6f52ca23697b35bccb9b18711fb sha_match=True json=valid
artifacts/phase3/browser_pipe_fallback_boundary_report.json bytes=1312 bytes_match=True sha256=28f5b9c78d9c54df025b8b607dd9783a20a56aa29aea17939dab016b1b402981 sha_match=True json=valid
artifacts/phase3/stdlib_surface_manifest.json bytes=15051 bytes_match=True sha256=28486ffb1370902617046ed6fa034b15497e1e5292bd600a55efb7d08650b136 sha_match=True json=valid
artifacts/phase3/contract_validation_report.json bytes=742 bytes_match=True sha256=b2d7eefdda5bc744ac16b76e84494e120e505d56acc12cc03f6257c062697e83 sha_match=True json=valid
```

Coverage meaning: manifest-listed Phase 3 artifacts exist, parse as JSON, and match recorded hashes/byte counts.

### 10. Phase 3 artifact semantic check

Command:

```bash
python3 - <<'PY'
import json, pathlib
repo=pathlib.Path('/mnt/Personal/Nixe')
surface=json.loads((repo/'artifacts/phase3/browser_surface_manifest.json').read_text())
boundary=json.loads((repo/'artifacts/phase3/browser_pipe_fallback_boundary_report.json').read_text())
validation=json.loads((repo/'artifacts/phase3/browser_contract_validation_report.json').read_text())
stdlib=json.loads((repo/'artifacts/phase3/stdlib_surface_manifest.json').read_text())
browser_mod=next(m for m in stdlib['modules'] if m['name']=='browser')
print(f"surface phase={surface['phase']} completion_boundary={surface['completion_boundary']} live_ready={surface['claims_live_browser_ready']} prod_fallback={surface['claims_production_fallback_ready']} entries={len(surface['entries'])}")
print('surface statuses=' + ';'.join(f"{e['name']}={e['status']}" for e in surface['entries']))
print(f"pipe status={boundary['pipe_transport']['status']} rejects_before_launch={boundary['pipe_transport']['rejects_before_launch']} launches_browser={boundary['pipe_transport']['launches_browser']}")
print(f"fallback status={boundary['fallback_boundary']['status']} live_fallback_ready={boundary['fallback_boundary']['http_to_live_browser_fallback_ready']} prod_claim={boundary['fallback_boundary']['claims_production_fallback_ready']}")
print(f"validation passed={validation['passed']} checks=" + ','.join(f"{c['id']}:{c['status']}" for c in validation['checks']))
print(f"stdlib browser status={browser_mod['status']} declared_function_count={browser_mod['declared_function_count']} rust_module={browser_mod['rust_module']}")
PY
```

Exit code: `0`

Observed output:

```text
surface phase=phase3-browser-contracts completion_boundary=contract_and_fail_closed_boundaries_only live_ready=False prod_fallback=False entries=5
surface statuses=Browser.launch=implemented_non_live_contract_tested;Page.goto=implemented_mock_contract_tested;cdp.pipe=unsupported_fail_closed;request_plan.browser_fallback=unsupported_fail_closed_for_live_execution;stdlib.browser_facade=implemented_contract_metadata_only
pipe status=unsupported_fail_closed rejects_before_launch=True launches_browser=False
fallback status=unsupported_fail_closed_for_live_execution live_fallback_ready=False prod_claim=False
validation passed=True checks=browser-stdlib-facade-file:pass,browser-stdlib-router:pass,browser-tl-contract-declarations:pass,cdp-pipe-fail-closed:pass,fallback-nonclaim:pass,docs-overclaim-boundary:pass
stdlib browser status=aligned declared_function_count=164 rust_module=True
```

Coverage meaning: artifacts match the tested boundary and explicitly avoid live/prod fallback claims.

## Test design assessment

### What is now adequately protected

1. **BLK-011 reclassification/closure for Phase 3:**  
   The browser facade is present as contract metadata, routed through stdlib dispatch, unit-tested, integration-tested, declared in `stdlib/browser.tl`, and represented in artifacts.

2. **BLK-012 truthful reclassification:**  
   CDP pipe transport remains unsupported but is fail-closed and test-covered. The current state should be described as `unsupported_fail_closed`, not as implemented pipe transport.

3. **Mock CDP regression coverage:**  
   The non-live WebSocket flow covers command correlation, `Page.navigate`, lifecycle/network event fallback, nested `Target.receivedMessageFromTarget` responses, title evaluation, and timeout diagnostics.

4. **Codegen/typeck regression coverage:**  
   Browser FFI emission, fetch/browser distinction, browser navigation marking, and W0100 behavior are covered without requiring Chrome or network I/O.

5. **Artifact/contract consistency:**  
   Machine-readable artifacts are valid and consistently state no live browser readiness and no production fallback readiness.

## Missing tests or gaps

No missing test is blocking Phase 3 acceptance under the stated objective. The following are intentional non-claims or later-phase work:

- **Live browser readiness is not proven.** The only live browser test is default-skipped unless `TALLOW_RUN_BROWSER_LIVE_TESTS=1`; I did not enable it.
- **Live external scraping/crawling is not proven.** No test exercises a real external target.
- **Production browser fallback is not proven.** Phase 3 only proves metadata and fail-closed boundary status.
- **Full implementation parity for all 164 `stdlib/browser.tl` declarations is not proven.** The Phase 3 contract facade marks the boundary; it does not implement or test every broad browser declaration.
- **Ignored interpreter/codegen parity test remains ignored** because it requires Chrome/live execution.
- **Windows pipe transport is not proven** and remains outside the Linux/CachyOS Phase 3 acceptance scope.

Optional future regression additions, not required for Phase 3 PASS:

1. A generated drift test that compares every artifact `browser_surface_manifest.entries[*].name` with the runtime facade entries.
2. A pure manifest-vs-`stdlib/browser.tl` status audit if the project wants every one of the broad `browser.tl` declarations individually status-tagged.
3. A future mock pipe-framing test only if pipe transport is actually implemented; until then, the fail-closed tests are the correct regression shape.
4. A human-approved live-browser gate suite for later phases, explicitly separate from default CI.

## Non-claims

This Agent 04 review does **not** claim:

- live browser launch readiness;
- live external website scraping/crawling readiness;
- production fallback readiness;
- credentialed session support;
- screenshot/HAR/full-capture readiness;
- CAPTCHA solving, stealth bypass readiness, or benchmark/performance readiness;
- Windows support.

## Final Agent 04 verdict

**PASS.** The actual TDD/regression coverage now proves Phase 3 acceptance for explicit browser contracts, stdlib facade metadata, mock WebSocket CDP regression behavior, and fail-closed pipe/fallback boundaries. The evidence truthfully reclassifies the remaining browser work: CDP pipe and live/production browser fallback are not ready, but they are now explicit, tested boundaries rather than silent overclaims.
