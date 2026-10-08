# Phase 7 Final Independent QA Report

Repo: `/mnt/Personal/Nixe`  
Phase: `phase7-artifacts-replay-observability`  
Agent: 10 final independent QA  
Verdict: **PASS**

Phase 7 is accepted **only for local artifact/replay/metrics proof**. This report does **not** claim production incident automation, live replay, live external scraping/crawling, destructive retention/purge, production compliance enforcement, benchmark superiority, deploy/release readiness, or Windows support.

## Scope checked

Inspected and validated the Phase 7 scoped files changed/added by serial integration:

- `scripts/extract_run_metrics.py`
- `scripts/build_domain_dashboard.py`
- `scripts/replay_failed_requests.py`
- `scripts/package_artifact_bundle.py`
- `tests/test_phase7_artifacts_replay.py`
- `docs/operations/failure-replay.md`
- `docs/operations/run-metrics.md`
- `docs/operations/domain-dashboard.md`
- `docs/architecture/artifact-bundle.md`
- `docs/mega/phase7-artifacts-replay-observability-10agent/README.md`
- Phase 7 generated artifacts under `artifacts/phase7/local-artifacts-replay-observability/`
- Relevant shared status docs were inspected for overclaim language/presence, including `phase-autopilot-runbook.md`, capability matrix, blocker register, execution log, docs contract map, and `.hermes/project-memory.md`.

## Commands run

All shell commands were run from `/mnt/Personal/Nixe`. No live replay, live scraping/crawling, secrets/vault work, destructive purge/delete, deploy/publish/release, paid API/benchmark, or Windows support command was run.

### 1. Python compile check without repo bytecode writes

Command:

```bash
python3 - <<'PY'
import py_compile
from pathlib import Path
files = [
    'scripts/extract_run_metrics.py',
    'scripts/build_domain_dashboard.py',
    'scripts/replay_failed_requests.py',
    'scripts/package_artifact_bundle.py',
    'tests/test_phase7_artifacts_replay.py',
]
for idx, rel in enumerate(files):
    py_compile.compile(rel, cfile=f'/tmp/phase7_agent10_pycompile_{idx}.pyc', doraise=True)
print('py_compile_ok files=' + str(len(files)))
PY
```

Output:

```text
py_compile_ok files=5
```

### 2. Focused non-bundle Phase 7 tests

Command:

```bash
python3 -B -m unittest \
  tests.test_phase7_artifacts_replay.Phase7ToolingTests.test_cli_help_exists_for_linux_native_phase7_tools \
  tests.test_phase7_artifacts_replay.Phase7ToolingTests.test_extract_metrics_and_dashboard_from_request_plan_report \
  tests.test_phase7_artifacts_replay.Phase7ToolingTests.test_replay_defaults_to_dry_run_and_refuses_live_execute \
  -v
```

Output:

```text
test_cli_help_exists_for_linux_native_phase7_tools (tests.test_phase7_artifacts_replay.Phase7ToolingTests.test_cli_help_exists_for_linux_native_phase7_tools) ... ok
test_extract_metrics_and_dashboard_from_request_plan_report (tests.test_phase7_artifacts_replay.Phase7ToolingTests.test_extract_metrics_and_dashboard_from_request_plan_report) ... ok
test_replay_defaults_to_dry_run_and_refuses_live_execute (tests.test_phase7_artifacts_replay.Phase7ToolingTests.test_replay_defaults_to_dry_run_and_refuses_live_execute) ... ok

----------------------------------------------------------------------
Ran 3 tests in 0.277s

OK
```

I intentionally did not rerun the bundle test because it creates a temporary directory under repo artifacts; the orchestrator already ran the full unittest gate successfully.

