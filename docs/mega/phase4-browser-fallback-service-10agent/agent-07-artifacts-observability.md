# Agent 07 — Artifacts / Observability / Reporting Audit

Phase: `phase4-browser-fallback-service`  
Role: report-only audit for Phase 4 browser fallback service artifacts, observability, reporting, metrics, and integrity checks.

## Scope and safety boundary

- Inspected only local repository files and local metadata relevant to Phase 4 reporting design.
- Did **not** launch a browser.
- Did **not** scrape/crawl external websites.
- Did **not** capture HAR, screenshots, live DOM, cookies, credentials, or secrets.
- Did **not** implement code or edit shared source/docs.
- Wrote exactly this assigned report: `docs/mega/phase4-browser-fallback-service-10agent/agent-07-artifacts-observability.md`.

## Commands and outputs

### Command 1 — audited relevant file inventory and artifact directory state

```bash
python3 - <<'PY'
from pathlib import Path
import hashlib
root = Path('/mnt/Personal/Nixe')
paths = [
    'docs/mega/phase4-browser-fallback-service-10agent/README.md',
    'docs/mega/phase4-browser-fallback-service-10agent/preflight-git-status-short.txt',
    'docs/mega/phase2-completion-10agent/agent-04-browser-fallback.md',
    'docs/browser-specs.md',
    'src/stdlib/browser.rs',
    'stdlib/browser.tl',
    'src/browser/route_model.rs',
    'src/browser/router.rs',
    'src/browser/dual_mode.rs',
    'src/browser/process.rs',
    'src/browser/pool.rs',
    'tests/browser_contracts.rs',
    'tests/browser_flow_runtime_integration.rs',
]
print('FILE_AUDIT')
for rel in paths:
    p = root / rel
    if not p.exists():
        print(f'{rel}: MISSING')
        continue
    data = p.read_bytes()
    text = data.decode('utf-8', errors='replace')
    print(f'{rel}: lines={text.count(chr(10))+1 if text else 0} bytes={len(data)} sha256={hashlib.sha256(data).hexdigest()}')
print('\nARTIFACTS_PHASE4')
phase4 = root / 'artifacts/phase4'
if not phase4.exists():
    print('artifacts/phase4: MISSING')
else:
    entries = sorted([p.relative_to(root).as_posix() for p in phase4.rglob('*') if p.is_file()])
    print(f'file_count={len(entries)}')
    for rel in entries[:50]: print(rel)
print('\nASSIGNED_REPORT_EXISTS')
report = root / 'docs/mega/phase4-browser-fallback-service-10agent/agent-07-artifacts-observability.md'
print(report.exists())
PY
```

Output:

```text
FILE_AUDIT
docs/mega/phase4-browser-fallback-service-10agent/README.md: lines=79 bytes=4019 sha256=bffbc8539cd991db575a492acc2086ba3d3a7c5a2adb70211dcbe73c4245e22a
docs/mega/phase4-browser-fallback-service-10agent/preflight-git-status-short.txt: lines=1436 bytes=59430 sha256=1ead98d05497f08bb16148c4b413a37d13e75b453a652473332c9647f29bdc73
docs/mega/phase2-completion-10agent/agent-04-browser-fallback.md: lines=191 bytes=11270 sha256=d0c3a4ed05330dc3d24c0917b6e1138ac364beb008efb1180f8a05201c058128
docs/browser-specs.md: lines=1778 bytes=55416 sha256=c91544ccc3a0c2d026d0ce2fe6d09d3dbe001994b8cc2917d0210929365c5b01
src/stdlib/browser.rs: lines=248 bytes=9160 sha256=50c74a7dcc1046076bea34b59925d8f610cb4657068df40fa2e62196131813c5
stdlib/browser.tl: lines=1907 bytes=59008 sha256=30095392ab93d4c43fc974805693719c6d71e3c879e302c715e37f107bdfc4b3
src/browser/route_model.rs: lines=1276 bytes=40522 sha256=cb08685bc6c1c4ef4ad36f253c6e25bdc4bcf6a410a99d4616a69f521128d29f
src/browser/router.rs: lines=164 bytes=5633 sha256=6f55d06bc469c075fe8c05c8a4c0b9c44628f0cafc5069cd888b4eff82733dc4
src/browser/dual_mode.rs: lines=1511 bytes=55431 sha256=7ccdd889fd252b1bd3a170c9c3c1084e081b9c7ab4d679a2708547b51e2c3939
src/browser/process.rs: lines=1245 bytes=44081 sha256=d6eae6b0836f4fb5ae0cd16a8fcdf6039274f6a3c712b2b7ab7ba541adf098ce
src/browser/pool.rs: lines=1082 bytes=36976 sha256=f6878aa51616a17b28740203a64dbd69c56bbd69f985d48bcd0b1451bfa7b72d
tests/browser_contracts.rs: lines=150 bytes=5228 sha256=1b425562c8645fb7db1efe04d33039314497ee988d1aa5573ea59fd27043281c
tests/browser_flow_runtime_integration.rs: lines=473 bytes=16360 sha256=6908b57869e8d4d3019b76470b92939c21ea8555d6acdf557194dc471bb2097d

ARTIFACTS_PHASE4
artifacts/phase4: MISSING

ASSIGNED_REPORT_EXISTS
False
```

### Command 2 — located existing observability/reporting hooks

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
checks = {
  'src/browser/route_model.rs': ['pub enum RouteTransportClass', 'pub enum RouteBudgetClass', 'pub struct RouteObservabilityTags', 'pub struct RouteDecision', 'pub fn route(', 'fn enforce_budget_guardrails', 'fn build_fallback_chain'],
  'src/browser/router.rs': ['pub const ROUTE_T1_T2_TARGET_SHARE', 'pub struct RouteKpiSummary', 'pub fn normalize_route_tags', 'pub fn summarize_t1_t2_share', 'pub fn no_completeness_loss'],
  'src/browser/dual_mode.rs': ['pub async fn fetch_auto', 'fn is_blocked_response', 'Status 403/429/503', 'Suspiciously small body'],
  'src/browser/process.rs': ['pub use_pipe: bool', 'if config.use_pipe', 'remote-debugging-pipe is configured'],
  'src/stdlib/browser.rs': ['claims_live_browser_ready', 'claims_production_fallback_ready', 'fallback_boundary', 'http_to_live_browser_fallback_ready'],
  'tests/browser_flow_runtime_integration.rs': ['cdp_navigate_without_response_uses_event_fallback', 'live_browser_tests_enabled', 'TALLOW_RUN_BROWSER_LIVE_TESTS'],
  'docs/mega/phase4-browser-fallback-service-10agent/README.md': ['No live browser launch', 'artifact policy hooks', 'artifacts/phase4'],
}
for rel, needles in checks.items():
    lines = (root/rel).read_text(encoding='utf-8', errors='replace').splitlines()
    print(f'## {rel}')
    for needle in needles:
        hits = [(i+1, line.strip()) for i, line in enumerate(lines) if needle in line]
        if hits:
            for line_no, line in hits[:3]:
                print(f'{line_no}: {line}')
        else:
            print(f'MISSING: {needle}')
    print()
