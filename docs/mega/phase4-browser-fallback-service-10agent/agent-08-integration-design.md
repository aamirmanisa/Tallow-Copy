# Agent 08 — Integration design and smallest closure slice

Phase: `phase4-browser-fallback-service` — Browser fallback service, reason-coded routing, and budgets  
Role: `integration-design-smallest-closure-slice`  
Repo: `/mnt/Personal/Nixe`  
Mode: report-only; this pass wrote only this assigned report file and did not implement source/docs/artifact changes.

## Verdict

The narrowest safe Phase 4 closure slice should be a **pure local/non-live browser fallback planner/service boundary**, not live browser fallback execution.

The current repo already has the important ingredients Phase 4 should reuse rather than replace:

- `src/browser/route_model.rs` already models `D1..D5`, `T1..T4`, fallback chains, reason strings, estimated costs, budget classes, and budget guardrails.
- `src/browser/router.rs` already provides route tag normalization and T1/T2 KPI helpers.
- Phase 3 browser facade artifacts and `src/stdlib/browser.rs` already make live/browser fallback non-claims explicit.
- `scripts/run_tallow_request_plan.py` currently fails closed for non-`never` `browser_fallback`, HAR, screenshots, auth refs, external URLs by default, and extraction schema refs before network I/O.
- `tests/browser_contracts.rs` and `tests/browser_flow_runtime_integration.rs` provide non-live browser boundary regression coverage.

Therefore, the smallest serial plan is to add a deterministic planner that can answer: **would browser fallback be justified, what reason codes and budgets apply, which artifacts would be policy-requested, and why execution is blocked/planned locally without launching a browser?**

This slice should not claim production/live browser fallback readiness and should not try to close all of `BLK-008` or `BLK-015`. It can only advance them for local/non-live planning semantics. `BLK-011` remains grounded in the Phase 3 browser contract facade. `BLK-012` should remain unsupported/fail-closed for CDP pipe unless a separate explicit implementation phase proves otherwise.

## Smallest closure semantics

A Phase 4 PASS should mean only:

> Tallow has a local, deterministic browser fallback planner/service contract that emits reason-coded decisions, budget metadata, route tags, artifact policy hooks, and fail-closed live/pipe/session/capture outcomes without launching a live browser or touching external URLs.

It should **not** mean:

- live browser launch is production-ready;
- live external scraping/crawling is approved;
- screenshot/HAR/DOM capture is implemented for live targets;
- session/cookie reuse is safe with real credentials;
- vault-backed auth exists;
- production compliance/legal policy choices are complete;
- CDP pipe is implemented;
- benchmark/performance claims are proven;
- Windows support is included.

## Recommended serial integration plan

### Step 0 — preserve dirty-worktree caution

Before any serial integration, record scoped dirty state and stop if the intended files are actively being edited by another agent. This repo is already very dirty and many relevant files are untracked in this working tree.

Recommended preflight:

```bash
pwd
git status --short -- docs/mega/phase4-browser-fallback-service-10agent src/browser/route_model.rs src/browser/router.rs src/stdlib/browser.rs stdlib/browser.tl scripts/*browser* scripts/*fallback* tests/browser_*.rs tests/*browser* tests/*fallback* artifacts/phase4
```

### Step 1 — tests first: add non-live planner tests

Add a new test file:

- `tests/browser_fallback_service.rs`

Minimum test cases:

1. **No fallback when HTTP/static route is enough**
   - input: D2/T1-style target, no browser-required reason;
   - expected: `decision.status = not_needed`, `route_transport = T1`, no live gate.

2. **Reason-coded fallback is planned but non-live**
   - input: target requires JavaScript-rendered state or D5/full-capture-like field;
   - expected: reason codes include e.g. `requires_javascript` or `requires_rendered_dom`; selected/required transport reaches `T4`; `launch_allowed=false`; output says `blocked_live_browser_human_gate` or `planned_non_live_only`.

3. **Budget guardrail blocks/downgrades before any launch**
   - input: cheap budget with D5/T4 floor;
   - expected: budget metadata mirrors route model (`estimated_cost_microusd`, `budget_cap_microusd`, `budget_within_cap=false` if floor exceeds cap); no live launch.

4. **CDP pipe stays fail-closed**
   - input: policy requests pipe transport;
   - expected: reason/code includes `cdp_pipe_unsupported_fail_closed`; `launch_allowed=false`; WebSocket remains the only future transport path.

