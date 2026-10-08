# Agent 08 - Request-plan execution reports and artifacts audit

Date: 2026-06-12
Mode: report-only reconnaissance
Scope: output/report/artifact schemas for the next Linux-native request-plan runner slice
Target platform: Linux/CachyOS

## Sources inspected

- `docs/mega/phase2-request-plan-runtime-10agent/README.md`
- `schemas/tallow/artifact-manifest.schema.json`
- `schemas/tallow/full-run.schema.json`
- `docs/architecture/launch-report-schema.md`
- `docs/architecture/full-json-schema.md`
- `docs/architecture/tallow-phase2-contracts.md`
- `docs/operations/tallow-request-plan-builder.md`
- `scripts/build_tallow_request_plan.py`
- Existing request-plan artifacts under `artifacts/phase2/request-plans/`
- Prior artifact/replay audit: `docs/mega/phase2-contract-reports/agent-03-artifact-replay-contract.md`

No source, schema, generated artifact, config, or test files were modified.

## Current contract truth

1. Request-plan builder output is implemented but only as producer-side artifacts:
   - `tallow.request_plan.v1` request plans.
   - `tallow.request_plan_report.v1` builder reports.
   - Optional legacy TL only for safe GET/global-header downgrade.
   - No direct Linux-native runner consumes request plans yet.

2. Formal artifact manifest schema exists:
   - File: `schemas/tallow/artifact-manifest.schema.json`.
   - Version: `tallow.artifact_manifest.v1`.
   - Required top-level fields: `schema_version`, `artifact_id`, `launch_id`, `run_id`, `generated_at_utc`, `files`, `redaction`, `retention`, `replay`.
   - `files[]` requires `path`, `artifact_class`, `exists`; optional `size_bytes`, `sha256`, `redaction_status`.
   - Allowed `artifact_class` values are currently: `manifest`, `raw_response`, `normalized_rows`, `metrics`, `logs`, `screenshot`, `har`, `quarantine`, `other`.

3. Launch report docs exist, but there is no formal JSON Schema file for `launch_report.json`:
   - Canonical documented path: `<launch_dir>/launch_report.json`.
   - Documented version: `schema_version: "1.0.0"`.
   - Required run entries include `artifact_manifest_exists`.
   - This shape is useful as lineage guidance, but it is not currently a validated request-plan runner contract.

4. Full-run schema exists but is legacy scraper-run oriented:
   - File: `schemas/tallow/full-run.schema.json`.
   - Version: `schema_version: "1.0.0"`.
   - Path pattern: `<launch_dir>/<run_id>/<pipeline_slug>_full.json`.
   - It models fetch/probe rows (`wave`, `url`, `status`, `body`, flags, `error_kind`) and does not carry request-plan IDs, target IDs, per-request method/body/auth/browser-fallback/artifact-policy execution evidence, or per-attempt artifact references.

5. Version namespace conflict to resolve before implementation:
   - `docs/architecture/launch-report-schema.md` documents per-run `artifact_manifest.json` as `schema_version: "1.0.0"` with an `artifacts` object.
   - `schemas/tallow/artifact-manifest.schema.json` defines `schema_version: "tallow.artifact_manifest.v1"` with a `files[]` array plus redaction/retention/replay blocks.
   - For the request-plan runner slice, prefer the formal schema file (`tallow.artifact_manifest.v1`) and treat the `launch-report-schema.md` manifest example as legacy documentation to reconcile.

## Existing request-plan artifact check

Existing request-plan artifacts are internally consistent enough to serve as runner inputs:

- `get-only-legacy-safe.request-plan.v1.json`: 2 requests, legacy-compatible, report passed, output hash matches.
- `targets.example.36b7ab6a20ea.request-plan.v1.json`: 5 requests, legacy-incompatible with 12 blocked reasons, report failed only because legacy TL emission was refused, output hash matches.
- `targets.v2.example.request-plan.v1.json`: 2 requests, legacy-incompatible with 8 blocked reasons, report failed only because legacy TL emission was refused, output hash matches.

This is the correct boundary: builder reports describe plan generation/downgrade safety, not request execution.

