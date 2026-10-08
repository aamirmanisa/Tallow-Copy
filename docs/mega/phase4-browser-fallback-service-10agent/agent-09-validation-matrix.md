# Agent 09 — Phase 4 Browser Fallback Service Validation Matrix

Report-only scope: `phase4-browser-fallback-service` validation planning and evidence mapping. I inspected only local repository files and ran only safe local/read-only discovery commands. I did **not** implement the fallback service, edit shared source/docs, launch a browser, scrape/crawl external sites, access secrets, deploy, run paid work, or perform Windows work. I wrote only this assigned report file.

## Executive result

**Status: validation matrix complete; Phase 4 itself is not validated by this report.**

Current inspection shows the repository has the Phase 3 browser contract/fail-closed boundary and route-model budget/reason primitives, but I did not find a dedicated Phase 4 browser fallback service/plan symbol or `artifacts/phase4/` proof directory during my local checks. Therefore, all Phase 4 acceptance below must remain **proposed/pending** until implementation and final QA run the required gates.

Key current observations:

- Phase 4 manifest exists at `docs/mega/phase4-browser-fallback-service-10agent/README.md` and defines required gates.
- `src/stdlib/browser.rs`, `stdlib/browser.tl`, `tests/browser_contracts.rs`, `tests/browser_flow_runtime_integration.rs`, and `scripts/phase1_smoke_ladder.py` exist.
- `artifacts/phase4` was missing at inspection time.
- Existing Phase 3 facade still states `phase3-browser-contracts`, `claims_live_browser_ready=false`, and `claims_production_fallback_ready=false`.
- Existing `src/browser/route_model.rs` includes route reasons, fallback chains, transport classes, and budget guardrails, but this is not itself proof of a Phase 4 fallback planner/service.

## Phase 4 requirement-to-validation matrix

