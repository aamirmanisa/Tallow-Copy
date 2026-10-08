# Agent 07 — Artifacts / Observability / Reporting Audit

Phase: `phase7-artifacts-replay-observability`  
Role: report-only artifacts-observability-reporting audit  
Workspace: `/mnt/Personal/Nixe`  
Write scope used: this file only

## Scope guard

- I did **not** run live replay, scraping, deploy, purge/delete, paid API work, secrets setup, or Windows support work.
- I did **not** edit shared source/docs/scripts/artifacts.
- The only created/modified file is this assigned report: `docs/mega/phase7-artifacts-replay-observability-10agent/agent-07-artifacts-observability.md`.
- PowerShell-based Phase 7 helpers could not be executed in this Linux environment because `pwsh` / `powershell` is not installed; I audited them by reading source and used Python read-only probes for artifact integrity.

## Commands and exact outputs

### 1) Focus artifact inventory

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
for base in ['artifacts/phase2/request-plan-runs','artifacts/phase4','artifacts/phase5']:
    p=root/base
    print(base)
    for child in sorted(p.rglob('*')):
        if child.is_file():
            print(f"  {child.relative_to(root)} ({child.stat().st_size} bytes)")
PY
```

Output:

```text
artifacts/phase2/request-plan-runs
  artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json (1521 bytes)
  artifacts/phase2/request-plan-runs/live-policy-preflight-proof/execution_report.json (2679 bytes)
  artifacts/phase2/request-plan-runs/live-policy-preflight-proof/request_plan.v1.json (1748 bytes)
  artifacts/phase2/request-plan-runs/live-policy-preflight-proof/requests.jsonl (447 bytes)
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json (4127 bytes)
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json (5251 bytes)
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/request_plan.v1.json (5369 bytes)
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0000-local_status/request.redacted.json (762 bytes)
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0000-local_status/response.body.redacted.txt (76 bytes)
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0000-local_status/response.metadata.json (750 bytes)
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/request.redacted.json (983 bytes)
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/response.body.redacted.txt (183 bytes)
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/response.metadata.json (745 bytes)
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0002-local_retry/request.redacted.json (741 bytes)
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0002-local_retry/response.body.redacted.txt (66 bytes)
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0002-local_retry/response.metadata.json (738 bytes)
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests.jsonl (2520 bytes)
artifacts/phase4
  artifacts/phase4/browser-fallback-service-local/README.txt (164 bytes)
  artifacts/phase4/browser-fallback-service-local/artifact_manifest.json (2588 bytes)
  artifacts/phase4/browser-fallback-service-local/command-log.txt (58 bytes)
  artifacts/phase4/browser-fallback-service-local/decision-report.json (6775 bytes)
  artifacts/phase4/browser-fallback-service-local/hash-checks.json (1159 bytes)
  artifacts/phase4/browser-fallback-service-local/metrics.json (289 bytes)
artifacts/phase5
  artifacts/phase5/extraction_rows/artifact_manifest.json (2634 bytes)
  artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl (2770 bytes)
  artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl (1406 bytes)
  artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json (1505 bytes)
  artifacts/phase5/extraction_rows/validation_report.json (1504 bytes)
