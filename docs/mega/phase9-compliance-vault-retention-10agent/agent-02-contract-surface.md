# Agent 02 — Phase 9 Contract/Schema/API Surface Audit

- Phase: `phase9-compliance-vault-retention`
- Scope: report-only contract/schema/API surface audit
- Workspace: `/mnt/Personal/Nixe`
- Assigned output: `docs/mega/phase9-compliance-vault-retention-10agent/agent-02-contract-surface.md`
- Date: 2026-06-13

## Executive summary

Existing Phase 2-era contracts already provide a usable spine for Phase 9:

- `target-manifest-v2.schema.json` has per-target `compliance` fields and an `auth_ref` string, but no structured vault reference, no secret/no-inline invariant beyond description text, no source/approval evidence schema, and no report schema for resolved compliance decisions.
- `artifact-manifest.schema.json` already requires `redaction`, `retention`, and `replay`, but these are coarse booleans/status fields. It lacks PII scanner counts, per-artifact class retention decisions, refusal/dry-run proof, and secret redaction evidence.
- `contract-index.json` indexes 9 Phase 2 contracts/examples only. It does not index Phase 9 vault/compliance/retention/redaction report contracts yet.
- `scripts/validate_tallow_contracts.py` is stdlib-only and validates hardcoded Phase 2 invariants, not full JSON Schema. It is compatible with adding Phase 9 schema files to `schemas/tallow/**` and index entries, but it will not validate their required fields unless extended. New target keys will fail unless added to `TARGET_ALLOWED_KEYS`; new nested fields inside existing `target.compliance` are not rejected by the Python validator, but JSON Schema `additionalProperties: false` would reject them in a full schema validator.
- Existing policy scripts are policy/cost gates, not Phase 9 vault/redaction/retention gates. No `scripts/*vault*` or `scripts/*retention*` files exist.
- No `tests/**policy**` or `tests/**compliance**` files exist under top-level `tests/`.

## Existing schema inventory

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
print('schemas/tallow JSON:')
for p in sorted((root/'schemas/tallow').rglob('*.json')):
    print('-', p.relative_to(root))
print('\nmatching scripts:')
for pat in ['*policy*','*compliance*','*vault*','*retention*']:
    files=sorted((root/'scripts').glob(pat))
    print(f'{pat}: {len(files)}')
    for p in files:
        print('-', p.relative_to(root))
print('\nmatching tests:')
for pat in ['*policy*','*compliance*']:
    files=sorted((root/'tests').rglob(pat))
    print(f'tests/{pat}: {len(files)}')
    for p in files:
        print('-', p.relative_to(root))
print('\noperations compliance docs:')
files=sorted((root/'docs/operations').glob('*compliance*')) if (root/'docs/operations').exists() else []
print(len(files))
for p in files:
    print('-', p.relative_to(root))
PY
```

Output:

```text
schemas/tallow JSON:
- schemas/tallow/artifact-manifest.schema.json
- schemas/tallow/capability-status.schema.json
- schemas/tallow/contract-index.json
- schemas/tallow/error-taxonomy.schema.json
- schemas/tallow/error-taxonomy.v1.json
- schemas/tallow/examples/product-listing.extraction.schema.json
- schemas/tallow/extraction-row-validation-report.schema.json
- schemas/tallow/extraction-row.schema.json
- schemas/tallow/extraction-schema.schema.json
- schemas/tallow/full-run.schema.json
- schemas/tallow/target-manifest-v2.schema.json

matching scripts:
*policy*: 3
- scripts/check_tallow_search_policy.sh
- scripts/line267_policy.json
- scripts/policy_manifest_validate.ps1
*compliance*: 3
- scripts/cost_compliance_gate.ps1
- scripts/line262_validate_cost_compliance.ps1
- scripts/line267_validate_cost_compliance.ps1
*vault*: 0
*retention*: 0

