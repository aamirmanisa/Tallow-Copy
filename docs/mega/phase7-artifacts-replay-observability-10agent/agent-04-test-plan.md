# Agent 04 — Phase 7 TDD test plan and regression design

Scope: Phase 7 `phase7-artifacts-replay-observability` — artifact bundles, replay, exports, dashboards, and observability.

This is report-only. I did not edit shared source, tests, scripts, schemas, or existing docs. The only write for this task is this report file.

## 1. Proposed RED tests/probes first

These should be added before implementation. They are intentionally local/mock-only, stdlib `unittest` style, and should be red until Phase 7 implementation or Linux-native wrappers are added.

### 1.1 `tests/test_phase7_artifact_bundle.py`

Goal: prove artifact bundle packaging is deterministic, hash-checked, portable, and safe on Linux.

Proposed tests:

1. `test_bundle_copies_launch_tree_and_writes_hash_verified_manifest`
   - Build a temp launch fixture:
     - `launch_report.json`
     - `run_00/results.csv`
     - `run_00/result_full.json`
     - `run_00/stdout.log`
     - `run_00/run_metrics.json`
   - Invoke the future Linux gate command, preferred:
     - `python3 -B scripts/package_artifact_bundle.py --launch-dir <fixture> --output-root <tmp>/bundles --bundle-name local_bundle`
   - Acceptance assertions:
     - exit `0`;
     - `bundle_manifest.json` has `schema_version == "tallow.artifact.bundle.v1"`;
     - every copied file exists under bundle root;
     - every manifest hash equals actual file `sha256`;
     - manifest class counts include `manifest`, `raw_responses`, `normalized_rows`, `logs`, and `metrics` when fixture contains those files;
     - no source secret canary appears in manifest fields unless it is fixture content intentionally copied as a raw artifact and classified as raw/redaction-risk.

2. `test_bundle_refuses_existing_output_without_force_and_force_is_safe_root_only`
   - First packaging succeeds.
   - Second packaging to same output without `--force` exits non-zero and does not modify files.
   - `--force` is accepted only inside the configured output root; attempts to force-delete outside the safe root fail closed.

3. `test_bundle_zip_hash_matches_manifest_when_compress_enabled`
   - Use `--compress --zip-path <tmp>/bundle.zip`.
   - Assert manifest `compression.enabled == true`, `size_bytes` matches, and `sha256` matches the zip.

4. `test_bundle_manifest_is_portable_or_paths_are_classified`
   - Required decision: either manifest stores repo/launch-relative paths only, or absolute paths are explicit and redacted/classified.
   - This should be red against current PowerShell behavior if absolute `source.path`/`bundled.path` are considered non-portable.

Expected red before implementation:
- `tests.test_phase7_artifact_bundle` does not exist yet.
- On this Linux host, `pwsh` is not available, so `.ps1`-only packaging cannot be a required local gate unless a Python/Linux-native wrapper is added or PowerShell becomes an explicit prerequisite.

### 1.2 `tests/test_phase7_failure_replay.py`

Goal: prove replay never performs accidental live/external requests, produces deterministic candidate reports, and redacts secrets.

Proposed tests:

1. `test_replay_dry_run_selects_retryable_candidates_without_network`
   - Fixture launch with `launch_report.json`, `run_00/results.csv`, `run_00/result_full.json`.
   - Include rows:
     - retryable loopback URL;
     - non-retryable 404;
     - retryable external URL `https://example.com/retry-me`;
     - row with `Authorization: Bearer phase7-secret-canary` in saved headers.
   - Invoke preferred future Linux command:
     - `python3 -B scripts/replay_failed_requests.py --input-path <fixture> --report-path <tmp>/failure_replay_report.json --dry-run`
   - Assert:
     - exit `0`;
     - local HTTP server request log remains empty;
     - only retryable rows are candidates;
     - external URL is reported as blocked/not executable in local proof;
     - secret canary is absent from report and replaced with `<redacted:sha256:...>` or equivalent.