```

### 2) Manifest hash/size/schema-class probe

Command:

```bash
python3 - <<'PY'
import json, hashlib, os
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
manifest_paths=[
 root/'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json',
 root/'artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json',
 root/'artifacts/phase4/browser-fallback-service-local/artifact_manifest.json',
 root/'artifacts/phase5/extraction_rows/artifact_manifest.json',
]
schema_enum={'manifest','raw_response','normalized_rows','metrics','logs','screenshot','har','quarantine','other'}
for mp in manifest_paths:
    doc=json.loads(mp.read_text())
    mismatches=[]; missing=[]; size_mismatches=[]; enum_violations=[]; resolved=[]
    for f in doc.get('files',[]):
        rel=f.get('path','')
        candidates=[root/rel, mp.parent/rel]
        p=next((c for c in candidates if c.exists()), None)
        if f.get('artifact_class') not in schema_enum:
            enum_violations.append((rel,f.get('artifact_class')))
        if f.get('exists') and p is None:
            missing.append(rel); continue
        if p:
            data=p.read_bytes(); h=hashlib.sha256(data).hexdigest(); sz=len(data)
            resolved.append((rel, str(p.relative_to(root)), sz, h[:12]))
            if f.get('sha256') and h != f.get('sha256'):
                mismatches.append((rel,f.get('sha256'),h))
            if f.get('size_bytes') is not None and sz != f.get('size_bytes'):
                size_mismatches.append((rel,f.get('size_bytes'),sz))
    print(f"MANIFEST {mp.relative_to(root)}")
    print(f"  artifact_id={doc.get('artifact_id')} schema={doc.get('schema_version')} files={len(doc.get('files',[]))} redaction={doc.get('redaction',{}).get('status')} safe_to_replay={doc.get('replay',{}).get('safe_to_replay')} requires_approval={doc.get('replay',{}).get('requires_approval')} retention_days={doc.get('retention',{}).get('retention_days')}")
    print(f"  hash_mismatches={len(mismatches)} size_mismatches={len(size_mismatches)} missing_declared={len(missing)} artifact_class_schema_enum_violations={len(enum_violations)}")
    if enum_violations:
        for rel,cls in enum_violations: print(f"    enum_violation {rel} class={cls}")
    if mismatches:
        for rel,exp,act in mismatches: print(f"    hash_mismatch {rel} expected={exp} actual={act}")
    if size_mismatches:
        for rel,exp,act in size_mismatches: print(f"    size_mismatch {rel} expected={exp} actual={act}")
    if missing:
        for rel in missing: print(f"    missing {rel}")
    classes={}
    for f in doc.get('files',[]): classes[f.get('artifact_class')]=classes.get(f.get('artifact_class'),0)+1
    print('  classes=' + ','.join(f'{k}:{v}' for k,v in sorted(classes.items())))
PY
```

Output:

```text
MANIFEST artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json
  artifact_id=local-get-post-graphql-runtime-proof schema=tallow.artifact_manifest.v1 files=12 redaction=passed safe_to_replay=False requires_approval=True retention_days=7
  hash_mismatches=0 size_mismatches=0 missing_declared=0 artifact_class_schema_enum_violations=0
  classes=manifest:1,metrics:1,normalized_rows:1,other:3,raw_response:6
MANIFEST artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json
  artifact_id=live-policy-preflight-proof schema=tallow.artifact_manifest.v1 files=3 redaction=passed safe_to_replay=False requires_approval=True retention_days=7
  hash_mismatches=0 size_mismatches=0 missing_declared=0 artifact_class_schema_enum_violations=0
  classes=manifest:1,metrics:1,normalized_rows:1
MANIFEST artifacts/phase4/browser-fallback-service-local/artifact_manifest.json
  artifact_id=phase4-browser-fallback-service-local-proof schema=tallow.artifact_manifest.v1 files=5 redaction=not_required safe_to_replay=True requires_approval=False retention_days=30
  hash_mismatches=0 size_mismatches=0 missing_declared=0 artifact_class_schema_enum_violations=4
    enum_violation artifacts/phase4/browser-fallback-service-local/decision-report.json class=fallback_decision_report
    enum_violation artifacts/phase4/browser-fallback-service-local/command-log.txt class=command_log
    enum_violation artifacts/phase4/browser-fallback-service-local/README.txt class=readme
    enum_violation artifacts/phase4/browser-fallback-service-local/hash-checks.json class=hash_checks
  classes=command_log:1,fallback_decision_report:1,hash_checks:1,metrics:1,readme:1
