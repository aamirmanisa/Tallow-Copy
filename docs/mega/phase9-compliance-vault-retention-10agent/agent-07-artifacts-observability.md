# Agent 07 — Artifacts / Observability / Reporting Audit

Phase: `phase9-compliance-vault-retention`  
Role: report-only audit for Phase 9 compliance/vault/redaction/retention proof artifacts and observability  
Workspace: `/mnt/Personal/Nixe`  
Write scope used: this file only

## Scope guard

- I did **not** run live external scraping/crawling, live replay, deploy/publish, paid APIs, Windows work, real vault configuration, or destructive retention purge/delete.
- I did **not** edit shared source/docs/scripts/artifacts.
- The only created/modified file is this assigned report: `docs/mega/phase9-compliance-vault-retention-10agent/agent-07-artifacts-observability.md`.
- I audited existing local files/artifacts from Phases 2/4/5/7 and recommended the Phase 9 proof bundle shape.
- One environment inventory command printed `TALLOW_VAULT_TOKEN=***`; the value was redacted by the execution environment/tooling. I did not use it, dereference it, call a vault, or include any secret value in this report. Future Phase 9 command logs should record only secret-env **presence booleans**, never values.

## Executive summary

Recommended Phase 9 local/no-secret proof root:

```text
artifacts/phase9/local-compliance-vault-retention-proof/
  compliance_audit_report.json
  redaction_scan_report.json
  vault_resolution_report.json
  retention_dry_run_report.json
  manifest_hash_verification.json
  command-log.txt
  artifact_manifest.json
```

Use the existing broad manifest spine `tallow.artifact_manifest.v1` for `artifact_manifest.json` and classify Phase 9 reports with the current enum (`metrics`, `logs`, `manifest`, `other`) unless the schema is intentionally revised first. Keep replay conservative (`safe_to_replay=false`, `requires_approval=true`) because Phase 9 evidence concerns compliance gates, vault/auth, and retention. No Phase 9 artifact root currently exists.

Important carry-forward findings:

1. Phase 2, Phase 5, and Phase 7 proof manifests use `tallow.artifact_manifest.v1`; their declared hashes/sizes match local files.
2. Phase 4 also labels its manifest `tallow.artifact_manifest.v1`, but it is **not schema-clean**: it is missing required `generated_at_utc` and uses 4 `artifact_class` values outside the schema enum.
3. Phase 7 `bundle_manifest.json` hash-checks source/bundled copies, but stores absolute source/bundled paths. For Phase 9, prefer repo-relative paths in artifact manifests and reserve absolute paths only for explicitly local-only diagnostic fields.
4. Existing reporting already proves useful patterns: exact command log, hash verification, local/non-live non-claims, dry-run replay/refusal, and redacted request/response artifacts.
5. There are no `scripts/*vault*`, no `scripts/*retention*`, no `tests/*policy*`, and no `tests/*compliance*` currently visible in the scoped inventory. Phase 9 needs new local/no-secret proof tooling/tests in serial integration.
6. `pwsh`/`powershell` is absent on this Linux host, so PowerShell-only policy/compliance scripts are not directly executable here without adding Linux-native equivalents or a documented blocker.

## Existing artifact/report conventions audited

### Manifest spine to preserve

`schemas/tallow/artifact-manifest.schema.json` requires:

- `schema_version: "tallow.artifact_manifest.v1"`
- `artifact_id`, `launch_id`, `run_id`, `generated_at_utc`
- `files[]`
- `redaction`, `retention`, `replay`

Current `files[].artifact_class` enum:

```text
har, logs, manifest, metrics, normalized_rows, other, quarantine, raw_response, screenshot
```

Phase 9 should not introduce classes like `compliance_report`, `command_log`, `hash_checks`, or `vault_report` inside `tallow.artifact_manifest.v1` unless the schema changes. Map them as follows for the smallest compatible proof:

| Phase 9 artifact | Recommended `artifact_class` |
| --- | --- |
| `artifact_manifest.json` | `manifest` |
| `compliance_audit_report.json` | `metrics` |
| `redaction_scan_report.json` | `metrics` |
| `vault_resolution_report.json` | `metrics` |
| `retention_dry_run_report.json` | `metrics` |
| `manifest_hash_verification.json` | `metrics` |
| `command-log.txt` | `logs` |
| Optional human README/report | `other` or not listed if it is coordination-only |

### Phase-specific observations

#### Phase 2

- Local request-plan proof manifest is schema-clean and hash-clean.
- Redaction status is `passed`; all request/response body artifacts are marked `redacted`.
- Replay remains human-gated: `safe_to_replay=false`, `requires_approval=true`.
- This is the closest predecessor for Phase 9 redaction/vault/refusal behavior because it already records unsupported `auth_ref`/artifact policy failures and redacted request/response artifacts.

#### Phase 4

- Useful artifact bundle shape exists: decision report, metrics, command log, hash checks, README, manifest.
- Manifest integrity hashes match, but the manifest is not valid against the current v1 enum and lacks required `generated_at_utc`.
- Phase 9 should avoid repeating this drift by validating required fields and enum values before claiming manifest contract compliance.

#### Phase 5

- Reuses `tallow.artifact_manifest.v1` cleanly.
- Provides good examples for validation report counters and non-claims.
- Redaction is `not_required` because raw HTML is not persisted; Phase 9 should be stricter and emit an explicit redaction scan report even if no PII/secrets are expected.

#### Phase 7

- Provides the best current observability model: metrics report, dashboard, replay dry-run report, command log, bundle manifest, top-level artifact manifest.
- Top-level Phase 7 manifest is schema-clean and hash-clean.
- Bundle manifest verifies source/bundled hashes but uses absolute paths; Phase 9 artifact manifest should use repo-relative paths for portability.
- Failure replay report is a good refusal/dry-run model: `dry_run=true`, counts, `non_claims.no_network_io_performed=true`, and no live replay.

## Recommended Phase 9 proof artifact bundle shape

### Directory

```text
artifacts/phase9/local-compliance-vault-retention-proof/
```

Use a stable run id for the first proof, for example:

```text
phase9-local-no-secret-compliance-proof
```

For repeatable future proofs, use a run subdirectory:

```text
artifacts/phase9/local-compliance-vault-retention-proof/<run_id>/
```

### 1. `compliance_audit_report.json`

Schema tag:

```json
"schema_version": "tallow.phase9.compliance_audit_report.v1"
```