2. `test_replay_requires_explicit_execute_and_local_network_scope`
   - Default invocation without `--execute` must behave like dry-run or exit with a clear refusal.
   - Execution requires both `--execute` and `--network-scope local`.
   - Loopback replay succeeds only for `127.0.0.1`/`localhost` URLs.
   - External URLs are refused before any request.

3. `test_replay_local_execute_records_status_error_kind_duration_and_snippet_limits`
   - Use a loopback server with one HTTP 200, one HTTP 500, and one timeout-like endpoint.
   - Assert per-item fields include original status/error, replay status/error, duration, `resolved`, bounded snippet length, and no raw secret.

4. `test_replay_max_replay_caps_candidates_deterministically`
   - With many retryable rows, `--max-replay 2` selects the first two in stable run/file/source-row order.

Expected red before implementation:
- `tests.test_phase7_failure_replay` does not exist yet.
- Current `scripts/replay_failed_requests.ps1` defaults to live replay unless `-DryRun` is passed, so a test requiring explicit `--execute`/local scope will fail until the CLI safety boundary is changed or a safe Linux wrapper is introduced.

### 1.3 `tests/test_phase7_exports_metrics_dashboard.py`

Goal: prove export, metrics, dashboard, and alerting flows operate on local artifacts only and have stable, machine-checkable outputs.

Proposed tests:

1. `test_ndjson_export_combined_and_per_run_are_stable`
   - Fixture includes `launch_report.json` and two `run_XX/*_full.json` files with rows in intentionally unsorted filesystem order.
   - Invoke future Linux command:
     - `python3 -B scripts/export_run_ndjson.py --input-path <fixture> --combined --per-run --force`
   - Assert:
     - combined rows are sorted by launch report/run order;
     - each row has `schema_version == "tallow.ndjson.row.v1"`;
     - `full_json_sha256` matches source;
     - body handling/redaction policy is explicit, with no unclassified secret canary.

2. `test_parquet_export_degrades_cleanly_when_optional_dependencies_missing`
   - Use a small NDJSON fixture.
   - If `pandas`/`pyarrow` are absent, command exits `0` unless `--require-parquet` is set, writes `*.parquet_export_report.json`, and reports `dependency_missing`.
   - With `--require-parquet`, missing dependency exits non-zero.
   - This prevents optional Parquet support from blocking local proof.

3. `test_run_metrics_extracts_rates_latency_and_has_no_runtime_now_timestamp`
   - Fixture has known CSV summary counts, retry attempts, and latency samples.
   - Assert aggregate success rate, retry rate, p95 nearest-rank latency, and throughput proxy values.
   - Assert output is deterministic for a fixed fixture. If `generated_at_utc` is retained, it must be excluded from deterministic hash checks or controlled via a clock injection/test flag.

4. `test_domain_dashboard_rolls_up_domains_and_preserves_status_distribution`
   - Fixture URLs include `app.example.com`, `www.example.com`, `sub.shop.co.uk`, loopback, and malformed URL.
   - Assert root-domain rollups, unknown bucket, status distributions, unresolved counts, stable sort order, and CSV/JSON agreement.

5. `test_alert_success_drop_pass_fail_outputs_are_machine_readable`
   - Baseline/current metrics fixtures cover:
     - pass when drop is within threshold;
     - fail on success-rate drop;
     - fail on block/challenge spike;
     - pass when no baseline but current minimum is met.
   - Assert `schema_version`, `passed`, threshold details, and exit codes.

Expected red before implementation:
- `tests.test_phase7_exports_metrics_dashboard` does not exist yet.
- Existing export/metrics/dashboard/alert tools are PowerShell `.ps1`; this host has no `pwsh`, so they cannot be required Linux gates as-is.

## 2. Current evidence and exact command outputs

### 2.1 Existing focused regression tests pass

Command:

```bash
python3 -B -m unittest tests.test_phase2_request_plan_runner tests.test_phase5_extraction_rows tests.test_phase6_queue_scheduler -v
```

Output:

```text
test_dry_run_writes_report_without_hitting_local_server (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_dry_run_writes_report_without_hitting_local_server) ... ok
test_external_network_is_blocked_by_default_before_any_request (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_external_network_is_blocked_by_default_before_any_request) ... ok
test_extraction_schema_ref_fails_closed_until_extractor_is_wired (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_extraction_schema_ref_fails_closed_until_extractor_is_wired) ... ok
test_get_and_post_graphql_loopback_execution_records_semantics (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_get_and_post_graphql_loopback_execution_records_semantics) ... ok
test_live_policy_preflight_denylist_blocks_without_network_requests (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_live_policy_preflight_denylist_blocks_without_network_requests) ... ok
test_live_policy_preflight_passes_without_network_requests (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_live_policy_preflight_passes_without_network_requests) ... ok
test_retry_and_artifact_manifest_for_local_retryable_failure (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_retry_and_artifact_manifest_for_local_retryable_failure) ... ok
test_sensitive_literal_headers_fail_closed_and_snapshot_is_redacted (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_sensitive_literal_headers_fail_closed_and_snapshot_is_redacted) ... ok
test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests) ... ok
test_malformed_row_missing_confidence_fails_closed (tests.test_phase5_extraction_rows.Phase5ExtractionRowsTests.test_malformed_row_missing_confidence_fails_closed) ... ok
test_missing_required_field_is_quarantined_and_fails_when_requested (tests.test_phase5_extraction_rows.Phase5ExtractionRowsTests.test_missing_required_field_is_quarantined_and_fails_when_requested) ... ok
test_row_contracts_are_indexed (tests.test_phase5_extraction_rows.Phase5ExtractionRowsTests.test_row_contracts_are_indexed) ... ok
test_valid_local_mock_rows_pass_and_write_report (tests.test_phase5_extraction_rows.Phase5ExtractionRowsTests.test_valid_local_mock_rows_pass_and_write_report) ... ok
test_cli_help_exists (tests.test_phase6_queue_scheduler.QueueSchedulerTests.test_cli_help_exists) ... ok
test_dry_run_writes_state_report_manifest_without_network (tests.test_phase6_queue_scheduler.QueueSchedulerTests.test_dry_run_writes_state_report_manifest_without_network) ... ok
test_external_live_url_refused_without_mock_base_url (tests.test_phase6_queue_scheduler.QueueSchedulerTests.test_external_live_url_refused_without_mock_base_url) ... ok
test_local_execution_adaptive_budget_retry_and_artifacts (tests.test_phase6_queue_scheduler.QueueSchedulerTests.test_local_execution_adaptive_budget_retry_and_artifacts) ... ok
test_resume_skips_completed_work_and_rejects_mutated_plan (tests.test_phase6_queue_scheduler.QueueSchedulerTests.test_resume_skips_completed_work_and_rejects_mutated_plan) ... ok
test_retry_exhaustion_moves_job_to_dead_letter_queue (tests.test_phase6_queue_scheduler.QueueSchedulerTests.test_retry_exhaustion_moves_job_to_dead_letter_queue) ... ok
test_unsupported_and_sensitive_inputs_block_without_requests_or_secret_leak (tests.test_phase6_queue_scheduler.QueueSchedulerTests.test_unsupported_and_sensitive_inputs_block_without_requests_or_secret_leak) ... ok

----------------------------------------------------------------------
Ran 20 tests in 7.210s

OK
```

Interpretation: prior local/mock regression spine is healthy. These should remain in the Phase 7 focused gate because they cover artifact manifest emission, redaction, no external network by default, extraction-row validation, scheduler resume/DLQ, and local loopback retry behavior.

### 2.2 Python syntax gate for existing local/mock Python tests/scripts passes

Command:

```bash
python3 -m py_compile scripts/build_tallow_request_plan.py scripts/run_tallow_request_plan.py scripts/validate_extraction_rows.py scripts/queue_scheduler.py tests/test_phase2_request_plan_runner.py tests/test_phase5_extraction_rows.py tests/test_phase6_queue_scheduler.py
```

Output:

```text

```

Exit code: `0`.

### 2.3 Proposed Phase 7 test modules are currently red because they do not exist

Command:

```bash
python3 -B -m unittest tests.test_phase7_artifact_bundle tests.test_phase7_failure_replay tests.test_phase7_exports_metrics_dashboard -v
```

Output:

```text
test_phase7_artifact_bundle (unittest.loader._FailedTest.test_phase7_artifact_bundle) ... ERROR
test_phase7_failure_replay (unittest.loader._FailedTest.test_phase7_failure_replay) ... ERROR
test_phase7_exports_metrics_dashboard (unittest.loader._FailedTest.test_phase7_exports_metrics_dashboard) ... ERROR

======================================================================
ERROR: test_phase7_artifact_bundle (unittest.loader._FailedTest.test_phase7_artifact_bundle)
----------------------------------------------------------------------
ImportError: Failed to import test module: test_phase7_artifact_bundle
Traceback (most recent call last):
  File "/usr/lib/python3.11/unittest/loader.py", line 162, in loadTestsFromName
    module = __import__(module_name)
             ^^^^^^^^^^^^^^^^^^^^^^^
ModuleNotFoundError: No module named 'tests.test_phase7_artifact_bundle'


======================================================================
ERROR: test_phase7_failure_replay (unittest.loader._FailedTest.test_phase7_failure_replay)
----------------------------------------------------------------------
ImportError: Failed to import test module: test_phase7_failure_replay
Traceback (most recent call last):
  File "/usr/lib/python3.11/unittest/loader.py", line 162, in loadTestsFromName
    module = __import__(module_name)
             ^^^^^^^^^^^^^^^^^^^^^^^
ModuleNotFoundError: No module named 'tests.test_phase7_failure_replay'


======================================================================
ERROR: test_phase7_exports_metrics_dashboard (unittest.loader._FailedTest.test_phase7_exports_metrics_dashboard)
----------------------------------------------------------------------
ImportError: Failed to import test module: test_phase7_exports_metrics_dashboard
Traceback (most recent call last):
  File "/usr/lib/python3.11/unittest/loader.py", line 162, in loadTestsFromName
    module = __import__(module_name)
             ^^^^^^^^^^^^^^^^^^^^^^^
ModuleNotFoundError: No module named 'tests.test_phase7_exports_metrics_dashboard'


----------------------------------------------------------------------
Ran 3 tests in 0.000s

FAILED (errors=3)
```

Interpretation: the cleanest TDD first step is to add these Phase 7 tests, observe this red state change from import errors to assertion failures against current implementation, then implement only the smallest local/mock slice needed to pass.

### 2.4 PowerShell is unavailable on this Linux host

Command:

```bash
command -v pwsh && pwsh -NoLogo -NoProfile -Command '$PSVersionTable.PSVersion.ToString()'
```

Output:

```text

```

Exit code: `1`.

Interpretation: current Phase 7 candidate tools are mostly `.ps1`. Because Phase 7 default platform is Linux/CachyOS and Windows support is forbidden unless explicitly requested, the local acceptance gate should not require PowerShell unless `pwsh` is installed as an explicit Phase 7 prerequisite. Prefer Linux-native Python CLIs/wrappers for testable local proof.

### 2.5 Current `test_phase*.py` coverage inventory

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
terms = ['artifact','replay','bundle','metrics','dashboard','ndjson','parquet','failure_replay','domain_dashboard','run_metrics']
for path in sorted((root/'tests').glob('test_phase*.py')):
    text = path.read_text(encoding='utf-8')
    hits = [t for t in terms if t in text]
    print(f'{path.relative_to(root)}: tests={text.count("def test_")} hits={hits}')
