# Agent 02 - Contract/schema/API surface audit for Phase 3 browser contracts

Date: 2026-06-12  
Workspace: `/mnt/Personal/Nixe`  
Assigned output: `docs/mega/phase3-browser-contracts-10agent/agent-02-contract-surface.md`  
Scope honored: inspected only assigned/allowed Phase 3 browser-contract paths; wrote only this report file. No live browser launch, no live external scraping, no secrets, no deploy/destructive/Windows work.

## Verdict

**Phase 3 browser contract/API surface is acceptable only as an explicit contract/fail-closed boundary, not as live browser or production fallback readiness.**

Current files now have the pieces that were missing in the earlier Agent 02 report:

- `src/stdlib/browser.rs` exists and exposes a non-live `tallow.browser` metadata facade.
- `src/stdlib/mod.rs` registers `pub mod browser`, dispatches module `"browser"`, and dispatches method reads for the Phase 3 contract structs.
- `stdlib/browser.tl` declares the three Phase 3 facade functions: `browser_surface_manifest`, `browser_pipe_transport_status`, and `browser_fallback_boundary`.
- CDP WebSocket remains the supported transport. CDP pipe is present only as a type/scaffold and is now fail-closed before launch plus erroring in `CdpClient::connect_pipe`.
- Mock/non-live CDP navigation and fallback-event behavior are covered by tests; live browser launch remains opt-in/human-gated and was not run.

Therefore:

- **BLK-011 recommendation:** close/reclassify as **resolved for Phase 3 contract-facade boundary only**. Do not claim full runtime parity for the whole broad `stdlib/browser.tl` API.
- **BLK-012 recommendation:** close/reclassify as **unsupported_fail_closed** for Phase 3. Do not claim pipe transport implementation, lower latency, or production readiness.

## Surface inventory and classification

| Surface | Current status | Evidence | Phase 3 claim allowed? |
|---|---:|---|---|
| `stdlib/browser.tl` Phase 3 facade structs/functions | Present | Declares `BrowserSurfaceManifest`, `BrowserSurfaceEntry`, `BrowserPipeTransportStatus`, `BrowserFallbackBoundary`, and 3 facade functions at lines 19-61 | Yes, contract schema only |
| Broad `stdlib/browser.tl` browser API | Broad and not fully contract-normalized | Direct scan counted `138` structs, `40` impl blocks, `201` `fn` declarations | No full parity/production claim |
| `src/stdlib/browser.rs` facade | Present and non-live | Dispatches `surface_manifest`, `pipe_transport_status`, `fallback_boundary`; hard-codes no live/prod fallback claims | Yes, metadata/fail-closed claim only |
| `src/stdlib/mod.rs` routing | Present | `pub mod browser`; `"browser" => browser::dispatch(...)`; method dispatch for Phase 3 structs | Yes |
| `src/browser/process.rs` WebSocket launch path | Implemented substrate | `use_pipe: false` default; WebSocket debug port path remains active | Only non-live contract-tested unless live gate approved |
| `src/browser/process.rs` pipe launch path | Fail-closed | `config.use_pipe` returns error before Chrome spawn | Yes: unsupported/fail-closed |
| `src/browser/cdp.rs` pipe connect path | Fail-closed | `connect_pipe` returns `BrowserError::ConnectionFailed` with not-available message | Yes: unsupported/fail-closed |
| `src/browser/page.rs` navigation fallback | Mock-tested substrate | `NavigationResult.status_code: Option<u16>`; event fallback path exists and is tested through mock CDP | Yes: mock/non-live proof only |
| Request-plan browser fallback | Unsupported/fail-closed for live execution | `docs/operations/tallow-request-plan-runner.md` rejects `browser_fallback.mode` other than absent/`never` before network I/O | Yes: non-claim/fail-closed only |
| Phase 3 artifacts | Present | `artifacts/phase3/browser_surface_manifest.json`, validation reports, pipe/fallback boundary report | Yes, but artifact count drift noted below |

## Notable schema/API drift to keep visible

1. **Full TL facade is much broader than the Phase 3 metadata facade.**  
   `stdlib/browser.tl` now starts with a narrow Phase 3 contract section, but the same file still contains a large browser facade. Phase 3 should not imply all `201` directly scanned `fn` declarations are runtime-contract-normalized or production-supported.