Recommended top-level fields:

```json
{
  "schema_version": "tallow.phase9.compliance_audit_report.v1",
  "phase": "phase9-compliance-vault-retention",
  "run_id": "phase9-local-no-secret-compliance-proof",
  "generated_at_utc": "<RFC3339>",
  "mode": "local_no_secret",
  "inputs": {
    "target_manifest_path": "<repo-relative-or-null>",
    "request_plan_path": "<repo-relative-or-null>",
    "artifact_roots_scanned": ["artifacts/phase2", "artifacts/phase4", "artifacts/phase5", "artifacts/phase7"]
  },
  "policy_gate": {
    "validator": "linux_native_phase9_policy_gate|policy_manifest_validate.ps1_unavailable_on_linux",
    "passed": false,
    "violations": [],
    "warnings": [],
    "robots_mode_observed": "strict|advisory|off|unknown",
    "allowlist_checked": true,
    "denylist_checked": true,
    "rate_limits_checked": true
  },
  "legal_metadata_gate": {
    "legal_choices_made_by_agent": false,
    "required_fields_checked": ["source_authority", "purpose", "legal_basis", "pii_policy", "retention_days", "robots_mode"],
    "missing_required_fields": [],
    "approval_required_targets": []
  },
  "artifact_gate": {
    "artifact_manifest_present": true,
    "artifact_hashes_valid": true,
    "forbidden_artifacts_present": false
  },
  "non_claims": {
    "no_live_external_scraping": true,
    "no_real_secrets_or_vault_config": true,
    "no_destructive_retention_purge": true,
    "not_legal_advice_or_approval": true,
    "not_production_compliance_readiness": true
  },
  "passed": false
}
```

Notes:

- The report should verify metadata is present and gateable; it should **not** invent legal determinations.
- Any `requires_approval=true`, missing legal field, non-strict robots mode, or unknown source authority should be a fail/warn/refusal according to policy chosen by the human/integration owner.

### 2. `redaction_scan_report.json`

Schema tag:

```json
"schema_version": "tallow.phase9.redaction_scan_report.v1"
```

Recommended fields:

```json
{
  "schema_version": "tallow.phase9.redaction_scan_report.v1",
  "phase": "phase9-compliance-vault-retention",
  "run_id": "phase9-local-no-secret-compliance-proof",
  "generated_at_utc": "<RFC3339>",
  "scan_scope": {
    "paths": ["artifacts/phase9/local-compliance-vault-retention-proof"],
    "include_text_extensions": [".json", ".jsonl", ".txt", ".md", ".csv"],
    "excluded_paths": []
  },
  "detectors": {
    "secret_like_patterns": true,
    "auth_header_values": true,
    "cookie_values": true,
    "private_key_blocks": true,
    "pii_patterns": true,
    "raw_response_body_markers": true
  },
  "counts": {
    "files_scanned": 0,
    "findings_total": 0,
    "secret_findings": 0,
    "pii_findings": 0,
    "raw_body_findings": 0,
    "redaction_markers_found": 0
  },
  "findings": [],
  "passed": true
}
```

Rules:

- Findings should include file path, detector id, line/byte span if available, severity, and **redacted preview only**.
- Do not record raw token/secret/PII values.
- Explicitly scan `command-log.txt`, all Phase 9 reports, and the manifest before accepting the bundle.

### 3. `vault_resolution_report.json`

Schema tag:

```json
"schema_version": "tallow.phase9.vault_resolution_report.v1"
```

Recommended fields:

```json
{
  "schema_version": "tallow.phase9.vault_resolution_report.v1",
  "phase": "phase9-compliance-vault-retention",
  "run_id": "phase9-local-no-secret-compliance-proof",
  "generated_at_utc": "<RFC3339>",
  "mode": "dry_run_no_secret",
  "resolver": {
    "provider": "none|mock_ref_resolver",
    "real_vault_config_used": false,
    "network_calls_performed": false,
    "secret_material_loaded": false
  },
  "auth_refs": [
    {
      "target_id": "<target>",
      "auth_ref_scheme": "vault",
      "auth_ref_hash": "sha256-of-ref-string-not-secret",
      "resolution_status": "refused_no_real_vault|mock_resolved_no_secret",
      "secret_value_recorded": false
    }
  ],
  "refusals": [
    {
      "reason_code": "real_vault_config_not_allowed_in_local_proof",
      "human_action": "supply_explicit_approval_and_real_vault_config_in_later_gate"
    }
  ],
  "passed": true
}
```

Rules:

- Never include secret values, token env values, resolved headers, cookies, or session material.
- Prefer hashes of `auth_ref` identifiers only if those identifiers are not themselves secrets. If an `auth_ref` might be sensitive, record only scheme and stable target id.
- Local proof may pass by proving fail-closed behavior for real vault config and mock-only non-secret resolution.

### 4. `retention_dry_run_report.json`

Schema tag:

```json
"schema_version": "tallow.phase9.retention_dry_run_report.v1"
```

Recommended fields:

```json
{
  "schema_version": "tallow.phase9.retention_dry_run_report.v1",
  "phase": "phase9-compliance-vault-retention",
  "run_id": "phase9-local-no-secret-compliance-proof",
  "generated_at_utc": "<RFC3339>",
  "mode": "dry_run",
  "destructive_delete_performed": false,
  "destructive_delete_refused": true,
  "manifests_scanned": [],
  "retention_policy": {
    "source": "artifact_manifest.retention|target_compliance.retention_days",
    "default_retention_days": null,
    "minimum_retention_days": 1
  },
  "candidates": [
    {
      "path": "artifacts/...",
      "retention_days": 7,
      "delete_after_utc": "<RFC3339>",
      "eligible_for_delete_at_scan_time": false,
      "dry_run_action": "keep|would_delete",
      "delete_performed": false
    }
  ],
  "counts": {
    "files_scanned": 0,
    "would_delete": 0,
    "kept": 0,
    "missing_retention_metadata": 0
  },
  "passed": true
}
```

Rules:

- This report must not delete, truncate, rewrite, or purge anything.
- Any actual purge/delete must remain a human gate outside this local proof.
- Missing `retention_days` or `delete_after_utc` on persisted artifacts should be a finding.

### 5. `manifest_hash_verification.json`

Schema tag:

```json
"schema_version": "tallow.phase9.manifest_hash_verification.v1"
```

