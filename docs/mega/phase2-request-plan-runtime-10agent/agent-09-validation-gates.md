# Agent 09 — Validation Gates and Regression Matrix for Request-Plan Runtime Slice

Timestamp: 2026-06-12
Scope: report-only audit for the next BLK-008 slice: Linux/CachyOS request-plan launcher/runtime consumption after target-manifest normalization and request-plan generation.

## Executive summary

Current state is strong for producer-side validation but not yet runtime-verified for request-plan execution.

What is verified now:

- Phase 1 Linux/CachyOS gate exists as `scripts/phase1_smoke_ladder.py` and is documented in `docs/operations/phase1-smoke-ladder.md`.
- Contract spine validator exists as `scripts/validate_tallow_contracts.py` and passed in this audit.
- Request-plan builder exists as `scripts/build_tallow_request_plan.py`.
- Request-plan builder tests exist as `tests/test_phase2_request_plan_builder.py` and passed in this audit.
- Safe legacy TL output exists at `artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl`; `tallow check` passed against it in this audit.
- Existing request-plan artifacts are internally coherent: source-manifest hashes, request counts, and sibling reports agree.

What is not verified yet:

- No Linux-native Tallow launcher/runtime path was found that consumes `tallow.request_plan.v1` directly.
- No runtime proof was found for request-plan semantics: non-GET methods, request bodies, GraphQL metadata, auth refs, per-target headers, retry policy, browser fallback, artifact policy, retention/redaction, or artifact-manifest emission.
- Current `tallow check` proof only validates the generated safe legacy TL syntax/typecheck path; it is not proof that full request-plan semantics execute.

Verdict: keep BLK-008 `Partial`. The next smallest implementation slice should add a mock/local-only request-plan runtime adapter plus tests before any live scraping, browser-live, benchmark, or production claim.

## Evidence inspected

Docs and status:

- `docs/mega/phase2-request-plan-runtime-10agent/README.md`
- `docs/operations/phase1-smoke-ladder.md`
- `docs/operations/tallow-contract-validation.md`
- `docs/operations/tallow-request-plan-builder.md`
- `docs/mega/phase2-producer-migration-10agent/request-plan-follow-up-report.md`
- `docs/mega/phase2-producer-migration-10agent/request-plan-qa-report.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `docs/mega/tallow-1000x-capability-matrix.md`

Scripts/tests/contracts/artifacts:

- `scripts/phase1_smoke_ladder.py`
- `scripts/validate_tallow_contracts.py`
- `scripts/build_tallow_request_plan.py`
- `tests/test_phase2_request_plan_builder.py`
- `schemas/tallow/target-manifest-v2.schema.json`
- `schemas/tallow/artifact-manifest.schema.json`
- `artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json`
- `artifacts/phase2/request-plans/*.request-plan.v1.json`
- `artifacts/phase2/request-plans/*.request-plan-report.json`
- `artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl`

Static search finding:

- Search under `src/**/*.rs` and `tests/**/*.rs` for request-plan/target-manifest runtime wiring returned no request-plan runtime consumer evidence.
- Search under `scripts/**/*.py` found producer-side normalizer/builder/validator code, not a direct Tallow runtime executor.

## Safe checks run in this audit

Command:

```text
git status --short && printf '\n-- python unittest --\n' && PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase2_request_plan_builder -v && printf '\n-- contract validator --\n' && PYTHONDONTWRITEBYTECODE=1 python3 -B scripts/validate_tallow_contracts.py && printf '\n-- tallow legacy TL check --\n' && ./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl && printf '\n-- request plan artifact coherence --\n' && PYTHONDONTWRITEBYTECODE=1 python3 -B - <<'PY'
import hashlib, json
from pathlib import Path
root = Path('.')
for plan_path in sorted(Path('artifacts/phase2/request-plans').glob('*.request-plan.v1.json')):
    plan = json.loads(plan_path.read_text(encoding='utf-8'))
    source_path = root / plan['source_manifest']['path']
    source_ok = source_path.exists() and hashlib.sha256(source_path.read_bytes()).hexdigest() == plan['source_manifest']['sha256']
    count_ok = plan['request_count'] == len(plan['requests'])
    report_path = plan_path.with_name(plan_path.name.replace('.request-plan.v1.json', '.request-plan-report.json'))
    report_ok = False
    if report_path.exists():
        report = json.loads(report_path.read_text(encoding='utf-8'))
        report_ok = report.get('request_count') == plan['request_count'] and report.get('legacy_tl', {}).get('compatible') == plan.get('legacy_http_batch', {}).get('compatible')
    print(f'{plan_path}: source_sha_ok={source_ok} request_count_ok={count_ok} report_ok={report_ok} legacy_compatible={plan["legacy_http_batch"]["compatible"]}')
