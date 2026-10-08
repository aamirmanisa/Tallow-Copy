# Phase 3 Browser Contracts — Final Independent QA Report

**Agent:** 10  
**Repo:** `/mnt/Personal/Nixe`  
**Phase:** `phase3-browser-contracts`  
**Date:** 2026-06-12  
**Verdict:** **PASS**

## Scope reviewed

Reviewed the integrated Phase 3 browser-contract surface within the assigned scope:

- `src/stdlib/browser.rs`
- `src/stdlib/mod.rs`
- `stdlib/browser.tl`
- `tests/browser_contracts.rs`
- `tests/browser_flow_runtime_integration.rs`
- `tests/browser_codegen_integration.rs`
- `src/browser/process.rs`
- `src/browser/cdp.rs`
- `docs/browser-specs.md`
- `docs/operations/troubleshooting.md`
- `.hermes/project-memory.md`
- `artifacts/phase3/*.json`

No shared source/docs/status files were edited. The only file written by this QA pass is this report.

## Commands run

### 1. Artifact manifest/hash/JSON integrity check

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

Output summary:

```text
manifest_schema=tallow.phase3_artifact_manifest.v1 phase=phase3-browser-contracts items=5
artifacts/phase3/browser_surface_manifest.json bytes=2570 bytes_match=True sha256=34d5279113203dd5241abdce582915db69ca0ef5a33d83a7fdfcaab7f47b8525 sha_match=True json=valid
artifacts/phase3/browser_contract_validation_report.json bytes=1627 bytes_match=True sha256=500c0c7f2d87241a5c93991968722d83d0e6a6f52ca23697b35bccb9b18711fb sha_match=True json=valid
artifacts/phase3/browser_pipe_fallback_boundary_report.json bytes=1312 bytes_match=True sha256=28f5b9c78d9c54df025b8b607dd9783a20a56aa29aea17939dab016b1b402981 sha_match=True json=valid
artifacts/phase3/stdlib_surface_manifest.json bytes=15051 bytes_match=True sha256=28486ffb1370902617046ed6fa034b15497e1e5292bd600a55efb7d08650b136 sha_match=True json=valid
artifacts/phase3/contract_validation_report.json bytes=742 bytes_match=True sha256=b2d7eefdda5bc744ac16b76e84494e120e505d56acc12cc03f6257c062697e83 sha_match=True json=valid
```

Result: **PASS** — all manifest-listed files exist, parse as JSON, and match declared byte counts and SHA-256 hashes.

### 2. Focused non-live contract tests

Command:

```bash
cargo test --test browser_contracts -- --nocapture
cargo test test_connect_pipe_returns_error --lib -- --nocapture
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture
```

Output summary:

```text
Running tests/browser_contracts.rs ...
running 4 tests
... 4 passed; 0 failed

Running unittests src/lib.rs ...
running 1 test
[tallow] warning: CDP pipe transport not yet implemented on unix; use WebSocket transport (BrowserConfig::use_pipe = false)
test browser::cdp::tests::test_connect_pipe_returns_error ... ok
1 passed; 0 failed; 6026 filtered out

Running tests/browser_flow_runtime_integration.rs ...
running 5 tests
skipping live browser test; set TALLOW_RUN_BROWSER_LIVE_TESTS=1 to enable
... 5 passed; 0 failed
```

Result: **PASS**. The only browser-flow live test was skipped because `TALLOW_RUN_BROWSER_LIVE_TESTS` was explicitly unset.

### 3. Focused non-live codegen/browser declaration test and artifact semantic summary

Command:

```bash
cargo test --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture
python3 - <<'PY'
import json, pathlib
repo=pathlib.Path('/mnt/Personal/Nixe')
manifest=json.loads((repo/'artifacts/phase3/browser_surface_manifest.json').read_text())
boundary=json.loads((repo/'artifacts/phase3/browser_pipe_fallback_boundary_report.json').read_text())
validation=json.loads((repo/'artifacts/phase3/browser_contract_validation_report.json').read_text())
stdlib=json.loads((repo/'artifacts/phase3/stdlib_surface_manifest.json').read_text())
print('browser_surface: schema=', manifest['schema_version'], 'phase=', manifest['phase'], 'live_ready=', manifest['claims_live_browser_ready'], 'prod_fallback=', manifest['claims_production_fallback_ready'], 'entries=', len(manifest['entries']))
print('entry_statuses=', ';'.join(f"{e['name']}={e['status']}" for e in manifest['entries']))
print('pipe_boundary: status=', boundary['pipe_transport']['status'], 'rejects_before_launch=', boundary['pipe_transport']['rejects_before_launch'], 'launches_browser=', boundary['pipe_transport']['launches_browser'])
print('fallback_boundary: status=', boundary['fallback_boundary']['status'], 'live_fallback_ready=', boundary['fallback_boundary']['http_to_live_browser_fallback_ready'], 'prod_claim=', boundary['fallback_boundary']['claims_production_fallback_ready'])
print('browser_validation_passed=', validation['passed'], 'checks=', ','.join(c['id']+':'+c['status'] for c in validation['checks']))
browser_mod=[m for m in stdlib['modules'] if m['name']=='browser'][0]
print('stdlib_browser: status=', browser_mod['status'], 'declared_function_count=', browser_mod['declared_function_count'], 'rust_module=', browser_mod['rust_module'])
PY
```

Output summary:

```text
running 1 test
[tallow] compile error: function `main` makes network calls but has no @legal annotation
         All network-touching functions require @legal(basis: ..., purpose: "...").
test codegen_emits_fetch_declaration ... ok
1 passed; 0 failed; 19 filtered out

browser_surface: schema= tallow.browser_surface_manifest.v1 phase= phase3-browser-contracts live_ready= False prod_fallback= False entries= 5
entry_statuses= Browser.launch=implemented_non_live_contract_tested;Page.goto=implemented_mock_contract_tested;cdp.pipe=unsupported_fail_closed;request_plan.browser_fallback=unsupported_fail_closed_for_live_execution;stdlib.browser_facade=implemented_contract_metadata_only
pipe_boundary: status= unsupported_fail_closed rejects_before_launch= True launches_browser= False
fallback_boundary: status= unsupported_fail_closed_for_live_execution live_fallback_ready= False prod_claim= False
browser_validation_passed= True checks= browser-stdlib-facade-file:pass,browser-stdlib-router:pass,browser-tl-contract-declarations:pass,cdp-pipe-fail-closed:pass,fallback-nonclaim:pass,docs-overclaim-boundary:pass
stdlib_browser: status= aligned declared_function_count= 164 rust_module= True
```

Result: **PASS**. The compile-error line is expected output inside the test; the test itself passed.

## Artifact integrity table

| Artifact | JSON | Bytes match | SHA-256 match | SHA-256 |
|---|---:|---:|---:|---|
| `artifacts/phase3/browser_surface_manifest.json` | valid | yes | yes | `34d5279113203dd5241abdce582915db69ca0ef5a33d83a7fdfcaab7f47b8525` |
| `artifacts/phase3/browser_contract_validation_report.json` | valid | yes | yes | `500c0c7f2d87241a5c93991968722d83d0e6a6f52ca23697b35bccb9b18711fb` |
| `artifacts/phase3/browser_pipe_fallback_boundary_report.json` | valid | yes | yes | `28f5b9c78d9c54df025b8b607dd9783a20a56aa29aea17939dab016b1b402981` |
| `artifacts/phase3/stdlib_surface_manifest.json` | valid | yes | yes | `28486ffb1370902617046ed6fa034b15497e1e5292bd600a55efb7d08650b136` |
| `artifacts/phase3/contract_validation_report.json` | valid | yes | yes | `b2d7eefdda5bc744ac16b76e84494e120e505d56acc12cc03f6257c062697e83` |

## Findings

- `src/stdlib/browser.rs` implements a non-live browser contract/facade boundary only. It exposes:
  - `surface_manifest` / `browser_surface_manifest`
  - `pipe_transport_status` / `browser_pipe_transport_status`
  - `fallback_boundary` / `browser_fallback_boundary`
- `src/stdlib/mod.rs` registers and routes the `browser` stdlib module and browser contract structs for field/method dispatch.
- `stdlib/browser.tl` declares the Phase 3 contract/facade structs and functions and explicitly states they do not launch Chrome, open CDP, or perform network I/O.
- `tests/browser_contracts.rs` verifies stdlib facade routing, pipe fail-closed behavior before attempting to spawn Chrome, and TL declarations.
- `src/browser/process.rs` fails closed when `BrowserConfig.use_pipe=true` before spawning Chrome.
- `src/browser/cdp.rs` returns a clear `CDP pipe transport not yet available` error for `connect_pipe`.
- `docs/browser-specs.md` now starts with an explicit Phase 3 verification-status boundary: current evidence is non-live/mock/fail-closed only, with live browser launch, live external scraping, production fallback, screenshots/HAR, and benchmark/performance claims human-gated or later phase.
- `docs/operations/troubleshooting.md` qualifies browser fallback guidance with the Phase 3+ gate and says not to auto-enable live browser fallback in production from the troubleshooting playbook alone.
- `artifacts/phase3/browser_surface_manifest.json` and `browser_pipe_fallback_boundary_report.json` explicitly set live/prod claims to false and classify pipe/fallback boundaries as unsupported fail-closed.
- `artifacts/phase3/stdlib_surface_manifest.json` reports `browser` as `aligned` with `declared_function_count=164` and `rust_module=true`.

## Non-claims / forbidden-gate confirmation

This QA pass did **not** run a live browser launch.  
This QA pass did **not** run live external website scraping/crawling.  
This QA pass did **not** touch secrets, deploy, publish, or perform destructive actions.

The rerun of `tests/browser_flow_runtime_integration.rs` was explicitly non-live:

```text
skipping live browser test; set TALLOW_RUN_BROWSER_LIVE_TESTS=1 to enable
```

Phase 3 evidence supports only the tested contract/facade and fail-closed boundary. It does **not** prove live browser readiness, production browser fallback readiness, credentialed sessions, screenshot/HAR capture, CAPTCHA solving, or external scraping readiness.

## Issues / caveats

- The worktree is very dirty, including many pre-existing modified/untracked files under `src/browser/**`, `src/stdlib/**`, docs, tests, and artifacts. I did not revert or normalize unrelated work.
- Cargo emitted numerous warnings during focused tests. These warnings appear consistent with the already-known dirty/pre-existing warning state and did not fail the scoped Phase 3 gates.
- `docs/operations/troubleshooting.md` still contains generic wording to “enable browser fallback when JS challenge is required,” but nearby guidance explicitly routes such cases through the Phase 3+ browser-fallback gate and forbids auto-enabling live production fallback from the troubleshooting playbook alone. I do not consider this a scoped blocker.

## Final verdict

**PASS** — Phase 3 browser contracts are acceptable within the scoped boundary: explicit browser capability metadata, stdlib facade routing, TL declarations, artifact integrity, and fail-closed pipe/fallback contracts are verified. No live browser or production fallback readiness is claimed or required.