MANIFEST artifacts/phase5/extraction_rows/artifact_manifest.json
  artifact_id=phase5-local-mock-extraction-rows schema=tallow.artifact_manifest.v1 files=4 redaction=not_required safe_to_replay=True requires_approval=False retention_days=30
  hash_mismatches=0 size_mismatches=0 missing_declared=0 artifact_class_schema_enum_violations=0
  classes=metrics:2,normalized_rows:1,quarantine:1
```

### 3) Available report / metric fields in existing artifacts

Command:

```bash
python3 - <<'PY'
import json, csv
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
paths=[
 root/'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json',
 root/'artifacts/phase2/request-plan-runs/live-policy-preflight-proof/execution_report.json',
 root/'artifacts/phase4/browser-fallback-service-local/metrics.json',
 root/'artifacts/phase4/browser-fallback-service-local/decision-report.json',
 root/'artifacts/phase5/extraction_rows/validation_report.json',
 root/'artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json',
]
for p in paths:
    doc=json.loads(p.read_text())
    print(f"JSON {p.relative_to(root)}")
    print('  top_keys=' + ','.join(doc.keys()))
    if 'summary' in doc and isinstance(doc['summary'], dict): print('  summary_keys=' + ','.join(doc['summary'].keys()))
    if 'counts' in doc and isinstance(doc['counts'], dict): print('  counts=' + json.dumps(doc['counts'], sort_keys=True))
    if 'metrics' in doc and isinstance(doc['metrics'], dict): print('  metrics_keys=' + ','.join(doc['metrics'].keys()))
    if 'requests' in doc and isinstance(doc['requests'], list):
        print(f"  requests_count={len(doc['requests'])}")
        if doc['requests']:
            print('  request_item_keys=' + ','.join(doc['requests'][0].keys()))
    if 'rows' in doc and isinstance(doc['rows'], list):
        print(f"  rows_count={len(doc['rows'])}")
        if doc['rows']:
            print('  row_item_keys=' + ','.join(doc['rows'][0].keys()))
print('JSONL artifacts')
for p in [root/'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests.jsonl', root/'artifacts/phase2/request-plan-runs/live-policy-preflight-proof/requests.jsonl', root/'artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl', root/'artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl']:
    lines=[json.loads(l) for l in p.read_text().splitlines() if l.strip()]
    keys=sorted(set().union(*(d.keys() for d in lines))) if lines else []
    print(f"  {p.relative_to(root)} lines={len(lines)} keys={','.join(keys)}")
    if lines: print('    first=' + json.dumps(lines[0], sort_keys=True)[:500])
PY
```

Output:

```text
JSON artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json
  top_keys=dry_run,exit_code,gates,generated_at_utc,mode,output,passed,plan,requests,runner,schema_version,summary,unsupported
  summary_keys=attempts,blocked,duration_ms,executed,failed,planned,succeeded,unsupported
  requests_count=3
  request_item_keys=artifacts,attempt_records,attempts,blocked_reasons,body_len,content_type,error_kind,error_message,executed_url,graphql,http_status,index,is_graphql,method,original_url,response_sha256,retryable,status,target_id
JSON artifacts/phase2/request-plan-runs/live-policy-preflight-proof/execution_report.json
  top_keys=dry_run,exit_code,gates,generated_at_utc,mode,output,passed,plan,requests,runner,schema_version,summary,unsupported
  summary_keys=attempts,blocked,duration_ms,executed,failed,planned,succeeded,unsupported
  requests_count=1
  request_item_keys=artifacts,attempts,blocked_reasons,body_len,content_type,error_kind,error_message,executed_url,graphql,http_status,index,is_graphql,method,original_url,response_sha256,status,target_id
JSON artifacts/phase4/browser-fallback-service-local/metrics.json
  top_keys=total_decisions,planned_fail_closed,blocked_by_policy,blocked_by_budget,http_only,live_launch_refusals,budget_refusals,pipe_refusals,artifact_capture_refusals,performed_network_io,captured_artifacts