PY
```

Output excerpts:

```text
-- python unittest --
test_default_retry_refuses_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_default_retry_refuses_legacy_tl_without_losing_plan_metadata) ... ok
test_get_only_manifest_writes_request_plan_and_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_get_only_manifest_writes_request_plan_and_legacy_tl) ... ok
test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata) ... ok
test_post_body_manifest_writes_plan_but_refuses_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_post_body_manifest_writes_plan_but_refuses_legacy_tl) ... ok

----------------------------------------------------------------------
Ran 4 tests in 0.182s

OK

-- contract validator --
contract validation passed

-- tallow legacy TL check --
check passed: 1 items, 0 warning(s)

-- request plan artifact coherence --
artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json: source_sha_ok=True request_count_ok=True report_ok=True legacy_compatible=True
artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json: source_sha_ok=True request_count_ok=True report_ok=True legacy_compatible=False
artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json: source_sha_ok=True request_count_ok=True report_ok=True legacy_compatible=False
```

Notes:

- The initial `git status --short` showed a large pre-existing dirty worktree. I did not reset, stash, stage, or revert anything.
- I did not run the full Phase 1 smoke ladder because it performs locked Cargo build/test work; it remains the recommended release/merge gate, not the smallest local request-plan loop.
- I did not run live external scraping, browser-live tests, benchmarks, or PowerShell scripts.

## Current validation gates by layer

| Layer | Evidence now | Status | Keep / add |
| --- | --- | --- | --- |
| Phase 1 bootstrap | `scripts/phase1_smoke_ladder.py`; docs list locked Cargo, doctor, hello check/run, browser path | Docs-present/source-present; prior evidence says verified; not rerun here | Keep as final pre-merge/pre-release gate |
| Contract spine | `scripts/validate_tallow_contracts.py` validates required Phase 2 JSON, target-manifest example, error taxonomy, artifact manifest schema | Runtime-verified in this audit: passed | Run in smallest loop; include generated v2 manifest with `--target-manifest` in final gate |
| Target manifest v2 | Schema supports `method`, `body`, `graphql`, `auth_ref`, `browser_fallback`, `artifact_policy`, `compliance`, `retry`, policy/rate limits | Contract-defined/source-present | Add full JSON Schema validation later; current validator is targeted only |
| Request-plan builder | `scripts/build_tallow_request_plan.py` emits `tallow.request_plan.v1`, preserves metadata, blocks lossy legacy TL | Test-present/runtime-verified in this audit by unit tests | Keep as producer regression gate |
| Safe legacy TL syntax | `get-only-legacy-safe.legacy-http-batch.tl` checks with `target/debug/tallow check` | Runtime-verified in this audit: passed | Keep as narrow downgrade syntax gate only |
| Request-plan artifact coherence | Existing request-plan/report/source hash probe passed | Runtime-verified in this audit by read-only Python probe | Promote to scripted gate when runtime adapter lands |
| Direct request-plan runtime consumption | No consumer found under `src/**/*.rs` or `tests/**/*.rs` | Missing | Add next |
| Full object-target semantics | No runtime proof for POST/body/GraphQL/auth/browser fallback/artifacts | Missing | Add local/mock runtime matrix before live scraping |

## Regression matrix for the next request-plan runtime slice

Use local/mock-only fixtures first. Do not hit external sites. Prefer a local HTTP test server, temp output directory, and deterministic JSON assertions.

| ID | Scenario | Fixture shape | Expected runtime assertion | Current coverage |
| --- | --- | --- | --- | --- |
| RP-001 | Parse request-plan v1 | Valid `tallow.request_plan.v1` with two GET requests | Runtime rejects unknown schema versions and accepts valid v1 | Missing |
| RP-002 | Source-manifest integrity | Plan references source manifest path + sha256 | Runtime can optionally verify source hash and reports mismatch cleanly | Read-only audit probe only |
| RP-003 | GET with global headers | Safe legacy fixture shape | Local server receives both GETs and expected global headers | Legacy TL syntax only; direct runtime missing |
| RP-004 | Per-target headers | GET with target-level header override | Local server observes per-target override; no header bleed across requests | Builder test preserves/blocks legacy downgrade; runtime missing |
| RP-005 | POST JSON body | POST target with `body.kind=json` | Local server receives POST, content type, JSON body; report records body redaction policy | Builder test preserves/blocks legacy downgrade; runtime missing |
| RP-006 | GraphQL metadata | POST JSON + `graphql.operation_type/name/variables` | Runtime sends correct body and records GraphQL metadata in result/report | Builder test preserves/blocks legacy downgrade; runtime missing |
| RP-007 | Auth ref | Target has `auth_ref` only, no inline secret | Runtime resolves through a test-only fake vault/env provider; logs/report redact value and never echo secret | Missing |
| RP-008 | Retry policy | First response fails with retryable error, then succeeds | Runtime honors `max_attempts`, error taxonomy mapping, backoff in test mode, and reports attempts | Builder retry regression only; runtime missing |
| RP-009 | Non-retryable error | 4xx/auth/robots-like mock result | Runtime does not retry when error kind is non-retryable; report uses taxonomy kind | Missing |
| RP-010 | Browser fallback `never` | HTTP failure with fallback disabled | Runtime records no browser attempt and clear terminal error | Missing |
| RP-011 | Browser fallback `reasoned` | Mock HTTP failure with reason `requires_javascript` | Non-live adapter emits fallback decision record; live browser remains separate opt-in gate | Missing |
| RP-012 | Browser fallback budget | `max_fallbacks_per_domain=1` with multiple failures | Runtime enforces domain fallback cap deterministically | Missing |
| RP-013 | Artifact policy: body none/redacted/full | Three local responses with different policies | Files/manifests match capture mode; redaction status is explicit | Missing |
| RP-014 | Screenshot/HAR policy | Browser fallback failure with screenshot/HAR policy | Non-live test can assert planned artifact manifest entries; live capture later | Missing |
| RP-015 | Artifact manifest contract | Any completed request-plan run | Emits `tallow.artifact_manifest.v1` with launch/run IDs, files, redaction, retention, replay | Schema exists; producer/runtime missing |
| RP-016 | Compliance metadata propagation | Target compliance block present | Runtime report/artifact includes purpose, legal basis, retention, robots mode or a reference to them | Contract exists; runtime missing |
| RP-017 | Policy allow/deny | Local allowlist/denylist in plan source manifest | Runtime refuses denied/non-allowed target before request | Missing |
| RP-018 | Rate/concurrency | Multiple same-domain requests with rate limit | Runtime enforces deterministic concurrency in local test | Missing |
| RP-019 | Lossy legacy downgrade protection | Plans incompatible with legacy TL | Runtime consumes the JSON directly; it must not silently fall back to URL-only GET | Builder covers downgrade refusal; direct runtime missing |
| RP-020 | Failure report shape | Mixed pass/fail local run | Runtime emits stable JSON report with request-level status/error kind/artifact refs | Missing |

Minimum required to claim the next slice complete:

- RP-001, RP-003, RP-004, RP-005, RP-006, RP-008, RP-013, RP-015, RP-019, and RP-020 should be automated and passing against local/mock inputs.
- RP-010 through RP-012 may initially be non-live decision-record tests; live browser proof should remain a separate explicit gate.
- RP-007 can use a fake test resolver before real vault integration, but it must prove no inline secret logging.

## Smallest verification loop

Use this during tight development of the runtime adapter. It avoids full Cargo rebuilds unless the runtime adapter is Rust-side and tests require them.

```bash
cd /mnt/Personal/Nixe