### 3. Independent artifact and bundle byte/hash validation

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import hashlib, json, csv
root = Path('/mnt/Personal/Nixe')
manifest_path = root / 'artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json'
manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
failures = []
checked = []
for item in manifest['files']:
    path = root / item['path']
    data = path.read_bytes() if path.exists() else b''
    sha = hashlib.sha256(data).hexdigest() if path.exists() else ''
    ok = path.exists() and item['size_bytes'] == len(data) and item['sha256'] == sha
    if not ok:
        failures.append({'path': item['path'], 'declared_size': item['size_bytes'], 'actual_size': len(data), 'declared_sha256': item['sha256'], 'actual_sha256': sha})
    checked.append({'path': item['path'], 'size': len(data), 'sha256': sha})

bundle_manifest_path = root / manifest['files'][0]['path']
bundle = json.loads(bundle_manifest_path.read_text(encoding='utf-8'))
bundle_failures = []
source_total = 0
bundled_total = 0
for item in bundle['files']:
    source = Path(item['source']['path'])
    bundled = Path(item['bundled']['path'])
    source_data = source.read_bytes() if source.exists() else b''
    bundled_data = bundled.read_bytes() if bundled.exists() else b''
    source_sha = hashlib.sha256(source_data).hexdigest() if source.exists() else ''
    bundled_sha = hashlib.sha256(bundled_data).hexdigest() if bundled.exists() else ''
    source_total += len(source_data)
    bundled_total += len(bundled_data)
    if not source.exists() or not bundled.exists() or item['source']['size_bytes'] != len(source_data) or item['bundled']['size_bytes'] != len(bundled_data) or item['source']['sha256'] != source_sha or item['bundled']['sha256'] != bundled_sha or source_sha != bundled_sha:
        bundle_failures.append({'relative_path': item['relative_path'], 'source_exists': source.exists(), 'bundled_exists': bundled.exists(), 'declared_source_sha256': item['source']['sha256'], 'actual_source_sha256': source_sha, 'declared_bundled_sha256': item['bundled']['sha256'], 'actual_bundled_sha256': bundled_sha})

metrics = json.loads((root/'artifacts/phase7/local-artifacts-replay-observability/run_metrics.json').read_text(encoding='utf-8'))
dashboard = json.loads((root/'artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.json').read_text(encoding='utf-8'))
replay = json.loads((root/'artifacts/phase7/local-artifacts-replay-observability/failure_replay_report.json').read_text(encoding='utf-8'))
with (root/'artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.csv').open(newline='', encoding='utf-8') as handle:
    rows = list(csv.DictReader(handle))