| ID | Phase 4 requirement / blocker | Proposed validation command(s) | Expected output / artifact evidence | Failure handling | Acceptance / non-claim criteria | Current status from this report |
| --- | --- | --- | --- | --- | --- | --- |
| P4-R0 | Correct repo, non-live report-only boundary, no forbidden action | `pwd`; inspect `docs/mega/phase4-browser-fallback-service-10agent/README.md`; ensure `TALLOW_RUN_BROWSER_LIVE_TESTS` is unset or explicitly unset in test commands | Workdir `/mnt/Personal/Nixe`; live env unset for browser-flow gate; no browser/chromedriver process launched by validation | Stop if wrong repo, live env required, external network/scrape required, or command would launch live browser | Validation may only claim local/non-live fallback planner/service behavior | **Observed precondition only** |
| P4-R1 | Local/non-live browser fallback planner/service proof | Proposed: `cargo test --test browser_fallback_service -- --nocapture` or equivalent focused Rust test | Tests prove plan/service runs against local/mock inputs only and emits deterministic plan/result structs; no Chrome/CDP live launch | Fail if tests require Chrome, external URL, screenshots, HAR, real credentials, or live target | Accept only a local planner/service proof, not live fallback readiness | **Pending; no dedicated Phase 4 service symbol found by simple term inspection** |
| P4-R2 | Reason-coded routing decisions | Proposed focused tests covering at least: API/static/rendered/browser escalation, policy denial, depth floor, blocked live, artifact disallowed, budget exhaustion | Plan/result includes stable reason codes such as `http_status_requires_browser`, `dynamic_dom_required`, `policy_disallows_browser`, `budget_guardrail_*`, `live_scope_denied`, etc.; docs enumerate code taxonomy | Fail on free-form-only reasons, empty reason fields, or unstable/non-machine-readable status text | Accept only if every route/fallback decision has a stable reason code and human-readable detail | **Partially supported by existing `RouteDecision.reason` and `route_reason`; Phase 4-specific taxonomy pending** |
| P4-R3 | Explicit budgets for browser fallback | Proposed focused tests plus JSON artifact parse: verify per-request/per-run max attempts, max browser escalations, max estimated cost, timeout, and budget class caps | Plan/result contains `budget_class`, `estimated_cost_microusd`, `budget_cap_microusd`, `budget_within_cap`, and fallback-specific budget counters; over-budget paths fail closed | Fail closed when budget is missing, non-finite, exceeded, or downgraded without reason code | Accept only if browser fallback cannot execute/plan as allowed without explicit budget evidence | **Existing route model has budget guardrails; Phase 4 fallback budget counters/artifacts pending** |
| P4-R4 | BLK-008 continuation: request-plan/browser fallback semantics | Proposed: local fixture request plan with `browser_fallback` allowed/denied modes; run planner with loopback/mock only; validate output JSON | Planner consumes Phase 2 request-plan semantics directly, preserves metadata, and rejects lossy/unsupported semantics before I/O | Fail if fallback plan ignores request-plan metadata, downgrades silently, or performs live network I/O | Accept only direct local/mock request-plan integration, not production live execution | **Pending Phase 4 proof** |
| P4-R5 | BLK-011 source of truth: Phase 3 browser contract boundary remains authoritative | Required: `cargo test --test browser_contracts -- --nocapture`; proposed additional assertion for Phase 4 status facade | Existing Phase 3 contract tests pass; Phase 4 additions must not flip live/prod claims to true | Fail if facade claims live/prod browser readiness or bypasses Phase 3 boundary | Accept only if Phase 4 explicitly extends status while preserving non-live/fail-closed non-claims | **Existing test file present; not rerun by this report** |
| P4-R6 | BLK-012: CDP pipe transport unsupported/fail-closed | Required: `cargo test --test browser_contracts -- --nocapture`; proposed `browser_fallback_service` test for pipe-denied plan | Output includes pipe fail-closed behavior; `use_pipe=true` rejected before spawn; Phase 4 plans do not require pipe | Hard fail if pipe is marked implemented, lower-latency claimed, debug port opened by pipe test, or Chrome spawn attempted for pipe rejection | Accept only `unsupported_fail_closed` unless a later explicit implementation gate exists | **Phase 3 support observed in files; Phase 4 must preserve** |
| P4-R7 | BLK-015: compliance/policy gates local/no-secret; production compliance deferred | Proposed tests with missing legal metadata, literal sensitive headers/auth refs, screenshot/HAR/full-capture requests, and live network scope | Planner rejects or marks blocked before I/O; artifacts redact sensitive values and include retention/artifact policy hooks; no secrets read | Fail if secret/env/vault access is required, raw auth leaks into artifacts, or production compliance is claimed | Accept only local/no-secret policy hooks; Phase 9 production compliance remains open | **Pending Phase 4 proof; Phase 2/3 non-claims must remain** |
| P4-R8 | Artifact policy hooks | Proposed: JSON parse/hash check for `artifacts/phase4/browser_fallback_plan_proof.json`, `browser_fallback_service_report.json`, and `artifact_manifest.json` | Artifacts include schema version, non-live claims, reason codes, budget fields, redaction policy, retention policy, final SHA-256 hashes | Fail if artifacts missing, unparsable, unhashable, include raw secrets/live captures, or omit non-claim flags | Accept artifacts as proof of local/mock planner only | **`artifacts/phase4` missing during inspection** |
| P4-R9 | Required gate: Rust compile | `cargo check` | Exit 0; warnings allowed if pre-existing and not Phase 4 blockers | Fail on nonzero exit; do not accept partial implementation | Required for Phase 4 final QA | **Not run by this report** |
| P4-R10 | Required gate: non-live browser flow runtime integration | `env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture` | Exit 0; output includes live-browser skip line; mock CDP tests pass | Hard fail if env enables live browser, skip line missing, external URL used, hang, or browser process remains | Proves browser-flow mock boundary only | **Test file present; not rerun by this report** |
| P4-R11 | Required gate: browser contracts | `cargo test --test browser_contracts -- --nocapture` | Exit 0; pipe fail-closed and facade tests pass; any Phase 4 added contract assertions pass | Fail if live/prod claim flips true, pipe no longer fail-closed, or facade dispatch breaks | Preserves Phase 3 boundary as Phase 4 foundation | **Test file present; not rerun by this report** |
| P4-R12 | Required gate: Phase 1 smoke regression | `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` | Exit 0; expected final summary pattern `pass=14 warn=0 fail=0` for reduced smoke | Fail on nonzero exit or smoke failure; note this command writes/updates Phase 1 smoke report and should be run by integration/QA, not report-only agents unless allowed | Phase 4 must not regress accepted Linux/CachyOS Phase 1 baseline | **Script present; not run by this report to avoid extra artifact writes** |
| P4-R13 | No live browser launch / no external scraping / no live capture | Post-gate process probe: `pgrep -a chromium || true; pgrep -a chrome || true; pgrep -a chromedriver || true`; artifact scan for HAR/screenshot/live target markers | No process lines attributable to validation; no HAR/screenshot/DOM/live crawl artifacts under Phase 4 proof | If a browser was launched by validation, stop and mark hard fail; do not claim Phase 4 acceptance | Phase 4 acceptance must explicitly say no live browser/scrape/capture was validated | **Recommended final QA check; not run after gates because gates were not run** |
| P4-R14 | Docs/status consistency | Inspect/update only after integration: `docs/browser-*.md`, `docs/operations/**browser**`, `docs/operations/**fallback**`, blocker register, project memory, final integration report | Docs say local/non-live only; production/live fallback deferred; blockers reclassified only within accepted scope | Fail if docs overclaim live/prod readiness or mark BLK-015 closed | Status docs may claim only local planner/service proof after gates pass | **Matrix provided; shared docs not edited** |

