# Agent 07 - Artifact Manifest and Compliance Producer Audit for BLK-015

Date: 2026-06-12
Workspace: `/mnt/Personal/Nixe`
Scope: report-only audit after request-plan runner changes. No source edits.

## Executive verdict

BLK-015 remains open as a production compliance blocker, but one local/native artifact-producer slice can now be credited as partial progress:

- `scripts/run_tallow_request_plan.py` now produces a concrete `tallow.artifact_manifest.v1` for the local/mock request-plan runner path.
- The produced manifest records file existence, sizes, SHA-256 hashes, redaction status, retention metadata, and replay safety for the local proof run.
- The runner also emits redacted request/response artifacts and fails closed for unsupported compliance-sensitive runtime features such as external network execution, unresolved-secret-looking headers, `auth_ref`, browser fallback, screenshot/HAR capture, and unsupported body/artifact policies.

This does not close BLK-015 overall. Production Phase 9 still needs enforced legal/compliance gates, credential vault resolution, full redaction coverage, PII detection, retention purge hooks, per-run compliance reports, and canonical producer integration beyond the local/mock Python runner.

## Files inspected

- `schemas/tallow/artifact-manifest.schema.json`
- `scripts/run_tallow_request_plan.py`
- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json`
- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json`
- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/request.redacted.json`
- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/response.metadata.json`
- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/response.body.redacted.txt`
- `docs/operations/target-policy.md`
- `docs/operations/tallow-request-plan-builder.md`
- `docs/operations/tallow-request-plan-runner.md`
- `docs/architecture/artifact-bundle.md`
- `scripts/package_artifact_bundle.ps1`
- `scripts/build_tallow_request_plan.py`
- `scripts/normalize_tallow_targets.py` search results for compliance behavior
- `docs/mega/tallow-1000x-blocker-register.md`
- Phase 9 plan section in `docs/plans/2026-05-31-tallow-1000x-scraper-upgrade.md`

## Commands run and observed output

### Contract/json parse validation

Command:

```bash
python3 scripts/validate_tallow_contracts.py --target-manifest artifacts/phase2/request-plans/local-get-post-graphql-runtime.target-manifest.v2.json && python3 -m json.tool schemas/tallow/artifact-manifest.schema.json >/dev/null && python3 -m json.tool artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json >/dev/null
```

Output:

```text
contract validation passed
```

Exit code: `0`. The two `json.tool` checks emitted no output and succeeded.

### Artifact manifest file/hash audit

Command:

```bash
python3 - <<'PY'
import hashlib, json
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
manifest_path = root / 'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json'
manifest = json.loads(manifest_path.read_text())
base = manifest_path.parent
required = {'schema_version','artifact_id','launch_id','run_id','generated_at_utc','files','redaction','retention','replay'}
missing_top = sorted(required - set(manifest))
bad = []
for entry in manifest.get('files', []):
    p = Path(entry['path'])
    full = (root / p) if str(p).startswith('artifacts/') else (base / p)
    exists = full.exists()
    hash_ok = None
    if exists and full.is_file() and 'sha256' in entry:
        hash_ok = hashlib.sha256(full.read_bytes()).hexdigest() == entry['sha256']
    if exists != entry.get('exists') or hash_ok is False:
        bad.append({'path': entry['path'], 'exists': exists, 'declared_exists': entry.get('exists'), 'hash_ok': hash_ok})
classes = {}
redaction = {}
for entry in manifest.get('files', []):
    classes[entry.get('artifact_class')] = classes.get(entry.get('artifact_class'), 0) + 1
    redaction[entry.get('redaction_status')] = redaction.get(entry.get('redaction_status'), 0) + 1
print('schema_version=', manifest.get('schema_version'), sep='')
print('missing_required_top_keys=', missing_top, sep='')
print('files_total=', len(manifest.get('files', [])), sep='')
print('class_counts=', dict(sorted(classes.items())), sep='')
print('redaction_status_counts=', dict(sorted(redaction.items())), sep='')
print('bad_file_entries=', bad, sep='')
print('retention_days=', manifest.get('retention', {}).get('retention_days'), sep='')
print('replay_safe_to_replay=', manifest.get('replay', {}).get('safe_to_replay'), sep='')
print('redaction_status=', manifest.get('redaction', {}).get('status'), sep='')
PY
```

Output:

```text
schema_version=tallow.artifact_manifest.v1
missing_required_top_keys=[]
files_total=12
class_counts={'manifest': 1, 'metrics': 1, 'normalized_rows': 1, 'other': 3, 'raw_response': 6}
redaction_status_counts={'redacted': 11, 'unknown': 1}
bad_file_entries=[]
retention_days=7
replay_safe_to_replay=False
redaction_status=passed
```

### Redaction spot check for GraphQL response capture

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
report = root / 'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json'
body = root / 'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/response.body.redacted.txt'
needle = 'query Products($limit:Int!){ products(limit:$limit){ name } }'
print('raw_graphql_query_in_execution_report=', needle in report.read_text(), sep='')
print('raw_graphql_query_in_response_body_artifact=', needle in body.read_text(), sep='')
print('redaction_marker_in_response_body=', '<redacted:sha256:' in body.read_text(), sep='')
PY
```