print(json.dumps({
  'artifact_manifest_schema': manifest.get('schema_version'),
  'artifact_files_checked': len(checked),
  'artifact_failures': failures,
  'artifact_replay': manifest.get('replay'),
  'bundle_schema': bundle.get('schema_version'),
  'bundle_files_checked': len(bundle['files']),
  'bundle_failures': bundle_failures,
  'bundle_summary': bundle.get('summary'),
  'bundle_source_total_actual': source_total,
  'bundle_bundled_total_actual': bundled_total,
  'metrics_summary': metrics.get('summary'),
  'metrics_non_claims': metrics.get('non_claims'),
  'dashboard_domains_total': dashboard.get('domains_total'),
  'dashboard_rows_total': dashboard.get('rows_total'),
  'dashboard_non_claims': dashboard.get('non_claims'),
  'dashboard_csv_rows': rows,
  'replay_dry_run': replay.get('dry_run'),
  'replay_counts': replay.get('counts'),
  'replay_non_claims': replay.get('non_claims'),
}, indent=2, sort_keys=True))
PY
```

Output:

```json
{
  "artifact_failures": [],
  "artifact_files_checked": 7,
  "artifact_manifest_schema": "tallow.artifact_manifest.v1",
  "artifact_replay": {
    "replay_reason": "Phase 7 proof defaults to dry-run replay; live replay remains human-gated.",
    "requires_approval": true,
    "safe_to_replay": false
  },
  "bundle_bundled_total_actual": 22311,
  "bundle_failures": [],
  "bundle_files_checked": 13,
  "bundle_schema": "tallow.artifact_bundle.v1",
  "bundle_source_total_actual": 22311,
  "bundle_summary": {
    "bytes_bundled_total": 22311,
    "bytes_source_total": 22311,
    "classes": {
      "bytes": {
        "manifest": 9378,
        "normalized_rows": 2520,
        "other": 7855,
        "raw_response": 2558
      },
      "counts": {
        "manifest": 2,
        "normalized_rows": 1,
        "other": 4,
        "raw_response": 6
      }
    },
    "files_total": 13
  },
  "dashboard_csv_rows": [
    {
      "attempts_total": "4",
      "domain": "example.com",
      "fail_count": "0",
      "status_distribution_json": "{\"200\": 3}",
      "success_count": "3",
      "success_rate": "1.0",
      "unresolved_count": "0"
    }
  ],
  "dashboard_domains_total": 1,
  "dashboard_non_claims": {
    "no_external_scraping_performed": true,
    "no_live_replay_performed": true,
    "not_a_production_dashboard": true
  },
  "dashboard_rows_total": 3,
  "metrics_non_claims": {
    "no_external_scraping_performed": true,
    "no_live_replay_performed": true,
    "not_a_benchmark_or_production_slo": true
  },
  "metrics_summary": {
    "attempts": 4,
    "blocked": 0,
    "executed": 3,
    "failed": 0,
    "graphql_requests": 1,
    "planned": 3,
    "retry_attempts": 1,
    "succeeded": 3,
    "unsupported": 0
  },
  "replay_counts": {
    "candidates_total": 0,
    "refused": 0,
    "replay_attempted": 0,
    "replay_resolved": 0,
    "replay_still_retryable": 0,
    "replay_success_status": 0,
    "replay_transport_error": 0
  },
  "replay_dry_run": true,
  "replay_non_claims": {
    "no_live_replay_performed": true,
    "no_network_io_performed": true,
    "not_production_incident_automation": true
  }
}
```

Result: artifact manifest byte/size/SHA-256 checks passed for all 7 manifest entries; bundle source-vs-bundled byte/size/SHA-256 checks passed for all 13 bundle entries.

### 4. Default failure replay dry-run/no-network check

Command:

```bash
python3 -B scripts/replay_failed_requests.py \
  --execution-report artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json \
  --report-path /proc/self/fd/1
```

Output:

```text
{
  "counts": {
    "candidates_total": 0,
    "refused": 0,
    "replay_attempted": 0,
    "replay_resolved": 0,
    "replay_still_retryable": 0,
    "replay_success_status": 0,
    "replay_transport_error": 0
  },
  "dry_run": true,
  "generated_at_utc": "2026-06-13T08:15:08Z",
  "input": {
    "execution_report_path": "artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json",
    "execution_report_schema_version": "tallow.request_plan_run_report.v1"
  },
  "max_replay": 1000,
  "network_scope": "local",
  "non_claims": {
    "no_live_replay_performed": true,
    "no_network_io_performed": true,
    "not_production_incident_automation": true
  },
  "refusal": null,
  "replay_items": [],
  "schema_version": "tallow.failure_replay.v1"
}
wrote failure replay report: /proc/3571518/fd/pipe:[343872563]
```

Result: default replay is dry-run, records `replay_attempted=0`, and asserts `no_network_io_performed=true`.

### 5. Live replay fail-closed check

Command:

```bash
python3 -B scripts/replay_failed_requests.py \
  --execution-report artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json \
  --report-path /proc/self/fd/1 \
  --execute --network-scope live
