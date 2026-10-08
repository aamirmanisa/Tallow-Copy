# Agent 03 Phase 2 Recon: Artifact Bundle, Launch Report, Output, and Replay Contract Truth

Date: 2026-06-12
Mode: report-only reconnaissance
Scope: artifact bundle, launch report, full JSON/output exports, failure replay, and producer/consumer contracts
Target platform: Linux/CachyOS; Windows/PowerShell-only implementation is legacy/deferred unless it defines a current contract to migrate.

## Sources inspected

Minimum required sources inspected:

- `AGENTS.md`
- `.hermes/project-memory.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `docs/architecture/artifact-bundle.md`
- `docs/architecture/launch-report-schema.md`
- `docs/architecture/full-json-schema.md`
- `schemas/tallow/full-run.schema.json`
- `scripts/package_artifact_bundle.ps1`
- `scripts/launch_tallow_parallel.ps1`
- `scripts/replay_failed_requests.ps1`
- `scripts/export_run_ndjson.ps1`
- `scripts/export_run_parquet.ps1`
- `docs/operations/failure-replay.md`
- `docs/operations/run-metrics.md`
- `docs/qa/launcher-integration-tests.md`

Additional adjacent evidence inspected:

- `scripts/validate_output_convention.ps1`
- `scripts/launcher_integration_test.ps1`
- `scripts/extract_run_metrics.ps1` relevant output section
- `scripts/tallow_max_scraper_graphql_json_parallel.tl`
- `scripts/tallow_max_scraper_graphql_json_parallel_v2.tl`
- `schemas/tallow/` file inventory

## Executive findings

1. The artifact/replay stack has multiple contract versions in use, but only `schemas/tallow/full-run.schema.json` exists as a formal JSON Schema under `schemas/tallow/`.
2. The documented canonical launch report contract `schema_version: "1.0.0"` is not what `scripts/launch_tallow_parallel.ps1` currently emits. The script emits a legacy/report-helper shape with `launched_at_utc`, `workers`, `launch_root`, and no `schema_version`, `launch_id`, `started_at`, `finished_at`, `duration_ms`, or `aggregate`.
3. The documented `artifact_manifest.json` contract is docs-only in the inspected launcher path. The packaging script classifies `artifact_manifest.json` if present, but the inspected launcher/Tallow producer does not generate it.
4. The full-run JSON schema requires `schema_version: "1.0.0"`, but the inspected Tallow scraper producers write `captured_at`, `target_urls`, `headers`, concurrency fields, and `rows` without `schema_version`. That means canonical full-run validation will currently fail for newly produced artifacts from these scripts unless another wrapper mutates them.
5. Artifact bundle packaging is substantially implemented by `scripts/package_artifact_bundle.ps1` as `schema_version: "tallow.artifact.bundle.v1"`, including file inventory, classes, SHA-256 verification, and optional zip hash. It has no formal JSON Schema file.
6. Failure replay is implemented by `scripts/replay_failed_requests.ps1` as `schema_version: "tallow.failure_replay.v1"`, but it is operational rather than contract-safe: it stores URLs, response headers, response snippets, and errors without a redaction schema; defaults allow up to 1,000,000 candidates; and POST/body replay is supported if body metadata exists, without an explicit replay-safety gate beyond rows being `retryable`.
7. All primary artifact/replay tools inspected are PowerShell scripts. On this Linux/CachyOS environment neither `pwsh` nor Windows PowerShell is installed, so the implementation cannot run on the active target without installing PowerShell or migrating the tools to native Rust/Python/shell-compatible commands.

## Current artifact/report contracts and versions

### Artifact bundle

- Documented in: `docs/architecture/artifact-bundle.md`
- Implemented by: `scripts/package_artifact_bundle.ps1`
- Emitted manifest: `bundle_manifest.json`
- Version: `tallow.artifact.bundle.v1`
- Core implemented fields:
  - `schema_version`
  - `generated_at_utc`
  - `bundle.bundle_name`
  - `bundle.bundle_dir`
  - `bundle.manifest_path`
  - `source.launch_id`
  - `source.launch_dir`
  - `source.has_launch_report`
  - `source.launch_report_path`
  - `summary.files_total`
  - `summary.runs_detected`
  - `summary.classes.counts`
  - `summary.classes.bytes`
  - `summary.bytes_source_total`
  - `summary.bytes_bundled_total`
  - `compression.enabled`, `zip_path`, `size_bytes`, `sha256`
  - `files[]` with `relative_path`, `run_id`, `artifact_class`, source path/size/time/hash, bundled path/size/hash
- File classes implemented:
  - `manifest`
  - `raw_responses`
  - `normalized_rows`
  - `metrics`
  - `logs`
  - `other_run_artifact`
  - `other_launch_artifact`
- Gaps:
  - No JSON Schema file for `bundle_manifest.json`.
  - No explicit redaction status or retention metadata.
  - Stores absolute paths from source and bundle.
  - Copies all files; no policy/redaction gate before bundling.

### Launch report

- Documented in: `docs/architecture/launch-report-schema.md`
- Documented canonical version: `schema_version: "1.0.0"`
- Documented canonical file: `<launch_dir>/launch_report.json`
- Documented run artifact manifest: `<launch_dir>/<run_id>/artifact_manifest.json`, also `schema_version: "1.0.0"`
- Implemented launcher: `scripts/launch_tallow_parallel.ps1`
- Implemented launcher reality:
  - Emits `launch_report.json` but not the documented canonical shape.
  - Top-level fields include `launched_at_utc`, `config_path`, `config_sha256`, `binary_path`, `binary_sha256`, `binary_version`, `script_path`, `script_sha256`, `git_commit`, `config_hash`, `launcher_working_directory`, `workers`, `connections`, `preset`, `timeout_minutes`, `dry_run`, `timed_out`, `launch_root`, and `runs`.
  - Per-run fields include `run` as string such as `run_01`, `pid`, `has_exited`, `exit_code`, `run_dir`, `summary_exists`, `csv_exists`, and `full_exists`.
- Mismatch against documented canonical shape:
  - Missing `schema_version`.
  - Missing `launch_id`.
  - Missing `command`.
  - Missing `workspace_root`.
  - Missing canonical `started_at`, `finished_at`, `duration_ms`.
  - Missing `parallel_requested`, `runs_total`, and `aggregate`.
  - Per-run entries omit canonical `run_id`, `started_at`, `finished_at`, `duration_ms`, `status`, `stdout_exists`, `stderr_exists`, and `artifact_manifest_exists`.
- Validator reality:
  - `scripts/validate_output_convention.ps1` validates the legacy/helper shape, not the canonical `docs/architecture/launch-report-schema.md` shape.
  - `docs/qa/launcher-integration-tests.md` describes integration tests for the PowerShell launcher, but the default command is Windows PowerShell-oriented.

### Per-run `artifact_manifest.json`

- Documented in: `docs/architecture/launch-report-schema.md`
- Documented version: `schema_version: "1.0.0"`
- Implemented by inspected launcher: no evidence found.
- Implemented by bundle script: only classified as `manifest` if already present.
- Required fields documented:
  - `schema_version`, `launch_id`, `run`, `run_id`, `pipeline_slug`, `started_at`, `finished_at`, `duration_ms`, `status`, `counters`, `artifacts`
  - Each artifact object must contain `path`, `exists`, `size_bytes`, `sha256`
- Contract status: docs-only for current inspected producer path.

### Full JSON run artifact

- Documented in: `docs/architecture/full-json-schema.md`
- Formal schema file: `schemas/tallow/full-run.schema.json`
- Version: `schema_version: "1.0.0"`
- Artifact path pattern: `<launch_dir>/<run_id>/<pipeline_slug>_full.json`
- Required top-level keys per docs/schema:
  - `schema_version`
  - `captured_at`
  - `target_urls`
  - `headers`
  - `l1_concurrency`
  - `l2_concurrency`
  - `l3_concurrency`
  - `rows`
- Required `rows[]` keys:
  - `wave`
  - `url`
  - `status`
  - `body`
  - `body_len`
  - `is_json`
  - `is_graphql`
  - `auth_blocked`
  - `rate_limited`
  - `retryable`
  - `error_kind`
- Implemented producer reality from `scripts/tallow_max_scraper_graphql_json_parallel*.tl`:
  - Writes `captured_at`, `target_urls`, `headers`, `l1_concurrency`, `l2_concurrency`, `l3_concurrency`, and `rows`.
  - Does not write `schema_version`.
  - Rows contain response body and flags, but no stable request ID, per-request headers, method, request body hash, response header metadata, response hash, timing, final URL, content type, or redaction status.
- Contract status: schema exists, but current inspected producer is not compliant because `schema_version` is missing.

### NDJSON export

- Implemented by: `scripts/export_run_ndjson.ps1`
- Row version: `tallow.ndjson.row.v1`
- Output patterns:
  - Per-run `<base>.ndjson`
  - Combined `combined_runs.ndjson`
- Implemented row fields include:
  - `schema_version`, `exported_at_utc`, `launch_id`, `run_id`, `run_index`, `full_json_path`, `full_json_sha256`, `captured_at`, `target_count`, `source_row_index`, `wave`, `url`, `status`, `body`, `body_len`, `is_json`, `is_graphql`, `auth_blocked`, `rate_limited`, `retryable`, `error_kind`, and concurrency fields.
- Gaps:
  - No JSON Schema file.
  - Exports raw `body` into NDJSON.
  - Preserves absolute `full_json_path`.
  - Does not carry redaction metadata or retention classification.

### Parquet export

- Implemented by: `scripts/export_run_parquet.ps1`
- Report version: `tallow.parquet-export.v1`
- Behavior:
  - Chooses `combined_runs.ndjson` under a directory when available; otherwise first CSV.
  - Uses `python` with `pandas` and `pyarrow` to write Parquet.
  - Emits a `.parquet_export_report.json` with status, source, output, and raw Python output.
- Gaps:
  - No formal schema file.
  - Dependency handling is best-effort; `-RequireParquet` controls nonzero failure.
  - Script uses `Get-Command python`; Linux environments may have only `python3` depending on shell/toolchain.

### Failure replay

- Documented in: `docs/operations/failure-replay.md`
- Implemented by: `scripts/replay_failed_requests.ps1`
- Report version: `tallow.failure_replay.v1`
- Inputs supported:
  - Launch directory
  - Run directory
  - `launch_report.json`
  - `*_full.json`
  - `*.csv`
- Implemented selection:
  - Only rows where `retryable` is true-like.
  - Dedupes by `run_id|wave|url|status|error_kind`.
  - Full JSON metadata overrides CSV if both match.
- Request metadata used when available:
  - URL
  - method from `request_method`, `method`, or `http_method`; defaults to `GET`
  - body from `request_body`, `request_payload`, `payload`, or `graphql_payload`
  - content type from row or top-level headers
  - top-level `headers` from full JSON
- Report fields:
  - `schema_version`, `generated_at_utc`, `input_path`, `dry_run`, `timeout_sec`, `maximum_redirection`, `max_replay`, `body_snippet_chars`, `counts`, `runs`, `replay_items`
- Gaps:
  - No JSON Schema file.
  - No explicit target/domain allowlist or policy gate.
  - No idempotency/replay-safety declaration for non-GET methods.
  - Default `MaxReplay` is very high (`1000000`).
  - Stores response headers and response body snippets without redaction metadata.
  - Uses top-level run headers; current producers do not emit per-request headers/method/body, so replay is usually lossy.

### Run metrics

- Documented in: `docs/operations/run-metrics.md`
- Implemented by: `scripts/extract_run_metrics.ps1`
- Version: `run-metrics.v1`
- Outputs:
  - `run_metrics.json`
  - `run_metrics.md`
- Metrics include counts, rates, throughput proxies, p95 latency when samples exist, and per-run metrics.
- Gaps:
  - No formal JSON Schema file.
  - Consumes current/legacy launch artifacts rather than a canonical Phase 2 report contract.

## Contracts: docs-only vs implemented by scripts

### Implemented by scripts now

- `tallow.artifact.bundle.v1`: implemented by `scripts/package_artifact_bundle.ps1`.
- Legacy/helper `launch_report.json`: implemented by `scripts/launch_tallow_parallel.ps1`; not versioned with `schema_version`.
- `tallow.failure_replay.v1`: implemented by `scripts/replay_failed_requests.ps1`.
- `tallow.ndjson.row.v1`: implemented by `scripts/export_run_ndjson.ps1`.
- `tallow.parquet-export.v1`: implemented by `scripts/export_run_parquet.ps1` report file.
- `run-metrics.v1`: implemented by `scripts/extract_run_metrics.ps1`.
- `tallow.output-convention-report.v1`: implemented by `scripts/validate_output_convention.ps1`; validates legacy output convention.

### Docs-only or partially implemented

- Canonical `launch_report.json` `schema_version: "1.0.0"`: documented but not emitted by inspected launcher.
- Canonical `artifact_manifest.json` `schema_version: "1.0.0"`: documented but not emitted by inspected launcher or Tallow script.
- Canonical full-run `schema_version: "1.0.0"`: formal schema exists, but inspected producers omit `schema_version`.
- Bundle manifest JSON Schema: absent.
- Launch report JSON Schema: absent.
- Artifact manifest JSON Schema: absent.
- Failure replay JSON Schema: absent.
- NDJSON row JSON Schema: absent.
- Run metrics JSON Schema: absent.
- Redaction/retention/replay-safety contract: absent as a validator-enforced contract.

## Linux/CachyOS migration issues for PowerShell-only artifact tooling

1. `pwsh`/`powershell` is not installed in the active Linux/CachyOS environment, so none of the inspected `.ps1` implementations can be executed here as-is.
2. Docs and examples use Windows-oriented invocations such as `powershell -NoProfile -ExecutionPolicy Bypass -File ...` and Windows paths such as `E:\Nixe`.
3. Launcher default binary path is `.tallow-bin\tallow.exe`, which is Windows-specific and conflicts with the active Linux/CachyOS binary expectations established by Phase 1 (`target/debug/tallow` or native PATH resolution).
4. Default output roots and path examples use backslashes. PowerShell Core can often handle these on Linux, but examples and manifests will still record Windows-style paths unless migrated/normalized.
5. `launch_tallow_parallel.ps1` uses `Start-Process`, `RedirectStandardOutput`, `RedirectStandardError`, and retry logic around `-NoNewWindow`. These may be portable in PowerShell Core but remain unverified because `pwsh` is missing.
6. `package_artifact_bundle.ps1` uses `Compress-Archive`; portability depends on PowerShell Core availability.
7. `export_run_parquet.ps1` discovers `python`, not `python3`; this environment does have a `python` shim from the Hermes venv, but that is not a safe project dependency assumption.
8. The active project direction says Windows support is deferred/non-target unless explicitly requested, so Phase 2 should not merely patch Windows PowerShell examples. It should establish Linux-native artifact tooling or Rust subcommands, while preserving legacy PowerShell contracts as migration inputs.

## Required Phase 2 canonical artifact/replay contract

Phase 2 should define a single canonical contract family that producers, packagers, exporters, replay tools, validators, and docs all consume. Recommended version namespace: `tallow.artifacts.v2` or separate explicit versions per artifact with a shared compatibility matrix.

### 1. Bundle manifest contract

Required fields:

- `schema_version`
- `generated_at_utc`
- `contract_version_set` listing versions for launch report, run manifest, full response, replay report, row export, metrics, and redaction policy
- `bundle_id` and `bundle_name`
- `source.launch_id`, `source.launch_dir`, `source.created_at_utc`
- `producer` block:
  - tool name/version
  - Tallow binary path/version/hash
  - git commit/dirty status if available
  - platform/OS/arch
  - command line or structured argv
- `redaction` block:
  - `redaction_policy_version`
  - `redaction_status`: `none`, `partial`, `complete`, `not_applicable`
  - counts by redacted field type
- `retention` block:
  - classification, created_at, expires_at, retention_days, purge_policy, legal_hold flag
- `files[]` inventory:
  - normalized relative path using `/`
  - artifact class
  - media type/logical type
  - size bytes
  - sha256 of stored bytes
  - optional unredacted source sha256 only if safe to retain
  - redaction status
  - retention class
  - producer/consumer role
- `integrity` block:
  - manifest canonicalization algorithm
  - optional manifest sha256 sidecar or detached signature path

### 2. Launch report contract

Required fields:

- `schema_version`
- `launch_id`
- `workspace_root`
- `launcher_working_directory`
- `started_at_utc`, `finished_at_utc`, `duration_ms`
- `command` and structured `argv`
- `script.path`, `script.sha256`
- `binary.path`, `binary.sha256`, `binary.version`
- `config.path`, `config.sha256`, `config_effective_sha256`
- `parallel_requested`, `runs_total`
- `runs[]` with `run_id`, numeric index, pid, run_dir, started/finished/duration, exit code, status, artifact manifest path/hash, stdout/stderr existence and hashes
- `aggregate` counters aligned with run metrics and error taxonomy
- `policy` summary: target policy gate result, robots/legal/compliance result, replay safety defaults

### 3. Per-run artifact manifest contract

Required fields:

- `schema_version`
- `launch_id`
- `run_id`
- `pipeline_slug`
- `started_at_utc`, `finished_at_utc`, `duration_ms`
- `status`: `success`, `partial`, `failed`, `cancelled`, `timed_out`
- `counters` using canonical names
- `artifacts` object or array with path/existence/size/hash/class/redaction/retention for:
  - stdout/stderr logs
  - full response JSON
  - normalized CSV/NDJSON/Parquet
  - summary/metrics
  - replay reports
  - validation reports
  - quarantined rows
- `producer` details for run-local generator.

### 4. Request metadata contract

Each request/attempt row must include:

- Stable `request_id` generated from canonical launch/run/target/attempt metadata.
- `target_id` and optional manifest source pointer.
- `attempt_index` and `wave`.
- URL metadata:
  - original URL
  - normalized URL
  - domain/host
  - query redaction metadata
- Method and body:
  - HTTP method
  - request body artifact reference or body sha256/size, not raw body by default
  - body content type
  - GraphQL operation name/type if applicable
- Header metadata:
  - redacted headers safe for replay
  - sensitive header names recorded with salted hash or `redacted: true`, not raw values
  - cookie/auth presence flags, not values
- Policy/replay metadata:
  - `replay_safe` boolean
  - `replay_method_allowed` boolean
  - `replay_requires_auth` boolean
  - `robots_policy_result`
  - `rate_limit_policy_id`
  - `credential_ref` only as a vault reference, never raw secret

### 5. Response metadata contract

Each response/attempt row must include:

- `status_code`, with `0` reserved for transport/no-response.
- `final_url` after redirects, with normalized/redacted form.
- `response_headers` redacted or represented by hashes/counts.
- `content_type`, `content_encoding`, `body_size_bytes`.
- `body_sha256` of stored body bytes after redaction; optional source hash only if policy allows.
- `body_artifact_path` when body is stored separately.
- `body_preview` only after redaction and size cap.
- Timing metadata where available: DNS/connect/TLS/TTFB/total or at minimum `duration_ms`.
- Retry/error metadata:
  - canonical `error_kind`
  - `error_code`
  - `retryable`
  - `retry_after_ms`/header when available
  - `attempt_terminal` boolean
- Extraction metadata if response feeds extraction:
  - parser/schema id
  - extraction status
  - row count
  - quality/confidence/null reason summary

### 6. Hashes and integrity

Required hash rules:

- SHA-256 for every stored artifact file.
- SHA-256 for full response body bytes or body artifact bytes.
- SHA-256 for request body bytes if retained or replayable.
- Hash canonical JSON with a defined stable serializer when computing logical artifact hashes.
- Do not hash absolute paths as part of portable identity.
- Bundle validation must fail if file bytes do not match manifest hashes.
- Redacted artifacts need their own hashes; if source/unredacted hashes are retained, mark them as sensitive metadata and include retention/legal policy.

### 7. Redaction contract

Required behavior:

- Define `schemas/tallow/redaction-policy.schema.json` or equivalent.
- Mandatory redaction classes:
  - Authorization headers
  - Cookies and set-cookie
  - API keys/tokens in headers/query/body
  - passwords/secrets/session identifiers
  - PII fields when detected by configured policy
- Every artifact that may contain raw request/response data must carry `redaction_status` and `redaction_policy_version`.
- Validators should fail bundles where sensitive fields are present without an explicit allow/hold policy.
- Replay reports should store snippets only after redaction.
- Bundle manifests should record redaction counts and policy version, not raw secrets.

### 8. Replay safety contract

Required behavior:

- Replay tool default must be dry-run/no-network.
- Network replay requires explicit `--allow-network` or equivalent.
- Default method allowlist should be `GET`/`HEAD`; `POST`, `PUT`, `PATCH`, and `DELETE` require per-request `replay_safe: true`, explicit operator flag, and preferably idempotency metadata.
- Require host/domain allowlist derived from target manifest or operator input.
- Enforce max candidates, max per-host concurrency, timeout, redirect cap, and backoff.
- Respect policy/legal/robots decisions and credential scopes.
- Never replay rows marked auth-blocked unless an explicit credential vault reference and policy approval exist.
- Replay output must include why each candidate was skipped/replayed.
- Store replayed request body by hash/ref, not raw body, unless policy allows.

### 9. Retention contract

Required behavior:

- Every artifact class gets a retention category:
  - raw response
  - redacted response
  - normalized row
  - log
  - metrics
  - replay report
  - validation report
- Include `created_at_utc`, `retention_days`, `expires_at_utc`, `legal_hold`, and purge eligibility.
- Bundle validator should flag expired raw artifacts unless `legal_hold` or explicit override exists.
- Deletion/purge operations should emit a signed/hashed deletion manifest.

### 10. Validator schema and compatibility

Required validator assets:

- JSON Schemas for every JSON artifact.
- NDJSON row schema with line-by-line validator.
- Compatibility adapters for legacy launch reports and full JSON missing `schema_version`, but adapters must mark output as migrated.
- One Linux-native validation command that checks a launch directory and bundle recursively.
- Golden fixtures for:
  - canonical success
  - partial failure/retryable rows
  - redaction failure
  - unsafe replay candidate
  - legacy launch report migration
  - missing file/hash mismatch

## Proposed files to create/modify in Phase 2 implementation

Create:

- `schemas/tallow/launch-report.schema.json`
- `schemas/tallow/artifact-manifest.schema.json`
- `schemas/tallow/artifact-bundle.schema.json`
- `schemas/tallow/failure-replay.schema.json`
- `schemas/tallow/ndjson-row.schema.json`
- `schemas/tallow/run-metrics.schema.json`
- `schemas/tallow/redaction-policy.schema.json`
- `schemas/tallow/artifact-retention.schema.json`
- `docs/architecture/artifact-replay-contract.md` or update existing architecture docs into one canonical cross-reference.
- `docs/operations/artifact-validation.md`
- Linux-native tooling, preferably one of:
  - `scripts/tallow_artifact_contract.py`
  - `scripts/package_artifact_bundle.py`
  - `scripts/replay_failed_requests.py`
  - `scripts/export_run_ndjson.py`
  - `scripts/validate_artifact_contract.py`
  - or Rust subcommands under the `tallow` CLI such as `tallow artifacts validate`, `tallow artifacts bundle`, and `tallow replay failures`.
- `tests/fixtures/artifacts/` with canonical and legacy fixture launch directories.
- `tests/artifact_contract_validation.rs` or Python tests for schemas and migration.

Modify:

- `docs/architecture/artifact-bundle.md`: align to canonical schema and Linux paths.
- `docs/architecture/launch-report-schema.md`: reconcile documented canonical shape with actual implementation and migration path.
- `docs/architecture/full-json-schema.md`: either update producer requirements or explicitly document legacy migration.
- `schemas/tallow/full-run.schema.json`: keep v1 but add a migration note/schema wrapper, or introduce v2 with request/response metadata.
- `scripts/tallow_max_scraper_graphql_json_parallel*.tl`: add `schema_version` immediately if these remain current producers; longer term emit canonical request/response metadata.
- `scripts/launch_tallow_parallel.ps1`: either emit canonical launch report or mark as legacy and point to Linux-native replacement.
- `scripts/package_artifact_bundle.ps1`, `scripts/replay_failed_requests.ps1`, `scripts/export_run_ndjson.ps1`, `scripts/export_run_parquet.ps1`: preserve legacy behavior but add deprecation/migration docs if not porting directly.
- `docs/operations/failure-replay.md`: add replay safety gates, redaction, and Linux-native command.
- `docs/operations/run-metrics.md`: align metrics schema/version with canonical launch/run manifests.
- `docs/qa/launcher-integration-tests.md`: replace Windows-only PowerShell invocation with Linux-native tests or mark legacy.

## Validation commands run and exact outputs

### 1. Required file presence and local tool availability

Command:

```bash
cd /mnt/Personal/Nixe && pwd && for f in AGENTS.md .hermes/project-memory.md docs/mega/tallow-1000x-blocker-register.md docs/architecture/artifact-bundle.md docs/architecture/launch-report-schema.md docs/architecture/full-json-schema.md schemas/tallow/full-run.schema.json scripts/package_artifact_bundle.ps1 scripts/launch_tallow_parallel.ps1 scripts/replay_failed_requests.ps1 scripts/export_run_ndjson.ps1 scripts/export_run_parquet.ps1 docs/operations/failure-replay.md docs/operations/run-metrics.md docs/qa/launcher-integration-tests.md; do if [ -e "$f" ]; then printf 'FOUND %s\n' "$f"; else printf 'MISSING %s\n' "$f"; fi; done
printf 'pwsh='; command -v pwsh || true
printf 'powershell='; command -v powershell || true
python3 --version
```

Output:

```text
/mnt/Personal/Nixe
FOUND AGENTS.md
FOUND .hermes/project-memory.md
FOUND docs/mega/tallow-1000x-blocker-register.md
FOUND docs/architecture/artifact-bundle.md
FOUND docs/architecture/launch-report-schema.md
FOUND docs/architecture/full-json-schema.md
FOUND schemas/tallow/full-run.schema.json
FOUND scripts/package_artifact_bundle.ps1
FOUND scripts/launch_tallow_parallel.ps1
FOUND scripts/replay_failed_requests.ps1
FOUND scripts/export_run_ndjson.ps1
FOUND scripts/export_run_parquet.ps1
FOUND docs/operations/failure-replay.md
FOUND docs/operations/run-metrics.md
FOUND docs/qa/launcher-integration-tests.md
pwsh=powershell=Python 3.11.14
```

### 2. PowerShell availability check

Command:

```bash
cd /mnt/Personal/Nixe && if command -v pwsh >/dev/null 2>&1; then pwsh -NoLogo -NoProfile -NonInteractive -Command '$PSVersionTable.PSVersion.ToString()'; else echo 'PWsh_MISSING'; fi
```

Output:

```text
PWsh_MISSING
```

### 3. Existing full-run schema JSON parse check

Command:

```bash
cd /mnt/Personal/Nixe && python3 -m json.tool schemas/tallow/full-run.schema.json >/dev/null && echo 'JSON_OK schemas/tallow/full-run.schema.json'
```

Output:

```text
JSON_OK schemas/tallow/full-run.schema.json
```

### 4. Python/node command discovery relevant to exporters/validators

Command:

```bash
cd /mnt/Personal/Nixe && printf 'python='; command -v python || true
printf 'python3='; command -v python3 || true
printf 'node='; command -v node || true
printf 'npm='; command -v npm || true
```

Output:

```text
python=/home/aamir/.hermes/hermes-agent/venv/bin/python
python3=/home/aamir/.hermes/hermes-agent/venv/bin/python3
node=/usr/bin/node
npm=/usr/bin/npm
```

### 5. Missing schema files check

Command:

```bash
cd /mnt/Personal/Nixe && python3 - <<'PY'
from pathlib import Path
for p in [
 'schemas/tallow/artifact-bundle.schema.json',
 'schemas/tallow/launch-report.schema.json',
 'schemas/tallow/artifact-manifest.schema.json',
 'schemas/tallow/failure-replay.schema.json',
 'schemas/tallow/ndjson-row.schema.json',
 'schemas/tallow/run-metrics.schema.json',
]:
    print(('EXISTS ' if Path(p).exists() else 'MISSING ') + p)