## Minimal request-plan execution report proposal

Introduce one runner-level report for this slice. Recommended file name:

`artifacts/phase2/request-plan-runs/<execution_id>/execution_report.json`

Recommended schema version:

`tallow.request_plan_execution_report.v1`

Minimal required fields:

```json
{
  "schema_version": "tallow.request_plan_execution_report.v1",
  "execution_id": "rp-run-20260612-195217-demo",
  "launch_id": "rp-run-20260612-195217-demo",
  "generated_at_utc": "2026-06-12T19:52:17Z",
  "started_at_utc": "2026-06-12T19:52:16Z",
  "finished_at_utc": "2026-06-12T19:52:17Z",
  "duration_ms": 1000,
  "status": "success",
  "workspace_root": "/mnt/Personal/Nixe",
  "output_root": "artifacts/phase2/request-plan-runs/rp-run-20260612-195217-demo",
  "runner": {
    "name": "tallow-request-plan-runner",
    "version": "phase2-slice-v1",
    "platform": "linux-cachyos",
    "argv": ["tallow", "request-plan", "run", "..."],
    "binary_path": "target/debug/tallow",
    "binary_sha256": "..."
  },
  "request_plan": {
    "path": "artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json",
    "sha256": "3c13900de71019c4ad5606f6b0eb3eeb038288d25335643f2de4ce4770d73662",
    "schema_version": "tallow.request_plan.v1",
    "manifest_id": "phase2-get-only-legacy-safe-demo",
    "request_count": 2
  },
  "aggregate": {
    "requests_total": 2,
    "requests_started": 2,
    "requests_succeeded": 2,
    "requests_failed": 0,
    "requests_skipped": 0,
    "attempts_total": 2,
    "http_status_counts": {"200": 2},
    "error_kind_counts": {"none": 2}
  },
  "artifact_manifest": {
    "path": "artifact_manifest.json",
    "schema_version": "tallow.artifact_manifest.v1",
    "sha256": "..."
  },
  "requests": []
}
```

Minimal required `requests[]` entry:

```json
{
  "index": 0,
  "request_id": "rp-run-20260612-195217-demo:0000:example_status",
  "target_id": "example_status",
  "method": "GET",
  "url": "https://example.com/status",
  "started_at_utc": "2026-06-12T19:52:16Z",
  "finished_at_utc": "2026-06-12T19:52:17Z",
  "duration_ms": 250,
  "status": "success",
  "attempts": 1,
  "terminal_attempt": 1,
  "http_status": 200,
  "error_kind": "none",
  "retryable": false,
  "replay_safe": true,
  "redaction_status": "passed",
  "retention_days": 7,
  "artifacts": {
    "request_metadata": "requests/0000-example_status/request.redacted.json",
    "response_metadata": "requests/0000-example_status/response.metadata.json",
    "response_body": "requests/0000-example_status/response.body.redacted.txt"
  }
}
```

Notes:

- `execution_id` and `launch_id` can be the same for this slice to satisfy existing artifact-manifest identity fields without inventing a separate launch layer.
- `status` should be one of `success`, `partial`, `failed`, `cancelled`, `timed_out`.
- `request_id` must be stable within the execution and should include execution ID, zero-padded request index, and target ID.
- `url` may remain raw only if the target policy permits it; otherwise add `url_redacted` and `url_sha256` and avoid raw query secrets.
- Keep raw request bodies and raw response bodies out of the execution report. Store only bounded/redacted metadata plus file references.
- `requests[].artifacts` is intentionally a convenience map for consumers; the authoritative inventory should be `artifact_manifest.json`.

## Artifact path layout for the runner slice

Recommended output root:

```text
artifacts/phase2/request-plan-runs/<execution_id>/
  execution_report.json
  artifact_manifest.json
  stdout.log
  stderr.log
  request_plan.v1.json
  requests.jsonl
  requests/
    0000-<target_id>/
      request.redacted.json
      response.metadata.json
      response.body.redacted.txt
      attempt_01.json
    0001-<target_id>/
      request.redacted.json
      response.metadata.json
      response.body.redacted.txt
      attempt_01.json
  quarantine/
    <request_id>.json
```