Recommended fields:

```json
{
  "schema_version": "tallow.phase9.manifest_hash_verification.v1",
  "generated_at_utc": "<RFC3339>",
  "manifest_path": "artifacts/phase9/local-compliance-vault-retention-proof/artifact_manifest.json",
  "manifest_sha256": "<sha256>",
  "files_checked": 7,
  "hash_mismatches": [],
  "size_mismatches": [],
  "missing_declared_files": [],
  "schema_enum_violations": [],
  "absolute_path_violations": [],
  "passed": true
}
```

This avoids self-hash ambiguity in `artifact_manifest.json` while still proving the finalized manifest bytes.

### 6. `command-log.txt`

Recommended line-oriented format:

```text
# Phase 9 local/no-secret command log
cwd=/mnt/Personal/Nixe
run_id=phase9-local-no-secret-compliance-proof

## command 001
command=python3 scripts/phase9_compliance_gate.py --input ...
exit_code=0
stdout_sha256=<sha256>
stderr_sha256=<sha256>
stdout_redacted_inline_or_path=<path>
stderr_redacted_inline_or_path=<path>
```

Rules:

- Record exact commands, cwd, exit code, and output or output artifact paths.
- Record environment gate state as booleans, e.g. `vault_addr_present=false`, not secret/env values.
- Include failed/refused commands; refusal output is part of the proof.

### 7. `artifact_manifest.json`

Use `tallow.artifact_manifest.v1`:

```json
{
  "schema_version": "tallow.artifact_manifest.v1",
  "artifact_id": "phase9-local-no-secret-compliance-proof",
  "launch_id": "phase9-local-no-secret-compliance-proof",
  "run_id": "phase9-local-no-secret-compliance-proof",
  "generated_at_utc": "<RFC3339>",
  "files": [
    {
      "path": "artifacts/phase9/local-compliance-vault-retention-proof/compliance_audit_report.json",
      "artifact_class": "metrics",
      "exists": true,
      "size_bytes": 0,
      "sha256": "<sha256>",
      "redaction_status": "redacted"
    }
  ],
  "redaction": {
    "status": "passed",
    "pii_policy": "phase9_local_no_secret_scan_passed",
    "notes": "All Phase 9 proof reports and command logs were scanned; no raw secret values are expected or permitted."
  },
  "retention": {
    "retention_days": 7,
    "delete_after_utc": "<RFC3339>"
  },
  "replay": {
    "safe_to_replay": false,
    "requires_approval": true,
    "replay_reason": "Compliance/vault/retention proof artifacts are audit evidence; live replay and destructive retention actions remain human-gated."
  }
}
```

Manifest requirements for Phase 9 acceptance:

1. `generated_at_utc` must be present.
2. All `artifact_class` values must be in the current schema enum.
3. All paths should be repo-relative and under `artifacts/phase9/local-compliance-vault-retention-proof/`.
4. Every listed file must exist, have `size_bytes`, and have a SHA-256 hash.
5. Do not include the manifest hash inside itself; use `manifest_hash_verification.json`.
6. `redaction.status` must be `passed` only after `redaction_scan_report.json` passes.
7. `replay.safe_to_replay` should remain `false` for Phase 9 local proof.
8. `retention.retention_days` and `delete_after_utc` should be set even though no destructive purge is performed.

## Acceptance checks recommended for Phase 9 serial integration

Minimum local/no-secret checks:

1. Contract validation: `python3 scripts/validate_tallow_contracts.py` passes.
2. Phase 9 artifact root exists and contains only the agreed proof files.
3. `artifact_manifest.json` conforms to `tallow.artifact_manifest.v1` required fields and enum values.
4. Manifest hash verification passes for all files.
5. Compliance audit report records policy/legal metadata gates without making new legal choices.
6. Redaction scan report scans all Phase 9 reports/logs and reports no unredacted secret/PII/raw-body findings.
7. Vault report proves no real vault config/network/secret material was used and records fail-closed/mock-only resolution.
8. Retention report is dry-run only and records `destructive_delete_performed=false`.
9. Command log contains exact commands/outputs and no secret values.
10. Final non-claims explicitly state: no live external scraping, no real secrets/vault config, no destructive purge/delete, no deploy/publish, no Windows support, no legal approval.

## Commands and exact outputs

### 1) Scope, environment, and contract inventory

Command:

```bash
set -euo pipefail
printf 'timestamp_utc='; date -u +%Y-%m-%dT%H:%M:%SZ
printf 'pwd='; pwd
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
paths=[
 'docs/mega/phase9-compliance-vault-retention-10agent/README.md',
 'docs/mega/phase9-compliance-vault-retention-10agent/preflight-git-status-short.txt',
 'docs/mega/phase2-completion-10agent/agent-07-artifact-compliance.md',
 'docs/mega/phase4-browser-fallback-service-10agent/agent-07-artifacts-observability.md',
 'docs/mega/phase5-extraction-rows-10agent/agent-07-artifacts-observability.md',
 'docs/mega/phase7-artifacts-replay-observability-10agent/agent-07-artifacts-observability.md',
 'schemas/tallow/artifact-manifest.schema.json',
 'docs/operations/target-policy.md',
 'src/browser/compliance.rs',
 'src/browser/privacy.rs',
]
print('FILE_AUDIT')
for rel in paths:
    p=root/rel
    if p.exists():
        text=p.read_text(encoding='utf-8', errors='replace')
        print(f'{rel}: exists=True bytes={p.stat().st_size} lines={text.count(chr(10))+1 if text else 0}')
    else:
        print(f'{rel}: exists=False')
print('PHASE9_ARTIFACT_ROOT_EXISTS', (root/'artifacts/phase9').exists())
print('ASSIGNED_REPORT_EXISTS', (root/'docs/mega/phase9-compliance-vault-retention-10agent/agent-07-artifacts-observability.md').exists())
PY
printf 'pwsh_path='; (command -v pwsh || command -v powershell || true)
for key in TALLOW_ALLOW_EXTERNAL_SCRAPE TALLOW_RUN_BROWSER_LIVE_TESTS TALLOW_ALLOW_LIVE_BROWSER TALLOW_VAULT_ADDR TALLOW_VAULT_TOKEN; do printf '%s=%s\n' "$key" "${!key-<unset>}"; done
python3 scripts/validate_tallow_contracts.py
```

Output:

```text
timestamp_utc=2026-06-13T08:37:16Z
pwd=/mnt/Personal/Nixe
FILE_AUDIT
docs/mega/phase9-compliance-vault-retention-10agent/README.md: exists=True bytes=3443 lines=76
docs/mega/phase9-compliance-vault-retention-10agent/preflight-git-status-short.txt: exists=True bytes=59912 lines=1452
docs/mega/phase2-completion-10agent/agent-07-artifact-compliance.md: exists=True bytes=16089 lines=301
docs/mega/phase4-browser-fallback-service-10agent/agent-07-artifacts-observability.md: exists=True bytes=24840 lines=546
docs/mega/phase5-extraction-rows-10agent/agent-07-artifacts-observability.md: exists=True bytes=23811 lines=397
docs/mega/phase7-artifacts-replay-observability-10agent/agent-07-artifacts-observability.md: exists=True bytes=31999 lines=553
schemas/tallow/artifact-manifest.schema.json: exists=True bytes=4631 lines=226
docs/operations/target-policy.md: exists=True bytes=3393 lines=114
src/browser/compliance.rs: exists=True bytes=13129 lines=423
src/browser/privacy.rs: exists=True bytes=40745 lines=1188
PHASE9_ARTIFACT_ROOT_EXISTS False
ASSIGNED_REPORT_EXISTS False
pwsh_path=TALLOW_ALLOW_EXTERNAL_SCRAPE=<unset>
TALLOW_RUN_BROWSER_LIVE_TESTS=<unset>
TALLOW_ALLOW_LIVE_BROWSER=<unset>
TALLOW_VAULT_ADDR=<unset>
TALLOW_VAULT_TOKEN=***
contract validation passed
```

### 2) Artifact manifest and bundle integrity audit

Command:

```bash
set -euo pipefail
python3 - <<'PY'
import hashlib, json
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
schema=json.loads((root/'schemas/tallow/artifact-manifest.schema.json').read_text())
classes=set(schema['$defs']['file']['properties']['artifact_class']['enum'])
manifest_paths=[
 root/'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json',
 root/'artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json',
 root/'artifacts/phase4/browser-fallback-service-local/artifact_manifest.json',
 root/'artifacts/phase5/extraction_rows/artifact_manifest.json',
 root/'artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json',
]
required={'schema_version','artifact_id','launch_id','run_id','generated_at_utc','files','redaction','retention','replay'}
print('artifact_manifest_schema_classes=' + ','.join(sorted(classes)))
for mp in manifest_paths:
    print(f'## {mp.relative_to(root)}')
    if not mp.exists():
        print('exists=False')
        continue
    doc=json.loads(mp.read_text())
    missing_top=sorted(required-set(doc))
    hash_mismatches=[]; size_mismatches=[]; missing_files=[]; enum_violations=[]; abs_paths=[]
    class_counts={}; redaction_counts={}
    for item in doc.get('files',[]):
        cls=item.get('artifact_class')
        class_counts[cls]=class_counts.get(cls,0)+1
        redaction_counts[item.get('redaction_status')]=redaction_counts.get(item.get('redaction_status'),0)+1
        if cls not in classes:
            enum_violations.append(f"{item.get('path')}:{cls}")
        raw_path=str(item.get('path',''))
        if Path(raw_path).is_absolute():
            abs_paths.append(raw_path)
        candidates=[root/raw_path, mp.parent/raw_path]
        found=next((p for p in candidates if p.exists()), None)
        if item.get('exists') and found is None:
            missing_files.append(raw_path); continue
        if found and found.is_file():
            data=found.read_bytes()
            if item.get('size_bytes') is not None and len(data)!=item.get('size_bytes'):
                size_mismatches.append(raw_path)
            if item.get('sha256') and hashlib.sha256(data).hexdigest()!=item.get('sha256'):
                hash_mismatches.append(raw_path)
    print(f"schema={doc.get('schema_version')} artifact_id={doc.get('artifact_id')} files={len(doc.get('files',[]))} missing_top={missing_top}")
    print(f"redaction={doc.get('redaction',{}).get('status')} retention_days={doc.get('retention',{}).get('retention_days')} safe_to_replay={doc.get('replay',{}).get('safe_to_replay')} requires_approval={doc.get('replay',{}).get('requires_approval')}")
    print(f"class_counts={dict(sorted(class_counts.items()))}")
    print(f"redaction_status_counts={dict(sorted(redaction_counts.items(), key=lambda kv: str(kv[0])))}")
    print(f"hash_mismatches={hash_mismatches} size_mismatches={size_mismatches} missing_files={missing_files} enum_violations={enum_violations} absolute_manifest_paths={len(abs_paths)}")
print('## bundle_manifest')
bp=root/'artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/bundle_manifest.json'
if bp.exists():
    b=json.loads(bp.read_text())
    mismatches=[]; missing=[]; abs_count=0
    for item in b.get('files',[]):
        for side in ['source','bundled']:
            path=Path(item[side]['path'])
            if path.is_absolute(): abs_count+=1
            if not path.exists():
                missing.append(f"{side}:{path}")
            else:
                h=hashlib.sha256(path.read_bytes()).hexdigest()
                if h != item[side].get('sha256'):
                    mismatches.append(f"{side}:{path}")
        if item.get('source',{}).get('sha256') != item.get('bundled',{}).get('sha256'):
            mismatches.append('source_vs_bundled:' + item.get('relative_path',''))
    print(f"schema={b.get('schema_version')} files={len(b.get('files',[]))} compression_enabled={b.get('compression',{}).get('enabled')} absolute_paths={abs_count} mismatches={mismatches} missing={missing}")
    print(f"summary={json.dumps(b.get('summary',{}), sort_keys=True)}")
else:
    print('exists=False')
PY
```

Output:

```text
artifact_manifest_schema_classes=har,logs,manifest,metrics,normalized_rows,other,quarantine,raw_response,screenshot
## artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json
schema=tallow.artifact_manifest.v1 artifact_id=local-get-post-graphql-runtime-proof files=12 missing_top=[]
redaction=passed retention_days=7 safe_to_replay=False requires_approval=True
class_counts={'manifest': 1, 'metrics': 1, 'normalized_rows': 1, 'other': 3, 'raw_response': 6}
redaction_status_counts={'redacted': 12}
hash_mismatches=[] size_mismatches=[] missing_files=[] enum_violations=[] absolute_manifest_paths=0
## artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json
schema=tallow.artifact_manifest.v1 artifact_id=live-policy-preflight-proof files=3 missing_top=[]
redaction=passed retention_days=7 safe_to_replay=False requires_approval=True
class_counts={'manifest': 1, 'metrics': 1, 'normalized_rows': 1}
redaction_status_counts={'redacted': 3}
hash_mismatches=[] size_mismatches=[] missing_files=[] enum_violations=[] absolute_manifest_paths=0
## artifacts/phase4/browser-fallback-service-local/artifact_manifest.json
schema=tallow.artifact_manifest.v1 artifact_id=phase4-browser-fallback-service-local-proof files=5 missing_top=['generated_at_utc']
redaction=not_required retention_days=30 safe_to_replay=True requires_approval=False
class_counts={'command_log': 1, 'fallback_decision_report': 1, 'hash_checks': 1, 'metrics': 1, 'readme': 1}
redaction_status_counts={'not_required': 5}
hash_mismatches=[] size_mismatches=[] missing_files=[] enum_violations=['artifacts/phase4/browser-fallback-service-local/decision-report.json:fallback_decision_report', 'artifacts/phase4/browser-fallback-service-local/command-log.txt:command_log', 'artifacts/phase4/browser-fallback-service-local/README.txt:readme', 'artifacts/phase4/browser-fallback-service-local/hash-checks.json:hash_checks'] absolute_manifest_paths=0
## artifacts/phase5/extraction_rows/artifact_manifest.json
schema=tallow.artifact_manifest.v1 artifact_id=phase5-local-mock-extraction-rows files=4 missing_top=[]
redaction=not_required retention_days=30 safe_to_replay=True requires_approval=False
class_counts={'metrics': 2, 'normalized_rows': 1, 'quarantine': 1}
redaction_status_counts={'not_applicable': 4}
hash_mismatches=[] size_mismatches=[] missing_files=[] enum_violations=[] absolute_manifest_paths=0
## artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json
schema=tallow.artifact_manifest.v1 artifact_id=phase7-local-artifacts-replay-observability files=7 missing_top=[]
redaction=passed retention_days=7 safe_to_replay=False requires_approval=True
class_counts={'logs': 1, 'manifest': 1, 'metrics': 5}
redaction_status_counts={'redacted': 7}
hash_mismatches=[] size_mismatches=[] missing_files=[] enum_violations=[] absolute_manifest_paths=0
## bundle_manifest
schema=tallow.artifact_bundle.v1 files=13 compression_enabled=False absolute_paths=26 mismatches=[] missing=[]
summary={"bytes_bundled_total": 22311, "bytes_source_total": 22311, "classes": {"bytes": {"manifest": 9378, "normalized_rows": 2520, "other": 7855, "raw_response": 2558}, "counts": {"manifest": 2, "normalized_rows": 1, "other": 4, "raw_response": 6}}, "files_total": 13}
```

### 3) Report surface and artifact file-count inventory

Command:

```bash
set -euo pipefail
python3 - <<'PY'
import json
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
paths=[
 'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json',
 'artifacts/phase4/browser-fallback-service-local/decision-report.json',
 'artifacts/phase4/browser-fallback-service-local/metrics.json',
 'artifacts/phase4/browser-fallback-service-local/hash-checks.json',
 'artifacts/phase5/extraction_rows/validation_report.json',
 'artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json',
 'artifacts/phase7/local-artifacts-replay-observability/run_metrics.json',
 'artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.json',
 'artifacts/phase7/local-artifacts-replay-observability/failure_replay_report.json',
]
print('JSON_REPORT_SURFACE')
for rel in paths:
    p=root/rel
    print(f'## {rel}')
    if not p.exists():
        print('exists=False'); continue
    doc=json.loads(p.read_text())
    if isinstance(doc, list):
        print(f'top_type=list length={len(doc)}')
        if doc and isinstance(doc[0], dict):
            print('item0_keys=' + ','.join(doc[0].keys()))
        continue
    print('top_keys=' + ','.join(doc.keys()))
    for key in ['schema_version','phase','run_id','passed','dry_run','all_valid']:
        if key in doc:
            print(f'{key}={doc[key]}')
    for key in ['summary','counts','metrics','non_claims','safety_gates','redaction','retention','replay','aggregate','outputs']:
        if isinstance(doc.get(key), dict):
            print(f'{key}_keys=' + ','.join(doc[key].keys()))
        elif isinstance(doc.get(key), list):
            print(f'{key}_list_count={len(doc[key])}')
    if isinstance(doc.get('requests'), list): print('requests_count=' + str(len(doc['requests'])))
    if isinstance(doc.get('decisions'), list): print('decisions_count=' + str(len(doc['decisions'])))
    if isinstance(doc.get('domains'), list): print('domains_count=' + str(len(doc['domains'])))
    if isinstance(doc.get('replay_items'), list): print('replay_items_count=' + str(len(doc['replay_items'])))
    if isinstance(doc.get('checks'), list): print('checks_count=' + str(len(doc['checks'])))
print('PHASE_ARTIFACT_FILE_COUNTS')
for base in ['artifacts/phase2/request-plan-runs','artifacts/phase4','artifacts/phase5','artifacts/phase7/local-artifacts-replay-observability','artifacts/phase9']:
    p=root/base
    if not p.exists():
        print(f'{base}: exists=False')
    else:
        files=[x for x in p.rglob('*') if x.is_file()]
        print(f'{base}: files={len(files)}')
        for x in sorted(files)[:25]: print('  ' + x.relative_to(root).as_posix())
PY
```

Output:

```text
JSON_REPORT_SURFACE
## artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json
top_keys=dry_run,exit_code,gates,generated_at_utc,mode,output,passed,plan,requests,runner,schema_version,summary,unsupported
schema_version=tallow.request_plan_run_report.v1
passed=True
dry_run=False
summary_keys=attempts,blocked,duration_ms,executed,failed,planned,succeeded,unsupported
requests_count=3
## artifacts/phase4/browser-fallback-service-local/decision-report.json
top_keys=schema_version,phase,run_id,decisions,metrics,non_claims
schema_version=tallow.browser_fallback_decision_report.v1
phase=phase4-browser-fallback-service
run_id=phase4-browser-fallback-service-local-proof
metrics_keys=total_decisions,planned_fail_closed,blocked_by_policy,blocked_by_budget,http_only,live_launch_refusals,budget_refusals,pipe_refusals,artifact_capture_refusals,performed_network_io,captured_artifacts
non_claims_keys=live_browser_ready,production_fallback_ready,live_scraping,screenshots_har_dom_capture,credentialed_sessions,windows_support
decisions_count=2
## artifacts/phase4/browser-fallback-service-local/metrics.json
top_keys=total_decisions,planned_fail_closed,blocked_by_policy,blocked_by_budget,http_only,live_launch_refusals,budget_refusals,pipe_refusals,artifact_capture_refusals,performed_network_io,captured_artifacts
## artifacts/phase4/browser-fallback-service-local/hash-checks.json
top_type=list length=4
item0_keys=path,artifact_class,exists,size_bytes,sha256,redaction_status
## artifacts/phase5/extraction_rows/validation_report.json
top_keys=checked_paths,confidence_summary,drift_summary,error_counts,generated_at_utc,hard_error_count,non_claims,null_reason_counts,passed,rows_quarantined,rows_total,rows_valid,schema_version,selector_health_summary,violations
schema_version=tallow.extraction_row_validation_report.v1
passed=True
non_claims_keys=external_dataset,live_scraping,production_ready
## artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json
top_keys=checked_paths,confidence_summary,drift_summary,error_counts,generated_at_utc,hard_error_count,non_claims,null_reason_counts,passed,rows_quarantined,rows_total,rows_valid,schema_version,selector_health_summary,violations
schema_version=tallow.extraction_row_validation_report.v1
passed=False
non_claims_keys=external_dataset,live_scraping,production_ready
## artifacts/phase7/local-artifacts-replay-observability/run_metrics.json
top_keys=generated_at_utc,latency,non_claims,quality,schema_version,source,summary
schema_version=tallow.run_metrics.v1
summary_keys=attempts,blocked,executed,failed,graphql_requests,planned,retry_attempts,succeeded,unsupported
non_claims_keys=no_external_scraping_performed,no_live_replay_performed,not_a_benchmark_or_production_slo
## artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.json
top_keys=domains,domains_total,generated_at_utc,non_claims,outputs,rows_total,runs_processed,runs_total,schema_version,source
schema_version=tallow.domain_dashboard.v1
non_claims_keys=no_external_scraping_performed,no_live_replay_performed,not_a_production_dashboard
outputs_keys=csv,json
domains_count=1
## artifacts/phase7/local-artifacts-replay-observability/failure_replay_report.json
top_keys=counts,dry_run,generated_at_utc,input,max_replay,network_scope,non_claims,refusal,replay_items,schema_version
schema_version=tallow.failure_replay.v1
dry_run=True
counts_keys=candidates_total,refused,replay_attempted,replay_resolved,replay_still_retryable,replay_success_status,replay_transport_error
non_claims_keys=no_live_replay_performed,no_network_io_performed,not_production_incident_automation
replay_items_count=0
PHASE_ARTIFACT_FILE_COUNTS
artifacts/phase2/request-plan-runs: files=17
  artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json
  artifacts/phase2/request-plan-runs/live-policy-preflight-proof/execution_report.json
  artifacts/phase2/request-plan-runs/live-policy-preflight-proof/request_plan.v1.json
  artifacts/phase2/request-plan-runs/live-policy-preflight-proof/requests.jsonl
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/request_plan.v1.json
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0000-local_status/request.redacted.json
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0000-local_status/response.body.redacted.txt
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0000-local_status/response.metadata.json
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/request.redacted.json
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/response.body.redacted.txt
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/response.metadata.json
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0002-local_retry/request.redacted.json
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0002-local_retry/response.body.redacted.txt
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0002-local_retry/response.metadata.json
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests.jsonl
artifacts/phase4: files=6
  artifacts/phase4/browser-fallback-service-local/README.txt
  artifacts/phase4/browser-fallback-service-local/artifact_manifest.json
  artifacts/phase4/browser-fallback-service-local/command-log.txt
  artifacts/phase4/browser-fallback-service-local/decision-report.json
  artifacts/phase4/browser-fallback-service-local/hash-checks.json
  artifacts/phase4/browser-fallback-service-local/metrics.json
artifacts/phase5: files=5
  artifacts/phase5/extraction_rows/artifact_manifest.json
  artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl
  artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl
  artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json
  artifacts/phase5/extraction_rows/validation_report.json
artifacts/phase7/local-artifacts-replay-observability: files=21
  artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json
  artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/artifact_manifest.json
  artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/bundle_manifest.json
  artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/execution_report.json
  artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/request_plan.v1.json
  artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/requests/0000-local_status/request.redacted.json
  artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/requests/0000-local_status/response.body.redacted.txt
  artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/requests/0000-local_status/response.metadata.json
  artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/requests/0001-local_graphql/request.redacted.json
  artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/requests/0001-local_graphql/response.body.redacted.txt
  artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/requests/0001-local_graphql/response.metadata.json
  artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/requests/0002-local_retry/request.redacted.json
  artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/requests/0002-local_retry/response.body.redacted.txt
  artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/requests/0002-local_retry/response.metadata.json
  artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/requests.jsonl
  artifacts/phase7/local-artifacts-replay-observability/command-log.txt
  artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.csv
  artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.json
  artifacts/phase7/local-artifacts-replay-observability/failure_replay_report.json
  artifacts/phase7/local-artifacts-replay-observability/run_metrics.json
  artifacts/phase7/local-artifacts-replay-observability/run_metrics.md
artifacts/phase9: exists=False
```

### 4) Scoped script/test inventory and targeted git status

Command:

```bash
set -euo pipefail
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
patterns=['*policy*','*compliance*','*vault*','*retention*']
print('SCOPED_SCRIPT_INVENTORY')
for pat in patterns:
    files=sorted((root/'scripts').glob(pat))
    print(f'{pat}: count={len(files)}')
    for p in files:
        if p.is_file():
            print(f'  {p.relative_to(root)} bytes={p.stat().st_size}')
print('SCOPED_TEST_INVENTORY')
for pat in ['*policy*','*compliance*']:
    files=sorted((root/'tests').glob(pat))
    print(f'tests/{pat}: count={len(files)}')
    for p in files:
        if p.is_file(): print(f'  {p.relative_to(root)} bytes={p.stat().st_size}')
print('PHASE9_REPORT_DIR')
phase9=root/'docs/mega/phase9-compliance-vault-retention-10agent'
for p in sorted(phase9.glob('*')):
    if p.is_file(): print(f'  {p.relative_to(root)} bytes={p.stat().st_size}')
PY

git status --short -- docs/mega/phase9-compliance-vault-retention-10agent/agent-07-artifacts-observability.md docs/mega/phase9-compliance-vault-retention-10agent/README.md docs/mega/phase9-compliance-vault-retention-10agent/preflight-git-status-short.txt artifacts/phase9 schemas/tallow scripts src/browser/compliance.rs src/browser/privacy.rs docs/operations/target-policy.md tests
```