PY
```

Output:

```text
tests/test_phase2_request_plan_builder.py: tests=4 hits=[]
tests/test_phase2_request_plan_runner.py: tests=9 hits=['artifact']
tests/test_phase2_stdlib_surface_manifest.py: tests=3 hits=[]
tests/test_phase5_extraction_rows.py: tests=4 hits=[]
tests/test_phase6_queue_scheduler.py: tests=7 hits=['artifact']
```

Interpretation: artifact behavior is covered only indirectly by Phase 2 and Phase 6 tests. There is no `test_phase7_*` coverage and no dedicated replay/export/metrics/dashboard/bundling test coverage in Python unittest style.

### 2.6 Existing phase artifact manifest samples are available for fixture guidance

Command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
for rel in [
 'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json',
 'artifacts/phase4/browser-fallback-service-local/artifact_manifest.json',
 'artifacts/phase5/extraction_rows/artifact_manifest.json',
 'artifacts/phase6/adaptive-scheduler-local/artifact_manifest.json',
 'artifacts/phase6/adaptive-scheduler-local/jobs/job_0001_local_graphql_a73f2242244c/artifact_manifest.json',
]:
    p = Path('/mnt/Personal/Nixe')/rel
    data = json.loads(p.read_text(encoding='utf-8'))
    print(f'{rel}: schema={data.get("schema_version")} files={len(data.get("files", []))} keys={sorted(data.keys())[:8]}')
PY
```

Output:

```text
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files=12 keys=['artifact_id', 'files', 'generated_at_utc', 'launch_id', 'redaction', 'replay', 'retention', 'run_id']
artifacts/phase4/browser-fallback-service-local/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files=5 keys=['artifact_id', 'files', 'launch_id', 'phase4_non_claims', 'redaction', 'replay', 'retention', 'run_id']
artifacts/phase5/extraction_rows/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files=4 keys=['artifact_id', 'error_taxonomy_ref', 'extraction_schema_ref', 'files', 'generated_at_utc', 'launch_id', 'phase5_non_claims', 'redaction']
artifacts/phase6/adaptive-scheduler-local/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files=12 keys=['artifact_id', 'files', 'generated_at_utc', 'launch_id', 'non_claims', 'redaction', 'replay', 'request']
artifacts/phase6/adaptive-scheduler-local/jobs/job_0001_local_graphql_a73f2242244c/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files=2 keys=['artifact_id', 'files', 'generated_at_utc', 'launch_id', 'redaction', 'replay', 'request', 'response']
```

Interpretation: use these as read-only fixture examples, but do not rely solely on checked-in artifacts. The RED tests should generate minimal temp fixtures so proof is reproducible and does not mutate phase artifacts.

## 3. Current test style to preserve

Existing Python tests use a consistent pattern that Phase 7 should copy:

- `unittest.TestCase`, not pytest-only fixtures.
- `tempfile.TemporaryDirectory()` for outputs.
- `subprocess.run([...], cwd=ROOT, text=True, stdout=PIPE, stderr=PIPE, check=False)`.
- Local loopback HTTP servers with `ThreadingHTTPServer` where network behavior is needed.
- Explicit assertions that unsupported/live/external behavior fails closed before any request.
- Secret canary strings asserted absent from reports/artifacts.
- Hash checks for artifact files.

Phase 7 tests should stay in that idiom to keep gates uniform with `tests/test_phase2_request_plan_runner.py`, `tests/test_phase5_extraction_rows.py`, and `tests/test_phase6_queue_scheduler.py`.

## 4. Regression design by Phase 7 component

### 4.1 Artifact bundles

Required behaviors:

- Local fixture packaging only; no network.
- Bundle manifest schema is stable: `tallow.artifact.bundle.v1`.
- Manifest records file class, source size/hash, bundled size/hash, and class counts.
- All hashes are actual SHA-256 of bytes on disk.
- Compression hash is verified when zip output is requested.
- Force overwrite is safe-root guarded.
- Bundle generation is deterministic enough for local proof:
  - stable file ordering;
  - stable class counts;
  - timestamp fields either controlled, explicitly excluded from deterministic assertions, or confined to metadata.

Regression risks to test:

- silent copy corruption;
- accidental recursive deletion outside output root;
- nondeterministic file ordering;
- absolute paths/secrets leaking into portable bundles;
- raw response/body artifacts incorrectly classified as normalized rows.

### 4.2 Failure replay

Required behaviors:

- Dry-run candidate selection is always safe and produces a report.
- Live/external replay is never default.
- Local execution requires explicit opt-in and `local` network scope.
- Replay only selects retryable candidates.
- Saved methods, bodies, headers, and snippets are redacted/classified.
- Max replay cap is deterministic.
- Report schema captures enough for incident/debug workflows without making production claims.

Regression risks to test:

- accidental external requests;
- replay of non-retryable rows;
- secret/header leakage;
- unbounded response snippets;
- candidate order drift;
- silent missing report on failures.

### 4.3 NDJSON and Parquet exports

Required behaviors:

- NDJSON export reads local `*_full.json` files and writes per-run and combined outputs.
- Rows include launch/run metadata and source hash.
- Combined output order is stable.
- Optional Parquet dependency absence is reported, not hidden.
- `--require-parquet` converts missing dependency into a failing gate only when intentionally requested.

Regression risks to test:

- loss of row order;
- body/secret leakage in normalized export;
- source hash mismatch;
- optional dependency causing unconditional local gate failure;
- empty input silently succeeding.

### 4.4 Metrics extraction

Required behaviors:

- Success, retry, throughput proxy, and p95 latency calculations are correct on fixed fixtures.
- Missing latency samples produce explicit `unavailable` status.
- Outputs are deterministic for fixed artifacts.
- Markdown and JSON agree on aggregate values.

Regression risks to test:

- divide-by-zero behavior;
- incorrect retry derivation;
- percentile method drift;
- runtime timestamp making reports non-repeatable;
- malformed summary/CSV causing unclear failures.

### 4.5 Domain dashboard

Required behaviors:

- Domain rollup handles `www.`, subdomains, multi-level TLDs, loopback/IP, and malformed URL.
- JSON and CSV outputs agree.
- Status distributions are stable and machine-readable.
- Dry-run writes nothing.

Regression risks to test:

- incorrect `co.uk` style root-domain rollup;
- missing unresolved URLs;
- status order drift;
- dry-run writing files;
- generated timestamps breaking deterministic proof unless accepted as metadata.

### 4.6 Alerting / observability gates

Required behaviors:

- Alert reports are machine-readable JSON.
- Exit code maps to pass/fail.
- Success-rate drop and block/challenge thresholds are explicit.
- Baseline missing behavior is clear.

Regression risks to test:

- threshold direction errors;
- percentage vs ratio confusion;
- missing metric path silently passing;
- block/challenge error-kind matching drift.

## 5. Focused local gate commands

Recommended post-implementation focused gate:

```bash
python3 -B -m unittest \
  tests.test_phase7_artifact_bundle \
  tests.test_phase7_failure_replay \
  tests.test_phase7_exports_metrics_dashboard \
  tests.test_phase2_request_plan_runner \
  tests.test_phase5_extraction_rows \
  tests.test_phase6_queue_scheduler \
  -v
```

Recommended syntax gate if Phase 7 adds Python/Linux-native wrappers:

```bash
python3 -m py_compile \
  scripts/package_artifact_bundle.py \
  scripts/replay_failed_requests.py \
  scripts/export_run_ndjson.py \
  scripts/export_run_parquet.py \
  scripts/extract_run_metrics.py \
  scripts/build_domain_dashboard.py \
  scripts/alert_success_drop.py \
  tests/test_phase7_artifact_bundle.py \
  tests/test_phase7_failure_replay.py \
  tests/test_phase7_exports_metrics_dashboard.py
```