2. **Generated stdlib manifest count differs from direct scan.**  
   `artifacts/phase3/stdlib_surface_manifest.json` reports browser `declared_function_count: 164`, while a direct regex scan of `stdlib/browser.tl` counted `201` `fn` declarations. This may be due to the generator counting only a subset/top-level declaration style, but acceptance wording should avoid using that manifest as proof of complete per-function browser parity.

3. **TL return shapes are not all normalized to Rust runtime shapes.**  
   Example: `stdlib/browser.tl` says `NavigationResult.status_code: i32`; `src/browser/page.rs` defines `status_code: Option<u16>`. `Page.query_selector` in `src/browser/page.rs` returns `Result<Option<ElementHandle>, BrowserError>`, while the TL prose/function shape says `Result<Element>` and comments “Err if no element matches.” This is acceptable for Phase 3 only because the accepted surface is the metadata/fail-closed manifest, not full browser API parity.

4. **Docs are intentionally a capability map, not readiness proof.**  
   `docs/browser-specs.md` now opens with a Phase 3 verification status that explicitly limits claims. That status banner must remain the governing interpretation for the rest of the broad browser spec.

5. **No live browser or external target was exercised.**  
   I ran only non-live/local/mock tests. `tests/browser_flow_runtime_integration.rs` includes a live browser test, but with `TALLOW_RUN_BROWSER_LIVE_TESTS=0` it printed the skip message and returned `ok` without launching a browser.

## Recommended acceptance/blocker wording

### BLK-011 recommended wording

**BLK-011: CLOSED for Phase 3 contract-boundary scope.**  
`src/stdlib/browser.rs` now provides a non-live browser stdlib facade exposing `browser_surface_manifest`, `browser_pipe_transport_status`, and `browser_fallback_boundary`; `src/stdlib/mod.rs` routes `browser` dispatch and method reads for the Phase 3 structs; `stdlib/browser.tl` declares the matching contract structs/functions; `tests/browser_contracts.rs` verifies routing and TL declarations.

**Non-claim:** This closure does not assert full `stdlib/browser.tl` live runtime parity, production browser automation readiness, or live external scraping readiness.

### BLK-012 recommended wording

**BLK-012: RECLASSIFIED/CLOSED as unsupported-fail-closed for Phase 3.**  
Pipe transport remains unimplemented, but it is now explicitly classified: `BrowserConfig::use_pipe=true` fails before Chrome spawn, `CdpClient::connect_pipe` returns a clear not-available error, artifacts classify `cdp.pipe` as `unsupported_fail_closed`, and targeted tests pass.

**Non-claim:** This does not implement CDP pipe transport, does not prove lower latency, and does not open or benchmark a pipe-backed browser session.

## Recommended non-claims for Phase 3 signoff

Use these exact non-claims in final integration/status surfaces:

- Phase 3 does **not** claim live browser launch readiness.
- Phase 3 does **not** claim live external scraping/crawling readiness.
- Phase 3 does **not** claim HTTP-to-live-browser fallback readiness.
- Phase 3 does **not** claim production browser fallback readiness.
- Phase 3 does **not** claim screenshot/HAR/captcha/auth/session/vault production readiness.
- Phase 3 does **not** claim CDP pipe implementation or lower-latency pipe performance.
- Phase 3 does **not** claim full `stdlib/browser.tl` per-function runtime parity.
- Phase 3 Linux/CachyOS evidence should not be generalized to Windows.

## Recommended acceptance tests/gates

Minimum gates for this contract/API surface:

```bash
cargo test --test browser_contracts -- --nocapture
cargo test test_connect_pipe_returns_error --lib -- --nocapture
TALLOW_RUN_BROWSER_LIVE_TESTS=0 cargo test --test browser_flow_runtime_integration -- --nocapture --test-threads=1
cargo test --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture
```

All four were run in this audit and passed. Pre-existing warnings were emitted; no test failures occurred.

## Command log and outputs

### Workspace/status baseline

Command:

```bash
pwd && git status --short
```

Output began:

```text
/mnt/Personal/Nixe
 M .claude/commands/baseline-ui.md
 M .claude/commands/fixing-accessibility.md
 M .claude/commands/fixing-motion-performance.md
...
 M tests/browser_codegen_integration.rs
 M tests/stdlib_dispatch.rs
...
?? docs/mega/
?? src/browser/advanced_stealth.rs
?? src/stdlib/browser.rs
?? tests/browser_contracts.rs
?? tests/browser_flow_runtime_integration.rs
...
```

Hermes truncated the very large dirty-worktree output (`[OUTPUT TRUNCATED]`). It confirmed extensive pre-existing unrelated dirty state; I did not revert or edit unrelated files.

A first file-list helper command had an f-string syntax error and was rerun corrected. Failed output:

```text
File "<stdin>", line 31
    print(f'FILE {p}: {'exists' if path.exists() else 'missing'}')
                        ^^^^^^
SyntaxError: f-string: expecting '}'
```

### Allowed-scope file discovery

Command:

```bash
python3 - <<'PY'
from pathlib import Path
patterns = [
 'stdlib/browser.tl',
 'src/stdlib/browser.rs',
 'src/stdlib/mod.rs',
 'src/browser',
 'artifacts/phase3',
 'docs/browser-specs.md',
 'tests/browser_*.rs',
 'tests/stdlib*.rs',
 'docs/browser-*.md',
 'docs/operations',
 'docs/mega',
 '.hermes/project-memory.md',
]
root = Path('.')
for p in patterns:
    path = root / p
    if '*' in p:
        matches = sorted(root.glob(p))
        print(f'PATTERN {p}: {len(matches)}')
        for m in matches:
            print(' ', m)
    elif path.is_dir():
        files = sorted([x for x in path.rglob('*') if x.is_file()])
        print(f'DIR {p}: {len(files)} files')
        for m in files[:200]:
            print(' ', m)
        if len(files)>200: print(f'  ... {len(files)-200} more')
    else:
        status = 'exists' if path.exists() else 'missing'
        print(f'FILE {p}: {status}')
PY
```

Output:

```text
FILE stdlib/browser.tl: exists
FILE src/stdlib/browser.rs: exists
FILE src/stdlib/mod.rs: exists
DIR src/browser: 126 files
  src/browser/ab_detector.rs
  src/browser/accessibility.rs
  src/browser/adaptive_crawler.rs
  src/browser/advanced_stealth.rs
  src/browser/affiliate.rs
  src/browser/ai_extract.rs
  src/browser/antibot.rs
  src/browser/auth.rs
  src/browser/auth_strategy.rs
  src/browser/autonomous.rs
  ...
DIR artifacts/phase3: 6 files
  artifacts/phase3/artifact_manifest.json
  artifacts/phase3/browser_contract_validation_report.json
  artifacts/phase3/browser_pipe_fallback_boundary_report.json
  artifacts/phase3/browser_surface_manifest.json
  artifacts/phase3/contract_validation_report.json
  artifacts/phase3/stdlib_surface_manifest.json
FILE docs/browser-specs.md: exists
PATTERN tests/browser_*.rs: 3
  tests/browser_codegen_integration.rs
  tests/browser_contracts.rs
  tests/browser_flow_runtime_integration.rs
PATTERN tests/stdlib*.rs: 6
  tests/stdlib_dispatch.rs
  tests/stdlib_fs.rs
  tests/stdlib_json.rs
  tests/stdlib_math_env.rs
  tests/stdlib_rand.rs
  tests/stdlib_time_log.rs
PATTERN docs/browser-*.md: 1
  docs/browser-specs.md
DIR docs/operations: 20 files
  docs/operations/alerting-thresholds.md
  docs/operations/domain-dashboard.md
  docs/operations/failure-replay.md
  docs/operations/incident-runbook.md
  docs/operations/manifest-injection.md
  docs/operations/operator-checklist.md
  docs/operations/phase1-smoke-ladder.md
  docs/operations/queue-dispatcher.md
  docs/operations/quickstart.md
  docs/operations/release-bootstrap-checklist.md
  docs/operations/retry-budget.md
  docs/operations/run-metrics.md
  docs/operations/tallow-contract-validation.md
  docs/operations/tallow-doctor.md
  docs/operations/tallow-request-plan-builder.md
  docs/operations/tallow-request-plan-runner.md
  docs/operations/tallow-runtime-bootstrap.md
  docs/operations/tallow-target-normalization.md
  docs/operations/target-policy.md
  docs/operations/troubleshooting.md
DIR docs/mega: 100 files
  docs/mega/MEGA_EXECUTION_BOARD.md
  docs/mega/m1-m5-release-plan.md
  docs/mega/phase-autopilot-runbook.md
  ...
FILE .hermes/project-memory.md: exists
```