matching tests:
tests/*policy*: 0
tests/*compliance*: 0

operations compliance docs:
0
```

## Contract index audit

Command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
idx=json.loads(Path('schemas/tallow/contract-index.json').read_text())
for c in idx['contracts']:
    print(f"{c['name']} | {c['version']} | {c['kind']} | {c['path']}")
PY
```

Output:

```text
error_taxonomy_schema | tallow.error_taxonomy.v1 | schema | schemas/tallow/error-taxonomy.schema.json
error_taxonomy | tallow.error_taxonomy.v1 | canonical_instance | schemas/tallow/error-taxonomy.v1.json
extraction_schema | tallow.extraction_schema.v1 | schema | schemas/tallow/extraction-schema.schema.json
extraction_row | tallow.extraction_row.v1 | schema | schemas/tallow/extraction-row.schema.json
extraction_row_validation_report | tallow.extraction_row_validation_report.v1 | schema | schemas/tallow/extraction-row-validation-report.schema.json
target_manifest_v2 | tallow.target_manifest.v2 | schema | schemas/tallow/target-manifest-v2.schema.json
artifact_manifest | tallow.artifact_manifest.v1 | schema | schemas/tallow/artifact-manifest.schema.json
target_manifest_v2_example | tallow.target_manifest.v2 | example | configs/tallow/targets.v2.example.json
product_listing_extraction_example | tallow.extraction_schema.v1 | example | schemas/tallow/examples/product-listing.extraction.schema.json
```

Findings:

- `contract-index.json` schema version is `tallow.contract_index.v1`.
- It indexes only Phase 2 schema/example artifacts.
- It does not yet index Phase 9 contracts for vault references, compliance audit reports, retention dry-run/refusal reports, or redaction/PII scanner reports.
- `validate_tallow_contracts.py` checks index entry uniqueness and path existence, and attempts to parse each indexed path as JSON. It does not require indexed entries to be in `REQUIRED_JSON`.

## `validate_tallow_contracts.py` behavior

Command:

```bash
python3 - <<'PY'
import ast
from pathlib import Path
p=Path('scripts/validate_tallow_contracts.py')
mod=ast.parse(p.read_text())
for node in mod.body:
    if isinstance(node, ast.Assign):
        names=[t.id for t in node.targets if isinstance(t, ast.Name)]
        if names and names[0] in {'REQUIRED_JSON','TARGET_ALLOWED_KEYS','COMPLIANCE_REQUIRED_KEYS','POLICY_REQUIRED_KEYS','TARGET_METHODS'}:
            val=ast.literal_eval(node.value)
            if isinstance(val,set): val=sorted(val)
            print(names[0]+':')
            for x in val:
                print(' -', x)
PY
```

Output:

```text
REQUIRED_JSON:
 - schemas/tallow/error-taxonomy.schema.json
 - schemas/tallow/error-taxonomy.v1.json
 - schemas/tallow/extraction-schema.schema.json
 - schemas/tallow/extraction-row.schema.json
 - schemas/tallow/extraction-row-validation-report.schema.json
 - schemas/tallow/target-manifest-v2.schema.json
 - schemas/tallow/artifact-manifest.schema.json
 - schemas/tallow/contract-index.json
 - configs/tallow/targets.v2.example.json
 - schemas/tallow/examples/product-listing.extraction.schema.json
TARGET_METHODS:
 - DELETE
 - GET
 - HEAD
 - PATCH
 - POST
 - PUT
TARGET_ALLOWED_KEYS:
 - artifact_policy
 - auth_ref
 - body
 - browser_fallback
 - compliance
 - extraction_schema_ref
 - graphql
 - headers
 - id
 - method
 - retry
 - tags
 - url
COMPLIANCE_REQUIRED_KEYS:
 - legal_basis
 - pii_policy
 - purpose
 - retention_days
 - robots_mode
 - source_authority
POLICY_REQUIRED_KEYS:
 - allowlist
 - denylist
 - rate_limits
 - robots
```

Command:

```bash
python3 scripts/validate_tallow_contracts.py
```

Output:

```text
contract validation passed
```

Command:

```bash
python3 scripts/validate_tallow_contracts.py --target-manifest configs/tallow/targets.v2.example.json
```

Output:

```text
contract validation passed
```

Validator compatibility findings:

- Adding new Phase 9 schema files under `schemas/tallow/**` is safe if they are valid JSON.
- Adding those files to `contract-index.json` is safe with the current Python validator if paths exist and names are unique.
- The validator will not enforce required fields of new Phase 9 schema/report types until explicitly extended.
- Any new top-level target key in `targets[]` will fail `target_manifest.target_keys` unless `TARGET_ALLOWED_KEYS` is expanded.
- New nested fields inside `target.compliance` are tolerated by the Python validator but rejected by `target-manifest-v2.schema.json` if a real JSON Schema validator is used, because `$defs.compliance.additionalProperties` is `false`.
- New top-level `policy` fields are tolerated by the Python validator only if `POLICY_REQUIRED_KEYS` are present; however the JSON Schema `policy.additionalProperties` is `false` and `scripts/policy_manifest_validate.ps1` rejects unknown policy keys.

## Target manifest compliance/auth surface

Command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
s=json.loads((root/'schemas/tallow/target-manifest-v2.schema.json').read_text())
comp=s['$defs']['compliance']
print('target compliance required:', ', '.join(comp['required']))
for k,v in comp['properties'].items():
    if 'enum' in v:
        print(f'target compliance {k} enum:', ', '.join(map(str,v['enum'])))
    else:
        print(f'target compliance {k} type:', v.get('type'))
print('target allowed keys:', ', '.join(s['$defs']['target']['properties'].keys()))
PY
```

Output excerpt:

```text
target compliance required: source_authority, purpose, legal_basis, pii_policy, retention_days, robots_mode
target compliance source_authority enum: public_web, owned_system, licensed_api, user_provided, unknown
target compliance purpose type: string
target compliance legal_basis enum: legitimate_interest, contract, consent, public_task, research, unknown
target compliance pii_policy enum: no_pii_expected, redact, allow_with_approval, block
target compliance retention_days type: integer
target compliance robots_mode enum: strict, advisory, off
target compliance requires_approval type: boolean
target compliance approval_ref type: string
target allowed keys: id, url, method, headers, body, graphql, auth_ref, extraction_schema_ref, browser_fallback, artifact_policy, compliance, retry, tags
```

Findings:

- Current per-target compliance object is minimal and useful: `source_authority`, `purpose`, `legal_basis`, `pii_policy`, `retention_days`, `robots_mode`, optional approval fields.
- It permits weak values (`source_authority=unknown`, `legal_basis=unknown`, `robots_mode=off`) at schema level. Production gate policy must decide whether these are blockers.
- `auth_ref` exists only as a string with description: “Reference to a vault/secret entry; inline secrets are forbidden in v2 examples.” There is no structured vault reference schema, no provider namespace, no scope/audience, no secret material prohibition pattern, no rotation/expiry metadata, and no audit link.
- `body.value`, `headers`, and `graphql.variables` can still carry sensitive values unless Phase 9 adds scanner/gate enforcement. `body.redaction` supports only `none|hash|omit`.

## Artifact manifest redaction/retention surface

Command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
art=json.loads((root/'schemas/tallow/artifact-manifest.schema.json').read_text())
print('artifact required:', ', '.join(art['required']))
for name in ['redaction','retention','replay','file']:
    d=art['$defs'][name]
    print(f'artifact {name} required:', ', '.join(d.get('required',[])))
    for k,v in d.get('properties',{}).items():
        if 'enum' in v:
            print(f'artifact {name}.{k} enum:', ', '.join(map(str,v['enum'])))
        else:
            print(f'artifact {name}.{k} type:', v.get('type'))
PY
```

Output excerpt:

```text
artifact required: schema_version, artifact_id, launch_id, run_id, generated_at_utc, files, redaction, retention, replay
artifact redaction required: status
artifact redaction.status enum: not_required, passed, failed, unknown
artifact redaction.pii_policy type: string
artifact redaction.notes type: string
artifact retention required: retention_days
artifact retention.retention_days type: integer
artifact retention.delete_after_utc type: string
artifact replay required: safe_to_replay
artifact replay.safe_to_replay type: boolean
artifact replay.replay_reason type: string
artifact replay.requires_approval type: boolean
artifact file required: path, artifact_class, exists
artifact file.path type: string
artifact file.artifact_class enum: manifest, raw_response, normalized_rows, metrics, logs, screenshot, har, quarantine, other
artifact file.exists type: boolean
artifact file.size_bytes type: integer
artifact file.sha256 type: string
artifact file.redaction_status enum: not_applicable, redacted, raw, unknown
```

Findings:

- The artifact manifest already has the correct Phase 9 anchors: `redaction`, `retention`, and per-file `redaction_status`.
- Current fields are not sufficient for compliance proof because they lack scanner version, PII class counts, secret hit counts, redacted byte/field counts, quarantine decisions, artifact class retention mapping, dry-run deletion lists, refusal reasons, and evidence hashes.
- `retention.retention_days` is required and `delete_after_utc` is optional. Phase 9 should require `delete_after_utc` in generated manifests/reports even if it remains optional in the schema for compatibility.

## Existing policy/compliance scripts

### `scripts/policy_manifest_validate.ps1`

Observed behavior from source audit:

- Inputs: `-ManifestPath`, `-ManifestJson`, optional `-ReportPath`.
- Accepts target entries as URL strings or objects with `url`.
- Requires top-level `policy` for governed runs.
- Allows only policy properties `allowlist`, `denylist`, `robots`, `rate_limits`; unknown policy fields are errors.
- Requires all targets to match allowlist and no targets to match denylist.
- Requires `robots.mode` in `strict|advisory|off`; non-`strict` is warning, not hard failure.
- Requires `rate_limits.per_domain` and `rate_limits.per_ip_pool`, with capacity in each limit object.
- Emits report schema `tallow.policy.validation.v1` with `passed`, counts, effective policy, violations, and warnings.

PowerShell execution was not available in this Linux environment:

Command:

```bash
if command -v pwsh >/dev/null 2>&1; then pwsh -NoProfile -File scripts/policy_manifest_validate.ps1 -ManifestPath configs/tallow/targets.v2.example.json; elif command -v powershell >/dev/null 2>&1; then powershell -NoProfile -ExecutionPolicy Bypass -File scripts/policy_manifest_validate.ps1 -ManifestPath configs/tallow/targets.v2.example.json; else echo 'PowerShell not available'; exit 127; fi
```

Output:

```text
PowerShell not available
```

### `scripts/check_tallow_search_policy.sh`

Command:

```bash
bash scripts/check_tallow_search_policy.sh
```

Output:

```text
Tallow policy gate passed.
```

Findings:

- This script scans `tallow-search/**` for hardcoded `DEMO_KEY` and new TODO/FIXME/HACK markers in a git diff. It is useful as a narrow repository policy gate, not as a Phase 9 compliance contract gate.

### Cost compliance scripts

Files present:

- `scripts/cost_compliance_gate.ps1`
- `scripts/line262_validate_cost_compliance.ps1`
- `scripts/line267_validate_cost_compliance.ps1`
- `scripts/line267_policy.json`

Findings:

- These scripts are benchmark/signoff gates for line 262/267 cost-compliance tasks.
- They default to Windows paths (`E:\Nixe`) and would write output artifacts if run without explicit isolated paths.
- They are not target-manifest compliance validators, vault gates, redaction scanners, or retention dry-run/refusal gates.

## Runtime API surface: compliance and privacy

### `src/browser/compliance.rs`

Existing API surface:

- `ComplianceManager`
- `DmcaContact`, `TakedownRequest`, `ProcessedTakedown`
- `TakedownReason`, `TakedownStatus`
- `AuthBoundary`
- `LegalBasis`
- `ComplianceCheck`
- `ImagePolicy`
- `FTC_DISCLOSURE`

Findings:

- Good local runtime primitives exist for takedowns, auth boundaries, legal basis decisions, and image policy.
- Not wired to `target-manifest-v2` or artifact/report contracts.
- Unknown retailers currently return `allowed=true` with a concern, which is unsafe for Phase 9 production gates unless overridden by stricter manifest policy.
- No vault reference model or audit report emission is present here.

### `src/browser/privacy.rs`

Existing API surface:

- `PiiType`: `Email`, `Phone`, `SSN`, `CreditCard`, `IPAddress`, `Name`, `Address`, `DateOfBirth`
- `PiiScanResult`: `count`, `types_found`, `redacted_text`, `original_length`
- `scan_and_redact(text: &str) -> PiiScanResult`
- `ContentFingerprint`
- `RetentionEntry`
- `RetentionRegistry` with `register`, `is_expired`, `len`, `is_empty`, `export_json`

Findings:

- The PII scanner and retention registry are useful implementation primitives.
- `PiiScanResult` is not a schema-backed report and does not include file path, artifact class, scanner version, severity, action, byte offsets, redaction hashes, or gate outcome.
- `RetentionRegistry::export_json()` exports an array of entries, not a dry-run/refusal report schema.

## Recommended minimal Phase 9 contracts

These recommendations preserve compatibility by adding separate schema files and index entries instead of breaking existing `target-manifest-v2`/`artifact-manifest` consumers.

### 1. Vault reference schema

Recommended file: `schemas/tallow/vault-reference.schema.json`

Recommended schema version: `tallow.vault_reference.v1`

Minimal fields:

```json
{
  "schema_version": "tallow.vault_reference.v1",
  "vault_ref": "vault://local/dev/example-token",
  "provider": "local_file|env|keyring|hashicorp_vault|aws_secrets_manager|gcp_secret_manager|azure_key_vault|onepassword|unknown",
  "secret_type": "bearer_token|basic_auth|api_key|cookie|oauth_client|custom_header|unknown",
  "scope": ["target:example_products_graphql", "domain:example.com"],
  "audience": ["https://example.com"],
  "required": true,
  "inline_secret_material_allowed": false,
  "rotation": {
    "last_rotated_at_utc": null,
    "expires_at_utc": null,
    "rotation_required": false
  },
  "access_policy": {
    "allow_dry_run_without_secret": true,
    "requires_approval": false,
    "approval_ref": null
  }
}
```

Compatibility:

- Keep current target `auth_ref` as a string and require it to reference a `vault-reference` artifact/path/URI.
- Do not add a new target key unless `TARGET_ALLOWED_KEYS` and JSON Schema are updated.
- Add the schema to `contract-index.json`; current Python validator will parse it and check path existence but not enforce its internals.

### 2. Compliance audit report schema

Recommended file: `schemas/tallow/compliance-audit-report.schema.json`

Recommended schema version: `tallow.compliance_audit_report.v1`

Minimal fields:

```json
{
  "schema_version": "tallow.compliance_audit_report.v1",
  "generated_at_utc": "2026-06-13T00:00:00Z",
  "run_id": "run-id",
  "manifest_ref": "configs/tallow/targets.v2.example.json",
  "passed": false,
  "gate_mode": "dry_run|enforce",
  "target_decisions": [
    {
      "target_id": "example_products_html",
      "url": "https://example.com/products",
      "source_authority": "public_web",
      "legal_basis": "legitimate_interest",
      "robots_mode": "strict",
      "pii_policy": "no_pii_expected",
      "retention_days": 30,
      "auth_ref": null,
      "decision": "allow|refuse|needs_approval|quarantine",
      "blockers": [],
      "warnings": [],
      "evidence_refs": []
    }
  ],
  "summary": {
    "targets_total": 1,
    "allowed": 0,
    "refused": 0,
    "needs_approval": 0,
    "warnings": 0,
    "blockers": 0
  },
  "non_claims": ["not_legal_advice", "no_live_scrape_performed"]
}
```

Compatibility:

- Separate report schema avoids changing existing artifact manifest required fields.
- Can be referenced from `artifact-manifest.files[]` with `artifact_class: "metrics"` or `"other"` until a new artifact class is added.
- Existing Python validator will accept it in `contract-index.json` as valid JSON but needs extension for field-level validation.

### 3. Retention dry-run/refusal schema

Recommended file: `schemas/tallow/retention-dry-run-report.schema.json`

Recommended schema version: `tallow.retention_dry_run_report.v1`

Minimal fields:

```json
{
  "schema_version": "tallow.retention_dry_run_report.v1",
  "generated_at_utc": "2026-06-13T00:00:00Z",
  "run_id": "run-id",
  "mode": "dry_run",
  "destructive_purge_performed": false,
  "policy": {
    "default_retention_days": 30,
    "max_retention_days": 90,
    "refuse_without_manifest": true
  },
  "items": [
    {
      "path": "artifacts/phase9/example/raw.json",
      "artifact_class": "raw_response",
      "content_hash": "sha256:...",
      "retention_days": 30,
      "created_at_utc": "2026-06-01T00:00:00Z",
      "delete_after_utc": "2026-07-01T00:00:00Z",
      "action": "keep|would_delete|refuse|quarantine",
      "refusal_reason": null
    }
  ],
  "summary": {
    "items_total": 1,
    "would_delete": 0,
    "refused": 0,
    "kept": 1
  }
}
```

Compatibility:

- Matches the human-gated constraint: destructive retention purge is forbidden for Phase 9 proof; use dry-run/refusal proof only.
- Can be linked from `artifact-manifest.retention.notes` indirectly today, but better as a separate indexed report.
- Existing `RetentionRegistry` can feed the `items[]` shape after adding artifact path/class and action/refusal fields.

### 4. Redaction/PII scanner report schema

Recommended file: `schemas/tallow/redaction-pii-scan-report.schema.json`

Recommended schema version: `tallow.redaction_pii_scan_report.v1`

Minimal fields:

```json
{
  "schema_version": "tallow.redaction_pii_scan_report.v1",
  "generated_at_utc": "2026-06-13T00:00:00Z",
  "run_id": "run-id",
  "scanner": {
    "name": "tallow-browser-privacy",
    "version": "v1",
    "pii_types": ["Email", "Phone", "SSN", "CreditCard", "IPAddress", "Name", "Address", "DateOfBirth"]
  },
  "passed": true,
  "files": [
    {
      "path": "artifacts/phase9/example/raw.json",
      "artifact_class": "raw_response",
      "redaction_status": "redacted|not_applicable|failed|quarantined",
      "pii_hits_total": 0,
      "pii_hits_by_type": {},
      "secret_hits_total": 0,
      "action": "allow|redact|quarantine|refuse",
      "redacted_output_ref": null,
      "quarantine_ref": null,
      "evidence_sha256": null
    }
  ],
  "summary": {
    "files_total": 1,
    "files_redacted": 0,
    "files_quarantined": 0,
    "pii_hits_total": 0,
    "secret_hits_total": 0
  }
}
```

Compatibility:

- Directly maps from `src/browser/privacy.rs` `PiiType`/`PiiScanResult` while adding artifact/report fields missing from the runtime struct.
- Can update `artifact-manifest.redaction.status` to `passed|failed` based on this report without changing `artifact-manifest.schema.json`.
- Existing validator needs an extension to check report required keys and allowed scanner PII types.

## Minimal validator extensions for Phase 9

1. Add new Phase 9 schema files to `contract-index.json`.
2. Extend `validate_tallow_contracts.py` with required-key checks similar to current extraction/artifact checks:
   - `validate_vault_reference_schema()`
   - `validate_compliance_audit_report_schema()`
   - `validate_retention_dry_run_report_schema()`
   - `validate_redaction_pii_scan_report_schema()`
3. Avoid adding new target keys initially. Reuse existing:
   - `auth_ref` for vault reference URI/path.
   - `compliance.approval_ref`, `requires_approval` for approval linkage.
   - `artifact_policy` and artifact manifest `redaction`/`retention` for coarse linkage.
4. If stronger nested compliance fields are added to `target.compliance`, update both:
   - `schemas/tallow/target-manifest-v2.schema.json` `$defs.compliance.properties`
   - `scripts/validate_tallow_contracts.py` if those fields become required.
5. Do not add new `policy` fields without updating `policy_manifest_validate.ps1`, because it currently hard-rejects unknown policy properties.

## Issues encountered

- PowerShell is not installed/available in this Linux environment, so `policy_manifest_validate.ps1` and cost compliance PowerShell scripts were source-audited but not executed.
- The repository has broad pre-existing dirty/untracked state. This audit did not modify shared source, schemas, scripts, tests, or operational docs.

## Files modified

- Created/updated only this assigned report:
  - `docs/mega/phase9-compliance-vault-retention-10agent/agent-02-contract-surface.md`