Output:

```text
SCOPED_SCRIPT_INVENTORY
*policy*: count=3
  scripts/check_tallow_search_policy.sh bytes=1463
  scripts/line267_policy.json bytes=326
  scripts/policy_manifest_validate.ps1 bytes=25043
*compliance*: count=3
  scripts/cost_compliance_gate.ps1 bytes=12965
  scripts/line262_validate_cost_compliance.ps1 bytes=12259
  scripts/line267_validate_cost_compliance.ps1 bytes=19395
*vault*: count=0
*retention*: count=0
SCOPED_TEST_INVENTORY
tests/*policy*: count=0
tests/*compliance*: count=0
PHASE9_REPORT_DIR
  docs/mega/phase9-compliance-vault-retention-10agent/README.md bytes=3443
  docs/mega/phase9-compliance-vault-retention-10agent/preflight-git-status-short.txt bytes=59912
 M src/browser/compliance.rs
 M src/browser/privacy.rs
 M tests/browser_codegen_integration.rs
 M tests/compiler_bench.rs
 M tests/fixtures/copy_dir.tl
 M tests/fixtures/copy_single.tl
 M tests/fixtures/filter_test.tl
 M tests/fixtures/stdlib_codegen_test.tl
 M tests/fuzz_safety.rs
 M tests/perf_binary_startup.rs
 M tests/perf_install.rs
 M tests/pkg_archive.rs
 M tests/pkg_cache.rs
 M tests/pkg_cli.rs
 M tests/pkg_import.rs
 M tests/pkg_lockfile.rs
 M tests/pkg_manifest.rs
 M tests/pkg_registry.rs
 M tests/pkg_resolver.rs
 M tests/stdlib_dispatch.rs
 M tests/stdlib_fs.rs
 M tests/stdlib_json.rs
 M tests/stdlib_math_env.rs
 M tests/stdlib_rand.rs
 M tests/stdlib_time_log.rs
?? docs/mega/phase9-compliance-vault-retention-10agent/README.md
?? docs/mega/phase9-compliance-vault-retention-10agent/preflight-git-status-short.txt
?? docs/operations/target-policy.md
?? schemas/tallow/
?? scripts/AGENTS.override.md
?? scripts/__pycache__/
?? scripts/alert_success_drop.ps1
?? scripts/analyze_route_distribution.ps1
?? scripts/apollo_turbo_max_parallel_graphql_json.tl
?? scripts/apollo_turbo_parallel_check.tl
?? scripts/benchmark_all_sites.ps1
?? scripts/benchmark_batch_http.tl
?? scripts/benchmark_compiler_parser.ps1
?? scripts/benchmark_copy_engine.ps1
?? scripts/benchmark_scaling_s0s1.ps1
?? scripts/build_domain_dashboard.ps1
?? scripts/build_domain_dashboard.py
?? scripts/build_phase7_baseline_uplift_evidence.ps1
?? scripts/build_phase8_expansion_evidence.ps1
?? scripts/build_scan_mega_rollup.ps1
?? scripts/build_site_profiles_mega_sheet.ps1
?? scripts/build_tallow_request_plan.py
?? scripts/check_tallow_search_policy.sh
?? scripts/classify_site_profiles.tl
?? scripts/codex/
?? scripts/collect_ci_required_checks.ps1
?? scripts/collect_release_signoff_gates.ps1
?? scripts/cost_compliance_gate.ps1
?? scripts/dual_cycle_slo_gate.ps1
?? scripts/enable_ls_compat.ps1
?? scripts/expansion_gate_runner.ps1
?? scripts/export_run_ndjson.ps1
?? scripts/export_run_parquet.ps1
?? scripts/extract_run_metrics.ps1
?? scripts/extract_run_metrics.py
?? scripts/extractor_sla_gate.ps1
?? scripts/full_run_slo_gate.ps1
?? scripts/gasbuddy_turbo_max_parallel_json.tl
?? scripts/generate_copy_benchmark_dataset.ps1
?? scripts/generate_golden_files.ps1
?? scripts/generate_stdlib_surface_manifest.py
?? scripts/hetzner_register_api_token.ps1
?? scripts/hetzner_remote_validation_runner.ps1
?? scripts/hetzner_run_unresolved_gates.ps1
?? scripts/inject_manifest_into_tl.ps1
?? scripts/launch_tallow_parallel.ps1
?? scripts/launcher_integration_test.ps1
?? scripts/line133_run_known_good_levels.ps1
?? scripts/line133_write_u2_report.ps1
?? scripts/line134_generate_completeness_report.ps1
?? scripts/line135_generate_line133_tied_report.ps1
?? scripts/line233_t1t2_uplift_check.ps1
?? scripts/line243_validate_scaling_gate.ps1
?? scripts/line246_local_pilot_server.py
?? scripts/line246_mock_server.py
?? scripts/line246_validate_scaling_gate.ps1
?? scripts/line253_validate_gate.ps1
?? scripts/line257_validate_gate.ps1
?? scripts/line262_validate_cost_compliance.ps1
?? scripts/line267_policy.json
?? scripts/line267_signoff_override.json
?? scripts/line267_validate_cost_compliance.ps1
?? scripts/line26_validate_baseline_ratio.ps1
?? scripts/line270_validate_expansion_2000.py
?? scripts/line271_validate_expansion_14400.py
?? scripts/line272_validate_dual_cycle.ps1
?? scripts/line275_validate_full_run_slo.ps1
?? scripts/line280_validate_dual_cycle.ps1
?? scripts/line284_run_full_run_slo.ps1
?? scripts/line316_evaluate_go.ps1
?? scripts/line_runtime_probe.ps1
?? scripts/ls.ps1
?? scripts/merge_mega_sheet_all_sites.ps1
?? scripts/no_regression_gate.ps1
?? scripts/normalize_csv_columns.ps1
?? scripts/normalize_tallow_targets.py
?? scripts/package_artifact_bundle.ps1
?? scripts/package_artifact_bundle.py
?? scripts/phase1_smoke_ladder.ps1
?? scripts/phase1_smoke_ladder.py
?? scripts/policy_manifest_validate.ps1
?? scripts/prepare_tallow_run_config.ps1
?? scripts/profile_sites.tl
?? scripts/quality_gate_all_sites.ps1
?? scripts/queue_dispatcher.ps1
?? scripts/queue_scheduler.py
?? scripts/release_readiness_report.ps1
?? scripts/replay_failed_requests.ps1
?? scripts/replay_failed_requests.py
?? scripts/retry_budget_engine.ps1
?? scripts/run_baseline_benchmark_500.ps1
?? scripts/run_e2e_mock_targets.ps1
?? scripts/run_snapshot_db_quality_gate.ps1
?? scripts/run_tallow_request_plan.py
?? scripts/run_zacks_full_pipeline.ps1
?? scripts/run_zacks_level_matrix.ps1
?? scripts/smbdealhunter_public_pipeline.tl
?? scripts/tallow_doctor.ps1
?? scripts/tallow_max_scraper_graphql_json_parallel.tl
?? scripts/tallow_max_scraper_graphql_json_parallel_v2.tl
?? scripts/tallow_max_stealth_parallel_graphql_json_scraper.tl
?? scripts/tmp_arcgis_geocode_probe.tl
?? scripts/tmp_arcgis_poi_probe.tl
?? scripts/tmp_arcgis_probe.tl
?? scripts/tmp_arcgis_query.tl
?? scripts/tmp_arcgis_query_simple.tl
?? scripts/tmp_baytown_chamber_probe.tl
?? scripts/tmp_baytown_layers.tl
?? scripts/tmp_baytown_queries.tl
?? scripts/tmp_chambers_dtconst.tl
?? scripts/tmp_chambers_post_probe.tl
?? scripts/tmp_chambers_probe.tl
?? scripts/tmp_chambers_queries.tl
?? scripts/tmp_chambers_search.tl
?? scripts/tmp_chambers_search_more.tl
?? scripts/tmp_chambers_searchtable_get.tl
?? scripts/tmp_chamberscad_site_probe.tl
?? scripts/tmp_harris_8944_grand.tl
?? scripts/tmp_harris_where_quote.tl
?? scripts/tmp_hcad_home.tl
?? scripts/tmp_hcad_js_probe.tl
?? scripts/tmp_hcad_org_probe.tl
?? scripts/tmp_hcad_probe.tl
?? scripts/tmp_hcad_search_probe.tl
?? scripts/tmp_overpass_kumi.tl
?? scripts/tmp_overpass_test.tl
?? scripts/tmp_overpass_test2.tl
?? scripts/tmp_owner_point_query.tl
?? scripts/tmp_poi_near_bound.tl
?? scripts/tmp_poi_nearby.tl
?? scripts/tmp_probe_sources.tl
?? scripts/tmp_reverse_kroozin.tl
?? scripts/tmp_reverse_target.tl
?? scripts/tmp_stratmap_probe.tl
?? scripts/tmp_stratmap_urls.tl
?? scripts/tmp_target_exact_probe.tl
?? scripts/validate_extraction_rows.py
?? scripts/validate_output_convention.ps1
?? scripts/validate_output_schema.ps1
?? scripts/validate_rows_strict.ps1
?? scripts/validate_tallow_contracts.py
?? scripts/zacks_fill_missing_turbo.tl
?? scripts/zacks_level_matrix.tl
?? scripts/zacks_mega_dump.tl
?? scripts/zacks_quality_gate.ps1
?? tests/AGENTS.override.md
?? tests/__pycache__/
?? tests/browser_contracts.rs
?? tests/browser_fallback_service.rs
?? tests/browser_flow_runtime_integration.rs
?? tests/copy_engine_basic.rs
?? tests/copy_engine_contract.rs
?? tests/extraction_rows.rs
?? tests/perf_copy_engine.rs
?? tests/test_phase2_request_plan_builder.py
?? tests/test_phase2_request_plan_runner.py
?? tests/test_phase2_stdlib_surface_manifest.py
?? tests/test_phase5_extraction_rows.py
?? tests/test_phase6_queue_scheduler.py
?? tests/test_phase7_artifacts_replay.py
```