Output:

```text
raw_graphql_query_in_execution_report=False
raw_graphql_query_in_response_body_artifact=False
redaction_marker_in_response_body=True
```

## Artifact manifest contract status

`schemas/tallow/artifact-manifest.schema.json` defines `tallow.artifact_manifest.v1` with these required top-level concepts:

- identity: `artifact_id`, `launch_id`, `run_id`, `generated_at_utc`
- `files[]`, with `path`, `artifact_class`, `exists`, and optional `size_bytes`, `sha256`, `redaction_status`
- `redaction.status`
- `retention.retention_days`
- `replay.safe_to_replay`

The request-plan runner now emits this shape for its local/mock proof run. The audited manifest has:

- schema version: `tallow.artifact_manifest.v1`
- 12 file entries
- all declared files present
- all checked SHA-256 hashes matching on disk
- 11 file entries marked `redacted`
- 1 file entry marked `unknown` for `request_plan.v1.json`
- retention: 7 days with `delete_after_utc`
- replay: `safe_to_replay=false`, `requires_approval=true`

This is enough to close a narrow local/native artifact-manifest producer gap for the request-plan runner path only.

## Request-plan runner compliance/artifact behavior now present

Local/native behavior that is now implemented or evidenced:

1. Artifact manifest producer
   - `write_artifact_manifest()` writes `artifact_manifest.json` with the v1 schema identifier.
   - It records the execution report, request-plan snapshot, `requests.jsonl`, per-request redacted request artifacts, response metadata, and redacted response body artifacts when present.

2. Checksum/existence accounting
   - File entries include `size_bytes` and `sha256` for existing files.
   - The audited proof artifact has no missing or hash-mismatched entries.

3. Redacted request artifacts
   - `request.redacted.json` records method, original/executed URL, header names rather than header values, body hash/size metadata rather than raw body, GraphQL metadata with variable hash, and target compliance metadata.

4. Redacted response artifacts
   - `response.metadata.json` records response status, header names, body size/hash, redacted body hash, capture mode, and body artifact path.
   - Redacted body capture removes/hash-redacts sensitive JSON keys such as `query`, tokens, cookies, passwords, and secrets.

5. Fail-closed boundaries
   - Runner refuses non-loopback URLs unless rewritten to loopback with `--mock-base-url`.
   - Runner refuses unresolved-secret-looking headers, `auth_ref`, browser fallback modes other than absent/`never`, screenshots, HAR, unsupported capture policies, unsupported methods, non-JSON POST bodies, GraphQL mutations, and `query_ref`.
   - Unsupported semantics return a report and exit `2` before network I/O.

6. Compliance metadata propagation
   - Request-plan builder requires target compliance objects with `source_authority`, `purpose`, `legal_basis`, `pii_policy`, `retention_days`, and `robots_mode`.
   - Request-plan builder preserves target compliance into request plans.
   - Runner writes a subset of request compliance into `request.redacted.json`.

## Gaps found

### 1. BLK-015 production compliance is still not enforced

The runner checks only that `request.compliance` is an object at shape level. It does not enforce production semantics for:

- legal-basis acceptability at runtime
- approval-required target blocking
- robots.txt fetch/evaluation
- allowlist/denylist policy evaluation
- rate-limit policy enforcement
- purpose restrictions
- source-authority restrictions
- PII policy validation against extracted data
- compliance signoff references
- per-run compliance report generation

`docs/operations/target-policy.md` documents `scripts/policy_manifest_validate.ps1` as a pre-launch policy gate for allowlist, denylist, robots mode, and rate limits, but this gate is not wired into `scripts/run_tallow_request_plan.py` or the local request-plan proof. It remains a separate PowerShell-era/pre-launch validator, not a production compliance runtime gate.

### 2. Retention is recorded but not enforced

The artifact manifest has `retention_days=7` and `delete_after_utc`, but no purge hook is executed or scheduled. The runner hard-codes manifest retention to 7 days rather than deriving a strict aggregate from target-level compliance retention values. This is acceptable for the local proof fixture but not sufficient for production Phase 9.

### 3. Vault/secret path is intentionally unsupported

The target schema has `auth_ref`, and the request-plan builder preserves it. The runner rejects any `auth_ref` as unsupported. That is safer than silently running without auth, but BLK-015 still lacks:

- credential vault resolver
- secret material lifecycle controls
- proof that resolved secrets never enter logs/artifacts
- auth-specific redaction tests

### 4. Redaction coverage is local and narrow

The local runner redacts header values, request bodies, sensitive response JSON keys, and GraphQL-like text snippets in captured response bodies. Remaining gaps:

- no whole-repo/all-run log redaction gate
- no PII detector for normalized rows
- no browser/HAR/screenshot redaction because those artifacts are not produced yet
- no external secret scanner over final bundles
- no compliance report summarizing redaction proof per run

### 5. Artifact bundle packaging is a bundle manifest, not the per-run v1 artifact manifest producer

`scripts/package_artifact_bundle.ps1` produces `tallow.artifact.bundle.v1` as `bundle_manifest.json`; it does not produce or validate `tallow.artifact_manifest.v1`. It copies existing launch files, hashes source/bundled copies, and recognizes existing `artifact_manifest.json` as a manifest-class input.

Important drift:

- `artifact-manifest.schema.json` uses artifact class `raw_response` singular.
- `package_artifact_bundle.ps1` uses bundle-specific classes such as `raw_responses`, `other_run_artifact`, and `other_launch_artifact`.

This is not necessarily invalid for `tallow.artifact.bundle.v1`, but it means the bundle script should not be counted as satisfying the per-run `tallow.artifact_manifest.v1` producer contract.

### 6. Existing architecture docs have stale producer status

`docs/architecture/tallow-phase2-contracts.md` still says artifact manifest producer status is pending for Linux. After the runner changes, the truthful status is more precise: local/mock request-plan runner producer exists; canonical launcher/package producers and production compliance producers remain pending. I did not edit that shared doc because this agent was assigned only this report file.

## What can be closed by local/native artifacts now

These subclaims can be closed or marked partial/complete for the local request-plan runner slice:

1. Local `tallow.artifact_manifest.v1` producer for request-plan runner artifacts.
2. Local manifest existence/hash accounting for execution report, request plan, request rows, redacted request artifacts, response metadata, and redacted response bodies.
3. Local redacted response body capture for supported HTTP/JSON/GraphQL proof paths.
4. Local request compliance metadata propagation from request plan into redacted request artifacts.
5. Local fail-closed behavior for unsupported auth, browser, HAR/screenshot, external-network, and unresolved-secret-looking inputs.

Recommended blocker wording:

- BLK-015 overall: keep `Open`.
- Artifact-manifest producer substatus: `Partial - local/mock request-plan runner emits and verifies tallow.artifact_manifest.v1`.
- Compliance producer substatus: `Partial - metadata propagation and fail-closed unsupported semantics only; no production enforcement`.

## What remains production Phase 9

Keep these as Phase 9 production requirements:

1. Production legal metadata gate
   - Enforce legal metadata for production scraper scripts/manifests.
   - Reject unknown/synthesized/approval-required compliance unless an explicit signoff artifact is present.

2. Runtime target policy enforcement
   - Integrate allowlist, denylist, robots modes, and rate limits into request-plan/live execution.
   - Produce policy decisions in run reports and compliance reports.

3. Credential vault integration
   - Resolve `auth_ref` through a vault/secret provider.
   - Prove secrets do not leak to request artifacts, response artifacts, logs, bundles, or reports.

4. Retention enforcement
   - Derive run retention from target/run policies.
   - Add purge hooks and audit output proving deletion scheduling/execution.

5. PII/data protection gates
   - Detect PII in extracted/normalized rows.
   - Quarantine or redact rows according to `pii_policy`.

6. Per-run compliance report
   - Emit a canonical compliance report per run with policy decisions, legal basis, robots handling, auth/secret handling, redaction proof, retention plan, replay approval state, and operator signoff references.

7. Broader artifact producers
   - Make canonical launchers and bundle tooling produce/consume the same per-run artifact-manifest contract.
   - Add schema/contract validation for emitted artifact manifests, not just schema-shape checks.

8. Browser/HAR/screenshot artifact compliance
   - Implement redaction and retention for browser fallback artifacts before enabling screenshot/HAR capture.

9. CI/gate integration
   - Add non-live local/native tests that fail if artifact manifests, compliance propagation, redaction markers, retention metadata, or fail-closed unsupported semantics regress.

## Final status for parent integration

The request-plan runner changes materially improve BLK-015 by adding a real local/native artifact-manifest producer and redacted artifact proof. They do not complete production compliance. The strongest truthful Phase 2 statement is:

`BLK-015 remains open, with a partial local/mock artifact-manifest producer slice complete for scripts/run_tallow_request_plan.py. Production Phase 9 still owns compliance enforcement, vault integration, retention purge, PII detection, per-run compliance reports, and canonical launcher/bundle producer migration.`