### Contract/API surface scan

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import json, re
files = [
    'stdlib/browser.tl',
    'src/stdlib/browser.rs',
    'src/stdlib/mod.rs',
    'src/browser/process.rs',
    'src/browser/cdp.rs',
    'src/browser/page.rs',
    'src/browser/mod.rs',
    'tests/browser_contracts.rs',
    'tests/browser_codegen_integration.rs',
    'tests/browser_flow_runtime_integration.rs',
    'tests/stdlib_dispatch.rs',
    'docs/browser-specs.md',
    'docs/operations/tallow-request-plan-runner.md',
    'docs/operations/troubleshooting.md',
    'artifacts/phase3/browser_surface_manifest.json',
    'artifacts/phase3/browser_contract_validation_report.json',
    'artifacts/phase3/browser_pipe_fallback_boundary_report.json',
    'artifacts/phase3/stdlib_surface_manifest.json',
    'artifacts/phase3/artifact_manifest.json',
]
print('checked_files=')
for f in files:
    p=Path(f)
    print(f'  {f}: exists={p.exists()} bytes={p.stat().st_size if p.exists() else "NA"}')
print('\nstdlib/browser.tl summary:')
tl=Path('stdlib/browser.tl').read_text(errors='replace')
structs=re.findall(r'\bstruct\s+([A-Za-z_][A-Za-z0-9_]*)\b', tl)
impls=re.findall(r'\bimpl\s+([A-Za-z_][A-Za-z0-9_]*)\b', tl)
funcs=re.findall(r'\bfn\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(', tl)
phase3=[name for name in funcs if name in {'browser_surface_manifest','browser_pipe_transport_status','browser_fallback_boundary'}]
print(f'  structs={len(structs)} impl_blocks={len(impls)} fn_declarations={len(funcs)}')
print(f'  phase3_facade_functions={phase3}')
print(f'  first_15_functions={funcs[:15]}')
print(f'  last_10_functions={funcs[-10:]}')
print('\nsrc/stdlib/browser.rs dispatch summary:')
rs=Path('src/stdlib/browser.rs').read_text(errors='replace')
for needle in ['SURFACE_SCHEMA_VERSION','surface_manifest','pipe_transport_status','fallback_boundary','claims_live_browser_ready','claims_production_fallback_ready','unsupported_fail_closed','unsupported_fail_closed_for_live_execution']:
    print(f'  contains {needle}: {needle in rs}')
print('\nsrc/stdlib/mod.rs router summary:')
mod=Path('src/stdlib/mod.rs').read_text(errors='replace')
print('  pub_mod_browser=', bool(re.search(r'pub\s+mod\s+browser\s*;', mod)))
print('  dispatch_browser=', '"browser" => browser::dispatch(function, args)' in mod)
print('  method_dispatch_browser_structs=', all(s in mod for s in ['BrowserSurfaceManifest','BrowserSurfaceEntry','BrowserPipeTransportStatus','BrowserFallbackBoundary']))
print('\nsrc/browser transport/runtime excerpts:')
proc=Path('src/browser/process.rs').read_text(errors='replace')
cdp=Path('src/browser/cdp.rs').read_text(errors='replace')
page=Path('src/browser/page.rs').read_text(errors='replace')
bmod=Path('src/browser/mod.rs').read_text(errors='replace')
print('  process_rejects_use_pipe_before_spawn=', 'if config.use_pipe {' in proc and 'not yet implemented' in proc)
print('  process_default_use_pipe_false=', 'use_pipe: false' in proc)
print('  cdp_connect_pipe_returns_error=', 'pub async fn connect_pipe' in cdp and 'pipe transport not yet available' in cdp)
print('  cdp_has_websocket_connect=', 'pub async fn connect(ws_url: &str)' in cdp)
print('  page_navigation_result_status_optional=', 'pub status_code: Option<u16>' in page)
print('  page_query_selector_option=', 'Result<Option<ElementHandle>, BrowserError>' in page)
print('  browser_pub_mod_count=', len(re.findall(r'^pub\s+mod\s+', bmod, re.M)))
print('\nartifact classifications:')
man=json.loads(Path('artifacts/phase3/browser_surface_manifest.json').read_text())
print('  schema_version=', man.get('schema_version'))
print('  claims_live_browser_ready=', man.get('claims_live_browser_ready'))
print('  claims_production_fallback_ready=', man.get('claims_production_fallback_ready'))
for e in man.get('entries', []):
    print(f"  entry {e.get('name')}: status={e.get('status')} transport={e.get('transport')} live_gate={e.get('requires_live_gate')} fail_closed={e.get('fail_closed')}")