JSON artifacts/phase4/browser-fallback-service-local/decision-report.json
  top_keys=schema_version,phase,run_id,decisions,metrics,non_claims
  metrics_keys=total_decisions,planned_fail_closed,blocked_by_policy,blocked_by_budget,http_only,live_launch_refusals,budget_refusals,pipe_refusals,artifact_capture_refusals,performed_network_io,captured_artifacts
JSON artifacts/phase5/extraction_rows/validation_report.json
  top_keys=checked_paths,confidence_summary,drift_summary,error_counts,generated_at_utc,hard_error_count,non_claims,null_reason_counts,passed,rows_quarantined,rows_total,rows_valid,schema_version,selector_health_summary,violations
JSON artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json
  top_keys=checked_paths,confidence_summary,drift_summary,error_counts,generated_at_utc,hard_error_count,non_claims,null_reason_counts,passed,rows_quarantined,rows_total,rows_valid,schema_version,selector_health_summary,violations
JSONL artifacts
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests.jsonl lines=3 keys=artifacts,attempt_records,attempts,blocked_reasons,body_len,content_type,error_kind,error_message,executed_url,graphql,http_status,index,is_graphql,method,original_url,response_sha256,retryable,status,target_id
    first={"artifacts": {"response_body": "requests/0000-local_status/response.body.redacted.txt", "response_metadata": "requests/0000-local_status/response.metadata.json"}, "attempt_records": [{"attempt": 1, "duration_ms": 2, "error_kind": "none", "http_status": 200, "success": true}], "attempts": 1, "blocked_reasons": [], "body_len": 85, "content_type": "application/json", "error_kind": "none", "error_message": null, "executed_url": "http://127.0.0.1:38491/status?case=get", "graphql": null, "http_status
  artifacts/phase2/request-plan-runs/live-policy-preflight-proof/requests.jsonl lines=1 keys=artifacts,attempts,blocked_reasons,body_len,content_type,error_kind,error_message,executed_url,graphql,http_status,index,is_graphql,method,original_url,response_sha256,status,target_id
    first={"artifacts": {"response_body": null, "response_metadata": null}, "attempts": 0, "blocked_reasons": [], "body_len": 0, "content_type": null, "error_kind": "none", "error_message": null, "executed_url": null, "graphql": null, "http_status": null, "index": 0, "is_graphql": false, "method": "GET", "original_url": "https://example.com/status", "response_sha256": null, "status": "policy_preflight_passed", "target_id": "example_status_policy_only"}
  artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl lines=2 keys=entity,extracted_at_utc,extraction_schema_id,extraction_schema_version,fields,mode,non_claims,quality,row_confidence,row_id,row_index,run_id,schema_version,source_url,status,target_id
    first={"entity": "product_listing", "extracted_at_utc": "2026-06-13T00:00:00Z", "extraction_schema_id": "example.product_listing.v1", "extraction_schema_version": "tallow.extraction_schema.v1", "fields": {"name": {"confidence": 0.95, "degraded": false, "null_reason": null, "required": true, "selector": "schema.org/Product.name", "selector_kind": "ld_json", "source_evidence": "method:json_ld", "type": "string", "value": "Local Mock Granola"}, "price": {"confidence": 0.95, "degraded": false, "null_reaso
  artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl lines=1 keys=entity,extracted_at_utc,extraction_schema_id,extraction_schema_version,fields,mode,non_claims,quality,row_confidence,row_id,row_index,run_id,schema_version,source_url,status,target_id
    first={"entity": "product_listing", "extracted_at_utc": "2026-06-13T00:00:00Z", "extraction_schema_id": "example.product_listing.v1", "extraction_schema_version": "tallow.extraction_schema.v1", "fields": {"name": {"confidence": 0.0, "degraded": false, "null_reason": "missing", "required": true, "selector": "schema.org/Product.name", "selector_kind": "ld_json", "source_evidence": "method:json_ld", "type": "string", "value": null}, "price": {"confidence": 0.95, "degraded": false, "null_reason": null, "r
```

Note: the `first=` lines for long JSONL rows were intentionally truncated by the probe to 500 characters.

### 4) PowerShell availability / helper execution blocker

Command:

```bash
command -v pwsh || command -v powershell || true
```

Output:

```text

```

Command:

```bash
pwsh -NoProfile -File scripts/build_domain_dashboard.ps1 -LaunchPath artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof -DryRun
```

Output:

```text
/usr/bin/bash: line 3: pwsh: command not found
```

Exit code: `127`.

## Artifact integrity observations

### Phase 2 request-plan run artifacts

Audited manifests:

- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json`
- `artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json`

Findings:

- All declared files resolved using a root-relative first, manifest-directory-relative second path lookup.
- `sha256` and `size_bytes` matched for all declared files.
- No missing files were declared as existing.
- `artifact_class` values conform to `schemas/tallow/artifact-manifest.schema.json` enum.
- Redaction status is `passed` on both manifests.
- Replay policy is conservative: `safe_to_replay=false`, `requires_approval=true` on both manifests.
- Retention is `7` days; `delete_after_utc` is present.
- The local runtime proof includes request-level redacted request/response artifacts; the policy preflight proof is metadata-only and has no response body artifacts.

Risk / gap for Phase 7:

- Existing Phase 2 artifacts use `execution_report.json` plus `requests.jsonl`, not launcher `launch_report.json` + `run_*/*.csv` + `*_full.json` layout.
- Current Phase 7 helper scripts primarily target launcher-style runs, so an adapter or a dedicated request-plan fixture is needed for local proof against Phase 2 artifacts.

### Phase 4 browser fallback artifacts

Audited manifest:

- `artifacts/phase4/browser-fallback-service-local/artifact_manifest.json`

Findings:

- All declared files exist and match declared `sha256` / `size_bytes`.
- Redaction status is `not_required`; replay states `safe_to_replay=true`, `requires_approval=false` because this is a local/non-live planner fixture.
- Manifest has useful non-claim fields: `live_scraping=false`, `live_browser_ready=false`, `production_fallback_ready=false`, `screenshots_har_dom_capture=false`, `windows_support=false`.

Schema issue:

- The manifest declares `schema_version=tallow.artifact_manifest.v1`, but 4 `artifact_class` values are outside the enum in `schemas/tallow/artifact-manifest.schema.json`:
  - `fallback_decision_report`
  - `command_log`
  - `readme`
  - `hash_checks`
- Either map these to existing enum values (`metrics`, `logs`, `other`) or revise the schema before treating this as schema-valid Phase 7 proof.

### Phase 5 extraction-row artifacts

Audited manifest:

- `artifacts/phase5/extraction_rows/artifact_manifest.json`

Findings:

- All declared files exist and match declared `sha256` / `size_bytes`.
- Artifact classes conform to schema enum: `normalized_rows`, `quarantine`, `metrics`.
- Redaction status is `not_required`; raw HTML is not persisted according to manifest notes.
- Replay states `safe_to_replay=true`, `requires_approval=false` because this is local/mock only.
- Useful local observability fields are available in validation reports: `rows_total`, `rows_valid`, `rows_quarantined`, `hard_error_count`, `error_counts`, `confidence_summary`, `selector_health_summary`, `drift_summary`, `null_reason_counts`, `violations`, `non_claims`.

## Script / reporting surface observations

### `scripts/extract_run_metrics.ps1`

Observed by source audit:

- Input: `-LaunchPath` directory or `launch_report.json`; requires `runs[]` entries.
- Outputs by default: `run_metrics.json`, `run_metrics.md` next to launch root.
- Emits `schema_version=run-metrics.v1`.
- Aggregate fields include:
  - `aggregate.runs_analyzed`
  - `aggregate.counts.targets_total`
  - `aggregate.counts.targets_success_json`
  - `aggregate.counts.targets_unresolved`
  - `aggregate.counts.attempts_total`
  - `aggregate.counts.retry_attempts`
  - `aggregate.rates.success_rate`
  - `aggregate.rates.retry_rate`
  - `aggregate.rates.retry_per_target_rate`
  - `aggregate.throughput_proxy.by_worker_time.*`
  - `aggregate.throughput_proxy.by_wallclock.*`
  - `aggregate.latency.p95_ms`, `sample_count`, `status`, `reason`
- Latency source fields recognized in CSV/full JSON: `latency_ms`, `elapsed_ms`, `duration_ms`, `response_ms`, `time_ms`, `request_latency_ms`, plus full JSON `latencies_ms` / `latency_samples_ms`.
- Gap: Phase 2 request-plan artifacts have `execution_report.summary.duration_ms` and per-attempt `attempt_records[].duration_ms`, but not launcher `launch_report.json`. The script does not currently consume `execution_report.json` / `requests.jsonl` directly.

### `scripts/build_domain_dashboard.ps1`

Observed by source audit:

- Input: launch directory or `launch_report.json`.
- Reads `run_*` directories, first `*.csv`, and `*summary*.txt`.
- Outputs: `domain_dashboard.json`, `domain_dashboard.csv` unless custom paths provided.
- Dry-run mode exists and should be used for non-writing probes once PowerShell is available.
- JSON schema emitted: `tallow.domain.dashboard.v1`.
- Domain fields: `domain`, `attempts_total`, `success_count`, `fail_count`, `unresolved_count`, `success_rate`, `status_distribution`, `status_distribution_json`.
- CSV fields: `domain`, `attempts_total`, `success_count`, `fail_count`, `unresolved_count`, `success_rate`, `status_distribution_json`.
- Gap: Phase 2 uses JSONL field names `original_url`, `http_status`, `status`, `error_kind`, `retryable`; the dashboard currently expects CSV `url`, `is_json`, `status` and summary `unresolved_urls`.

### `scripts/replay_failed_requests.ps1`

Observed by source audit:

- Supports `-DryRun`, but still writes `failure_replay_report.json` unless `-ReportPath` points elsewhere.
- Replays retryable rows from CSV and `*_full.json` rows, not Phase 2 `requests.jsonl` / `execution_report.json` directly.
- Emits `schema_version=tallow.failure_replay.v1` with counts:
  - `runs_scanned`
  - `candidates_total`
  - `replay_attempted`
  - `replay_success_status`
  - `replay_transport_error`
  - `replay_still_retryable`
  - `replay_resolved`
- Gap: It requires careful local-output routing for report-only use and should not be run live during this phase. For Phase 7 proof, use only `-DryRun` against local fixtures and write under `artifacts/phase7/**`.

### `scripts/package_artifact_bundle.ps1`

Observed by source audit:

- Input: `-LaunchDir` directory.
- Copies all files recursively into `artifacts/artifact_bundles/<bundle_name>` by default.
- Computes source and bundled SHA-256 for every file and fails if copy hash mismatches.
- Emits `bundle_manifest.json` with `schema_version=tallow.artifact.bundle.v1`.
- Optional `-Compress` creates zip and records zip `size_bytes` and `sha256`.
- Artifact class mapping recognizes launcher-style files and generic `*.ndjson`, `*.csv`, `*.log`, `run_metrics.*`.
- Risk: default output path uses backslash string `artifacts\\artifact_bundles`; verify on Linux that it resolves as intended once PowerShell is available.

### `scripts/export_run_ndjson.ps1` and `scripts/export_run_parquet.ps1`

Observed by source audit:

- `export_run_ndjson.ps1` expects `*_full.json` files with top-level `rows` and optional `target_urls`; emits rows with `schema_version=tallow.ndjson.row.v1`, launch/run IDs, source hash, URL/status/body/error/retry fields and concurrency fields.
- `export_run_parquet.ps1` depends on Python packages `pandas` and `pyarrow`; if missing it writes a dependency report unless `-RequireParquet` fails hard.
- Gap: neither export script directly consumes Phase 2 `requests.jsonl` or Phase 5 extraction JSONL.

## Recommended local proof artifacts for Phase 7

Create these under `artifacts/phase7/**` during serial integration, not in report-only agent work:

1. `artifacts/phase7/request-plan-adapter-fixture/`
   - `source_execution_report.json` copied/adapted from Phase 2 local proof.
   - `source_requests.jsonl` copied/adapted from Phase 2 local proof.
   - `launch_report.json` in canonical local fixture shape if existing scripts remain launcher-oriented.
   - `run_01/requests.csv` containing dashboard-compatible columns.
   - `run_01/requests_full.json` or `run_01/tallow_request_plan_full.json` containing rows compatible with replay/export scripts.
   - `run_01/artifact_manifest.json` and top-level manifest hash report.

2. `artifacts/phase7/metrics-proof/`
   - `run_metrics.json`
   - `run_metrics.md`
   - `metrics_command_log.txt`
   - `manifest_hash_verification.json`

3. `artifacts/phase7/domain-dashboard-proof/`
   - `domain_dashboard.json`
   - `domain_dashboard.csv`
   - `dashboard_command_log.txt`

4. `artifacts/phase7/replay-dry-run-proof/`
   - `failure_replay_report.dry_run.json`
   - Must be dry-run/local-only; do not perform live replay.

5. `artifacts/phase7/export-proof/`
   - `combined_runs.ndjson`
   - Optional `combined_runs.parquet_export_report.json`; actual parquet only if dependencies are local/free and no network install is required.

6. `artifacts/phase7/bundle-proof/`
   - `bundle_manifest.json`
   - Optional zip plus zip `sha256` in manifest.
   - `bundle_hash_verification.json` proving source and bundled hashes match.

## Dashboard/export fixture shape

Minimum local fixture row shape to bridge Phase 2 request-plan artifacts into current dashboard/export/replay scripts:

### CSV row for `build_domain_dashboard.ps1`

```csv
url,status,is_json,retryable,error_kind,wave,latency_ms,target_id,method
http://127.0.0.1:38491/status?case=get,200,true,false,none,L1,2,local_status,GET
http://127.0.0.1:38491/graphql,200,true,false,none,L1,3,local_graphql,POST
http://127.0.0.1:38491/retry,200,true,false,none,L2,5,local_retry,GET
```

Notes:

- Use local loopback URLs only in committed fixtures, or scrub to deterministic `mock.local` if no replay will occur.
- Include `latency_ms` so metrics extraction can compute p95 without relying only on summary fallback.
- Include `wave` so retry attempts can be counted by existing metrics logic.

### Full JSON for `export_run_ndjson.ps1` / `replay_failed_requests.ps1`

```json
{
  "captured_at": "2026-06-13T00:00:00Z",
  "target_urls": ["http://127.0.0.1:38491/status?case=get"],
  "l1_concurrency": 1,
  "l2_concurrency": 1,
  "l3_concurrency": 1,
  "headers": {"Accept": "application/json"},
  "latency_samples_ms": [2, 3, 5],
  "rows": [
    {
      "wave": "L1",
      "url": "http://127.0.0.1:38491/status?case=get",
      "status": 200,
      "body": "{\"ok\":true}",
      "body_len": 11,
      "is_json": true,
      "is_graphql": false,
      "auth_blocked": false,
      "rate_limited": false,
      "retryable": false,
      "error_kind": "none",
      "latency_ms": 2,
      "request_method": "GET"
    }
  ]
}
```

### Domain dashboard output shape

Expected `domain_dashboard.json` top-level keys:

```json
{
  "schema_version": "tallow.domain.dashboard.v1",
  "generated_at_utc": "...",
  "launch_root": "...",
  "launch_report_path": "...",
  "runs_total": 1,
  "runs_processed": 1,
  "rows_total": 3,
  "domains_total": 1,
  "outputs": {"json_path": "...", "csv_path": "..."},
  "runs": [{"run_id": "run_01", "run_dir": "...", "csv_path": "...", "summary_path": "...", "rows_processed": 3, "unresolved_items": 0}],
  "domains": [{"domain": "127.0.0.1", "attempts_total": 3, "success_count": 3, "fail_count": 0, "unresolved_count": 0, "success_rate": 1.0, "status_distribution": {"200": 3}, "status_distribution_json": "{\"200\":3}"}]
}
```

## Manifest hash verification plan

Recommended Phase 7 local verifier behavior:

1. Discover manifests under explicit allowlisted roots only:
   - `artifacts/phase2/request-plan-runs/**/artifact_manifest.json`
   - `artifacts/phase4/**/artifact_manifest.json`
   - `artifacts/phase5/**/artifact_manifest.json`
   - `artifacts/phase7/**/artifact_manifest.json`
   - `artifacts/phase7/**/bundle_manifest.json`
2. Parse JSON and validate required fields:
   - `schema_version`
   - `artifact_id` or bundle `bundle.bundle_name`
   - `launch_id` / `run_id` where applicable
   - `files[]`
   - `redaction`, `retention`, `replay` for artifact manifests
3. Resolve each `files[].path` deterministically:
   - First try repo-root-relative path.
   - Then try manifest-directory-relative path.
   - Reject paths escaping repo root after normalization.
4. For every file with `exists=true`:
   - assert file exists;
   - compute SHA-256;
   - compare to manifest `sha256`;
   - compare byte length to `size_bytes`;
   - record `redaction_status` and `artifact_class`.
5. Validate `artifact_class` against `schemas/tallow/artifact-manifest.schema.json` enum, or explicitly record schema-extension exceptions.
6. Validate replay gate policy:
   - `safe_to_replay=false` or `requires_approval=true` for Phase 2 request-plan artifacts unless a dry-run/local-only adapter proves otherwise.
   - No live replay in Phase 7 acceptance evidence.
7. Validate redaction/retention:
   - `redaction.status` must be `passed`, `not_required`, or `not_applicable` with notes.
   - `retention_days >= 1` and `delete_after_utc` present for persisted artifacts.
8. For `bundle_manifest.json`:
   - verify every `source.sha256 == bundled.sha256`;
   - verify bundled file exists and size matches;
   - if compression enabled, verify zip `sha256` and `size_bytes`.
9. Emit `manifest_hash_verification.json` with:
   - `schema_version: "tallow.manifest_hash_verification.v1"`
   - `generated_at_utc`
   - `manifests_checked`
   - `files_checked`
   - `hash_mismatches`
   - `size_mismatches`
   - `missing_declared_files`
   - `schema_enum_violations`
   - `replay_policy_findings`
   - `passed` boolean.

## Phase 7 closure recommendations

1. Add/adapt a local request-plan artifact adapter so Phase 2 `execution_report.json` + `requests.jsonl` can feed metrics, dashboard, replay dry-run, and exports without pretending they are live scraper launcher runs.
2. Keep proof under `artifacts/phase7/**`; do not modify existing Phase 2/4/5 proof artifacts.
3. Fix or consciously document Phase 4 artifact class enum drift before using that manifest as schema-valid evidence.
4. Provide Linux execution path for helper scripts. Current helpers are PowerShell-only and `pwsh` is absent in this environment.
5. Add focused tests for:
   - manifest hash verification;
   - Phase 2 request-plan adapter fixture;
   - metrics extraction from request-plan attempts/durations;
   - domain dashboard from request-plan rows;
   - replay dry-run report generation without network;
   - bundle manifest hash verification.
6. Acceptance should claim only local artifact/replay-dry-run/metrics/export/dashboard proof, not production incident automation, live replay, live scraping, destructive retention enforcement, deploy/release readiness, benchmark superiority, or Windows support.