## Required final gate bundle

The final integration/QA runner should execute the Phase 4 manifest gates from `/mnt/Personal/Nixe` after implementation:

```bash
cargo check
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture
cargo test --test browser_contracts -- --nocapture
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Additional Phase 4-specific gates should be added before acceptance:

```bash
cargo test --test browser_fallback_service -- --nocapture
python3 -m json.tool artifacts/phase4/browser_fallback_service_report.json >/dev/null
python3 -m json.tool artifacts/phase4/browser_fallback_plan_proof.json >/dev/null
python3 -m json.tool artifacts/phase4/artifact_manifest.json >/dev/null
```

If no dedicated `browser_fallback_service` test file is created, equivalent coverage must be present in `tests/browser_contracts.rs` or another allowed `tests/**browser**` / `tests/**fallback**` path and cited explicitly in the final report.

## Minimum Phase 4 artifact contract

Recommended artifacts under `artifacts/phase4/`:

| Artifact | Required contents | Acceptance check |
| --- | --- | --- |
| `browser_fallback_service_report.json` | Schema tag; phase id; implementation status; `claims_live_browser_ready=false`; `claims_production_fallback_ready=false`; command evidence summary | JSON parses; non-claim flags remain false |
| `browser_fallback_plan_proof.json` | Local/mock input id; selected route; fallback chain; stable reason codes; budget fields; policy decisions; zero-I/O/live-denied evidence | JSON parses; every decision has reason code and budget; no external/live target evidence |
| `browser_fallback_policy_report.json` | Compliance policy hooks; auth/secrets handling; artifact policy; retention/redaction mode; blocked modes | JSON parses; secrets and live capture modes fail closed |
| `artifact_manifest.json` | Schema tag; file list; byte sizes; SHA-256 hashes; generated-at timestamp; non-live claim flags | Hashes match final bytes; manifest does not include forbidden artifacts |

## Failure handling rules

- **Live gate failure:** If `TALLOW_RUN_BROWSER_LIVE_TESTS` is set for required browser-flow validation, rerun only with `env -u TALLOW_RUN_BROWSER_LIVE_TESTS`; do not accept any live-launch evidence for this phase.
- **Browser process observed:** Mark hard fail and do not claim Phase 4 acceptance. Final QA may clean up only processes it intentionally started; report-only agents should not launch any.
- **External URL/network requirement:** Mark hard fail unless the operation is a zero-I/O policy preflight or loopback/mock-only test.
- **Missing reason code:** Reject the planner/service proof. Human-readable text is not sufficient without stable machine-readable codes.
- **Missing/over-budget path:** Reject if fallback can be planned as allowed without explicit budget caps and budget outcome fields.
- **Pipe transport regression:** Reject if CDP pipe is marked implemented, attempted, or no longer fail-closed before spawn.
- **Artifact overclaim/leak:** Reject if artifacts claim live/prod readiness, include raw secrets/auth tokens, or contain HAR/screenshot/DOM/live capture outputs.
- **Required gate failure:** Do not update shared status files to PASS. Produce a blocker report with exact failing command/output.

## Acceptance criteria

Phase 4 can be accepted only when all are true:

1. All required manifest gates exit 0.
2. A Phase 4-specific local/mock fallback planner/service proof exists and passes tests.
3. Every fallback decision includes stable reason codes, selected transport/route, fallback chain, and budget outcome fields.
4. Browser fallback remains disabled/fail-closed for live execution by default.
5. CDP pipe remains `unsupported_fail_closed` unless a later explicit implementation gate replaces this boundary.
6. Artifact policy hooks are present for redaction, retention, capture modes, and hashable manifests.
7. No command launches a live browser, scrapes/crawls external websites, captures live screenshots/HAR/DOM, touches secrets, deploys, performs paid work, or claims Windows support.
8. Status docs and blocker updates state the exact local/non-live boundary and preserve Phase 9 production compliance deferral.

## Non-claims to preserve

This Phase 4 matrix does **not** claim:

- live browser launch works;
- live external scraping/crawling was executed;
- production browser fallback is ready;
- CDP pipe transport is implemented;
- screenshots, HAR, DOM capture, credentialed sessions, or real secret/vault paths are validated;
- production compliance is complete;
- benchmark/performance readiness is proven;
- Windows support is validated.

## Exact local command evidence from this report

### E1 — existence and live-env discovery

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
print('workdir', root)
for rel in [
    'docs/mega/phase4-browser-fallback-service-10agent/README.md',
    'src/stdlib/browser.rs',
    'stdlib/browser.tl',
    'tests/browser_contracts.rs',
    'tests/browser_flow_runtime_integration.rs',
    'scripts/phase1_smoke_ladder.py',
    'artifacts/phase4',
]:
    p=root/rel
    print(f'{rel}:', 'exists' if p.exists() else 'missing')
print('TALLOW_RUN_BROWSER_LIVE_TESTS=', '<unset>' if 'TALLOW_RUN_BROWSER_LIVE_TESTS' not in __import__('os').environ else __import__('os').environ['TALLOW_RUN_BROWSER_LIVE_TESTS'])
PY
```

Output:

```text
workdir /mnt/Personal/Nixe
docs/mega/phase4-browser-fallback-service-10agent/README.md: exists
src/stdlib/browser.rs: exists
stdlib/browser.tl: exists
tests/browser_contracts.rs: exists
tests/browser_flow_runtime_integration.rs: exists
scripts/phase1_smoke_ladder.py: exists
artifacts/phase4: missing
TALLOW_RUN_BROWSER_LIVE_TESTS= <unset>
```

Exit code: `0`.

### E2 — Phase 4/related symbol term counts in scoped files

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
files=[
 'src/browser/route_model.rs','src/browser/router.rs','src/stdlib/browser.rs','stdlib/browser.tl','tests/browser_contracts.rs','tests/browser_flow_runtime_integration.rs'
]
terms=['BrowserFallbackService','fallback_service','FallbackPlan','fallback plan','browser_fallback_plan','budget_guardrail','route_reason','RouteBudgetClass','BrowserFallbackBoundary','TALLOW_RUN_BROWSER_LIVE_TESTS','unsupported_fail_closed']
for rel in files:
    text=(root/rel).read_text(errors='ignore')
    print(f'[{rel}]')
    for term in terms:
        count=text.count(term)
        if count:
            print(f'  {term}: {count}')
PY
```

Output:

```text
[src/browser/route_model.rs]
  budget_guardrail: 27
  route_reason: 3
  RouteBudgetClass: 13
[src/browser/router.rs]
  RouteBudgetClass: 2
[src/stdlib/browser.rs]
  BrowserFallbackBoundary: 2
  unsupported_fail_closed: 5
[stdlib/browser.tl]
  BrowserFallbackBoundary: 2
[tests/browser_contracts.rs]
  unsupported_fail_closed: 2
[tests/browser_flow_runtime_integration.rs]
  TALLOW_RUN_BROWSER_LIVE_TESTS: 2
```

Exit code: `0`.

### E3 — relevant test/function names discovered locally

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
for rel in ['tests/browser_contracts.rs','tests/browser_flow_runtime_integration.rs','src/browser/route_model.rs','src/browser/router.rs']:
    text=(root/rel).read_text(errors='ignore').splitlines()
    tests=[line.strip().split('fn ',1)[1].split('(',1)[0] for line in text if line.strip().startswith('fn ') and line.strip().endswith('{')]
    tests += [line.strip().split('fn ',1)[1].split('(',1)[0] for line in text if line.strip().startswith('async fn ') and line.strip().endswith('{')]
    print(f'[{rel}] functions={len(tests)}')
    for name in tests:
        if any(tok in name for tok in ['browser','fallback','route','budget','pipe','cdp','live','contract','transport']):
            print(' ', name)
PY
```

Output:

```text
[tests/browser_contracts.rs] functions=7
  stdlib_browser_facade_routes_contract_status
  stdlib_browser_facade_reports_pipe_fail_closed
  browser_process_rejects_pipe_before_spawning_chrome
  stdlib_browser_tl_declares_phase3_contract_facade
[tests/browser_flow_runtime_integration.rs] functions=6
  live_browser_tests_enabled
  cdp_new_page_navigate_title_flow_tracks_goto_path
  cdp_timeout_diagnostics_include_method_session_and_id
  cdp_wrapped_target_message_flow_handles_nested_responses
  cdp_navigate_without_response_uses_event_fallback
  live_browser_launch_new_page_goto_title_data_url
[src/browser/route_model.rs] functions=38
  minimum_transport
  allows_transport
  normalized_route_domain
  estimate_route_cost_microusd
  transport_policy_helpers_reflect_permissions
  route_policy_defaults_are_valid
  route_policy_round_trip_serialization
  route_policy_rejects_unknown_fields
  transport_dt_code_round_trip
  route_policy_dt_style_round_trip
  route_policy_dt_style_rejects_invalid_payloads
  infer_route_depth_defaults_to_d1_without_fields
  infer_route_depth_marks_d5_for_full_capture_markers
  route_prefers_low_cost_api_when_depth_allows
  route_skips_disallowed_transports_in_fallback_chain
  route_uses_preferred_transport_when_valid_for_depth
  route_decision_includes_observability_tags
  build_route_observability_tags_normalizes_domain
  route_budget_guardrail_downgrades_expensive_preference
  route_budget_guardrail_reports_when_depth_floor_exceeds_budget
[src/browser/router.rs] functions=3
```

Exit code: `0`.

### E4 — blocked scoped status command

I attempted one additional scoped `git status` summarizer. The execution environment blocked it and instructed not to retry that command/outcome. I did not retry it.

Command:

```bash
git status --short -- docs/mega/phase4-browser-fallback-service-10agent src/browser src/stdlib/browser.rs stdlib/browser.tl tests/browser_*.rs scripts/*browser* scripts/*fallback* artifacts/phase4 .hermes/project-memory.md | python3 - <<'PY'
import sys
rows=sys.stdin.read().splitlines()
print('scoped_status_rows=', len(rows), sep='')
for row in rows[:40]:
    print(row)
if len(rows)>40:
    print(f'... {len(rows)-40} more rows omitted by inspection command')
PY
```

Tool result:

```text
BLOCKED: User denied this command. The user has NOT consented to this action. Do NOT retry this command, do NOT rephrase it, and DO NOT attempt the same outcome via a different command.
```

## Issues encountered

- The repository worktree was already very dirty in the Phase 4 README preflight (`1435` status rows); I did not attempt cleanup or reversion.
- One scoped status command was blocked by the execution environment, so this report relies on file inspection and the successful local discovery commands above rather than a fresh scoped dirty-status count.
- I did not run the required Phase 4 gates because this was a report-only matrix task and the Phase 1 smoke command writes/upserts an artifact; final integration/QA should run the gate bundle after implementation.
