# Agent 02 — Contract / Schema / API Surface Audit

Phase: `phase7-artifacts-replay-observability`  
Role: report-only contract/schema/API surface audit  
Repo: `/mnt/Personal/Nixe`  
Boundary: local artifact/replay/metrics proof only; no live replay/scraping, no secrets, no deletion/purge, no deploy, no paid APIs, no Windows-support work.

## Scope audited

Read-only inputs reviewed:

- `schemas/tallow/artifact-manifest.schema.json`
- `schemas/tallow/contract-index.json`
- `docs/architecture/artifact-bundle.md`
- `docs/architecture/launch-report-schema.md`
- `docs/operations/failure-replay.md`
- `docs/operations/run-metrics.md`
- `docs/operations/domain-dashboard.md`
- `docs/operations/tallow-request-plan-runner.md`
- `scripts/replay_failed_requests.ps1`
- `scripts/package_artifact_bundle.ps1`
- `scripts/extract_run_metrics.ps1`
- `scripts/build_domain_dashboard.ps1`
- `scripts/validate_tallow_contracts.py`
- Phase artifacts under `artifacts/phase2/**`, `artifacts/phase4/**`, and `artifacts/phase5/**`.

No live replay/scraping was performed. No shared source/docs were edited.

## Commands and observed outputs

### Preflight / worktree context

Command run:

```bash
pwd && git status --short
```

Observed output began with:

```text
/mnt/Personal/Nixe
 M .claude/commands/baseline-ui.md
 M .claude/commands/fixing-accessibility.md
 M .claude/commands/fixing-motion-performance.md
 M .claude/settings.json
 M .claude/settings.local.json
 M .github/workflows/hackthecart-ci.yml
 M .github/workflows/release.yml
 M .gitignore
 D .playwright-mcp/page-2026-04-04T23-58-07-832Z.yml
 ... [tool output truncated; very dirty unrelated worktree]
```

Interpretation: repo path is correct; worktree is already very dirty outside this report scope. This audit only writes the assigned report file.

### Contract validator and artifact/schema surface summary

Command run:

```bash
python3 scripts/validate_tallow_contracts.py
python3 - <<'PY'
import json, pathlib, collections
root=pathlib.Path('/mnt/Personal/Nixe')
paths=[
 'schemas/tallow/artifact-manifest.schema.json',
 'docs/architecture/artifact-bundle.md',
 'docs/architecture/launch-report-schema.md',
 'scripts/replay_failed_requests.ps1',
 'scripts/package_artifact_bundle.ps1',
 'scripts/extract_run_metrics.ps1',
 'scripts/build_domain_dashboard.ps1',
 'scripts/validate_tallow_contracts.py',
]
print('surface_files=')
for rel in paths:
    p=root/rel
    print(f'{rel} exists={p.exists()} bytes={p.stat().st_size if p.exists() else "NA"}')
print('\nartifact_manifests=')
for p in sorted((root/'artifacts').glob('phase[245]/**/artifact_manifest.json')):
    doc=json.loads(p.read_text())
    classes=collections.Counter(f.get('artifact_class') for f in doc.get('files',[]))
    print(f'{p.relative_to(root)} schema={doc.get("schema_version")} files={len(doc.get("files",[]))} classes={dict(classes)} replay={doc.get("replay",{})} redaction={doc.get("redaction",{}).get("status")} retention_days={doc.get("retention",{}).get("retention_days")} extra_top={sorted(set(doc)-{"schema_version","artifact_id","launch_id","run_id","generated_at_utc","target_manifest_ref","extraction_schema_ref","error_taxonomy_ref","files","request","response","redaction","retention","replay"})}')
PY
command -v pwsh || true
```

Observed output:

```text
contract validation passed
surface_files=
schemas/tallow/artifact-manifest.schema.json exists=True bytes=4631
docs/architecture/artifact-bundle.md exists=True bytes=5132
docs/architecture/launch-report-schema.md exists=True bytes=7387
scripts/replay_failed_requests.ps1 exists=True bytes=22735
scripts/package_artifact_bundle.ps1 exists=True bytes=10705
scripts/extract_run_metrics.ps1 exists=True bytes=32391
scripts/build_domain_dashboard.ps1 exists=True bytes=15408
scripts/validate_tallow_contracts.py exists=True bytes=18875

artifact_manifests=
artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json schema=tallow.artifact_manifest.v1 files=3 classes={'metrics': 1, 'manifest': 1, 'normalized_rows': 1} replay={'replay_reason': 'phase2 local/mock runner artifacts require request-level review before replay', 'requires_approval': True, 'safe_to_replay': False} redaction=passed retention_days=7 extra_top=[]
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json schema=tallow.artifact_manifest.v1 files=12 classes={'metrics': 1, 'manifest': 1, 'normalized_rows': 1, 'other': 3, 'raw_response': 6} replay={'replay_reason': 'phase2 local/mock runner artifacts require request-level review before replay', 'requires_approval': True, 'safe_to_replay': False} redaction=passed retention_days=7 extra_top=[]
artifacts/phase4/browser-fallback-service-local/artifact_manifest.json schema=tallow.artifact_manifest.v1 files=5 classes={'fallback_decision_report': 1, 'metrics': 1, 'command_log': 1, 'readme': 1, 'hash_checks': 1} replay={'replay_reason': 'Local/non-live planner fixture only; no network or browser process.', 'requires_approval': False, 'safe_to_replay': True} redaction=not_required retention_days=30 extra_top=['phase4_non_claims']
artifacts/phase5/extraction_rows/artifact_manifest.json schema=tallow.artifact_manifest.v1 files=4 classes={'normalized_rows': 1, 'quarantine': 1, 'metrics': 2} replay={'replay_reason': 'Local/mock fixture only; no live network or external dataset.', 'requires_approval': False, 'safe_to_replay': True} redaction=not_required retention_days=30 extra_top=['phase5_non_claims']
```

`command -v pwsh || true` emitted no path.

### Schema/manifest strictness probe

Command run:

```bash
if command -v pwsh >/dev/null 2>&1; then echo "pwsh=$(command -v pwsh)"; else echo "pwsh=missing"; fi
python3 - <<'PY'
import json, pathlib
root=pathlib.Path('/mnt/Personal/Nixe')
schema=json.loads((root/'schemas/tallow/artifact-manifest.schema.json').read_text())
allowed=set(schema['$defs']['file']['properties']['artifact_class']['enum'])
required=set(schema['required'])
allowed_top=set(schema['properties'])
print('schema_required='+','.join(sorted(required)))
print('schema_allowed_artifact_class='+','.join(schema['$defs']['file']['properties']['artifact_class']['enum']))
for rel in ['artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json','artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json','artifacts/phase4/browser-fallback-service-local/artifact_manifest.json','artifacts/phase5/extraction_rows/artifact_manifest.json']:
    doc=json.loads((root/rel).read_text())
    missing=sorted(required-set(doc))
    extra=sorted(set(doc)-allowed_top)
    bad_classes=sorted({f.get('artifact_class') for f in doc.get('files',[]) if f.get('artifact_class') not in allowed})
    print(f'{rel}: missing_required={missing} extra_top={extra} bad_artifact_classes={bad_classes}')
PY
```

Observed output:

```text
pwsh=missing
schema_required=artifact_id,files,generated_at_utc,launch_id,redaction,replay,retention,run_id,schema_version
schema_allowed_artifact_class=manifest,raw_response,normalized_rows,metrics,logs,screenshot,har,quarantine,other
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json: missing_required=[] extra_top=[] bad_artifact_classes=[]
artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json: missing_required=[] extra_top=[] bad_artifact_classes=[]
artifacts/phase4/browser-fallback-service-local/artifact_manifest.json: missing_required=['generated_at_utc'] extra_top=['phase4_non_claims'] bad_artifact_classes=['command_log', 'fallback_decision_report', 'hash_checks', 'readme']
artifacts/phase5/extraction_rows/artifact_manifest.json: missing_required=[] extra_top=['phase5_non_claims'] bad_artifact_classes=[]
```