Path rules:

- Use repository-relative paths with `/` separators in reports/manifests.
- Keep all per-execution files under one output root.
- Copy or hard-link the input request plan to `request_plan.v1.json` only if the runner needs an immutable local snapshot; otherwise reference the original path and hash.
- Do not store absolute paths in portable identity fields. Absolute paths are acceptable only in diagnostic fields if clearly marked non-portable.
- File names should use zero-padded request indexes plus sanitized target IDs.

## Artifact manifest mapping

Each execution should emit one formal artifact manifest:

`artifacts/phase2/request-plan-runs/<execution_id>/artifact_manifest.json`

Use schema `tallow.artifact_manifest.v1` from `schemas/tallow/artifact-manifest.schema.json`.

Recommended required identity mapping:

- `artifact_id`: `<execution_id>` or `<execution_id>:artifacts`.
- `launch_id`: `<execution_id>` for this slice.
- `run_id`: `request_plan_runner` or `run_01` if the runner later supports parallel run shards.
- `generated_at_utc`: UTC date-time.
- `target_manifest_ref`: copied from `request_plan.source_manifest.path` when present.
- `extraction_schema_ref`: include only when the plan has a single global extraction schema; otherwise leave per-request extraction refs in `execution_report.requests[]`.

Recommended `files[]` classes:

| Path | artifact_class | redaction_status |
|---|---|---|
| `artifact_manifest.json` | `manifest` | `not_applicable` |
| `execution_report.json` | `metrics` | `redacted` or `not_applicable` |
| `request_plan.v1.json` or original plan ref | `manifest` | `unknown` unless checked |
| `stdout.log` / `stderr.log` | `logs` | `unknown` or `redacted` |
| `requests.jsonl` | `normalized_rows` | `redacted` |
| `requests/*/request.redacted.json` | `other` | `redacted` |
| `requests/*/response.metadata.json` | `raw_response` | `redacted` |
| `requests/*/response.body.redacted.txt` | `raw_response` | `redacted` |
| `requests/*/screenshot.png` | `screenshot` | `redacted` or `unknown` |
| `requests/*/*.har` | `har` | `redacted` or `unknown` |
| `quarantine/*.json` | `quarantine` | `redacted` |

Required policy blocks:

```json
{
  "redaction": {
    "status": "passed",
    "pii_policy": "from target compliance pii_policy or runner default",
    "notes": "raw bodies not embedded in execution_report.json"
  },
  "retention": {
    "retention_days": 7,
    "delete_after_utc": "2026-06-19T19:52:17Z"
  },
  "replay": {
    "safe_to_replay": false,
    "requires_approval": true,
    "replay_reason": "runner output may include non-GET/body/auth targets; per-request replay_safe flags are authoritative"
  }
}
```

For all-safe GET/HEAD executions, `replay.safe_to_replay` can be true only if every request entry has `replay_safe: true`, no auth requirement, and a policy allowlist was enforced.

## Request/response artifact minimums

`request.redacted.json` should contain:

- `schema_version`: `tallow.request_plan_request_artifact.v1`.
- `execution_id`, `request_id`, `target_id`, `index`.
- `method`, URL or redacted URL/hash.
- `headers_redacted: true` plus allowed non-secret headers.
- Body metadata: kind/content-type/size/hash/ref, not raw body by default.
- GraphQL metadata if present: operation name/type and query hash, not raw secrets.
- `auth_ref_present` boolean and vault ref only if policy allows.
- Compliance snapshot: source authority, legal basis, purpose, PII policy, robots mode, retention days.

`response.metadata.json` should contain:

- `schema_version`: `tallow.request_plan_response_artifact.v1`.
- `execution_id`, `request_id`, `attempt_index`.
- `status_code` with `0` reserved for transport failure.
- `final_url` redacted or hashed if redirects add secrets.
- Redacted response headers or header names/counts.
- Body size, body hash of stored/redacted bytes, content type/encoding.
- `duration_ms`, `error_kind`, `retryable`, `retry_after_ms` when known.
- Pointer to body artifact when retained.