5. **Screenshot/HAR/DOM capture hooks are represented but blocked by policy**
   - input: artifact policy asks for screenshot/HAR/DOM snapshot;
   - expected: artifact hooks appear in decision, but status is blocked/fail-closed unless local/mock-only fixture mode explicitly allows metadata-only proof.

6. **Session/cookie handoff with credentials is blocked**
   - input: session reuse/auth/cookie handoff requested;
   - expected: `credentialed_session_human_gate` / `unsupported_auth_ref` and zero execution.

7. **Observability tags are complete**
   - expected: normalized route tags include `route_domain`, `route_depth`, `route_transport`, `route_budget`, `route_reason`, `route_fallback_chain`, `route_ladder`, `route_signature`.

These tests should not start a browser, open CDP, scrape external URLs, read secrets, or depend on network.

### Step 2 — implement the smallest pure planner module

Add exactly one core module:

- `src/browser/fallback.rs`

Minimal data model:

- `BrowserFallbackReasonCode`
  - examples: `requires_javascript`, `requires_rendered_dom`, `http_403`, `http_429`, `http_5xx`, `schema_completeness_gap`, `route_depth_d5`, `policy_requested_browser`, `cdp_pipe_unsupported_fail_closed`, `budget_exceeded`, `artifact_capture_blocked`, `credentialed_session_human_gate`.
- `BrowserFallbackArtifactPolicy`
  - metadata only: requested screenshot/HAR/DOM/body capture choices and whether each is allowed.
- `BrowserFallbackRequest`
  - target id/domain/url, fields, route policy/budget, HTTP outcome/error kind if present, browser/pipe/session/artifact policy knobs.
- `BrowserFallbackDecision`
  - status, reason codes, `RouteDecision` or normalized route tags, cost/budget fields, artifact hook status, non-live/live-gate status, and stop/next-action string.
- `plan_browser_fallback(request: &BrowserFallbackRequest) -> BrowserFallbackDecision`
  - pure function; no async; no process launch; no CDP; no network; no filesystem.

Reuse `src/browser/route_model.rs` rather than inventing a parallel routing ladder. The planner should call existing route functions and then add fallback-specific gates.

Update only:

- `src/browser/mod.rs` — `pub mod fallback;` and selected `pub use` exports.

### Step 3 — expose a non-live stdlib/status facade

Extend existing Phase 3 facade, not runtime execution:

- `src/stdlib/browser.rs`
  - add a status/manifest function such as `fallback_service_status` or `browser_fallback_service_status`;
  - report `planner_available=true`, `launches_browser=false`, `touches_network=false`, `claims_production_fallback_ready=false`, `cdp_pipe_status=unsupported_fail_closed`.
- `stdlib/browser.tl`
  - add matching structs/declarations.
- `tests/browser_contracts.rs`
  - add assertions that the new facade is routed and preserves non-live/non-production claims.

Do **not** wire this into live `Browser.launch`, `Page.goto`, or real request execution.

### Step 4 — optional sidecar script for artifacts only

Because the allowed scope includes `scripts/*browser*` and `scripts/*fallback*` but not `scripts/run_tallow_request_plan.py`, do not edit the Phase 2 runner in the smallest slice. If artifacts are needed, add a sidecar generator:

- `scripts/generate_browser_fallback_phase4_artifacts.py`

It should only emit deterministic local JSON from hard-coded/local fixture decisions or from a local fixture file. It must not launch a browser or fetch external URLs.

### Step 5 — generate Phase 4 artifacts

Recommended artifact packet:

- `artifacts/phase4/browser_fallback_service_manifest.json`
  - schema/version, planner status, non-claims, CDP pipe fail-closed status, live gate list.
- `artifacts/phase4/browser_fallback_decision_cases.json`
  - deterministic planner fixtures covering no-fallback, JS-required, budget-exceeded, pipe-blocked, artifact-blocked, credentialed-session-blocked.
- `artifacts/phase4/browser_fallback_boundary_report.json`
  - explicit fail-closed report for live browser launch, external URL execution, CDP pipe, HAR/screenshot/DOM capture, session/cookie reuse, auth refs.
- `artifacts/phase4/artifact_manifest.json`
  - byte sizes and SHA-256 hashes of final artifact files.

All artifacts should include `claims_live_browser_ready=false` and `claims_production_fallback_ready=false` or equivalent fields.

### Step 6 — docs/status updates after gates only

