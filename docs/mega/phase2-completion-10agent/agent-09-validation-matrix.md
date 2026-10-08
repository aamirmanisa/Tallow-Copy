# Agent 09 — Phase 2 validation matrix

Timestamp: 2026-06-12
Workspace: `/mnt/Personal/Nixe`
Scope: report-only validation matrix for the current Phase 2 completion sweep. This report writes no code and makes no live/external scraping claim.

## Executive verdict

Current truthful Phase 2 state: PARTIAL.

The repo now has a strong Linux/CachyOS Phase 2 validation spine for BLK-008 local/mock request-plan execution:

- contract-defined Phase 2 schemas and targeted validator exist;
- legacy/string target manifests can be normalized to `tallow.target_manifest.v2`;
- `tallow.request_plan.v1` artifacts can be generated while refusing lossy legacy `http.batch` downgrades;
- `scripts/run_tallow_request_plan.py` consumes request plans directly for a local/mock HTTP subset: GET, POST JSON, GraphQL query metadata, per-request headers, retry, redacted response artifacts, execution report, and artifact manifest;
- the prior redaction QA failure is fixed in current code/tests/artifacts: the GraphQL response artifact is still labeled redacted, but byte checks now show no raw GraphQL query in the redacted body and the redacted body SHA matches response metadata.

Do not call full Phase 2 complete yet. BLK-008 remains Partial until live/external policy gates, vault-backed auth, browser fallback, and production compliance are runtime-verified. BLK-009, BLK-010, and BLK-015 remain open beyond the contract/local-mock slice.

## Reports and repo evidence consumed

Current sweep context:

- `docs/mega/phase2-completion-10agent/README.md`

Prior Phase 2 reports:

- `docs/mega/phase2-contract-reports/agent-08-phase2-qa-report.md`
- `docs/mega/phase2-producer-migration-10agent/request-plan-qa-report.md`
- `docs/mega/phase2-request-plan-runtime-10agent/agent-09-validation-gates.md`
- `docs/mega/phase2-request-plan-runtime-10agent/final-integration-report.md`
- `docs/mega/phase2-request-plan-runtime-10agent/post-integration-qa-report.md`

Current docs/status:

- `docs/operations/tallow-request-plan-runner.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `docs/mega/tallow-1000x-capability-matrix.md`
- `docs/mega/tallow-1000x-phase-execution-log.md`

Current scripts/tests/artifacts:

- `scripts/validate_tallow_contracts.py`
- `scripts/normalize_tallow_targets.py`
- `scripts/build_tallow_request_plan.py`
- `scripts/run_tallow_request_plan.py`
- `scripts/phase1_smoke_ladder.py`
- `tests/test_phase2_request_plan_builder.py`
- `tests/test_phase2_request_plan_runner.py`
- `artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json`
- `artifacts/phase2/request-plans/*.request-plan.v1.json`
- `artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl`
- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json`
- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json`

## Validation matrix

| Gate | Requirement | Current evidence | Command / check | Expected acceptance result | Blocker mapping | Status |
| --- | --- | --- | --- | --- | --- | --- |
| G0 | Worktree review boundary | `docs/mega/phase2-completion-10agent/README.md` says dirty worktree is intentional and agents must not revert unrelated changes. | `git status --short` plus path-scoped review for this file. | Dirty worktree allowed; only this report should be new/modified for Agent 09. | Cross-cutting QA boundary. | Required review gate |
| G1 | Phase 1 Linux/CachyOS regression remains green | `scripts/phase1_smoke_ladder.py`; `artifacts/phase1/phase1_smoke_ladder_report.json`; doctor report `pass=12 warn=0 fail=0`. | Fresh-shell smoke ladder. | Full run exits 0 and prints `Summary: pass=17 warn=0 fail=0`; reduced run may print `Summary: pass=14 warn=0 fail=0` when build/targeted tests are skipped. | Keeps BLK-002/004/005/006/020 closed. | Required before closure/promotion |
| G2 | Contract spine is valid | `schemas/tallow/*`, `configs/tallow/targets.v2.example.json`, `scripts/validate_tallow_contracts.py`; prior QA approved contract-defined checkpoint. | `python3 -B scripts/validate_tallow_contracts.py --target-manifest ...` | `contract validation passed` | BLK-008/009/015 contract-defined; does not close producer/runtime gaps. | Passing in current audit |
| G3 | Target manifest v2 normalization exists | `scripts/normalize_tallow_targets.py`; generated normalized target manifest and normalization report. | Validate generated v2 manifest through G2. | Target manifest accepted by validator. | BLK-008 producer migration partial. | Partial complete |
| G4 | Request-plan builder preserves object-target semantics | `scripts/build_tallow_request_plan.py`; `tests/test_phase2_request_plan_builder.py`. | `python3 -B -m unittest tests.test_phase2_request_plan_builder -v` | 4 tests OK, including retry/lossy-downgrade regression. | BLK-008 producer migration partial. | Passing in current audit |
| G5 | Legacy TL downgrade is guarded | Safe artifact: `get-only-legacy-safe.legacy-http-batch.tl`; lossy plans marked incompatible. | `./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl` | `check passed: 1 items, 0 warning(s)` | BLK-008: protects legacy path but is not runtime proof for full request-plan semantics. | Passing in current audit |
| G6 | Direct request-plan runtime consumption exists | `scripts/run_tallow_request_plan.py`; no legacy TL fallback required for local/mock proof. | Runner unit suite and existing proof artifacts. | Runner consumes `tallow.request_plan.v1`; execution report schema is `tallow.request_plan_run_report.v1`. | BLK-008 runtime migration partial. | Passing local/mock subset |
| G7 | Runtime supports local GET/POST JSON/GraphQL/retry/artifacts | `tests/test_phase2_request_plan_runner.py`; `execution_report.json`. | `python3 -B -m unittest tests.test_phase2_request_plan_runner -v` | 5 tests OK. | BLK-008 supported subset. | Passing in current audit |
| G8 | Unsupported runtime semantics fail closed before network I/O | Runner tests cover external-network default block, unsupported browser/auth/HAR semantics, unsupported local semantics, and no requests on fail-closed path. | Runner unit suite. | Unsupported plans exit 2 in tests and local server receives no request. | BLK-008 pending auth/browser/live gates remain explicit. | Passing for tested unsupported cases |
| G9 | Execution report/artifact manifest consistency | `execution_report.json`; `artifact_manifest.json`; report hash/size in manifest. | Read-only Python consistency probe. | Report passed, executed=3, succeeded=3, attempts=4; manifest schema `tallow.artifact_manifest.v1`; file count 12; hashes/sizes match. | BLK-008 artifact proof; BLK-015 only local/redacted proof, not production compliance. | Passing in current audit |
| G10 | Redaction artifact byte checks | Current fix in `scripts/run_tallow_request_plan.py` redacts sensitive JSON keys including `query`; runner test asserts no raw GraphQL query in response artifact. | Read exact redacted artifact bytes and metadata hash. | GraphQL response body artifact size 183 bytes; SHA `7fb419350dd8792629b9eddc95aff782b217813fa9dbff2d1169173eebfe40b6`; no `query Products` or `products(limit`; marker present; metadata SHA matches. | Prior QA-FAIL-001; BLK-015 local redaction sub-gate. | Fixed/passing in current audit |
| G11 | Extraction schema contract exists | `schemas/tallow/extraction-schema.schema.json`; product listing example; contract validator. | G2. | Contract validator passes. | BLK-009 remains open until extractors/row validators migrate. | Contract-defined only |
| G12 | Stdlib/runtime/docs drift is bounded | Status docs identify drift; no generated stdlib surface manifest found. | Docs/status review. | Must not claim BLK-010 closed. | BLK-010 open. | Open |
| G13 | Compliance/artifact contract exists but production gates not claimed | `schemas/tallow/artifact-manifest.schema.json`; local artifact manifest proof; status docs avoid production readiness claim. | G2 + G9 + G10. | Local redacted artifact proof passes; no production compliance claim. | BLK-015 open. | Contract/local proof only |
| G14 | Docs/status truth boundary | Blocker register and capability matrix keep BLK-008 Partial and BLK-009/010/015 Open. | Read/review docs. | No claim of live external scraping, vault auth, browser fallback execution, production compliance, benchmarks, or Windows support. | BLK-008/009/010/015. | Passing review |

## Current audit commands run and observed outputs

All commands below were run from `/mnt/Personal/Nixe` and exited 0.

### Runner unit tests

Command:

```bash
cd /mnt/Personal/Nixe
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase2_request_plan_runner -v
```

Observed output:

```text
test_dry_run_writes_report_without_hitting_local_server (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_dry_run_writes_report_without_hitting_local_server) ... ok
test_external_network_is_blocked_by_default_before_any_request (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_external_network_is_blocked_by_default_before_any_request) ... ok
test_get_and_post_graphql_loopback_execution_records_semantics (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_get_and_post_graphql_loopback_execution_records_semantics) ... ok
test_retry_and_artifact_manifest_for_local_retryable_failure (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_retry_and_artifact_manifest_for_local_retryable_failure) ... ok
test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests) ... ok

----------------------------------------------------------------------
Ran 5 tests in 2.674s

OK
```

### Builder unit tests

Command:

```bash
cd /mnt/Personal/Nixe
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase2_request_plan_builder -v
```

Observed output:

```text
test_default_retry_refuses_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_default_retry_refuses_legacy_tl_without_losing_plan_metadata) ... ok
test_get_only_manifest_writes_request_plan_and_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_get_only_manifest_writes_request_plan_and_legacy_tl) ... ok
test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata) ... ok
test_post_body_manifest_writes_plan_but_refuses_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_post_body_manifest_writes_plan_but_refuses_legacy_tl) ... ok

----------------------------------------------------------------------
Ran 4 tests in 0.188s

OK
```

### AST parse, contract validator, legacy TL check

Command:

```bash
cd /mnt/Personal/Nixe
PYTHONDONTWRITEBYTECODE=1 python3 -B - <<'PY'
import ast
from pathlib import Path
for path in [
    Path('scripts/normalize_tallow_targets.py'),
    Path('scripts/build_tallow_request_plan.py'),
    Path('scripts/run_tallow_request_plan.py'),
    Path('scripts/validate_tallow_contracts.py'),
    Path('tests/test_phase2_request_plan_builder.py'),
    Path('tests/test_phase2_request_plan_runner.py'),
]:
    ast.parse(path.read_text(encoding='utf-8'), filename=str(path))
    print(f'ast_parse_ok {path}')
PY
PYTHONDONTWRITEBYTECODE=1 python3 -B scripts/validate_tallow_contracts.py \
  --target-manifest artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json
./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl
```

Observed output:

```text
ast_parse_ok scripts/normalize_tallow_targets.py
ast_parse_ok scripts/build_tallow_request_plan.py
ast_parse_ok scripts/run_tallow_request_plan.py
ast_parse_ok scripts/validate_tallow_contracts.py
ast_parse_ok tests/test_phase2_request_plan_builder.py
ast_parse_ok tests/test_phase2_request_plan_runner.py
contract validation passed
check passed: 1 items, 0 warning(s)
```

### Execution report, artifact manifest, and redaction byte checks

Command:

```bash
cd /mnt/Personal/Nixe
PYTHONDONTWRITEBYTECODE=1 python3 -B - <<'PY'
import hashlib, json
from pathlib import Path
root = Path('.')
run_dir = root/'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof'
report_path = run_dir/'execution_report.json'
manifest_path = run_dir/'artifact_manifest.json'
plan_path = root/'artifacts/phase2/request-plans/local-get-post-graphql-runtime.request-plan.v1.json'
target_manifest_path = root/'artifacts/phase2/request-plans/local-get-post-graphql-runtime.target-manifest.v2.json'
report_text = report_path.read_text(encoding='utf-8')
report = json.loads(report_text)
manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
plan = json.loads(plan_path.read_text(encoding='utf-8'))
report_hash = hashlib.sha256(report_path.read_bytes()).hexdigest()
manifest_report = next(f for f in manifest['files'] if f['path'] == str(report_path))
plan_hash = hashlib.sha256(plan_path.read_bytes()).hexdigest()
target_hash = hashlib.sha256(target_manifest_path.read_bytes()).hexdigest()
body_path = run_dir/'requests/0001-local_graphql/response.body.redacted.txt'
request_artifact_path = run_dir/'requests/0001-local_graphql/request.redacted.json'
metadata_path = run_dir/'requests/0001-local_graphql/response.metadata.json'
body_bytes = body_path.read_bytes()
request_artifact_text = request_artifact_path.read_text(encoding='utf-8')
metadata = json.loads(metadata_path.read_text(encoding='utf-8'))
needles = [b'query Products', b'products(limit']
print('report_schema', report['schema_version'])
print('report_passed', report['passed'], 'exit_code', report['exit_code'])
print('summary', report['summary'])
print('request_statuses', [r['status'] for r in report['requests']])
print('request_methods', [r['method'] for r in report['requests']])
print('graphql_report_fields', report['requests'][1]['graphql'])
print('artifact_manifest_schema', manifest['schema_version'])
print('artifact_manifest_file_count', len(manifest['files']))
print('manifest_report_hash_matches', manifest_report['sha256'] == report_hash)
print('manifest_report_size_matches', manifest_report['size_bytes'] == report_path.stat().st_size)
print('report_plan_hash_matches', report['plan']['sha256'] == plan_hash)
print('report_target_manifest_hash_matches', report['plan']['source_manifest']['sha256'] == target_hash)
print('plan_request_count', plan['request_count'], 'legacy_compatible', plan['legacy_http_batch']['compatible'])
print('all_manifest_files_exist', all((root/f['path']).exists() if f['path'].startswith('artifacts/') else (manifest_path.parent/f['path']).exists() for f in manifest['files']))
print('graphql_response_body_path', body_path)
print('graphql_response_body_size_bytes', len(body_bytes))
print('graphql_response_body_sha256', hashlib.sha256(body_bytes).hexdigest())
print('graphql_response_metadata_body_size', metadata['body_size'])
print('graphql_response_metadata_body_sha256', metadata['body_sha256'])
print('graphql_response_metadata_redacted_body_sha256', metadata['redacted_body_sha256'])
print('graphql_response_redacted_sha_matches_metadata', hashlib.sha256(body_bytes).hexdigest() == metadata['redacted_body_sha256'])
print('raw_graphql_query_in_execution_report', any(n.decode() in report_text for n in needles))
print('raw_graphql_query_in_graphql_response_body_artifact', any(n in body_bytes for n in needles))
print('raw_graphql_query_in_request_redacted_artifact', any(n.decode() in request_artifact_text for n in needles))
print('redaction_marker_in_graphql_response_body_artifact', b'<redacted:sha256:' in body_bytes)
PY
```

Observed output:

```text
report_schema tallow.request_plan_run_report.v1
report_passed True exit_code 0
summary {'attempts': 4, 'blocked': 0, 'duration_ms': 15, 'executed': 3, 'failed': 0, 'planned': 3, 'succeeded': 3, 'unsupported': 0}
request_statuses ['succeeded', 'succeeded', 'succeeded']
request_methods ['GET', 'POST', 'GET']
graphql_report_fields {'operation_name': 'Products', 'operation_type': 'query', 'variables_sha256': '649c187d840a97ceebfecf4a5e8a1121655263c52487be7d5cd1970fe17e1bd3'}
artifact_manifest_schema tallow.artifact_manifest.v1
artifact_manifest_file_count 12
manifest_report_hash_matches True
manifest_report_size_matches True
report_plan_hash_matches True
report_target_manifest_hash_matches True
plan_request_count 3 legacy_compatible False
all_manifest_files_exist True
graphql_response_body_path artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/response.body.redacted.txt
graphql_response_body_size_bytes 183
graphql_response_body_sha256 7fb419350dd8792629b9eddc95aff782b217813fa9dbff2d1169173eebfe40b6
graphql_response_metadata_body_size 175
graphql_response_metadata_body_sha256 aab93ea6f9485740809f32230ec9ee1158460f588c412a0ea74fe142d583d191
graphql_response_metadata_redacted_body_sha256 7fb419350dd8792629b9eddc95aff782b217813fa9dbff2d1169173eebfe40b6
graphql_response_redacted_sha_matches_metadata True
raw_graphql_query_in_execution_report False
raw_graphql_query_in_graphql_response_body_artifact False
raw_graphql_query_in_request_redacted_artifact False
redaction_marker_in_graphql_response_body_artifact True
```

## Final acceptance command set

Run this set before claiming the current Phase 2 local/mock completion slice accepted. It intentionally does not run live external scraping.

```bash
cd /mnt/Personal/Nixe

# 0. Confirm review boundary. Dirty worktree is allowed, but Agent 09 should only add this report.
git status --short

# 1. Full Phase 1 Linux/CachyOS regression gate from a clean shell.
env -i HOME="$HOME" USER="$USER" PATH="/usr/local/sbin:/usr/local/bin:/usr/bin:/bin" SHELL="/bin/bash" TERM="${TERM:-dumb}" \
  bash --noprofile --norc -lc 'cd /mnt/Personal/Nixe && python3 scripts/phase1_smoke_ladder.py'

# 2. Phase 2 contract validator over both generated v2 manifests.
PYTHONDONTWRITEBYTECODE=1 python3 -B scripts/validate_tallow_contracts.py \
  --target-manifest artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json \
  --target-manifest artifacts/phase2/request-plans/local-get-post-graphql-runtime.target-manifest.v2.json

# 3. Producer and local/mock runtime regression suites.
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest \
  tests.test_phase2_request_plan_builder \
  tests.test_phase2_request_plan_runner \
  -v

# 4. Parse check without writing pyc files.
PYTHONDONTWRITEBYTECODE=1 python3 -B - <<'PY'
import ast
from pathlib import Path
for path in [
    Path('scripts/normalize_tallow_targets.py'),
    Path('scripts/build_tallow_request_plan.py'),
    Path('scripts/run_tallow_request_plan.py'),
    Path('scripts/validate_tallow_contracts.py'),
    Path('tests/test_phase2_request_plan_builder.py'),
    Path('tests/test_phase2_request_plan_runner.py'),
]:
    ast.parse(path.read_text(encoding='utf-8'), filename=str(path))
    print(f'ast_parse_ok {path}')
PY

# 5. Safe legacy downgrade syntax/typecheck only.
./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl

# 6. Artifact consistency and redaction-byte acceptance.
PYTHONDONTWRITEBYTECODE=1 python3 -B - <<'PY'
import hashlib, json
from pathlib import Path
root = Path('.')
run_dir = root/'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof'
report_path = run_dir/'execution_report.json'
manifest_path = run_dir/'artifact_manifest.json'
plan_path = root/'artifacts/phase2/request-plans/local-get-post-graphql-runtime.request-plan.v1.json'
target_manifest_path = root/'artifacts/phase2/request-plans/local-get-post-graphql-runtime.target-manifest.v2.json'
report_text = report_path.read_text(encoding='utf-8')
report = json.loads(report_text)
manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
plan = json.loads(plan_path.read_text(encoding='utf-8'))
report_hash = hashlib.sha256(report_path.read_bytes()).hexdigest()
manifest_report = next(f for f in manifest['files'] if f['path'] == str(report_path))
plan_hash = hashlib.sha256(plan_path.read_bytes()).hexdigest()
target_hash = hashlib.sha256(target_manifest_path.read_bytes()).hexdigest()
body_path = run_dir/'requests/0001-local_graphql/response.body.redacted.txt'
request_artifact_path = run_dir/'requests/0001-local_graphql/request.redacted.json'
metadata_path = run_dir/'requests/0001-local_graphql/response.metadata.json'
body_bytes = body_path.read_bytes()
request_artifact_text = request_artifact_path.read_text(encoding='utf-8')
metadata = json.loads(metadata_path.read_text(encoding='utf-8'))
needles = [b'query Products', b'products(limit']
checks = {
    'report_passed': report['passed'] is True and report['exit_code'] == 0,
    'summary_counts_ok': report['summary']['executed'] == 3 and report['summary']['succeeded'] == 3 and report['summary']['attempts'] == 4,
    'manifest_schema_ok': manifest['schema_version'] == 'tallow.artifact_manifest.v1',
    'manifest_file_count_ok': len(manifest['files']) == 12,
    'manifest_report_hash_matches': manifest_report['sha256'] == report_hash,
    'manifest_report_size_matches': manifest_report['size_bytes'] == report_path.stat().st_size,
    'report_plan_hash_matches': report['plan']['sha256'] == plan_hash,
    'report_target_manifest_hash_matches': report['plan']['source_manifest']['sha256'] == target_hash,
    'all_manifest_files_exist': all((root/f['path']).exists() if f['path'].startswith('artifacts/') else (manifest_path.parent/f['path']).exists() for f in manifest['files']),
    'graphql_response_redacted_sha_matches_metadata': hashlib.sha256(body_bytes).hexdigest() == metadata['redacted_body_sha256'],
    'raw_graphql_query_not_in_execution_report': not any(n.decode() in report_text for n in needles),
    'raw_graphql_query_not_in_graphql_response_body_artifact': not any(n in body_bytes for n in needles),
    'raw_graphql_query_not_in_request_redacted_artifact': not any(n.decode() in request_artifact_text for n in needles),
    'redaction_marker_in_graphql_response_body_artifact': b'<redacted:sha256:' in body_bytes,
}
for key, value in checks.items():
    print(key, value)
print('graphql_response_body_size_bytes', len(body_bytes))
print('graphql_response_body_sha256', hashlib.sha256(body_bytes).hexdigest())
raise SystemExit(0 if all(checks.values()) else 1)
PY
```

Expected acceptance output highlights:

```text
Summary: pass=17 warn=0 fail=0
Report: /mnt/Personal/Nixe/artifacts/phase1/phase1_smoke_ladder_report.json
contract validation passed
Ran 9 tests
OK
ast_parse_ok scripts/normalize_tallow_targets.py
ast_parse_ok scripts/build_tallow_request_plan.py
ast_parse_ok scripts/run_tallow_request_plan.py
ast_parse_ok scripts/validate_tallow_contracts.py
ast_parse_ok tests/test_phase2_request_plan_builder.py
ast_parse_ok tests/test_phase2_request_plan_runner.py
check passed: 1 items, 0 warning(s)
report_passed True
summary_counts_ok True
manifest_schema_ok True
manifest_file_count_ok True
manifest_report_hash_matches True
manifest_report_size_matches True
report_plan_hash_matches True
report_target_manifest_hash_matches True
all_manifest_files_exist True
graphql_response_redacted_sha_matches_metadata True
raw_graphql_query_not_in_execution_report True
raw_graphql_query_not_in_graphql_response_body_artifact True
raw_graphql_query_not_in_request_redacted_artifact True
redaction_marker_in_graphql_response_body_artifact True
graphql_response_body_size_bytes 183
graphql_response_body_sha256 7fb419350dd8792629b9eddc95aff782b217813fa9dbff2d1169173eebfe40b6
```

## Blocker mapping

| Blocker | Current result | Acceptance implication | Remaining blocker work |
| --- | --- | --- | --- |
| BLK-008 | Partial, materially advanced. Contract, normalization, request-plan generation, guarded legacy TL, and local/mock direct runtime execution are validated. | The current local/mock BLK-008 slice can be accepted if final gates pass. Do not close BLK-008. | Add live/external request-plan policy gates, robots/allowlist/rate-limit enforcement, vault-backed `auth_ref` resolver and redaction proof, browser fallback execution, screenshot/HAR handling, and production compliance enforcement. Decide later whether to promote Rust/Tallow-native CLI integration. |
| BLK-009 | Open. Extraction schema contract exists and validates. | Do not claim schema-first extraction production readiness. | Migrate extractors/row validators to the extraction schema; add parser registry, confidence/null reasons, selector drift signals, quarantine, and output-quality gates. |
| BLK-010 | Open. Runtime/docs/tests drift is acknowledged; no generated stdlib surface manifest was found. | Do not claim stdlib/runtime/docs/tests synchronization. | Generate `stdlib_surface_manifest.json` and add scraper-critical conformance tests across `.tl` declarations, Rust dispatch, interpreter behavior, docs, tests, and examples. |
| BLK-015 | Open. Artifact manifest contract exists and local redacted response artifact proof now passes byte checks. | Accept local/mock artifact/redaction proof only; do not claim production compliance. | Enforce legal metadata, credential vault, secret redaction, retention purge, audit reports, replay approval, and compliance reports in production run paths. |
| QA-FAIL-001 | Fixed in current repo/artifacts. Prior issue: GraphQL response body artifact was labeled redacted but contained raw query text. | Redaction acceptance must include byte-level artifact checks, not just report-level query absence. | Keep `tests/test_phase2_request_plan_runner.py` redaction assertions and final artifact byte checks in the release gate. |

## Non-claims

This matrix does not approve or claim:

- live external scraping;
- robots/allowlist/rate-limit production enforcement;
- vault-backed auth execution;
- browser fallback execution;
- screenshot/HAR capture;
- full production compliance gates;
- benchmark/performance readiness;
- Windows/PowerShell support;
- BLK-008, BLK-009, BLK-010, or BLK-015 closure.