`attempt_XX.json` should be optional in the first slice unless retries are implemented. If retries are implemented, each attempt must record start/finish/duration, status/error, and artifact refs.

## Validation commands run and outputs

### JSON parse checks

Command:

```bash
cd /mnt/Personal/Nixe && python3 - <<'PY'
import json, pathlib
paths = [
 'schemas/tallow/artifact-manifest.schema.json',
 'schemas/tallow/full-run.schema.json',
 'artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json',
 'artifacts/phase2/request-plans/get-only-legacy-safe.request-plan-report.json',
 'artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json',
 'artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan-report.json',
 'artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json',
 'artifacts/phase2/request-plans/targets.v2.example.request-plan-report.json',
]
for p in paths:
    json.loads(pathlib.Path(p).read_text())
    print(f'JSON_OK {p}')
PY
```

Output:

```text
JSON_OK schemas/tallow/artifact-manifest.schema.json
JSON_OK schemas/tallow/full-run.schema.json
JSON_OK artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json
JSON_OK artifacts/phase2/request-plans/get-only-legacy-safe.request-plan-report.json
JSON_OK artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json
JSON_OK artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan-report.json
JSON_OK artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json
JSON_OK artifacts/phase2/request-plans/targets.v2.example.request-plan-report.json
```

Exit code: `0`.

### Request-plan/report consistency check

Command:

```bash
cd /mnt/Personal/Nixe && python3 - <<'PY'
import hashlib, json
from pathlib import Path
plans = sorted(Path('artifacts/phase2/request-plans').glob('*.request-plan.v1.json'))
for plan_path in plans:
    plan_raw = plan_path.read_bytes()
    plan = json.loads(plan_raw)
    report_path = plan_path.with_name(plan_path.name.replace('.request-plan.v1.json', '.request-plan-report.json'))
    report = json.loads(report_path.read_text()) if report_path.exists() else None
    print(f'PLAN {plan_path}')
    print(f'  schema={plan.get("schema_version")} requests={plan.get("request_count")} actual_requests={len(plan.get("requests", []))} sha256={hashlib.sha256(plan_raw).hexdigest()}')
    legacy = plan.get('legacy_http_batch', {})
    print(f'  legacy_compatible={legacy.get("compatible")} blocked_reasons={len(legacy.get("blocked_reasons", []))}')
    src = plan.get('source_manifest', {})
    src_path = Path(src.get('path', ''))
    src_ok = src_path.exists() and hashlib.sha256(src_path.read_bytes()).hexdigest() == src.get('sha256')
    print(f'  source_path={src.get("path")} source_hash_ok={src_ok}')
    if report:
        print(f'  REPORT {report_path}')
        print(f'    schema={report.get("schema_version")} passed={report.get("passed")} request_count={report.get("request_count")} output_hash_matches={report.get("output", {}).get("sha256") == hashlib.sha256(plan_raw).hexdigest()} legacy_emitted={report.get("legacy_tl", {}).get("emitted")}')
    else:
        print('  REPORT missing')
PY
```

Output:

```text
PLAN artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json
  schema=tallow.request_plan.v1 requests=2 actual_requests=2 sha256=3c13900de71019c4ad5606f6b0eb3eeb038288d25335643f2de4ce4770d73662
  legacy_compatible=True blocked_reasons=0
  source_path=artifacts/phase2/request-plans/get-only-legacy-safe.target-manifest.v2.json source_hash_ok=True
  REPORT artifacts/phase2/request-plans/get-only-legacy-safe.request-plan-report.json
    schema=tallow.request_plan_report.v1 passed=True request_count=2 output_hash_matches=True legacy_emitted=True
PLAN artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json
  schema=tallow.request_plan.v1 requests=5 actual_requests=5 sha256=47c6e07cecf3006275fba5ecbedb0fb6e7d77961e292aa2d9c3e8dc680b6171b
  legacy_compatible=False blocked_reasons=12
  source_path=artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json source_hash_ok=True
  REPORT artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan-report.json
    schema=tallow.request_plan_report.v1 passed=False request_count=5 output_hash_matches=True legacy_emitted=False
PLAN artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json
  schema=tallow.request_plan.v1 requests=2 actual_requests=2 sha256=fb5a3bd929b3ba152ed0916ba4c0facd7895f7f4f14f32a94b77065cf1bfa21c
  legacy_compatible=False blocked_reasons=8
  source_path=configs/tallow/targets.v2.example.json source_hash_ok=True
  REPORT artifacts/phase2/request-plans/targets.v2.example.request-plan-report.json
    schema=tallow.request_plan_report.v1 passed=False request_count=2 output_hash_matches=True legacy_emitted=False
```