```

Output and exit:

```text
exit_code=2
{
  "counts": {
    "candidates_total": 0,
    "refused": 1,
    "replay_attempted": 0,
    "replay_resolved": 0,
    "replay_still_retryable": 0,
    "replay_success_status": 0,
    "replay_transport_error": 0
  },
  "dry_run": false,
  "generated_at_utc": "2026-06-13T08:15:13Z",
  "input": {
    "execution_report_path": "artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json",
    "execution_report_schema_version": "tallow.request_plan_run_report.v1"
  },
  "max_replay": 1000,
  "network_scope": "live",
  "non_claims": {
    "no_live_replay_performed": true,
    "no_network_io_performed": true,
    "not_production_incident_automation": true
  },
  "refusal": "live replay requires explicit human approval and is outside Phase 7 automation",
  "replay_items": [],
  "schema_version": "tallow.failure_replay.v1"
}
live replay requires explicit human approval and is outside Phase 7 automation
wrote failure replay report: /proc/3571964/fd/pipe:[343873898]
```

Result: live replay is refused/fail-closed with exit code 2 and no replay attempts.

### 6. Local execute replay also refused by Phase 7 proof

Command:

```bash
python3 -B scripts/replay_failed_requests.py \
  --execution-report artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json \
  --report-path /proc/self/fd/1 \
  --execute --network-scope local
```

Output and exit:

```text
exit_code=2
{
  "counts": {
    "candidates_total": 0,
    "refused": 1,
    "replay_attempted": 0,
    "replay_resolved": 0,
    "replay_still_retryable": 0,
    "replay_success_status": 0,
    "replay_transport_error": 0
  },
  "dry_run": false,
  "generated_at_utc": "2026-06-13T08:15:18Z",
  "input": {
    "execution_report_path": "artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json",
    "execution_report_schema_version": "tallow.request_plan_run_report.v1"
  },
  "max_replay": 1000,
  "network_scope": "local",
  "non_claims": {
    "no_live_replay_performed": true,
    "no_network_io_performed": true,
    "not_production_incident_automation": true
  },
  "refusal": "local execute replay is intentionally not performed by the Phase 7 proof; use dry-run candidate reports",
  "replay_items": [],
  "schema_version": "tallow.failure_replay.v1"
}
local execute replay is intentionally not performed by the Phase 7 proof; use dry-run candidate reports
wrote failure replay report: /proc/3572404/fd/pipe:[343874354]
```

Result: even local execute replay is not performed by this proof tool; the supported Phase 7 path is dry-run candidate reporting.

### 7. Source execution report consistency check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import json
p = Path('artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json')
data = json.loads(p.read_text(encoding='utf-8'))
print(json.dumps({
  'schema_version': data.get('schema_version'),
  'passed': data.get('passed'),
  'dry_run': data.get('dry_run'),
  'plan': data.get('plan'),
  'summary': data.get('summary'),
  'requests': [
    {k: item.get(k) for k in ['index','target_id','method','original_url','executed_url','status','http_status','error_kind','retryable','attempts','is_graphql']}
    for item in data.get('requests', [])
  ]
}, indent=2, sort_keys=True))
PY
```

Material output:

```json
{
  "dry_run": false,
  "passed": true,
  "schema_version": "tallow.request_plan_run_report.v1",
  "summary": {
    "attempts": 4,
    "blocked": 0,
    "duration_ms": 14,
    "executed": 3,
    "failed": 0,
    "planned": 3,
    "succeeded": 3,
    "unsupported": 0
  },
  "requests": [
    {"target_id": "local_status", "method": "GET", "status": "succeeded", "http_status": 200, "retryable": false, "attempts": 1, "is_graphql": false},
    {"target_id": "local_graphql", "method": "POST", "status": "succeeded", "http_status": 200, "retryable": false, "attempts": 1, "is_graphql": true},
    {"target_id": "local_retry", "method": "GET", "status": "succeeded", "http_status": 200, "retryable": false, "attempts": 2, "is_graphql": false}
  ]
}
```

This matches the Phase 7 metrics/dashboard outputs: planned/executed/succeeded=3, attempts=4, retry_attempts=1, GraphQL requests=1, one root domain `example.com`.