# 1. Producer/request-plan regressions.
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase2_request_plan_builder -v

# 2. Contract spine plus generated v2 target-manifest artifact.
PYTHONDONTWRITEBYTECODE=1 python3 -B scripts/validate_tallow_contracts.py \
  --target-manifest artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json

# 3. Safe legacy TL still typechecks; this protects downgrade output only.
./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl

# 4. Read-only request-plan/report/source-hash coherence probe.
PYTHONDONTWRITEBYTECODE=1 python3 -B - <<'PY'
import hashlib, json
from pathlib import Path
root = Path('.')
failed = False
for plan_path in sorted(Path('artifacts/phase2/request-plans').glob('*.request-plan.v1.json')):
    plan = json.loads(plan_path.read_text(encoding='utf-8'))
    source_path = root / plan['source_manifest']['path']
    source_ok = source_path.exists() and hashlib.sha256(source_path.read_bytes()).hexdigest() == plan['source_manifest']['sha256']
    count_ok = plan['request_count'] == len(plan['requests'])
    report_path = plan_path.with_name(plan_path.name.replace('.request-plan.v1.json', '.request-plan-report.json'))
    report_ok = False
    if report_path.exists():
        report = json.loads(report_path.read_text(encoding='utf-8'))
        report_ok = report.get('request_count') == plan['request_count'] and report.get('legacy_tl', {}).get('compatible') == plan.get('legacy_http_batch', {}).get('compatible')
    print(f'{plan_path}: source_sha_ok={source_ok} request_count_ok={count_ok} report_ok={report_ok} legacy_compatible={plan["legacy_http_batch"]["compatible"]}')
    failed = failed or not (source_ok and count_ok and report_ok)
raise SystemExit(1 if failed else 0)
PY
```

When a request-plan runtime adapter is added, append the narrow local/mock runtime test to the loop, for example:

```bash
# Placeholder name; add after implementation exists.
# cargo test --locked --test request_plan_runtime -- --nocapture --test-threads=1
```

## Final gate commands before claiming request-plan runtime completion

The final gate should be stricter than the smallest loop and should not rely on live external scraping.

```bash
cd /mnt/Personal/Nixe