Required phase-level smoke from the Phase 7 README, after focused tests are green:

```bash
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Optional PowerShell parse gate only if `pwsh` is installed and declared as a Linux prerequisite:

```bash
pwsh -NoLogo -NoProfile -Command '$ErrorActionPreference="Stop"; foreach ($p in @("scripts/package_artifact_bundle.ps1","scripts/replay_failed_requests.ps1","scripts/export_run_ndjson.ps1","scripts/export_run_parquet.ps1","scripts/extract_run_metrics.ps1","scripts/build_domain_dashboard.ps1","scripts/alert_success_drop.ps1")) { $null = [System.Management.Automation.Language.Parser]::ParseFile((Resolve-Path $p), [ref]$null, [ref]$null) }'
```

Do not make the PowerShell gate mandatory on this host unless `pwsh` availability is solved.

## 6. Acceptance criteria for local/mock proof

Phase 7 local/mock acceptance should require all of the following:

1. No live replay, scraping, crawling, paid API, deploy, secrets, retention purge, or destructive migration is performed.
2. All Phase 7 tests create their own temp fixtures and outputs; they do not mutate checked-in phase artifacts.
3. Artifact bundle tests prove copied file hashes and compression hashes.
4. Replay tests prove dry-run/default safety and explicit local-only execute behavior.
5. Replay tests prove external URLs are blocked before any request in local proof.
6. Secret canaries are absent from reports/manifests/exports except in intentionally raw fixture files that are classified as raw/redaction-risk.
7. NDJSON export tests prove stable row ordering and source hashes.
8. Parquet tests prove clean optional dependency degradation.
9. Metrics tests prove success/retry/latency/throughput calculations on fixed fixtures.
10. Dashboard tests prove domain rollups and JSON/CSV agreement.
11. Alert tests prove threshold pass/fail exit codes and machine-readable report structure.
12. Existing Phase 2, Phase 5, and Phase 6 regression tests remain green.
13. Any use of PowerShell is either optional or backed by an explicit Linux prerequisite; otherwise Python/Linux-native wrappers are used for required gates.
14. Final report explicitly labels remaining non-claims: no production incident automation, live replay, destructive retention enforcement, production compliance/legal approval, live scraping/crawling, performance superiority, deploy/release readiness, or Windows support.

## 7. Issues found

- No dedicated Phase 7 unittest modules currently exist.
- Existing Python phase tests only cover artifact behavior indirectly in Phase 2 and Phase 6.
- Existing replay/export/metrics/dashboard/bundling scripts are PowerShell `.ps1`, but this Linux host does not have `pwsh`.
- `scripts/replay_failed_requests.ps1` documentation and parameters show live replay unless `-DryRun` is supplied; Phase 7 tests should force safer default or require explicit execute/local scope.
- Existing artifact manifests across Phase 2/4/5/6 share `tallow.artifact_manifest.v1` but have different extra keys/non-claim shapes; Phase 7 should test the exact contract it intends to support instead of assuming all historical artifacts validate identically.

## 8. Recommended smallest TDD sequence

1. Add `tests/test_phase7_artifact_bundle.py` with temp fixture builder and expected Linux command contract.
2. Run the focused Phase 7 command and observe red failures.
3. Implement the smallest Linux-native bundle path or wrapper to pass only those bundle tests.
4. Add `tests/test_phase7_failure_replay.py`; make default replay safe before adding any execute behavior.
5. Implement local-only replay dry-run and explicit local execute.
6. Add `tests/test_phase7_exports_metrics_dashboard.py` for NDJSON, Parquet degrade, metrics, dashboard, and alert thresholds.
7. Run full focused gate with Phase 2/5/6 regressions.
8. Run Phase 1 smoke ladder with skips as required by the Phase 7 README.