### 5) Assigned report write verification

Command:

```bash
git status --short -- docs/mega/phase9-compliance-vault-retention-10agent/agent-07-artifacts-observability.md && python3 - <<'PY'
from pathlib import Path
p=Path('/mnt/Personal/Nixe/docs/mega/phase9-compliance-vault-retention-10agent/agent-07-artifacts-observability.md')
text=p.read_text(encoding='utf-8')
print(f'exists={p.exists()} bytes={p.stat().st_size} lines={text.count(chr(10))+1 if text else 0}')
print('contains_required_bundle=' + str('compliance_audit_report.json' in text and 'redaction_scan_report.json' in text and 'vault_resolution_report.json' in text and 'retention_dry_run_report.json' in text and 'artifact_manifest.json' in text))
PY
```

Output:

```text
?? docs/mega/phase9-compliance-vault-retention-10agent/agent-07-artifacts-observability.md
exists=True bytes=49253 lines=1042
contains_required_bundle=True
```

## Probe caveat

Two intermediate JSON-surface probes failed before I adjusted the script to handle Phase 4 `hash-checks.json` being a top-level JSON list rather than an object. The final successful probe above records the corrected output. The failure mode itself is useful: Phase 9 verifiers should tolerate both object and list JSON only when that shape is documented; otherwise they should fail with a clear schema error.

## Final recommendation

For Phase 9, implement the smallest local/no-secret proof as an evidence bundle, not a live compliance/vault system. The acceptance target should be: policy/legal metadata gates are reported, redaction scanning is explicit, vault resolution is mock/refused without secret material, retention is dry-run/refusal only, command output is captured and redacted, and every proof artifact is listed in a schema-clean `tallow.artifact_manifest.v1` with matching SHA-256 hashes.

Do **not** claim BLK-015 production closure from this bundle alone. A truthful closure statement after serial integration would be: `BLK-015 has a local/no-secret compliance gate proof with auditable artifacts; live external scraping, real secrets/vault config, destructive retention purge, legal approval choices, and production compliance readiness remain human-gated/deferred.`