PY
```

Output:

```text
MISSING schemas/tallow/artifact-bundle.schema.json
MISSING schemas/tallow/launch-report.schema.json
MISSING schemas/tallow/artifact-manifest.schema.json
MISSING schemas/tallow/failure-replay.schema.json
MISSING schemas/tallow/ndjson-row.schema.json
MISSING schemas/tallow/run-metrics.schema.json
```

## Blockers, risks, and confidence

### Blockers

- `BLK-019` docs truth remains relevant: artifact docs and scripts disagree on launch/full-run contract truth.
- Active Linux/CachyOS cannot run the PowerShell artifact/replay stack because `pwsh` is missing.
- No formal JSON Schemas exist for bundle, launch report, artifact manifest, replay report, NDJSON row, or run metrics.
- Current inspected producer full JSON omits the required `schema_version`, so it is incompatible with `schemas/tallow/full-run.schema.json` as written.
- Canonical `artifact_manifest.json` is not produced by the inspected launcher path.

### Risks

- Consumers may be depending on the legacy launch report shape validated by `validate_output_convention.ps1`, while docs instruct them to expect canonical v1.0.0.
- Replay can leak sensitive data through headers, URLs, response snippets, or raw body exports unless redaction becomes a first-class contract.
- Replay of non-idempotent methods is possible if body metadata appears in future artifacts; Phase 2 needs an explicit safety gate before richer request metadata is added.
- Bundle manifests currently contain absolute paths, reducing portability and potentially leaking local environment details.
- NDJSON exports duplicate raw response bodies, multiplying retention/redaction burden.

### Confidence

- High confidence in the mismatch findings for launch report, artifact manifest, bundle manifest, replay report, and full JSON schema because they are backed by direct inspection of docs/scripts/schema files.
- Medium confidence in broader producer coverage because only the required/adjacent scraper producers were inspected, not every `.tl` or Rust runtime artifact writer in the workspace.
- High confidence that Linux/CachyOS execution of the current PowerShell tools is blocked in this environment because `pwsh`/`powershell` command discovery returned no executable.