# 0. Confirm only intended files changed for the slice.
git status --short

# 1. Phase 1 Linux/CachyOS regression gate from a fresh shell.
env -i HOME="$HOME" USER="$USER" PATH="/usr/local/sbin:/usr/local/bin:/usr/bin:/bin" SHELL="/bin/bash" TERM="${TERM:-dumb}" \
  bash --noprofile --norc -lc 'cd /mnt/Personal/Nixe && python3 scripts/phase1_smoke_ladder.py'

# 2. Contract spine and generated target-manifest validation.
PYTHONDONTWRITEBYTECODE=1 python3 -B scripts/validate_tallow_contracts.py \
  --target-manifest artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json

# 3. Producer/request-plan regression suite.
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase2_request_plan_builder -v

# 4. Safe legacy TL downgrade syntax/typecheck.
./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl

# 5. New local/mock request-plan runtime suite; name to be added with implementation.
cargo test --locked --test request_plan_runtime -- --nocapture --test-threads=1

# 6. If the runtime adapter is exposed through the Tallow CLI, add a no-network/mock CLI smoke.
# Example shape, not currently implemented:
# ./target/debug/tallow request-plan run artifacts/phase2/request-plans/local-runtime-fixture.request-plan.v1.json \
#   --offline-fixture tests/fixtures/request-plan-runtime/mock-server.json \
#   --artifact-dir /tmp/nixe-request-plan-runtime-artifacts
```

Promotion criteria:

- All commands exit 0.
- New runtime tests prove direct JSON request-plan consumption, not legacy TL fallback.
- Runtime report/artifacts include enough evidence to distinguish method, body, GraphQL, auth ref, retry, browser fallback decision, artifact policy, redaction, retention, and error taxonomy behavior.
- No live browser, live external scraping, benchmark, or production-readiness claim is made unless separate explicit gates are run.

## Recommended serial edits

1. Add a Linux-native request-plan runtime adapter behind a local/mock-safe entry point first. Keep it separate from legacy `http.batch` downgrade generation.
2. Define a minimal request-plan runtime report schema before implementation assertions spread across ad hoc output.
3. Add local-only fixtures for GET, per-target headers, POST JSON/GraphQL, retry, artifact-policy, and mixed success/failure.
4. Add an artifact-manifest writer for runtime outputs and validate it against `schemas/tallow/artifact-manifest.schema.json` concepts.
5. Add a fake auth resolver for tests; fail closed if `auth_ref` cannot resolve and never log resolved secret values.
6. Add browser fallback decision-record tests before live browser tests; keep live browser launch opt-in and separate.
7. Only after local/mock gates pass, consider a live-browser smoke and later live external scraping/benchmark gates.

## Validation/gate commands

Small loop now:

```bash
cd /mnt/Personal/Nixe
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase2_request_plan_builder -v
PYTHONDONTWRITEBYTECODE=1 python3 -B scripts/validate_tallow_contracts.py --target-manifest artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json
./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl
```

Final loop once runtime adapter exists:

```bash
cd /mnt/Personal/Nixe
env -i HOME="$HOME" USER="$USER" PATH="/usr/local/sbin:/usr/local/bin:/usr/bin:/bin" SHELL="/bin/bash" TERM="${TERM:-dumb}" \
  bash --noprofile --norc -lc 'cd /mnt/Personal/Nixe && python3 scripts/phase1_smoke_ladder.py'
PYTHONDONTWRITEBYTECODE=1 python3 -B scripts/validate_tallow_contracts.py --target-manifest artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase2_request_plan_builder -v
./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl
cargo test --locked --test request_plan_runtime -- --nocapture --test-threads=1
```

## Blockers / risks

- Direct request-plan runtime consumption is missing; current code proves producer/adapter behavior only.
- Full object-target semantics remain unproven at runtime: method/body/GraphQL/auth/browser fallback/artifacts/retry/compliance.
- `scripts/validate_tallow_contracts.py` is intentionally not a full JSON Schema validator, so it should not be the only schema gate forever.
- The safe legacy TL check can mask scope if overinterpreted; it is only a syntax/typecheck gate for downgrade transport.
- Full Phase 1 smoke is heavier but should remain mandatory before closing the runtime slice.
- The worktree was already very dirty before this audit; use path-scoped `git status --short docs/mega/phase2-request-plan-runtime-10agent/agent-09-validation-gates.md` when reviewing this report.

## Confidence

High for producer-side validation gate recommendations and current missing-runtime finding, because the audit inspected the relevant scripts, tests, docs, schemas, artifacts, and ran safe local checks.

Medium for exact future runtime test names and CLI command shapes, because no request-plan runtime adapter exists yet; those command names should be finalized with the implementation.