Exit code: `0`.

### Phase 2 contract validator

Command:

```bash
cd /mnt/Personal/Nixe && python3 scripts/validate_tallow_contracts.py --report-path /tmp/agent08-contract-validation-report.json
python3 - <<'PY'
import json
from pathlib import Path
p = Path('/tmp/agent08-contract-validation-report.json')
data = json.loads(p.read_text())
print(f'CONTRACT_REPORT schema_version={data.get("schema_version")} passed={data.get("passed")} violations_count={data.get("violations_count")} checked_files={len(data.get("checked_files", []))} path={p}')
PY
```

Output:

```text
contract validation passed
CONTRACT_REPORT schema_version=tallow.contract_validation.v1 passed=True violations_count=0 checked_files=8 path=/tmp/agent08-contract-validation-report.json
```

Exit code: `0`.

## Validation/gate commands

Use these as the minimum gate once the request-plan runner writes an execution directory.

### 1. Contract spine remains valid

```bash
cd /mnt/Personal/Nixe
python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json
```

### 2. Execution report is valid JSON and has required minimal fields

```bash
cd /mnt/Personal/Nixe
python3 -m json.tool artifacts/phase2/request-plan-runs/<execution_id>/execution_report.json >/dev/null
python3 - <<'PY'
import json, sys
from pathlib import Path
p = Path('artifacts/phase2/request-plan-runs/<execution_id>/execution_report.json')
d = json.loads(p.read_text())
required = ['schema_version','execution_id','launch_id','generated_at_utc','started_at_utc','finished_at_utc','duration_ms','status','workspace_root','output_root','runner','request_plan','aggregate','artifact_manifest','requests']
missing = [k for k in required if k not in d]
if missing:
    raise SystemExit(f'missing execution_report fields: {missing}')
if d['schema_version'] != 'tallow.request_plan_execution_report.v1':
    raise SystemExit('bad execution report schema_version')
if d['request_plan']['request_count'] != len(d['requests']):
    raise SystemExit('request_count does not match requests[] length')
print('EXECUTION_REPORT_MIN_OK')
PY
```

### 3. Artifact manifest validates against the formal schema

Preferred once `ajv-cli` is available:

```bash
cd /mnt/Personal/Nixe
npx ajv-cli validate --spec=draft2020 \
  -s schemas/tallow/artifact-manifest.schema.json \
  -d artifacts/phase2/request-plan-runs/<execution_id>/artifact_manifest.json
```

Stdlib fallback until Node/AJV is a declared dependency:

```bash
cd /mnt/Personal/Nixe
python3 -m json.tool artifacts/phase2/request-plan-runs/<execution_id>/artifact_manifest.json >/dev/null
python3 - <<'PY'
import json
from pathlib import Path
p = Path('artifacts/phase2/request-plan-runs/<execution_id>/artifact_manifest.json')
d = json.loads(p.read_text())
required = ['schema_version','artifact_id','launch_id','run_id','generated_at_utc','files','redaction','retention','replay']
missing = [k for k in required if k not in d]
if missing:
    raise SystemExit(f'missing artifact_manifest fields: {missing}')
if d['schema_version'] != 'tallow.artifact_manifest.v1':
    raise SystemExit('bad artifact manifest schema_version')
for i, f in enumerate(d['files']):
    for k in ['path','artifact_class','exists']:
        if k not in f:
            raise SystemExit(f'files[{i}] missing {k}')
print('ARTIFACT_MANIFEST_MIN_OK')
PY
```