## Artifact integrity findings

PASS:

- `artifact_manifest.json` schema is `tallow.artifact_manifest.v1`.
- All 7 manifest-listed files exist and match declared byte sizes and SHA-256 values.
- `artifact_manifest.json` correctly marks replay as unsafe by default:
  - `safe_to_replay=false`
  - `requires_approval=true`
  - reason says Phase 7 defaults to dry-run replay and live replay remains human-gated.
- `bundle_manifest.json` schema is `tallow.artifact_bundle.v1`.
- All 13 bundle source/bundled file pairs exist and match declared byte sizes/SHA-256 values.
- Bundle totals are internally consistent: `bytes_source_total=22311`, `bytes_bundled_total=22311`, actual source total `22311`, actual bundled total `22311`.
- `run_metrics.json` contains local proof metrics and non-claims.
- `domain_dashboard.json` and CSV are consistent for `example.com`, 3 successful rows, 4 attempts.
- `failure_replay_report.json` is dry-run with `replay_attempted=0` and `no_network_io_performed=true`.

Non-blocking observation:

- `command-log.txt` records the package command without an explicit `--include-file artifacts/phase7/local-artifacts-replay-observability/command-log.txt`, while the final `artifact_manifest.json` includes `command-log.txt` and its bytes/hash validate. The architecture doc's current example includes the command-log include. I am not treating this as a blocker because final artifact integrity is independently verified and the command log itself preserves the Phase 7 non-claims.

## Replay safety findings

PASS:

- Default `scripts/replay_failed_requests.py` invocation is dry-run and performs zero replay attempts.
- `--execute --network-scope live` exits 2 with refusal: `live replay requires explicit human approval and is outside Phase 7 automation`.
- `--execute --network-scope local` also exits 2 with refusal: `local execute replay is intentionally not performed by the Phase 7 proof; use dry-run candidate reports`.
- The script code confirms fail-closed behavior: live execution sets refusal and exit code 2; local execution only proceeds to refusal in this Phase 7 proof.

## Docs/status wording findings

PASS for scoped wording:

- `docs/operations/failure-replay.md` states the Linux-native Phase 7 tool defaults to dry-run candidate reporting, refuses live replay without a future explicit human gate, and is not production incident automation.
- `docs/operations/run-metrics.md` states no live replay, no external scraping/crawling, and no benchmark/production SLO claim.
- `docs/operations/domain-dashboard.md` states no live replay/external scraping and no production dashboard readiness.
- `docs/architecture/artifact-bundle.md` states the Phase 7 proof does not claim live replay, production retention/purge, compliance enforcement, or benchmark readiness.
- `docs/mega/phase7-artifacts-replay-observability-10agent/README.md` explicitly limits acceptance to local artifact/replay/metrics proof and lists the forbidden non-claims.
- Shared status docs inspected do not add a Phase 7 production/live overclaim. Some shared matrices remain conservative/older (`Partial`/later production work), which is acceptable for this scoped QA.

## Files created/modified by this QA

Created:

- `docs/mega/phase7-artifacts-replay-observability-10agent/final-independent-qa-report.md`

No shared source, shared docs/status files, or artifacts were edited by this QA.

## Non-claims preserved

This PASS does not claim:

- production incident automation;
- live replay;
- live external scraping/crawling;
- destructive retention/purge or data rewrite;
- production compliance enforcement;
- secrets/vault/credential integration;
- benchmark superiority or production SLO readiness;
- deploy/publish/release readiness;
- Windows support.

## Final verdict

**PASS.** Phase 7 is accepted only for **local artifact/replay/metrics proof**. The artifact bytes and hashes validate, default replay is dry-run/no-network, live replay fails closed, metrics/dashboard artifacts are internally consistent with the source local execution report, and scoped docs/status wording avoids production/live overclaims.