val=json.loads(Path('artifacts/phase3/browser_contract_validation_report.json').read_text())
print('  validation_passed=', val.get('passed'))
print('  validation_checks=', [(c.get('id'), c.get('status')) for c in val.get('checks', [])])
std=json.loads(Path('artifacts/phase3/stdlib_surface_manifest.json').read_text())
browser=[m for m in std.get('modules',[]) if m.get('name')=='browser']
print('  stdlib_manifest_browser=', browser[0] if browser else None)
PY
```

Output:

```text
checked_files=
  stdlib/browser.tl: exists=True bytes=59008
  src/stdlib/browser.rs: exists=True bytes=9160
  src/stdlib/mod.rs: exists=True bytes=14374
  src/browser/process.rs: exists=True bytes=44081
  src/browser/cdp.rs: exists=True bytes=62220
  src/browser/page.rs: exists=True bytes=135351
  src/browser/mod.rs: exists=True bytes=10058
  tests/browser_contracts.rs: exists=True bytes=5228
  tests/browser_codegen_integration.rs: exists=True bytes=12967
  tests/browser_flow_runtime_integration.rs: exists=True bytes=16360
  tests/stdlib_dispatch.rs: exists=True bytes=11486
  docs/browser-specs.md: exists=True bytes=55416
  docs/operations/tallow-request-plan-runner.md: exists=True bytes=6076
  docs/operations/troubleshooting.md: exists=True bytes=4720
  artifacts/phase3/browser_surface_manifest.json: exists=True bytes=2570
  artifacts/phase3/browser_contract_validation_report.json: exists=True bytes=1627
  artifacts/phase3/browser_pipe_fallback_boundary_report.json: exists=True bytes=1312
  artifacts/phase3/stdlib_surface_manifest.json: exists=True bytes=15051
  artifacts/phase3/artifact_manifest.json: exists=True bytes=1092

stdlib/browser.tl summary:
  structs=138 impl_blocks=40 fn_declarations=201
  phase3_facade_functions=['browser_surface_manifest', 'browser_pipe_transport_status', 'browser_fallback_boundary']
  first_15_functions=['browser_surface_manifest', 'browser_pipe_transport_status', 'browser_fallback_boundary', 'launch', 'new_page', 'close', 'goto', 'navigate', 'title', 'url', 'query_selector', 'query_selector_all', 'wait_for_selector', 'reload', 'go_back']
  last_10_functions=['create', 'enqueue', 'dequeue', 'retry', 'dead_letter', 'status', 'create', 'record', 'summary', 'prometheus']

src/stdlib/browser.rs dispatch summary:
  contains SURFACE_SCHEMA_VERSION: True
  contains surface_manifest: True
  contains pipe_transport_status: True
  contains fallback_boundary: True
  contains claims_live_browser_ready: True
  contains claims_production_fallback_ready: True
  contains unsupported_fail_closed: True
  contains unsupported_fail_closed_for_live_execution: True

src/stdlib/mod.rs router summary:
  pub_mod_browser= True
  dispatch_browser= True
  method_dispatch_browser_structs= True