PY
```

Output:

```text
## src/browser/route_model.rs
325: pub enum RouteTransportClass {
377: pub enum RouteBudgetClass {
410: pub struct RouteObservabilityTags {
529: pub struct RouteDecision {
607: pub fn route(
815: fn enforce_budget_guardrails(
863: fn build_fallback_chain(

## src/browser/router.rs
9: pub const ROUTE_T1_T2_TARGET_SHARE: f64 = 0.80;
13: pub struct RouteKpiSummary {
28: pub fn normalize_route_tags(decision: &RouteDecision) -> RouteObservabilityTags {
58: pub fn summarize_t1_t2_share<'a, I>(decisions: I) -> RouteKpiSummary
90: pub fn no_completeness_loss(baseline: f64, projected: f64) -> bool {

## src/browser/dual_mode.rs
353: pub async fn fetch_auto(&mut self, url: &str) -> Result<DualModeResponse, BrowserError> {
572: fn is_blocked_response(resp: &DualModeResponse) -> bool {
349: /// - Status 403/429/503
611: // Suspiciously small body for a real page

## src/browser/process.rs
56: pub use_pipe: bool,
186: if config.use_pipe {
188: "remote-debugging-pipe is configured, but pipe CDP transport is not yet implemented; set browser.use_pipe=false"

## src/stdlib/browser.rs
57: bool_field("claims_live_browser_ready", false),
228: assert!(!bool_field_value(&fields, "claims_live_browser_ready"));
58: bool_field("claims_production_fallback_ready", false),
147: bool_field("claims_production_fallback_ready", false),
231: "claims_production_fallback_ready"
25: "fallback_boundary" | "browser_fallback_boundary" => Some(fallback_boundary(args)),
138: fn fallback_boundary(args: Vec<Value>) -> StdlibResult {
139: ensure_no_args("browser.fallback_boundary", &args)?;
146: bool_field("http_to_live_browser_fallback_ready", false),

## tests/browser_flow_runtime_integration.rs
380: async fn cdp_navigate_without_response_uses_event_fallback() {
424: fn live_browser_tests_enabled() -> bool {
436: if !live_browser_tests_enabled() {
425: match std::env::var("TALLOW_RUN_BROWSER_LIVE_TESTS") {
437: eprintln!("skipping live browser test; set TALLOW_RUN_BROWSER_LIVE_TESTS=1 to enable");

## docs/mega/phase4-browser-fallback-service-10agent/README.md
46: - No live browser launch.
16: Promote the Phase 3 browser contract boundary into a safe local/non-live browser fallback service design and proof: reason-coded fallback decisions, explicit budgets, fail-closed CDP transport policy, and artifact policy hooks without live external scraping by default.
78: Complete only for a local/non-live browser fallback planner/service boundary with reason codes, budgets, artifact policy hooks, and fail-closed live behavior. Production/live browser fallback readiness remains blocked behind explicit human approval and later compliance gates.
39: - `artifacts/phase4/**`
```

### Command 3 — targeted git status and inherited live-env check

```bash
git status --short -- docs/mega/phase4-browser-fallback-service-10agent src/browser/route_model.rs src/browser/router.rs src/browser/dual_mode.rs src/browser/process.rs src/browser/pool.rs src/stdlib/browser.rs stdlib/browser.tl tests/browser_contracts.rs tests/browser_flow_runtime_integration.rs docs/browser-specs.md && python3 - <<'PY'
import os
for key in ['TALLOW_RUN_BROWSER_LIVE_TESTS','TALLOW_ALLOW_LIVE_BROWSER','TALLOW_ALLOW_EXTERNAL_SCRAPE']:
    print(f'{key}={os.environ.get(key, "<unset>")}')
PY
```

Output:

```text
M docs/browser-specs.md
 M src/browser/pool.rs
 M src/browser/process.rs
 M stdlib/browser.tl
?? docs/mega/phase4-browser-fallback-service-10agent/
?? src/browser/dual_mode.rs
?? src/browser/route_model.rs
?? src/browser/router.rs
?? src/stdlib/browser.rs
?? tests/browser_contracts.rs
?? tests/browser_flow_runtime_integration.rs
TALLOW_RUN_BROWSER_LIVE_TESTS=<unset>
TALLOW_ALLOW_LIVE_BROWSER=<unset>
TALLOW_ALLOW_EXTERNAL_SCRAPE=<unset>
```

Note: an initial broad `git status --short` was also run with `pwd && git rev-parse --show-toplevel && git status --short`; the status output exceeded the tool display limit and was truncated, so I used the targeted status command above as the recorded status evidence.

## Current-state observations relevant to artifacts and observability

1. `artifacts/phase4` does not currently exist in this worktree. Phase 4 needs to define exact expected artifact names before any implementation, otherwise later agents may create ad-hoc evidence files.
2. The Phase 4 README explicitly requires a local/non-live design with reason-coded fallback decisions, budgets, artifact policy hooks, fail-closed live behavior, and output under `artifacts/phase4/**`.
3. `src/browser/route_model.rs` already has the right reporting primitives to reuse:
   - transport ladder: `T1`, `T2`, `T3`, `T4`;
   - `RouteBudgetClass` and microusd estimates/caps;
   - `RouteDecision` with `reason`, `fallback_chain`, budget fields, and `RouteObservabilityTags`;
   - budget guardrail strings such as `within_budget_cap`, `budget_guardrail_downgraded_to_*`, and `budget_guardrail_depth_floor_exceeds_budget_cap`.
4. `src/browser/router.rs` already has KPI helpers for route-tag normalization, T1/T2 share, and no-completeness-loss checks. These should be surfaced in Phase 4 reports rather than duplicated under a new metric vocabulary.
5. `src/browser/process.rs` fails closed for `use_pipe=true` before spawning Chrome, which should be reported as a refusal reason in Phase 4 artifacts.
6. `src/stdlib/browser.rs` still declares `claims_live_browser_ready=false`, `claims_production_fallback_ready=false`, and `http_to_live_browser_fallback_ready=false`; Phase 4 reports must not imply production/live fallback readiness.
7. `stdlib/browser.tl` has broad screenshot/HAR/trace-looking surfaces, but Phase 4 forbidden actions mean artifacts must explicitly record `screenshots=never`, `har=never`, and no raw DOM capture for this phase.

## Recommended Phase 4 artifact set

Use one deterministic run directory under `artifacts/phase4` so local/non-live proofs are self-contained and easy to hash:

```text
artifacts/phase4/browser-fallback-service-local/
  decision-report.json
  metrics.json
  artifact-manifest.json
  hash-checks.json
  command-log.txt
  README.txt
```

Recommended roles:

| Artifact | Purpose | Must contain live content? |
|---|---|---:|
| `decision-report.json` | Canonical machine-readable fallback decision report. | No |
| `metrics.json` | Rollup counters and gate booleans derived from decisions. | No |
| `artifact-manifest.json` | Manifest of all Phase 4 artifacts with hashes, sizes, roles, and policy metadata. | No |
| `hash-checks.json` | Recomputed integrity results for all manifest entries. | No |
| `command-log.txt` | Exact local commands used to produce/verify the proof. | No |
| `README.txt` | Human explanation that the bundle is local/non-live and contains no browser launch evidence. | No |

Avoid creating `.har`, `.png`, `.jpg`, `.webp`, raw `.html`, or raw DOM/snapshot files in Phase 4 unless a later approved phase explicitly changes the artifact policy. For this phase, any attempted screenshot/HAR/DOM artifact should be represented as a refusal in `decision-report.json`, not as captured content.

## Recommended `decision-report.json` shape

Schema tag: `tallow.phase4.browser_fallback_decision_report.v1`.

Minimum top-level fields:

```json
{
  "schema_version": "tallow.phase4.browser_fallback_decision_report.v1",
  "phase": "phase4-browser-fallback-service",
  "run_id": "local-non-live-<timestamp-or-stable-id>",
  "generated_at_utc": "<RFC3339>",
  "execution_mode": "local_non_live",
  "live_browser_launch_allowed": false,
  "external_network_allowed": false,
  "cdp_transport_policy": {
    "allowed": ["websocket"],
    "refused": ["pipe"],
    "pipe_status": "unsupported_fail_closed_before_launch"
  },
  "artifact_policy": {
    "screenshots": "never",
    "har": "never",
    "raw_dom": "never",
    "secrets": "never",
    "redaction": "hash_or_remove"
  },
  "input_hashes": {
    "request_plan_sha256": "<optional-if-plan-input-exists>",
    "fixture_sha256": "<optional-local-fixture-hash>",
    "source_surface_hashes": {
      "src/browser/route_model.rs": "cb08685bc6c1c4ef4ad36f253c6e25bdc4bcf6a410a99d4616a69f521128d29f",
      "src/browser/router.rs": "6f55d06bc469c075fe8c05c8a4c0b9c44628f0cafc5069cd888b4eff82733dc4"
    }
  },
  "decisions": [],
  "summary": {}
}
```

Recommended per-decision object:

```json
{
  "decision_id": "d-000001",
  "request_id": "<stable request id>",
  "target": {
    "url_redacted": "http://127.0.0.1:<port>/<path> or <redacted>",
    "domain": "127.0.0.1",
    "is_loopback": true,
    "external_network": false
  },
  "route": {
    "depth": "D1|D2|D3|D4|D5",
    "transport": "T1|T2|T3|T4",
    "transport_name": "api_http|static_http|rendered_http|browser",
    "fallback_chain": ["T1", "T2", "T3", "T4"],
    "reason_code": "<stable_snake_case_reason>",
    "reason_detail": "<human-readable non-secret detail>",
    "observability_tags": {
      "route_domain": "example.local",
      "route_depth": "D2",
      "route_transport": "T2",
      "route_transport_name": "static_http",
      "route_budget": "standard",
      "route_estimated_cost_microusd": 4500,
      "route_budget_cap_microusd": 180000,
      "route_budget_guardrail": "within_budget_cap",
      "route_budget_within_cap": true,
      "route_reason": "static_http_satisfies_depth_floor",
      "route_fallback_chain": ["T2", "T3", "T4"],
      "route_fallback_chain_names": ["static_http", "rendered_http", "browser"],
      "route_ladder": "T2>T3>T4",
      "route_signature": "D2-T2-standard"
    }
  },
  "budget": {
    "class": "cheap|standard|expensive",
    "estimated_cost_microusd": 4500,
    "cap_microusd": 180000,
    "within_cap": true,
    "refused": false,
    "refusal_code": null
  },
  "policy_outcome": {
    "decision": "allow_non_live_plan|refuse_live_browser|refuse_external_network|refuse_budget|refuse_pipe_transport|refuse_artifact_policy",
    "fallback_executed": false,
    "browser_launched": false,
    "network_io": "none|loopback_only",
    "artifacts_requested": [],
    "artifacts_refused": []
  },
  "integrity": {
    "decision_canonical_sha256": "<sha256 of canonicalized decision object>",
    "redaction_applied": true,
    "contains_secret_material": false,
    "contains_live_capture": false
  }
}
```

Reason codes should be stable snake_case values. Recommended initial set:

- `api_http_satisfies_depth_floor`
- `static_http_satisfies_depth_floor`
- `rendered_http_satisfies_depth_floor`
- `browser_satisfies_depth_floor`
- `preferred_transport_api_http`
- `preferred_transport_static_http`
- `preferred_transport_rendered_http`
- `preferred_transport_browser`
- `policy_constraint_promoted_to_static_http`
- `policy_constraint_promoted_to_rendered_http`
- `policy_constraint_promoted_to_browser`
- `budget_guardrail_downgraded_to_api_http`
- `budget_guardrail_downgraded_to_static_http`
- `budget_guardrail_downgraded_to_rendered_http`
- `budget_guardrail_depth_floor_exceeds_budget_cap`
- `refused_live_browser_not_approved`
- `refused_external_network_not_approved`
- `refused_cdp_pipe_unsupported`
- `refused_screenshot_policy_never`
- `refused_har_policy_never`
- `refused_raw_dom_policy_never`

## Recommended `metrics.json` shape

Schema tag: `tallow.phase4.browser_fallback_metrics.v1`.

Required counters:

```json
{
  "schema_version": "tallow.phase4.browser_fallback_metrics.v1",
  "phase": "phase4-browser-fallback-service",
  "run_id": "<same as decision-report>",
  "decision_report_sha256": "<hash>",
  "counts": {
    "total_decisions": 0,
    "allowed_non_live_plans": 0,
    "fallback_intent_total": 0,
    "fallback_executed_total": 0,
    "browser_launch_attempts": 0,
    "browser_launch_refusals": 0,
    "external_network_refusals": 0,
    "budget_refusals": 0,
    "budget_downgrades": 0,
    "cdp_pipe_refusals": 0,
    "artifact_policy_refusals": 0,
    "screenshot_refusals": 0,
    "har_refusals": 0,
    "raw_dom_refusals": 0,
    "secret_policy_refusals": 0
  },
  "transport_counts": {
    "T1": 0,
    "T2": 0,
    "T3": 0,
    "T4": 0
  },
  "budget_counts": {
    "cheap": 0,
    "standard": 0,
    "expensive": 0,
    "within_cap": 0,
    "over_cap": 0
  },
  "reason_counts": {},
  "kpis": {
    "t1_t2_share": 0.0,
    "passes_t1_t2_gate": false,
    "no_completeness_loss": true
  },
  "safety_gates": {
    "no_live_browser_launch": true,
    "no_external_scrape": true,
    "no_har_screenshot_dom_capture": true,
    "no_secrets": true,
    "all_manifest_hashes_valid": true
  }
}
```

Metric interpretation rules:

- `fallback_executed_total` must remain `0` for any Phase 4 report that does not have explicit approval for live browser launch. If a local/mock planner simulates decisions, count the decisions but do not call them executed browser fallback.
- `browser_launch_refusals` should increment when a decision reaches `T4` but live launch is not approved.
- `budget_refusals` should increment when no acceptable transport can satisfy the depth floor within the selected budget cap.
- `budget_downgrades` should increment for `budget_guardrail_downgraded_to_*` outcomes.
- `cdp_pipe_refusals` should increment for any pipe-only or pipe-preferred route that would require unsupported CDP pipe transport.
- `artifact_policy_refusals` should aggregate screenshot, HAR, raw DOM, and secret/cookie/session artifact refusals.

## Recommended `artifact-manifest.json` integration

Schema tag: `tallow.phase4.artifact_manifest.v1`.

Each manifest entry should include:

```json
{
  "path": "artifacts/phase4/browser-fallback-service-local/decision-report.json",
  "kind": "decision_report|metrics|hash_checks|command_log|readme",
  "media_type": "application/json",
  "bytes": 1234,
  "sha256": "<artifact bytes sha256>",
  "created_at_utc": "<RFC3339>",
  "producer": "phase4-browser-fallback-service-local-proof",
  "source_inputs": [
    {
      "path": "src/browser/route_model.rs",
      "sha256": "cb08685bc6c1c4ef4ad36f253c6e25bdc4bcf6a410a99d4616a69f521128d29f"
    }
  ],
  "policy": {
    "phase": "phase4-browser-fallback-service",
    "local_non_live": true,
    "contains_live_browser_capture": false,
    "contains_external_scrape": false,
    "contains_har": false,
    "contains_screenshot": false,
    "contains_raw_dom": false,
    "contains_secret_material": false,
    "redaction": "not_required_or_applied"
  }
}
```

Manifest integrity requirements:

1. All paths must be relative to repo root and begin with `artifacts/phase4/browser-fallback-service-local/`.
2. No manifest entry may be a symlink.
3. No manifest entry may point outside `artifacts/phase4/**`.
4. Every entry must have `bytes > 0` and a 64-hex-character SHA-256 hash.
5. The manifest should include hashes for `decision-report.json`, `metrics.json`, `hash-checks.json`, `command-log.txt`, and `README.txt`.
6. Use a detached hash file or `hash-checks.json` for the manifest hash itself to avoid self-referential hashing ambiguity.
7. Canonicalize JSON before hashing: sorted keys, UTF-8, LF newlines, no trailing whitespace, one final newline.

## Recommended `hash-checks.json` shape

Schema tag: `tallow.phase4.hash_checks.v1`.

```json
{
  "schema_version": "tallow.phase4.hash_checks.v1",
  "phase": "phase4-browser-fallback-service",
  "run_id": "<same run id>",
  "checked_at_utc": "<RFC3339>",
  "manifest_path": "artifacts/phase4/browser-fallback-service-local/artifact-manifest.json",
  "manifest_sha256": "<sha256>",
  "all_valid": true,
  "checks": [
    {
      "path": "artifacts/phase4/browser-fallback-service-local/decision-report.json",
      "expected_sha256": "<sha256>",
      "actual_sha256": "<sha256>",
      "bytes": 1234,
      "exists": true,
      "valid": true
    }
  ],
  "forbidden_artifact_scan": {
    "har_files": 0,
    "screenshot_files": 0,
    "raw_dom_files": 0,
    "secret_like_files": 0,
    "valid": true
  }
}
```

Forbidden artifact scan extensions/patterns for Phase 4:

- HAR/network capture: `*.har`.
- Screenshots/images: `*.png`, `*.jpg`, `*.jpeg`, `*.webp`, except explicitly documented static docs assets outside the Phase 4 artifact bundle.
- Raw DOM/live HTML captures: `*.html`, `*.mhtml`, `*dom*`, `*snapshot*` within `artifacts/phase4/**` unless the file is a schema/doc stub and marked `contains_raw_dom=false`.
- Secrets/session material: `*cookie*`, `*session*`, `*localStorage*`, `*token*`, `*secret*` within `artifacts/phase4/**`.

## Specific acceptance checks for later implementation

A later implementation should pass these local/non-live artifact checks:

1. `artifacts/phase4/browser-fallback-service-local/decision-report.json` exists and has schema `tallow.phase4.browser_fallback_decision_report.v1`.
2. Every decision has a non-empty stable `reason_code` and either an allow outcome or a refusal outcome.
3. Every decision includes normalized route observability tags compatible with `RouteObservabilityTags`.
4. Any `T4`/browser decision has `browser_launched=false` unless an explicit live gate is recorded; for this phase, the expected gate is false.
5. Pipe transport is refused with `refused_cdp_pipe_unsupported` and `browser_launched=false`.
6. Screenshot/HAR/raw-DOM requests are refused under artifact policy, not captured.
7. `metrics.json` counts equal the `decisions[]` rollup in `decision-report.json`.
8. `artifact-manifest.json` lists every file in the run directory and no file outside it.
9. `hash-checks.json` recomputes every listed hash successfully.
10. Safety booleans are all true: no live browser launch, no external scrape, no HAR/screenshot/raw DOM capture, no secrets.

## Gaps / risks to address before implementation

- There is no existing `artifacts/phase4` directory or agreed artifact contract yet.
- Existing route primitives are strong, but there is no Phase 4-specific decision report schema tying route decisions to artifact policy outcomes.
- Existing `dual_mode.rs` can perform HTTP and browser fallback, but it does not expose reason-coded reporting, budgets, manifest entries, or no-live refusal accounting. It should not be used as Phase 4 proof without a fail-closed wrapper.
- `stdlib/browser.tl` exposes broad screenshot/HAR/trace-style concepts; Phase 4 must explicitly record refusals for those artifacts to prevent accidental overclaiming.
- The worktree is intentionally dirty and many inspected files are untracked/modified. Use source hashes in reports/manifests so reviewers know exactly which local file contents produced the proof.

## Bottom-line recommendation

For Phase 4, define and gate the artifact/report contract before adding runtime behavior. The smallest honest artifact bundle is a local/non-live decision report plus metrics, manifest, and hash checks under `artifacts/phase4/browser-fallback-service-local/`. Reports should reuse `RouteDecision`/`RouteObservabilityTags`, count budget/live/pipe/artifact-policy refusals explicitly, and prove integrity via SHA-256 manifest checks. Browser launch, external scraping, HAR, screenshots, raw DOM, cookies, and session artifacts must remain refused and counted, not captured.