### 4. Manifest file existence/hash gate

```bash
cd /mnt/Personal/Nixe
python3 - <<'PY'
import hashlib, json
from pathlib import Path
root = Path('artifacts/phase2/request-plan-runs/<execution_id>')
manifest = json.loads((root / 'artifact_manifest.json').read_text())
errors = []
for f in manifest['files']:
    path = root / f['path']
    if f['exists'] and not path.exists():
        errors.append(f"missing file: {f['path']}")
        continue
    if f['exists'] and 'size_bytes' in f and path.stat().st_size != f['size_bytes']:
        errors.append(f"size mismatch: {f['path']}")
    if f['exists'] and f.get('sha256'):
        actual = hashlib.sha256(path.read_bytes()).hexdigest()
        if actual != f['sha256']:
            errors.append(f"sha256 mismatch: {f['path']}")
if errors:
    raise SystemExit('\n'.join(errors))
print('ARTIFACT_HASH_GATE_OK')
PY
```

### 5. No raw secret/body leakage in summary files

```bash
cd /mnt/Personal/Nixe
python3 - <<'PY'
import json, re
from pathlib import Path
root = Path('artifacts/phase2/request-plan-runs/<execution_id>')
texts = [root / 'execution_report.json', root / 'artifact_manifest.json']
secretish = re.compile(r'(authorization|set-cookie|cookie|api[_-]?key|bearer\s+[A-Za-z0-9._-]+)', re.I)
for p in texts:
    text = p.read_text(errors='replace')
    if secretish.search(text):
        raise SystemExit(f'possible secret in {p}')
print('SUMMARY_REDACTION_GATE_OK')
PY
```

## Recommended serial edits

1. Add `schemas/tallow/request-plan-execution-report.schema.json` for `tallow.request_plan_execution_report.v1` with the minimal fields above.
2. Add a Linux-native runner output writer that creates `artifacts/phase2/request-plan-runs/<execution_id>/execution_report.json` and `artifact_manifest.json` in one directory.
3. Reuse `schemas/tallow/artifact-manifest.schema.json` as the authoritative per-execution artifact inventory, not the older docs-only `artifact_manifest.json` example in `launch-report-schema.md`.
4. Add a stdlib validation helper, e.g. `scripts/validate_request_plan_run.py`, that performs JSON parse, minimal execution-report checks, artifact-manifest checks, file existence/hash validation, and summary redaction scan.
5. Add one fixture execution directory for the safe GET/global-header plan and one fixture for a lossy/unsupported request-plan execution that produces `status: failed` or `partial` without network side effects.
6. Only after the report/artifact gate passes, wire real HTTP execution semantics for method/body/GraphQL/auth/browser fallback.

## Blockers / risks

- There is no formal JSON Schema yet for request-plan execution reports.
- There is no direct Linux-native request-plan runner yet, so this report specifies the output contract but cannot verify real runtime emission.
- `launch_report.json` and documented per-run `artifact_manifest.json` use a different version/shape from the formal `schemas/tallow/artifact-manifest.schema.json`; implementation must pick one canonical path. For this slice, use the formal schema.
- Current `artifact_class` enum lacks `report`, `request_metadata`, and `response_metadata`; the proposed mapping uses `metrics`, `raw_response`, `normalized_rows`, and `other` to avoid schema changes, but a future schema may want more precise classes.
- Redaction is only a manifest status today; there is no redaction-policy schema or scanner gate beyond ad hoc validation.
- Replay safety is coarse at artifact-manifest level; per-request replay flags must be added to the execution report before any replay tooling trusts runner outputs.
- Existing worktree is broadly dirty before this task; do not infer unrelated modifications from this report.

## Confidence

Medium-high for the report/artifact schema recommendation. It is grounded in the existing formal artifact-manifest schema, launch/full-run architecture docs, the implemented request-plan builder/report shape, and local JSON/hash consistency checks. Confidence is not high for runtime behavior because no Linux-native request-plan runner exists yet and no real execution artifacts can be validated for this slice.