src/browser transport/runtime excerpts:
  process_rejects_use_pipe_before_spawn= True
  process_default_use_pipe_false= True
  cdp_connect_pipe_returns_error= True
  cdp_has_websocket_connect= True
  page_navigation_result_status_optional= True
  page_query_selector_option= True
  browser_pub_mod_count= 101

artifact classifications:
  schema_version= tallow.browser_surface_manifest.v1
  claims_live_browser_ready= False
  claims_production_fallback_ready= False
  entry Browser.launch: status=implemented_non_live_contract_tested transport=cdp_websocket live_gate=True fail_closed=True
  entry Page.goto: status=implemented_mock_contract_tested transport=cdp_websocket live_gate=True fail_closed=True
  entry cdp.pipe: status=unsupported_fail_closed transport=cdp_pipe live_gate=False fail_closed=True
  entry request_plan.browser_fallback: status=unsupported_fail_closed_for_live_execution transport=request_plan_runner live_gate=True fail_closed=True
  entry stdlib.browser_facade: status=implemented_contract_metadata_only transport=non_live_stdlib_dispatch live_gate=False fail_closed=False
  validation_passed= True
  validation_checks= [('browser-stdlib-facade-file', 'pass'), ('browser-stdlib-router', 'pass'), ('browser-tl-contract-declarations', 'pass'), ('cdp-pipe-fail-closed', 'pass'), ('fallback-nonclaim', 'pass'), ('docs-overclaim-boundary', 'pass')]
  stdlib_manifest_browser= {'declaration_path': 'stdlib/browser.tl', 'declared': True, 'declared_function_count': 164, 'doc_page': True, 'doc_path': 'docs/api/stdlib-browser.html', 'name': 'browser', 'rust_module': True, 'rust_path': 'src/stdlib/browser.rs', 'scraper_critical': True, 'status': 'aligned'}
```

### Test surface scan

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import re
for p in [Path('tests/browser_contracts.rs'), Path('tests/browser_codegen_integration.rs'), Path('tests/browser_flow_runtime_integration.rs'), Path('tests/stdlib_dispatch.rs')]:
    text=p.read_text(errors='replace')
    names=[]
    lines=text.splitlines()
    for i,l in enumerate(lines):
        if '#[test]' in l or '#[tokio::test]' in l:
            for j in range(i+1,min(i+8,len(lines))):
                m=re.search(r'\b(?:async\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(', lines[j])
                if m:
                    names.append(m.group(1)); break
    print(f'{p}: test_attrs={len(names)} ignored={text.count("#[ignore]")} live_flag={"TALLOW_RUN_BROWSER_LIVE_TESTS" in text}')
    print('  names=' + ', '.join(names))
PY
```

Output:

```text
tests/browser_contracts.rs: test_attrs=4 ignored=0 live_flag=False
  names=stdlib_browser_facade_routes_contract_status, stdlib_browser_facade_reports_pipe_fail_closed, browser_process_rejects_pipe_before_spawning_chrome, stdlib_browser_tl_declares_phase3_contract_facade
tests/browser_codegen_integration.rs: test_attrs=20 ignored=1 live_flag=False
  names=fetch_typechecks_as_network_function, browser_goto_typechecks_as_browser_nav_function, fetch_and_browser_are_distinct_code_paths, fetch_without_legal_produces_e0100, browser_launch_program_typechecks, codegen_emits_browser_launch_declaration, codegen_emits_fetch_declaration, codegen_emits_page_goto_and_query_selector, codegen_fetch_and_browser_coexist, codegen_browser_element_click, codegen_browser_element_attribute, codegen_browser_page_reload, browser_object_display_browser, browser_object_display_page, browser_object_display_element, browser_handle_debug_format, browser_object_clone_independence, w0100_warning_integration_fetch_personal_data, w0100_not_emitted_with_browser_goto, interpreter_codegen_parity
tests/browser_flow_runtime_integration.rs: test_attrs=5 ignored=0 live_flag=True
  names=cdp_new_page_navigate_title_flow_tracks_goto_path, cdp_timeout_diagnostics_include_method_session_and_id, cdp_wrapped_target_message_flow_handles_nested_responses, cdp_navigate_without_response_uses_event_fallback, live_browser_launch_new_page_goto_title_data_url
tests/stdlib_dispatch.rs: test_attrs=17 ignored=0 live_flag=False
  names=stdlib_dispatch_fs_read_file_routes_through_stdlib, stdlib_dispatch_fs_write_file_works, stdlib_dispatch_math_tan_now_works, backward_compat_db_memory_still_works, backward_compat_fs_exists_still_works, backward_compat_math_sqrt_still_works, backward_compat_log_info_still_works, backward_compat_time_now_still_works, backward_compat_json_parse_still_works, privacy_fs_write_file_with_secret_is_error, privacy_fs_write_file_with_private_is_error, privacy_log_info_with_private_is_error, privacy_log_info_with_redacted_is_ok, typeck_http_get_requires_legal_annotation, typeck_http_post_requires_legal_annotation, typeck_http_get_with_legal_is_ok, typeck_net_connect_requires_legal_annotation
```

