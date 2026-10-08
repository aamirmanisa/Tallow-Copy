# Agent 02 — Contract/schema/API surface audit for Phase 4 browser fallback service

Phase: `phase4-browser-fallback-service`  
Repo: `/mnt/Personal/Nixe`  
Agent: report-only Agent 02  
Output: `docs/mega/phase4-browser-fallback-service-10agent/agent-02-contract-surface.md`

## Scope and constraints followed

- Inspected existing browser facade, target/request-plan browser fallback fields, fail-closed CDP pipe declarations, and local/mock request-plan behavior.
- Ran only read-only/safe local commands and tests. No browser was launched, no live external scraping/capture was performed, and no secrets/deploys/destructive actions were used.
- Created/modified exactly this assigned report file.

## Executive findings

1. **Phase 3 already provides a non-live browser contract facade.** `src/stdlib/browser.rs` exposes `surface_manifest`, `pipe_transport_status`, and `fallback_boundary`; `stdlib/browser.tl` declares the corresponding structs/functions; `tests/browser_contracts.rs` verifies facade routing and CDP pipe fail-closed behavior.
2. **Existing target/request-plan contracts already contain minimal browser fallback fields**, but they are not a Phase 4 decision/service contract. Current `browser_fallback` has `mode`, `reasons`, and `max_fallbacks_per_domain`; `policy.cost_budget` is only typed as a generic object; request plans preserve metadata, and the runner fails closed for `browser_fallback.mode` other than absent/`never`.
3. **CDP pipe is explicitly fail-closed before browser spawn.** `src/browser/process.rs` returns an error when `BrowserConfig.use_pipe=true`; `src/browser/cdp.rs::connect_pipe` returns not-implemented/not-available errors. `cargo test --test browser_contracts -- --nocapture` passed locally.
4. **There is no explicit Phase 4 fallback decision shape yet.** Missing pieces are: reason-coded decision output, budget accounting, artifact-policy hook statuses, live-policy refusal fields, and a single pipe status object embedded into fallback reports.
5. **Important allowed-scope mismatch:** the canonical JSON schema and the current request-plan builder/runner live at `schemas/tallow/target-manifest-v2.schema.json`, `scripts/build_tallow_request_plan.py`, and `scripts/run_tallow_request_plan.py`. The Phase 4 allowed future serial-integration scope does **not** include `schemas/**`, `configs/**`, or these two script names unless new `*browser*`/`*fallback*` scripts are added. Therefore, Phase 4 can define/verify a local non-live browser fallback planner/facade inside allowed scope, but changing the canonical target/request-plan schema or current runner behavior requires explicit scope expansion.

## Existing contract/API surface audited

### 1. Browser stdlib facade (`src/stdlib/browser.rs`, `stdlib/browser.tl`)

Current Rust facade constants and dispatch:

- `SURFACE_SCHEMA_VERSION = "tallow.browser_surface_manifest.v1"`
- `surface_manifest` / `browser_surface_manifest`
- `pipe_transport_status` / `browser_pipe_transport_status`
- `fallback_boundary` / `browser_fallback_boundary`

Current facade structs/fields from `stdlib/browser.tl`:

- `BrowserSurfaceEntry`
  - `name: String`
  - `category: String`
  - `status: String`
  - `transport: String`
  - `requires_live_gate: bool`
  - `fail_closed: bool`
  - `evidence: String`
- `BrowserSurfaceManifest`
  - `schema_version: String`
  - `phase: String`
  - `completion_boundary: String`
  - `claims_live_browser_ready: bool`
  - `claims_production_fallback_ready: bool`
  - `non_claim: String`
  - `entries: []BrowserSurfaceEntry`
- `BrowserPipeTransportStatus`
  - `transport: String`
  - `status: String`
  - `rejects_before_launch: bool`
  - `opens_debug_port: bool`
  - `launches_browser: bool`
  - `claims_lower_latency: bool`
  - `operator_action: String`
  - `evidence: String`
- `BrowserFallbackBoundary`
  - `status: String`
  - `mock_cdp_navigation_event_fallback_tested: bool`
  - `http_to_live_browser_fallback_ready: bool`
  - `claims_production_fallback_ready: bool`
  - `allowed_phase3_proof: String`
  - `human_gate: String`

Assessment:

- Good Phase 3 boundary: non-live, explicit non-claims, and fail-closed fields are present.
- Phase 4 needs additional structs rather than overloading `BrowserFallbackBoundary`: a decision/result contract, budget contract, artifact hook status contract, live refusal contract, and planner/report contract.

### 2. Phase 3 machine-readable artifacts

`artifacts/phase3/browser_surface_manifest.json` already records:

- `claims_live_browser_ready: false`
- `claims_production_fallback_ready: false`
- `request_plan.browser_fallback` entry with status `unsupported_fail_closed_for_live_execution`
- `cdp.pipe` entry with status `unsupported_fail_closed`

`artifacts/phase3/browser_pipe_fallback_boundary_report.json` records:

- `pipe_transport.status: unsupported_fail_closed`
- `pipe_transport.rejects_before_launch: true`
- `pipe_transport.opens_debug_port: false`
- `pipe_transport.launches_browser: false`
- `fallback_boundary.status: unsupported_fail_closed_for_live_execution`
- `fallback_boundary.http_to_live_browser_fallback_ready: false`
- `fallback_boundary.claims_production_fallback_ready: false`

Assessment:

- These artifacts should be treated as the Phase 3 baseline for Phase 4 compatibility.
- Phase 4 artifact schemas should use new `tallow.browser_fallback_*` schema tags and continue to carry the Phase 3 non-claim booleans.

### 3. Target manifest schema (`schemas/tallow/target-manifest-v2.schema.json`)