### Existing generated Phase 7-style output artifacts search

Command run:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
for name in ['launch_report.json','run_metrics.json','domain_dashboard.json','failure_replay_report.json','bundle_manifest.json']:
    matches=list(root.rglob(name))
    print(f'{name}: {len(matches)}')
    for p in matches[:10]:
        print('  '+str(p.relative_to(root)))
PY
```

Observed output:

```text
launch_report.json: 1
  artifacts/phase1/launcher-metadata-smoke/parallel1_20260531-201458/launch_report.json
run_metrics.json: 0
domain_dashboard.json: 0
failure_replay_report.json: 0
bundle_manifest.json: 0
```

## Existing contracts and API surface

### `tallow.artifact_manifest.v1`

Canonical schema exists at `schemas/tallow/artifact-manifest.schema.json` and is indexed in `schemas/tallow/contract-index.json` as `artifact_manifest` version `tallow.artifact_manifest.v1`.

Required top-level fields:

- `schema_version`
- `artifact_id`
- `launch_id`
- `run_id`
- `generated_at_utc`
- `files`
- `redaction`
- `retention`
- `replay`

Allowed top-level optional contract fields:

- `target_manifest_ref`
- `extraction_schema_ref`
- `error_taxonomy_ref`
- `request`
- `response`

`additionalProperties` is `false`, so phase-specific top-level keys are not schema-compliant unless the schema is changed.

Allowed `files[].artifact_class` values:

- `manifest`
- `raw_response`
- `normalized_rows`
- `metrics`
- `logs`
- `screenshot`
- `har`
- `quarantine`
- `other`

Required per-file fields: `path`, `artifact_class`, `exists`; hashes/size/redaction are optional.

Required replay semantics today: `replay.safe_to_replay` boolean. Optional: `replay_reason`, `requires_approval`.

### Launch report schema surface

`docs/architecture/launch-report-schema.md` defines canonical `launch_report.json` version `1.0.0`, including run entries and aggregate counters. It also explicitly documents backward compatibility with legacy array-shaped launcher reports.

Important mismatch for Phase 7: current repo only has one `launch_report.json`, under Phase 1, and it is object-shaped but not the canonical `v1.0.0` shape. It uses fields such as `launched_at_utc`, `binary_path`, `workers`, `connections`, `preset`, `dry_run`, and `launch_root`; run entries omit many canonical required fields (`run_id`, timestamps, duration, status, stdout/stderr/artifact manifest booleans). The Phase 7 metrics/dashboard scripts partly tolerate legacy/object variants, but the architecture doc remains stricter than available artifacts.

### Artifact bundle surface

`docs/architecture/artifact-bundle.md` documents `scripts/package_artifact_bundle.ps1` and output schema `tallow.artifact.bundle.v1` for `bundle_manifest.json`.

Main API parameters in the script:

- `-LaunchDir` required
- `-OutputRoot` default `artifacts\artifact_bundles`
- `-BundleName`
- `-Compress`
- `-ZipPath`
- `-Force`

Behavior matches the doc at a high level: copy launch files, hash source and copy, classify, write `bundle_manifest.json`, optional zip.

Contract gaps:

1. No JSON Schema file exists for `tallow.artifact.bundle.v1` and it is not in `contract-index.json`.
2. Bundle classes are not aligned with `artifact-manifest.schema.json`: bundle uses `raw_responses`, `other_run_artifact`, `other_launch_artifact`; artifact manifest uses `raw_response` and `other`.
3. Bundle script and doc examples are PowerShell/Windows-path oriented; local environment has `pwsh=missing`, so no Linux-local proof can rely on these scripts without either adding Linux-native tooling or installing a runtime in the gate environment.
4. `-Force` can remove existing bundle directories under `OutputRoot`; for Phase 7 proof, use unique output directories and avoid `-Force` unless explicitly reviewed. This is not destructive outside its safe root, but the phase boundary says no deletion/purge/destructive rewrites.

### Failure replay surface

`docs/operations/failure-replay.md` and `scripts/replay_failed_requests.ps1` define report schema version `tallow.failure_replay.v1`.

Inputs accepted by script:

- launch dir
- run dir
- `launch_report.json`
- `*_full.json`
- `*.csv`

Parameters include:

- `-InputPath` required
- `-ReportPath`
- `-TimeoutSec`
- `-MaximumRedirection`
- `-MaxReplay`
- `-BodySnippetChars`
- `-DryRun`

Output top-level fields emitted by script:

- `schema_version = tallow.failure_replay.v1`
- `generated_at_utc`
- `input_path`
- `dry_run`
- `timeout_sec`
- `maximum_redirection`
- `max_replay`
- `body_snippet_chars`
- `counts`
- `runs`
- `replay_items`

Contract gaps:

1. No JSON Schema file exists for `tallow.failure_replay.v1` and it is not in `contract-index.json`.
2. `-DryRun` does not mean no output write; it still writes a replay report. That is fine for local proof if output path is an allowed Phase 7 artifact directory, but it should be explicit in gates.
3. Non-dry-run performs live HTTP requests via `Invoke-WebRequest`; Phase 7 must use only `-DryRun` or a loopback/mock-only replay adapter. No live replay was run in this audit.
4. Candidate extraction is CSV/full-json oriented (`retryable`, `url`, `status`, `error_kind`, optional body fields); it does not directly consume Phase 2 `tallow.request_plan_run_report.v1` request entries, which use different keys (`requests[]`, `original_url`, `executed_url`, `retryable`, `attempt_records`). An adapter or fixture is needed for Phase 2-local proof.
5. The script preserves response body snippets and response headers in reports. That is not automatically unsafe for local mocks, but Phase 7 should require redaction/local-only assertions before claiming replay report safety.

### Run metrics surface

`docs/operations/run-metrics.md` and `scripts/extract_run_metrics.ps1` define output schema string `run-metrics.v1`.

Inputs:

- launch directory containing `launch_report.json`, or direct `launch_report.json`
- run directories containing summary text, CSV, full JSON, stdout/stderr logs

Output files by default:

- `run_metrics.json`
- `run_metrics.md`

Top-level output structure from script:

- `schema_version = run-metrics.v1`
- `launch`
- `aggregate`
- `runs`

Metric semantics:

- `success_rate = targets_success_json / targets_total`
- `retry_rate = retry_attempts / attempts_total`
- `retry_per_target_rate = retry_attempts / targets_total`
- throughput proxies from duration proxies
- p95 latency only when artifact latency samples or `p95_latency_ms` summary fallback exists; otherwise `latency.status = unavailable`

Contract gaps:

1. No JSON Schema file exists for `run-metrics.v1` and it is not in `contract-index.json`.
2. Schema version does not use the `tallow.*.v1` namespace pattern used elsewhere.
3. Metrics extraction is coupled to legacy scraper artifacts (`*summary*.txt`, `*.csv`, `*full*.json`, run folders). It cannot directly parse Phase 2 request-plan-runner artifacts without an adapter/fixture output shape.
4. It writes output by default into the launch root. For Phase 7 serial integration, output paths must be explicit and under `artifacts/phase7/**`.
5. It is PowerShell-only in a repo/environment where `pwsh` is missing.

### Domain dashboard surface

`docs/operations/domain-dashboard.md` and `scripts/build_domain_dashboard.ps1` define output schema string `tallow.domain.dashboard.v1`.

Inputs:

- launch directory containing `launch_report.json`, or direct `launch_report.json`
- `run_*` folders with CSV and summary text

Output files by default:

- `domain_dashboard.json`
- `domain_dashboard.csv`

Top-level output keys:

- `schema_version`
- `generated_at_utc`
- `launch_root`
- `launch_report_path`
- `runs_total`
- `runs_processed`
- `rows_total`
- `domains_total`
- `outputs`
- `runs`
- `domains`

Per-domain keys:

- `domain`
- `attempts_total`
- `success_count`
- `fail_count`
- `unresolved_count`
- `success_rate`
- `status_distribution`
- `status_distribution_json`

Contract gaps:

1. No JSON Schema file exists for `tallow.domain.dashboard.v1` and it is not in `contract-index.json`.
2. It is PowerShell-only and cannot be locally exercised here because `pwsh=missing`.
3. It is CSV-summary-centric and not directly wired to Phase 2 request-plan-runner reports.
4. It emits `generated_at_utc`, so output is not fully deterministic byte-for-byte across runs. That is acceptable if tests assert shape/invariants, not exact whole-file hash.

## Artifact manifest compatibility findings

### Phase 2 artifacts are schema-aligned

Both Phase 2 audited artifact manifests satisfy the local top-level/schema enum probe:

- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json`
- `artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json`

They use only schema-allowed artifact classes and have no extra top-level keys. They also have the clearest replay boundary for Phase 7:

- local/mock runtime proof: `safe_to_replay=false`, `requires_approval=true`, redaction passed, 7-day retention.
- live-policy-preflight proof: no network requests executed, but still `safe_to_replay=false`, `requires_approval=true`.

Important nuance: the Phase 2 local runtime proof has redacted request/response artifacts and execution report, but does not provide canonical `launch_report.json`, `run_metrics.json`, `domain_dashboard.json`, `failure_replay_report.json`, or `bundle_manifest.json` artifacts yet.

### Phase 4 manifest claims `tallow.artifact_manifest.v1` but is not schema-compliant

Probe result:

```text
missing_required=['generated_at_utc'] extra_top=['phase4_non_claims'] bad_artifact_classes=['command_log', 'fallback_decision_report', 'hash_checks', 'readme']
```

Because `additionalProperties=false` and file class enum is closed, Phase 4 should not be used as a validation baseline for `tallow.artifact_manifest.v1` until either normalized or schema-updated. For Phase 7, treat it as historical/local evidence only.

### Phase 5 manifest claims `tallow.artifact_manifest.v1` but uses an extra top-level key

Probe result:

```text
missing_required=[] extra_top=['phase5_non_claims'] bad_artifact_classes=[]
```

The file classes are compatible, but the phase-specific top-level key conflicts with `additionalProperties=false`. For Phase 7, either ignore phase-specific non-claims in strict schema validation or move non-claims into an allowed field if the schema is evolved.

## Required local proof semantics for Phase 7

A Phase 7 proof should be local, bounded, and explicit. Minimum contract semantics should be:

1. **No live replay.** Any replay proof must be dry-run candidate selection only or loopback/mock-only. Reports must include `dry_run=true` or equivalent local/mock marker.
2. **No production incident automation claim.** Reports may demonstrate local observability/triage artifacts only.
3. **No destructive output defaults.** Use unique `artifacts/phase7/**` output roots and avoid `-Force` or purge/delete flows.
4. **No secrets.** Inputs must be fixtures with no Authorization/Cookie/token values; reports must not include raw GraphQL query secrets, credentials, or response bodies from live systems.
5. **Manifest-first outputs.** Every generated Phase 7 artifact should be indexed by a `tallow.artifact_manifest.v1` manifest that passes the existing schema enum/top-level checks.
6. **Stable shape checks, not hash-only checks.** Outputs with `generated_at_utc` should be validated by JSON shape/invariants, not exact bytes across runs.
7. **Linux-local execution.** Because `pwsh=missing`, the smallest proof should not depend on `.ps1` execution unless integration first provides a Linux-native path or explicitly adds a PowerShell runtime gate. The phase prompt also forbids Windows support work.
8. **Schema version discipline.** New Phase 7 outputs should either reuse existing schema strings exactly or add schemas/index entries for:
   - `tallow.artifact.bundle.v1`
   - `tallow.failure_replay.v1`
   - `tallow.run_metrics.v1` or maintain documented `run-metrics.v1` with a clear compatibility note
   - `tallow.domain.dashboard.v1`

## Smallest recommended integration slice

Smallest safe closure for Phase 7 should avoid live HTTP and avoid PowerShell dependency:

1. **Create a tiny Linux-native local fixture under `artifacts/phase7/local-proof/`** from existing Phase 2 local/mock semantics:
   - one `launch_report.json` in canonical or adapter-supported shape;
   - one or two `run_*` directories with a minimal CSV/full-json/summary fixture compatible with existing metrics/dashboard/replay contracts;
   - no live URLs except `mock.local`/loopback examples and no secrets.
2. **Add a Linux-native proof/adapter script or tests** that can generate/validate:
   - `run_metrics.json` / `run_metrics.md` invariants;
   - `domain_dashboard.json` / `domain_dashboard.csv` invariants;
   - `failure_replay_report.json` with `dry_run=true` and `candidates_total` based only on retryable local fixture rows;
   - `bundle_manifest.json`-equivalent file listing/hashes without compression or force deletion.
3. **Write a Phase 7 `artifact_manifest.json`** using only current allowed classes:
   - `manifest` for reports/manifests;
   - `normalized_rows` for CSV/NDJSON;
   - `metrics` for run metrics/domain dashboard/failure replay summaries;
   - `logs` if command logs are saved;
   - `other` for anything not represented by the enum.
4. **Validate the manifest against current strict expectations** using a small Python check or proper JSON Schema validator if already available. Do not use Phase 4/5 manifests as strict examples without normalization.
5. **Gate assertions should be local and semantic:**
   - all generated JSON parses;
   - schema_version strings match expected values;
   - replay report has `dry_run=true` and no live request execution;
   - metrics latency is either available from fixture samples or explicitly `unavailable` with reason;
   - bundle file hashes match source files;
   - artifact manifest has no extra top-level keys and only allowed classes.

This slice proves the Phase 7 artifact/replay/metrics/dashboard contract surface locally without claiming live replay, production observability, destructive retention automation, deployment readiness, or Windows support.

## Issues / blockers for serial integration

1. **PowerShell dependency blocker:** all current Phase 7-facing operational scripts are `.ps1`, but `pwsh` is missing in this Linux environment. A Linux-native implementation/adapter or toolchain gate is needed for local proof.
2. **Missing schemas for generated Phase 7 outputs:** bundle, failure replay, run metrics, and domain dashboard output shapes are documented or scripted but not schema-indexed.
3. **Artifact manifest drift:** Phase 4 and Phase 5 manifests claim `tallow.artifact_manifest.v1` while violating strict schema constraints. Phase 2 is the clean baseline.
4. **Launch report gap:** canonical launch-report docs exist, but available artifacts do not provide a Phase 2/4/5 canonical launch report for metrics/dashboard scripts.
5. **Input shape mismatch:** replay/metrics/dashboard tools are legacy scraper artifact oriented, while Phase 2 proof uses request-plan-runner reports and request artifacts. A small adapter fixture is required.
6. **Replay safety defaults:** `replay_failed_requests.ps1` can perform live network calls unless `-DryRun` is used. Phase 7 gates must enforce dry-run/local-only behavior.

## File written by this agent

- `docs/mega/phase7-artifacts-replay-observability-10agent/agent-02-contract-surface.md`