### Contract facade tests

Command:

```bash
cargo test --test browser_contracts -- --nocapture
```

Relevant output:

```text
Finished `test` profile [unoptimized + debuginfo] target(s) in 0.73s
     Running tests/browser_contracts.rs (target/debug/deps/browser_contracts-2f7a036f448e9d74)

running 4 tests
test stdlib_browser_facade_reports_pipe_fail_closed ... ok
test stdlib_browser_facade_routes_contract_status ... ok
test browser_process_rejects_pipe_before_spawning_chrome ... ok
test stdlib_browser_tl_declares_phase3_contract_facade ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

The command also emitted pre-existing warnings (unused imports/variables, unexpected `cfg(feature = "real-ml")`, dead code); no failures.

### CDP pipe fail-closed unit test

Command:

```bash
cargo test test_connect_pipe_returns_error --lib -- --nocapture
```

Relevant output:

```text
Finished `test` profile [unoptimized + debuginfo] target(s) in 0.79s
     Running unittests src/lib.rs (target/debug/deps/tallow-2588f87a2704d35a)

running 1 test
[tallow] warning: CDP pipe transport not yet implemented on unix; use WebSocket transport (BrowserConfig::use_pipe = false)
test browser::cdp::tests::test_connect_pipe_returns_error ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6026 filtered out; finished in 0.00s
```

The command also emitted pre-existing warnings; no failures.

### Mock/non-live browser flow tests

Command:

```bash
TALLOW_RUN_BROWSER_LIVE_TESTS=0 cargo test --test browser_flow_runtime_integration -- --nocapture --test-threads=1
```

Relevant output:

```text
Finished `test` profile [unoptimized + debuginfo] target(s) in 0.76s
     Running tests/browser_flow_runtime_integration.rs (target/debug/deps/browser_flow_runtime_integration-b56494589e67b158)

running 5 tests
test cdp_navigate_without_response_uses_event_fallback ... ok
test cdp_new_page_navigate_title_flow_tracks_goto_path ... ok
test cdp_timeout_diagnostics_include_method_session_and_id ... ok
test cdp_wrapped_target_message_flow_handles_nested_responses ... ok
test live_browser_launch_new_page_goto_title_data_url ... skipping live browser test; set TALLOW_RUN_BROWSER_LIVE_TESTS=1 to enable
ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.43s
```

The command also emitted pre-existing warnings; no live browser was launched.

### Fetch/browser codegen boundary test

Command:

```bash
cargo test --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture
```

Relevant output:

```text
Finished `test` profile [unoptimized + debuginfo] target(s) in 0.87s
     Running tests/browser_codegen_integration.rs (target/debug/deps/browser_codegen_integration-a5c3cff743730279)

running 1 test
[tallow] compile error: function `main` makes network calls but has no @legal annotation
         All network-touching functions require @legal(basis: ..., purpose: "...").
test codegen_emits_fetch_declaration ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 19 filtered out; finished in 0.00s
```

The compile-error text is expected diagnostic output from the test fixture; the test passed. The command also emitted pre-existing warnings; no failures.

## Files changed

Only this assigned report file was modified:

- `docs/mega/phase3-browser-contracts-10agent/agent-02-contract-surface.md`