Current `browserFallback` definition:

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["mode"],
  "properties": {
    "mode": {"type": "string", "enum": ["never", "reasoned", "always"]},
    "reasons": {
      "type": "array",
      "items": {
        "type": "string",
        "enum": [
          "requires_javascript",
          "http_failed",
          "blocked_by_policy",
          "extraction_failed",
          "manual"
        ]
      },
      "uniqueItems": true
    },
    "max_fallbacks_per_domain": {"type": "integer", "minimum": 0}
  }
}
```

Current `artifactPolicy` definition:

```json
{
  "type": "object",
  "additionalProperties": false,
  "properties": {
    "capture_body": {"type": "string", "enum": ["none", "redacted", "full"]},
    "screenshots": {"type": "string", "enum": ["never", "on_fallback_failure", "always"]},
    "har": {"type": "string", "enum": ["never", "on_fallback_failure", "always"]},
    "response_snippet_bytes": {"type": "integer", "minimum": 0}
  }
}
```

Current budget surface:

- `policy.cost_budget` exists, but schema only says `{ "type": "object" }`.
- Example config uses:
  - `max_browser_fallbacks: 10`
  - `max_run_seconds: 300`

Assessment:

- Existing reason codes are a good seed but too coarse for Phase 4 service decisions.
- Budget is not contract-defined. Phase 4 should not rely on untyped `policy.cost_budget` alone unless schema scope is expanded later.
- `mode: "always"` exists in schema, but current local runner refuses browser fallback execution. Phase 4 planner should treat `always` as a planning input but still refuse live execution by default.

### 4. Request-plan builder/runner scripts

`build_tallow_request_plan.py`:

- Preserves `browser_fallback`, `artifact_policy`, and `retry` from defaults/target onto each request.
- Produces `schema_version: "tallow.request_plan.v1"`.
- Includes `legacy_http_batch.compatible` and `blocked_reasons`.
- Marks status boundary: request plan preserves metadata; legacy TL output is not full runtime proof.

`run_tallow_request_plan.py`:

- Validates `schema_version == "tallow.request_plan.v1"`.
- Rejects `browser_fallback.mode` when mode is not absent/`never` with:
  - field: `browser_fallback.mode`
  - code: `unsupported_browser_fallback`
  - reason: `browser fallback runtime is not implemented in phase2 runner`
- Rejects screenshot/HAR artifact policy hooks when not `never` with `unsupported_artifact_policy`.
- Supports local/mock HTTP only by default; external network in local scope is refused with `external_network_disabled`.
- Has `--network-scope live`, but live execution is disabled unless `--live-policy-preflight` is used; live preflight performs zero I/O and checks source manifest allowlist/denylist/robots/rate-limit/compliance.

Assessment:

- Current runner already has useful refusal codes and report rows, but the current scripts are outside Phase 4 allowed future touch scope by name.
- Phase 4 should either:
  1. add a separate allowed script such as `scripts/browser_fallback_contract_probe.py`, or
  2. request explicit scope expansion to edit `scripts/run_tallow_request_plan.py` and schema files.

### 5. CDP transport surface (`src/browser/process.rs`, `src/browser/cdp.rs`)

`src/browser/process.rs`:

- `BrowserConfig.use_pipe` defaults to `false`.
- `BrowserProcess::launch` returns an error before spawning Chrome when `config.use_pipe` is true:
  - `remote-debugging-pipe is configured, but pipe CDP transport is not yet implemented; set browser.use_pipe=false`

`src/browser/cdp.rs`:

- Defines `TransportMode::{WebSocket, Pipe}`.
- `CdpClient::connect_pipe` returns a clear not-implemented/not-available error.
- `is_pipe_transport()` and `transport_mode()` exist.

Important terminology note:

- `CdpClient::send_command_internal` has an internal fallback from flattened session command to `Target.sendMessageToTarget` on timeout. That is **CDP command routing fallback**, not browser fallback service routing. Phase 4 docs/tests should avoid conflating this with HTTP-to-browser fallback decisions.

## Gaps for Phase 4 contract closure

| Gap | Current state | Phase 4 need |
|---|---|---|
| Decision schema | Only `BrowserFallbackBoundary` and target `browser_fallback` config exist | `BrowserFallbackDecision` with deterministic status, reason codes, budget status, artifact hook statuses, live refusal, pipe status |
| Reason code vocabulary | `requires_javascript`, `http_failed`, `blocked_by_policy`, `extraction_failed`, `manual` | Add refusal/budget/artifact/live/transport codes while preserving existing seed codes |
| Budget model | `max_fallbacks_per_domain` plus untyped `policy.cost_budget` | Explicit per-run/per-domain/per-request fields, consumed/remaining counters, fail-closed `budget_exhausted` status |
| Artifact policy hooks | Target schema has desired policy values; runner refuses HAR/screenshot | Explicit hook status: requested, allowed, blocked reason, redaction status, files emitted (none in non-live planner) |
| Live-policy refusal | Runner has `external_network_disabled` and `live_execution_disabled`; facade only has `human_gate` string | Structured `BrowserLivePolicyRefusal` embedded in every decision/report |
| Pipe status in fallback reports | Separate Phase 3 pipe status exists | Embed pipe status in Phase 4 planner/report and assert `rejects_before_launch=true`, `launches_browser=false` |
| Allowed-scope alignment | Canonical schema/runner files are outside Phase 4 allowed scope | Keep Phase 4 implementation in `src/browser/**`, `src/stdlib/browser.rs`, `stdlib/browser.tl`, `tests/browser_*.rs`, `docs/browser-*.md`, `docs/operations/**browser**`, `artifacts/phase4/**`, and optional `scripts/*browser*`/`scripts/*fallback*` |

## Proposed explicit Phase 4 contract shape

The following is a recommended contract shape, not an implementation.

### Schema/version tags

- `tallow.browser_fallback_contract.v1`
- `tallow.browser_fallback_decision.v1`
- `tallow.browser_fallback_plan_report.v1`
- Keep existing `tallow.browser_surface_manifest.v1` for Phase 3 compatibility.

### Core structs to add to `stdlib/browser.tl`

```tl
struct BrowserFallbackReason {
    code:        String,  // enum by convention in Phase 4
    source:      String,  // config | http_result | extraction | policy | budget | artifact_policy | transport | operator
    severity:    String,  // info | warning | fatal
    message:     String,
}

struct BrowserFallbackBudget {
    max_fallbacks_per_run:        i64,
    max_fallbacks_per_domain:     i64,
    max_browser_seconds_per_run:  i64,
    max_browser_seconds_per_item: i64,
    max_artifact_bytes_per_run:   i64,
    consumed_fallbacks_run:       i64,
    consumed_fallbacks_domain:    i64,
    remaining_fallbacks_run:      i64,
    remaining_fallbacks_domain:   i64,
    status:                      String, // within_budget | exhausted | disabled
}

struct BrowserArtifactHookStatus {
    capture_body:            String, // none | redacted | full
    capture_body_status:     String, // allowed | blocked | not_requested
    screenshots:             String, // never | on_fallback_failure | always
    screenshots_status:      String, // blocked_non_live | allowed | not_requested
    har:                     String,
    har_status:              String, // blocked_non_live | allowed | not_requested
    response_snippet_bytes:  i64,
    redaction_status:        String, // required | passed | not_applicable
    artifact_manifest_hook:  String, // required | not_required
}

struct BrowserLivePolicyRefusal {
    live_requested:       bool,
    live_allowed:         bool,
    network_scope:        String, // local | live_preflight | live_execution
    human_gate_required:  bool,
    refusal_code:         String, // live_execution_disabled | external_network_disabled | approval_required | policy_denied
    refusal_message:      String,
}

struct BrowserFallbackDecision {
    schema_version:           String,
    phase:                    String,
    target_id:                String,
    url_host:                 String,
    input_mode:               String, // never | reasoned | always
    decision:                 String, // stay_http | plan_browser_non_live | refuse_browser | blocked
    status:                   String, // planned_non_live | refused_fail_closed | budget_exhausted | artifact_policy_blocked | policy_blocked
    triggered_reason_codes:   []String,
    reasons:                  []BrowserFallbackReason,
    budget:                   BrowserFallbackBudget,
    artifact_policy:          BrowserArtifactHookStatus,
    live_policy_refusal:      BrowserLivePolicyRefusal,
    pipe_transport_status:    BrowserPipeTransportStatus,
    claims_live_browser_ready: bool,
    claims_production_fallback_ready: bool,
}

struct BrowserFallbackPlanReport {
    schema_version:                    String,
    phase:                             String,
    completion_boundary:               String,
    passed:                            bool,
    dry_run:                           bool,
    decisions:                         []BrowserFallbackDecision,
    claims_live_browser_ready:         bool,
    claims_production_fallback_ready:  bool,
    non_claim:                         String,
}
```

### Recommended reason/refusal codes

Preserve existing target-manifest reason codes:

- `requires_javascript`
- `http_failed`
- `blocked_by_policy`
- `extraction_failed`
- `manual`

Add Phase 4 decision/refusal/budget codes:

- `mode_never`
- `mode_always_non_live_only`
- `unsupported_mode`
- `external_network_disabled`
- `live_execution_disabled`
- `human_gate_required`
- `approval_required`
- `budget_exhausted`
- `max_fallbacks_per_domain_exceeded`
- `max_fallbacks_per_run_exceeded`
- `artifact_policy_disallowed`
- `har_blocked_non_live`
- `screenshot_blocked_non_live`
- `pipe_transport_unsupported`
- `auth_required_unsupported`
- `extraction_schema_unwired`

### Recommended decision/status semantics

- `mode=never` -> `decision=stay_http`, `status=refused_fail_closed` if browser was requested by a reason.
- `mode=reasoned` with no triggered reason -> `decision=stay_http`, `status=planned_non_live`.
- `mode=reasoned` with triggered reason and budget available -> `decision=plan_browser_non_live`, but `live_policy_refusal.live_allowed=false`; no browser launch.
- `mode=always` -> `decision=plan_browser_non_live`, but fail closed for live execution by default; include `mode_always_non_live_only` and `live_execution_disabled`.
- Budget exhausted -> `decision=blocked`, `status=budget_exhausted`, no artifacts beyond redacted report.
- Screenshot/HAR desired in non-live Phase 4 -> hook status `blocked_non_live`, not a silent pass.
- Pipe transport requested/observed -> `pipe_transport_status.status=unsupported_fail_closed`, `launches_browser=false`, `rejects_before_launch=true`.

## Exact files recommended for future serial integration inside allowed scope

Primary contract/planner files:

1. `src/browser/fallback.rs` — new pure local/non-live planner and structs; no Chrome launch, no network I/O.
2. `src/browser/mod.rs` — export `fallback` module and public planner structs.
3. `src/stdlib/browser.rs` — add facade schema/version constants and zero-I/O dispatch functions, for example:
   - `fallback_contract` / `browser_fallback_contract`
   - `fallback_decision_contract` / `browser_fallback_decision_contract`
   - `fallback_plan_report_contract` / `browser_fallback_plan_report_contract`
4. `stdlib/browser.tl` — declare Phase 4 structs and facade functions.

Tests inside allowed scope:

5. `tests/browser_contracts.rs` — extend existing facade tests to assert Phase 4 functions/fields and preserve Phase 3 booleans.
6. `tests/browser_fallback_contracts.rs` — add pure planner tests for reason codes, budgets, artifact hook statuses, live refusal, and pipe status.
7. Optional: `tests/browser_fallback_plan.rs` or `tests/browser_fallback_service.rs` if the planner grows beyond simple contract metadata.

Docs/artifacts inside allowed scope:

8. `docs/browser-specs.md` — add Phase 4 non-live fallback planner section and non-claims.
9. `docs/operations/browser-fallback-service.md` — operator-facing contract and refusal semantics.
10. `docs/mega/phase4-browser-fallback-service-10agent/*` — integration and QA reports.
11. `artifacts/phase4/browser_fallback_contract.json`
12. `artifacts/phase4/browser_fallback_plan_report.json`
13. `artifacts/phase4/browser_pipe_fallback_boundary_report.json` if Phase 4 emits a refreshed artifact.

Optional allowed script:

14. `scripts/browser_fallback_contract_probe.py` or `scripts/fallback_contract_probe.py` — generate Phase 4 artifact JSON from stdlib/planner without modifying current Phase 2 request-plan runner.

## Files that are relevant but outside current allowed integration scope

Do **not** touch these in Phase 4 serial integration unless the orchestrator expands scope:

- `schemas/tallow/target-manifest-v2.schema.json`
- `configs/tallow/targets.v2.example.json`
- `scripts/build_tallow_request_plan.py`
- `scripts/run_tallow_request_plan.py`
- `tests/test_phase2_request_plan_builder.py`
- `tests/test_phase2_request_plan_runner.py`
- `src/stdlib/mod.rs` if new struct method dispatch requires registration beyond current browser structs; current allowed list did not include this file.

Potential blocker: if Phase 4 acceptance requires canonical target-manifest/request-plan schema evolution rather than a browser-local/facade contract, scope expansion is required.

## Recommended tests to add

All tests should be non-live and zero external I/O.

1. `tests/browser_fallback_contracts.rs::fallback_contract_declares_schema_and_non_claims`
   - Assert schema tags and `claims_live_browser_ready=false`, `claims_production_fallback_ready=false`.
2. `tests/browser_fallback_contracts.rs::reasoned_requires_javascript_plans_non_live_and_refuses_live`
   - Input: `mode=reasoned`, reason `requires_javascript`, local budget available.
   - Expect: `decision=plan_browser_non_live`, `live_policy_refusal.live_allowed=false`, `refusal_code=live_execution_disabled`.
3. `tests/browser_fallback_contracts.rs::mode_never_stays_http_and_records_reason`
   - Expect: `decision=stay_http`, reason `mode_never`, no browser launch fields.
4. `tests/browser_fallback_contracts.rs::budget_exhausted_blocks_fallback`
   - Input consumed fallback count at max.
   - Expect: `status=budget_exhausted`, `decision=blocked`.
5. `tests/browser_fallback_contracts.rs::artifact_policy_hooks_block_har_and_screenshot_non_live`
   - Input artifact policy `screenshots=on_fallback_failure`, `har=on_fallback_failure`.
   - Expect hook statuses `blocked_non_live`, no capture files.
6. `tests/browser_fallback_contracts.rs::pipe_status_embedded_and_fail_closed`
   - Expect `rejects_before_launch=true`, `opens_debug_port=false`, `launches_browser=false`, `status=unsupported_fail_closed`.
7. Extend `tests/browser_contracts.rs::stdlib_browser_tl_declares_phase3_contract_facade`
   - Add Phase 4 facade declarations.
8. Optional safe script test if script added:
   - `python3 scripts/browser_fallback_contract_probe.py --output artifacts/phase4/browser_fallback_contract.json --dry-run`

## Validation performed by this agent

### Command 1

```bash
pwd

git status --short -- docs/mega/phase4-browser-fallback-service-10agent/agent-02-contract-surface.md src/stdlib/browser.rs stdlib/browser.tl src/browser/process.rs src/browser/cdp.rs schemas/tallow/target-manifest-v2.schema.json scripts/build_tallow_request_plan.py scripts/run_tallow_request_plan.py tests/browser_contracts.rs tests/test_phase2_request_plan_runner.py

python3 - <<'PY'
import json
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
schema = json.loads((root/'schemas/tallow/target-manifest-v2.schema.json').read_text())
print('schema_version_const=', schema['properties']['schema_version']['const'])
print('browserFallback=', json.dumps(schema['$defs']['browserFallback'], sort_keys=True))
print('artifactPolicy=', json.dumps(schema['$defs']['artifactPolicy'], sort_keys=True))
print('policy_cost_budget_type=', schema['$defs']['policy']['properties']['cost_budget']['type'])
stdlib = (root/'src/stdlib/browser.rs').read_text()
for needle in ['tallow.browser_surface_manifest.v1','claims_live_browser_ready','claims_production_fallback_ready','unsupported_fail_closed_for_live_execution','mock_cdp_navigation_event_fallback_tested','http_to_live_browser_fallback_ready','human_gate','rejects_before_launch','opens_debug_port','launches_browser']:
    print(f'{needle}=', needle in stdlib)
PY
```

Output:

```text
/mnt/Personal/Nixe
 M src/browser/cdp.rs
 M src/browser/process.rs
 M stdlib/browser.tl
?? schemas/tallow/target-manifest-v2.schema.json
?? scripts/build_tallow_request_plan.py
?? scripts/run_tallow_request_plan.py
?? src/stdlib/browser.rs
?? tests/browser_contracts.rs
?? tests/test_phase2_request_plan_runner.py
schema_version_const= tallow.target_manifest.v2
browserFallback= {"additionalProperties": false, "properties": {"max_fallbacks_per_domain": {"minimum": 0, "type": "integer"}, "mode": {"enum": ["never", "reasoned", "always"], "type": "string"}, "reasons": {"items": {"enum": ["requires_javascript", "http_failed", "blocked_by_policy", "extraction_failed", "manual"], "type": "string"}, "type": "array", "uniqueItems": true}}, "required": ["mode"], "type": "object"}
artifactPolicy= {"additionalProperties": false, "properties": {"capture_body": {"enum": ["none", "redacted", "full"], "type": "string"}, "har": {"enum": ["never", "on_fallback_failure", "always"], "type": "string"}, "response_snippet_bytes": {"minimum": 0, "type": "integer"}, "screenshots": {"enum": ["never", "on_fallback_failure", "always"], "type": "string"}}, "type": "object"}
policy_cost_budget_type= object
tallow.browser_surface_manifest.v1= True
claims_live_browser_ready= True
claims_production_fallback_ready= True
unsupported_fail_closed_for_live_execution= True
mock_cdp_navigation_event_fallback_tested= True
http_to_live_browser_fallback_ready= True
human_gate= True
rejects_before_launch= True
opens_debug_port= True
launches_browser= True
```

### Command 2

```bash
cargo test --test browser_contracts -- --nocapture
```

Output excerpt (full command completed with exit code 0; warnings omitted here are pre-existing compiler warnings from unrelated modules):

```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.26s
     Running tests/browser_contracts.rs (target/debug/deps/browser_contracts-2f7a036f448e9d74)

running 4 tests
test stdlib_browser_facade_reports_pipe_fail_closed ... ok
test stdlib_browser_facade_routes_contract_status ... ok
test browser_process_rejects_pipe_before_spawning_chrome ... ok
test stdlib_browser_tl_declares_phase3_contract_facade ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### Command 3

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

## Issues encountered

- The worktree is intentionally very dirty; relevant files inspected include tracked modifications and untracked Phase 2/3 contract files. I did not revert or modify any shared source/docs.
- `cargo test --test browser_contracts -- --nocapture` emitted many existing warnings from unrelated modules, but the browser contract test passed.
- Current Phase 4 allowed scope is narrower than the canonical schema/request-plan files that define `browser_fallback`; if integration needs to alter those canonical contracts, the orchestrator must expand scope.

## Bottom-line recommendation

Implement Phase 4 as a **pure local/non-live browser fallback planner contract** first, inside `src/browser/fallback.rs` plus the existing browser stdlib facade. It should output reason-coded `BrowserFallbackDecision`/`BrowserFallbackPlanReport` values with explicit budgets, artifact hook statuses, live refusal fields, and embedded fail-closed pipe status. Do not modify current request-plan schema/runner unless scope is expanded; instead, add allowed browser/fallback-specific tests and artifact generation under `tests/browser_*.rs`, `scripts/*browser*` or `scripts/*fallback*`, and `artifacts/phase4/**`.