Add or update only after tests/artifacts pass:

- `docs/operations/browser-fallback-service.md`
  - local/non-live usage and non-claims;
  - reason code list;
  - budget fields;
  - stop conditions and human gates.
- `docs/browser-specs.md`
  - small Phase 4 addendum; do not imply production readiness.
- `docs/mega/phase4-browser-fallback-service-10agent/final-integration-report.md`
  - serial integration summary after implementation.
- Shared status files (`.hermes/project-memory.md`, blocker register, capability matrix, execution log) only after independent QA PASS.

## QA / required gates

Minimum gate sequence after serial implementation:

```bash
cargo test --test browser_fallback_service -- --nocapture
cargo test --test browser_contracts -- --nocapture
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture
cargo check
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
python3 -m json.tool artifacts/phase4/browser_fallback_service_manifest.json >/dev/null
python3 -m json.tool artifacts/phase4/browser_fallback_decision_cases.json >/dev/null
python3 -m json.tool artifacts/phase4/browser_fallback_boundary_report.json >/dev/null
python3 -m json.tool artifacts/phase4/artifact_manifest.json >/dev/null
```

Artifact integrity gate:

```bash
python3 - <<'PY'
import hashlib, json
from pathlib import Path
repo = Path('/mnt/Personal/Nixe')
manifest = json.loads((repo/'artifacts/phase4/artifact_manifest.json').read_text())
for item in manifest['items']:
    data = (repo/item['path']).read_bytes()
    assert len(data) == item['bytes'], item['path']
    assert hashlib.sha256(data).hexdigest() == item['sha256'], item['path']
    json.loads(data.decode('utf-8'))
print('phase4 artifact manifest integrity ok')
PY
```

Independent QA should additionally confirm:

- no `TALLOW_RUN_BROWSER_LIVE_TESTS=1` use;
- no live external URLs fetched;
- no browser process spawned;
- no screenshot/HAR/DOM live capture files produced;
- no secrets/vault/cookie/session material read;
- no production compliance status overclaim;
- status docs preserve the local/non-live boundary.

## Rollback plan

If the serial slice fails, rollback should be small:

1. Remove `src/browser/fallback.rs` and its `src/browser/mod.rs` export.
2. Revert the Phase 4 additions to `src/stdlib/browser.rs` and `stdlib/browser.tl`.
3. Remove `tests/browser_fallback_service.rs` and Phase 4-only additions in `tests/browser_contracts.rs`.
4. Remove `scripts/generate_browser_fallback_phase4_artifacts.py` if added.
5. Remove `artifacts/phase4/**` generated in the failed slice.
6. Remove or mark draft docs/status updates that claimed Phase 4 acceptance.
7. Leave Phase 2/3 accepted artifacts unchanged.

## Stop conditions / do-not-cross lines

Stop instead of implementing if closure requires any of these:

- live browser launch;
- live external website scrape/crawl;
- real HAR/screenshot/DOM capture against a live target;
- real credentials, cookies, session handoff, or vault/auth resolver;
- CDP pipe implementation beyond explicit fail-closed status;
- editing disallowed files such as the current Phase 2 runner unless the allowed scope is explicitly expanded;
- production compliance/legal policy choices;
- deployment, paid services, destructive data changes, or Windows work;
- changing shared status files before required gates and independent QA pass.

## Blocker impact if this slice passes

- `BLK-008`: advances only for local/non-live request-plan/browser-fallback planning semantics. It should remain open/partial for live execution, auth, production compliance, and full runtime integration.
- `BLK-011`: remains supported by the Phase 3 browser stdlib facade; Phase 4 may extend it with planner status but should not reopen live browser claims.
- `BLK-012`: remains closed/reclassified as unsupported fail-closed for CDP pipe; do not implement pipe in this slice.
- `BLK-015`: advances only for local fail-closed policy hooks and non-claim documentation; production compliance remains Phase 9/human-gated.

## Commands run in this Agent 08 pass

### 1. Scoped repo/status check

Command:

```bash
pwd && git status --short -- docs/mega/phase4-browser-fallback-service-10agent src/browser/route_model.rs src/browser/router.rs src/stdlib/browser.rs stdlib/browser.tl scripts/run_tallow_request_plan.py tests/browser_contracts.rs tests/browser_flow_runtime_integration.rs tests/test_phase2_request_plan_runner.py artifacts/phase4
```

Output:

```text
/mnt/Personal/Nixe
 M stdlib/browser.tl
?? docs/mega/phase4-browser-fallback-service-10agent/
?? scripts/run_tallow_request_plan.py
?? src/browser/route_model.rs
?? src/browser/router.rs
?? src/stdlib/browser.rs
?? tests/browser_contracts.rs
?? tests/browser_flow_runtime_integration.rs
?? tests/test_phase2_request_plan_runner.py
```

### 2. Existing file/semantic presence check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
paths = [
    'src/browser/route_model.rs',
    'src/browser/router.rs',
    'src/stdlib/browser.rs',
    'stdlib/browser.tl',
    'scripts/run_tallow_request_plan.py',
    'tests/browser_contracts.rs',
    'tests/browser_flow_runtime_integration.rs',
    'tests/test_phase2_request_plan_runner.py',
    'artifacts/phase3/browser_surface_manifest.json',
    'artifacts/phase3/browser_pipe_fallback_boundary_report.json',
]
for rel in paths:
    p = root / rel
    print(f'exists {rel}: {p.exists()} bytes={p.stat().st_size if p.exists() else "missing"}')
route = (root/'src/browser/route_model.rs').read_text(encoding='utf-8')
runner = (root/'scripts/run_tallow_request_plan.py').read_text(encoding='utf-8')
flow = (root/'tests/browser_flow_runtime_integration.rs').read_text(encoding='utf-8')
print('route_has_transport_classes', all(token in route for token in ['T1ApiHttp','T2StaticHttp','T3RenderedHttp','T4Browser']))
print('route_has_budget_guardrails', 'enforce_budget_guardrails' in route and 'budget_guardrail_depth_floor_exceeds_budget_cap' in route)
print('route_has_reason_tags', 'route_reason' in route and 'route_fallback_chain' in route and 'route_signature' in route)
print('runner_rejects_browser_fallback', 'unsupported_browser_fallback' in runner and 'browser fallback runtime is not implemented in phase2 runner' in runner)
print('runner_rejects_har_screenshot', 'artifact_policy.har' in runner and 'artifact_policy.screenshots' in runner)
print('flow_live_guard', 'TALLOW_RUN_BROWSER_LIVE_TESTS' in flow)
PY
```

Output:

```text
exists src/browser/route_model.rs: True bytes=40522
exists src/browser/router.rs: True bytes=5633
exists src/stdlib/browser.rs: True bytes=9160
exists stdlib/browser.tl: True bytes=59008
exists scripts/run_tallow_request_plan.py: True bytes=52259
exists tests/browser_contracts.rs: True bytes=5228
exists tests/browser_flow_runtime_integration.rs: True bytes=16360
exists tests/test_phase2_request_plan_runner.py: True bytes=24578
exists artifacts/phase3/browser_surface_manifest.json: True bytes=2570
exists artifacts/phase3/browser_pipe_fallback_boundary_report.json: True bytes=1312
route_has_transport_classes True
route_has_budget_guardrails True
route_has_reason_tags True
runner_rejects_browser_fallback True
runner_rejects_har_screenshot True
flow_live_guard True
```

### 3. Existing fail-closed request-plan runner test

Command:

```bash
python3 -B -m unittest tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests -v
```

Output:

```text
test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests) ... ok

----------------------------------------------------------------------
Ran 1 test in 0.503s

OK
```

### 4. Existing browser contract test

Command:

```bash
cargo test --test browser_contracts -- --nocapture
```

Output summary:

```text
Finished `test` profile [unoptimized + debuginfo] target(s) in 0.24s
     Running tests/browser_contracts.rs (target/debug/deps/browser_contracts-2f7a036f448e9d74)

running 4 tests
test stdlib_browser_facade_reports_pipe_fail_closed ... ok
test stdlib_browser_facade_routes_contract_status ... ok
test browser_process_rejects_pipe_before_spawning_chrome ... ok
test stdlib_browser_tl_declares_phase3_contract_facade ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

The full Cargo output also included existing warnings from the dirty workspace; I did not change source to address unrelated warnings in this report-only pass.

## Issues / caveats

- The worktree is very dirty and relevant Phase 2/3 files appear untracked or modified in this checkout; do not overwrite unrelated work.
- I did not run live browser launch, live external scraping, HAR/screenshot/DOM capture, secrets, deploys, destructive actions, paid actions, or Windows work.
- I did not implement the proposed planner. This report is the requested integration design and closure-slice recommendation only.
