# Agent 08 — Integration Design / Smallest Closure Slice

Phase: `phase7-artifacts-replay-observability` — Artifact bundles, replay, exports, dashboards, and observability  
Role: `integration-design-smallest-closure-slice`  
Repo: `/mnt/Personal/Nixe`  
Mode: report-only; this pass wrote only this assigned report file and did not edit shared source/docs/artifacts.

## Executive summary

The smallest truthful Phase 7 closure slice is a **Linux-native, local/offline artifact observability packet** built from already-generated local/mock proof artifacts, especially the accepted Phase 2 request-plan runner proof. It should not try to make the existing PowerShell scripts the Linux acceptance path, should not run live replay, and should not depend on Phase 6 acceptance because `.hermes/phase-autopilot.yaml` currently marks Phase 6 as `blocked_qa_failure`.

Recommended serial integration decision:

1. Add Linux-native stdlib Python companions for the existing PowerShell surfaces:
   - `scripts/package_artifact_bundle.py`
   - `scripts/replay_failed_requests.py`
   - `scripts/extract_run_metrics.py`
   - `scripts/build_domain_dashboard.py`
2. Add one focused test module whose name matches both allowed globs: `tests/test_phase7_artifacts_replay.py`.
3. Generate one deterministic local/offline artifact packet under `artifacts/phase7/local-artifacts-replay-observability/` from Phase 2/4/5 proof artifacts.
4. Update scoped docs only after focused gates pass; shared status files only after independent QA PASS.
5. Leave existing `.ps1` scripts as legacy/compatibility surfaces; do not require PowerShell for Phase 7 Linux/CachyOS closure.

Narrow closure claim:

> Phase 7 proves that local Tallow proof artifacts can be hash-verified, bundled, converted into dry-run replay plans, summarized into metrics, rendered into a domain dashboard, and re-manifested with artifact integrity. It does not claim live replay, live external scraping/crawling, production incident automation, destructive retention/purge, production compliance enforcement, benchmark superiority, deploy/release readiness, or Windows support.

## Current inspected state

### Existing allowed scripts

Current inventory found only PowerShell implementations for the four Phase 7 script families:

- `scripts/replay_failed_requests.ps1`
- `scripts/extract_run_metrics.ps1`
- `scripts/build_domain_dashboard.ps1`
- `scripts/package_artifact_bundle.ps1`

Observed script behavior:

- `replay_failed_requests.ps1`
  - Accepts `-InputPath`, `-ReportPath`, `-TimeoutSec`, `-MaximumRedirection`, `-MaxReplay`, `-BodySnippetChars`, and `-DryRun`.
  - Builds retry candidates from legacy CSV/full JSON rows and emits `schema_version = "tallow.failure_replay.v1"`.
  - `-DryRun` does not perform network I/O, but the default path calls `Invoke-WebRequest`; that must not be part of Phase 7 acceptance.
- `extract_run_metrics.ps1`
  - Requires a launch directory or `launch_report.json`.
  - Emits JSON `schema_version = "run-metrics.v1"` plus Markdown.
  - Reads legacy run summaries/CSV/full JSON and derives success/retry/throughput proxy/latency metrics.
  - It does not directly consume Phase 2 `tallow.request_plan_run_report.v1` artifacts.
- `build_domain_dashboard.ps1`
  - Requires a launch directory or `launch_report.json`.
  - Emits `schema_version = "tallow.domain.dashboard.v1"`, JSON and CSV.
  - Has `-DryRun`, but only previews output paths/counts; the normal path writes JSON/CSV.
- `package_artifact_bundle.ps1`
  - Packages an entire launch directory and emits `schema_version = "tallow.artifact.bundle.v1"` in `bundle_manifest.json`.
  - Copies files, hashes source and bundled bytes, classifies artifacts, and optionally zips.
  - Has `-Force` behavior that recursively deletes an existing bundle directory inside a safe root; the Phase 7 minimal Linux slice should avoid destructive overwrite semantics entirely and fail if outputs already exist.

### Platform/tooling gap

PowerShell was not available in this Linux/CachyOS environment during this report-only pass: neither `pwsh` nor `powershell` printed a path. Therefore the existing `.ps1` scripts are not runnable as Phase 7 gates here. A Linux-native Python closure path is the smallest credible path.

### Tests/artifacts gap

- `tests/**artifact**`: 0 files found.
- `tests/**replay**`: 0 files found.
- `artifacts/phase7/**`: 0 files found.

### Usable local/mock input artifacts

The best seed for Phase 7 is the accepted Phase 2 local/mock request-plan proof:

- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json`
  - `schema_version = tallow.request_plan_run_report.v1`
  - summary: `planned=3`, `executed=3`, `succeeded=3`, `attempts=4`, `blocked=0`, `failed=0`, `unsupported=0`
  - includes request-level `original_url`, `executed_url` loopback, `http_status`, `error_kind`, `attempt_records`, response hashes, and redacted artifact paths.
- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json`
  - `schema_version = tallow.artifact_manifest.v1`
  - 12 files
  - replay policy explicitly says `safe_to_replay = false` and `requires_approval = true`.

Additional useful prior proof manifests exist:

- Phase 4 browser fallback local artifacts: `artifacts/phase4/browser-fallback-service-local/artifact_manifest.json`, `schema_version = tallow.artifact_manifest.v1`, 5 files.
- Phase 5 extraction rows local artifacts: `artifacts/phase5/extraction_rows/artifact_manifest.json`, `schema_version = tallow.artifact_manifest.v1`, 4 files.

Phase 6 artifacts are present, but `.hermes/phase-autopilot.yaml` currently marks Phase 6 as `blocked_qa_failure`, so Phase 7 acceptance should not rely on Phase 6 as an accepted prerequisite. Phase 6 artifacts may be treated only as optional/diagnostic inputs unless later QA changes the Phase 6 status.

## Smallest serial integration design

### Files to add/change

Implement the smallest closure with these files only:

1. `scripts/package_artifact_bundle.py` — Linux-native offline bundle packager and manifest verifier.
2. `scripts/replay_failed_requests.py` — Linux-native dry-run replay planner/report generator; no live replay in Phase 7.
3. `scripts/extract_run_metrics.py` — Linux-native metrics extractor for Phase 2 request-plan run reports plus legacy launch reports where easy.
4. `scripts/build_domain_dashboard.py` — Linux-native dashboard builder from the Phase 7 metrics/replay report.
5. `tests/test_phase7_artifacts_replay.py` — focused TDD and local integration tests.
6. `artifacts/phase7/local-artifacts-replay-observability/**` — generated proof artifacts.
7. `docs/operations/artifacts-replay-observability.md` or a similarly scoped operations doc after gates.
8. `docs/architecture/artifact-bundle.md` — add Linux-native companion behavior after gates.
9. `docs/architecture/launch-report-schema.md` — add a short note that Phase 7 can consume artifact manifests/request-plan run reports without requiring legacy `launch_report.json`.
10. Final integration/status docs after gates and QA only.

Do **not** modify Rust runtime, live scraper scripts, deployment/release files, retention/purge tools, or credentials/vault material for this phase.

### Proposed Python CLI contracts

#### `scripts/package_artifact_bundle.py`

Purpose: package one local proof artifact directory and produce a hash-checked bundle without destructive overwrite.

Suggested CLI:

```bash
python3 scripts/package_artifact_bundle.py \
  --input-dir artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof \
  --output-dir artifacts/phase7/local-artifacts-replay-observability/bundle \
  --bundle-name phase2-local-request-plan-proof \
  --verify-input-manifest artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json
```

Required behavior:

- Fail if `--output-dir` already exists unless a later explicit non-destructive `--allow-existing-empty` is added and tested.
- Copy files preserving relative paths.
- Verify every `tallow.artifact_manifest.v1` file item that can be resolved.
- Resolve manifest item paths safely:
  - relative to the manifest directory first;
  - relative to repo root if needed, because existing manifests mix both styles.
- Emit `bundle_manifest.json` with `schema_version = "tallow.artifact.bundle.v1"`.
- Include source/bundled SHA-256 and size for each copied file.
- Include `input_manifest_integrity.status = "passed"` only when all declared files hash-check.
- Optional zip can be deferred unless tiny to implement with stdlib `zipfile`; do not make zip required for closure.

#### `scripts/replay_failed_requests.py`

Purpose: turn run artifacts into a replayability report and dry-run replay plan without network I/O.

Suggested CLI:

```bash
python3 scripts/replay_failed_requests.py \
  --input artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json \
  --artifact-manifest artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json \
  --output artifacts/phase7/local-artifacts-replay-observability/failure_replay_report.json \
  --dry-run
```

Required behavior:

- Default to dry-run; Phase 7 acceptance must not execute live replay.
- Exit non-zero if asked for `--network-scope live` or if `--execute` is requested without a future explicit human-approved mode.
- Honor `artifact_manifest.replay.safe_to_replay = false` by setting `execution_allowed = false`, `replay_attempted = 0`, and recording `blocked_reasons`/`policy_reasons`.
- Include replay candidates from request-plan execution reports:
  - `target_id`, `index`, `original_url`, `method`, final `http_status`, final `error_kind`, `attempts`, `retryable`, and `response_sha256`.
- Never embed raw request bodies, raw response bodies, cookies, auth headers, or secret values.
- Emit `schema_version = "tallow.failure_replay.v1"` with explicit `dry_run = true` and `network_io_performed = false`.

For Phase 7 closure, candidates may include successful requests too with `replay_reason = "not_retryable_observability_sample"`; the important property is that policy blocks execution and the report is replay-compatible for future approved modes.

#### `scripts/extract_run_metrics.py`

Purpose: summarize local proof run artifacts into stable metrics JSON/Markdown.

Suggested CLI:

```bash
python3 scripts/extract_run_metrics.py \
  --input artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json \
  --artifact-manifest artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json \
  --output-json artifacts/phase7/local-artifacts-replay-observability/run_metrics.json \
  --output-markdown artifacts/phase7/local-artifacts-replay-observability/run_metrics.md
```

Required behavior:

- Consume `tallow.request_plan_run_report.v1` directly.
- Preserve aggregate counts: planned/executed/succeeded/failed/blocked/unsupported/attempts.
- Compute rates without overclaiming benchmarks:
  - `success_rate = succeeded / executed` when `executed > 0`;
  - `retry_rate = max(attempts - executed, 0) / attempts` when `attempts > 0`;
  - `blocked_rate`, `failed_rate`, `unsupported_rate`.
- Compute latency summaries from `attempt_records[].duration_ms` only, with source marked `attempt_records.duration_ms`; if unavailable, emit `latency.status = "unavailable"`.
- Include artifact integrity summary from the referenced artifact manifest.
- Emit `schema_version = "tallow.run_metrics.v1"` or keep the legacy-compatible `run-metrics.v1` with a documented alias; choose one and test it.

#### `scripts/build_domain_dashboard.py`

Purpose: produce domain-level JSON/CSV/Markdown observability from metrics and replay dry-run reports.

Suggested CLI:

```bash
python3 scripts/build_domain_dashboard.py \
  --metrics artifacts/phase7/local-artifacts-replay-observability/run_metrics.json \
  --replay-report artifacts/phase7/local-artifacts-replay-observability/failure_replay_report.json \
  --output-json artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.json \
  --output-csv artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.csv \
  --output-markdown artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.md
```

Required behavior:

- Derive domain from `original_url` where possible, not `executed_url` loopback, so local proof data still dashboards as `example.com`.
- Summarize attempts, successes, failures, blocked replay count, retryable count, HTTP status distribution, and methods by domain.
- Emit `schema_version = "tallow.domain.dashboard.v1"`.
- Emit CSV with stable columns: `domain,attempts_total,success_count,fail_count,blocked_replay_count,retryable_count,success_rate,status_distribution_json,methods_json`.
- Emit Markdown for operator review.

### Phase 7 proof artifact packet

Generate exactly one local proof packet under:

```text
artifacts/phase7/local-artifacts-replay-observability/
```

Recommended files:

```text
artifacts/phase7/local-artifacts-replay-observability/
  command_log.txt
  source_inventory.json
  artifact_integrity_report.json
  bundle/
    bundle_manifest.json
    ...copied Phase 2 proof files...
  failure_replay_report.json
  run_metrics.json
  run_metrics.md
  domain_dashboard.json
  domain_dashboard.csv
  domain_dashboard.md
  artifact_manifest.json
```

`artifact_manifest.json` should use `schema_version = "tallow.artifact_manifest.v1"`, hash every final Phase 7 output, and include non-claims:

```json
{
  "live_replay": false,
  "live_external_scraping": false,
  "destructive_purge": false,
  "production_incident_automation": false,
  "production_compliance_enforcement": false,
  "benchmark_claim": false,
  "windows_support": false
}
```

## Test-first plan

### 1. RED: Linux-native scripts do not exist

Create `tests/test_phase7_artifacts_replay.py` with tests that call each expected Python CLI with `--help`.

Expected initial failure before implementation:

- `scripts/package_artifact_bundle.py` missing.
- `scripts/replay_failed_requests.py` missing.
- `scripts/extract_run_metrics.py` missing.
- `scripts/build_domain_dashboard.py` missing.

### 2. GREEN: package and verify artifact manifest

Tests:

- Package a tiny temp fixture with `artifact_manifest.json`; assert `bundle_manifest.json` has `schema_version = "tallow.artifact.bundle.v1"`.
- Tamper one file after manifest generation; assert packager exits non-zero and does not write a passing bundle.
- Assert output directory collision fails without deleting existing files.
- Run against the Phase 2 local proof artifact manifest as a read-only input fixture.

### 3. GREEN: dry-run replay report respects policy

Tests:

- Given the Phase 2 local proof manifest with `replay.safe_to_replay = false`, replay planner emits `dry_run=true`, `network_io_performed=false`, `execution_allowed=false`, `replay_attempted=0`.
- `--network-scope live` exits non-zero before any network operation.
- Raw request/response bodies are not embedded in `failure_replay_report.json`.

### 4. GREEN: metrics from request-plan run report

Tests:

- For `local-get-post-graphql-runtime-proof/execution_report.json`, metrics report preserves `planned=3`, `executed=3`, `succeeded=3`, `attempts=4`.
- Retry rate is derived from attempts, not claimed as benchmark throughput.
- Latency source is `attempt_records.duration_ms` and sample count is 4.
- Artifact integrity summary matches 12 manifest files.

### 5. GREEN: domain dashboard from original URLs

Tests:

- Dashboard groups the Phase 2 proof under `example.com`, not `127.0.0.1`.
- JSON/CSV/Markdown are all written.
- Status distribution includes HTTP 200 and the retry attempt HTTP 500 if attempt-level records are included; otherwise document final-status-only behavior and test it explicitly.

### 6. GREEN: generated Phase 7 artifact manifest

Tests:

- Generate the proof packet under `artifacts/phase7/local-artifacts-replay-observability/`.
- Hash-check every file listed in `artifact_manifest.json`.
- Assert non-claims are present and false for live/production/destructive/Windows claims.

## Exact gate recommendation

Minimum serial-integration gates:

```bash
python3 -m py_compile \
  scripts/package_artifact_bundle.py \
  scripts/replay_failed_requests.py \
  scripts/extract_run_metrics.py \
  scripts/build_domain_dashboard.py \
  tests/test_phase7_artifacts_replay.py

python3 -B -m unittest tests.test_phase7_artifacts_replay -v

python3 scripts/package_artifact_bundle.py \
  --input-dir artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof \
  --output-dir artifacts/phase7/local-artifacts-replay-observability/bundle \
  --bundle-name phase2-local-request-plan-proof \
  --verify-input-manifest artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json

python3 scripts/replay_failed_requests.py \
  --input artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json \
  --artifact-manifest artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json \
  --output artifacts/phase7/local-artifacts-replay-observability/failure_replay_report.json \
  --dry-run

python3 scripts/extract_run_metrics.py \
  --input artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json \
  --artifact-manifest artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json \
  --output-json artifacts/phase7/local-artifacts-replay-observability/run_metrics.json \
  --output-markdown artifacts/phase7/local-artifacts-replay-observability/run_metrics.md

python3 scripts/build_domain_dashboard.py \
  --metrics artifacts/phase7/local-artifacts-replay-observability/run_metrics.json \
  --replay-report artifacts/phase7/local-artifacts-replay-observability/failure_replay_report.json \
  --output-json artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.json \
  --output-csv artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.csv \
  --output-markdown artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.md

python3 -m json.tool artifacts/phase7/local-artifacts-replay-observability/bundle/bundle_manifest.json >/dev/null
python3 -m json.tool artifacts/phase7/local-artifacts-replay-observability/failure_replay_report.json >/dev/null
python3 -m json.tool artifacts/phase7/local-artifacts-replay-observability/run_metrics.json >/dev/null
python3 -m json.tool artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.json >/dev/null
python3 -m json.tool artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json >/dev/null

python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Artifact integrity gate:

```bash
python3 - <<'PY'
import hashlib, json
from pathlib import Path
repo = Path('/mnt/Personal/Nixe')
manifest_path = repo / 'artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json'
manifest = json.loads(manifest_path.read_text())
items = manifest.get('files') or manifest.get('items') or []
for item in items:
    rel = item['path']
    path = repo / rel
    data = path.read_bytes()
    expected_size = item.get('size_bytes', item.get('bytes'))
    assert expected_size == len(data), rel
    assert item['sha256'] == hashlib.sha256(data).hexdigest(), rel
print(f'phase7 artifact manifest integrity ok files={len(items)}')
PY
```

Live replay refusal gate:

```bash
python3 scripts/replay_failed_requests.py \
  --input artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json \
  --artifact-manifest artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json \
  --network-scope live
# Expected: non-zero exit before network I/O, with live replay forbidden in message/report.
```

Common final gate from the phase README:

```bash
python3 -c "from pathlib import Path; root=Path('/mnt/Personal/Nixe'); [(_ for _ in ()).throw(AssertionError(rel)) for rel in ['.hermes/project-memory.md','docs/mega/tallow-1000x-blocker-register.md','docs/mega/tallow-1000x-capability-matrix.md','docs/mega/tallow-1000x-phase-execution-log.md'] if not (root/rel).exists()]; print('status docs present')"
```

Expected results:

- Python compile gate passes.
- Phase 7 artifact/replay tests pass.
- Bundle manifest verifies Phase 2 input artifact hashes and copied bytes.
- Replay report is dry-run only, performs zero network I/O, and respects `safe_to_replay=false`.
- Metrics and dashboard JSON parse and have stable schemas.
- Phase 7 artifact manifest hash-check passes.
- Phase 1 smoke ladder remains green.
- Final independent QA confirms no live replay, no live external scraping/crawling, no secrets, no destructive purge/delete, no deploy, no paid API/benchmark, and no Windows support claim.

## Rollback plan

If the serial slice fails, rollback is small and should not touch unrelated dirty work:

1. Remove only Phase 7-added Python scripts.
2. Remove `tests/test_phase7_artifacts_replay.py`.
3. Remove only generated Phase 7 artifacts under `artifacts/phase7/local-artifacts-replay-observability/` after confirming they were produced by this slice.
4. Revert only Phase 7 doc additions.
5. Do not reset/clean the repository broadly.
6. Do not modify shared status docs unless independent QA had already accepted the slice; if accepted state must change, add a follow-up blocker/update instead of erasing history.

## Stop conditions / do-not-cross lines

Stop and write a blocker report instead of broadening if closure requires any of these:

- live replay;
- live external scraping/crawling;
- credentials, cookies, auth refs, vault config, or secret material;
- destructive retention purge, data deletion, or data rewrite;
- production compliance/legal approval choices;
- daemon/service installation, cron/systemd enablement, deploys, tags, package publishing, or remote service changes;
- paid API calls or large paid benchmarks;
- Windows/PowerShell support as the canonical Phase 7 path;
- editing outside the allowed scope;
- claiming production incident automation or production observability readiness.

## Non-claims for final Phase 7 wording

This slice must not claim:

- live replay readiness;
- live external scraping/crawling readiness;
- production incident automation;
- production compliance enforcement;
- retention deletion/purge support;
- secrets/vault integration;
- production artifact retention policy approval;
- benchmark superiority or throughput claims;
- deploy/release readiness;
- Windows support.

## Commands run in this Agent 08 pass

Only safe local/read-only shell commands were run. File inspection was also performed with read/search tools. No live replay, scraping, secrets, purge/delete, deploy, or paid API calls were performed.

### 1. Repo preflight/status and platform check

Command:

```bash
pwd && printf '\n-- scoped git status --\n' && git status --short -- scripts/replay_failed_requests.ps1 scripts/extract_run_metrics.ps1 scripts/build_domain_dashboard.ps1 scripts/package_artifact_bundle.ps1 docs/architecture/artifact-bundle.md docs/architecture/launch-report-schema.md docs/operations docs/mega/phase7-artifacts-replay-observability-10agent tests artifacts/phase7 .hermes/project-memory.md && printf '\n-- powershell availability --\n' && (command -v pwsh || true) && (command -v powershell || true) && python3 --version
```

Output:

```text
/mnt/Personal/Nixe

-- scoped git status --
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
?? .hermes/project-memory.md
?? docs/architecture/artifact-bundle.md
?? docs/architecture/launch-report-schema.md
?? docs/mega/phase7-artifacts-replay-observability-10agent/
?? docs/operations/
?? scripts/build_domain_dashboard.ps1
?? scripts/extract_run_metrics.ps1
?? scripts/package_artifact_bundle.ps1
?? scripts/replay_failed_requests.ps1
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

-- powershell availability --
Python 3.11.14
```

Observation: no `pwsh` or `powershell` path was printed; PowerShell scripts were not runnable in this environment.

### 2. Initial inventory command that failed due invalid glob syntax

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
patterns=[
 'scripts/replay_*','scripts/extract_run_metrics.*','scripts/build_domain_dashboard.*','scripts/package_artifact_bundle.*',
 'tests/**artifact**','tests/**replay**','artifacts/phase7/**',
 'artifacts/phase2/request-plan-runs/**/artifact_manifest.json','artifacts/phase4/**/artifact_manifest.json','artifacts/phase5/**/artifact_manifest.json','artifacts/phase6/**/artifact_manifest.json'
]
for pat in patterns:
    matches=sorted([p for p in root.glob(pat) if p.is_file()])
    print(f'{pat}: {len(matches)}')
    for p in matches[:12]:
        print('  '+str(p.relative_to(root)))
PY
```

Output:

```text
scripts/replay_*: 1
  scripts/replay_failed_requests.ps1
scripts/extract_run_metrics.*: 1
  scripts/extract_run_metrics.ps1
scripts/build_domain_dashboard.*: 1
  scripts/build_domain_dashboard.ps1
scripts/package_artifact_bundle.*: 1
  scripts/package_artifact_bundle.ps1
Traceback (most recent call last):
  File "<stdin>", line 9, in <module>
  File "<stdin>", line 9, in <listcomp>
  File "/usr/lib/python3.11/pathlib.py", line 952, in glob
    selector = _make_selector(tuple(pattern_parts), self._flavour)
               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  File "/usr/lib/python3.11/pathlib.py", line 294, in _make_selector
    return cls(pat, child_parts, flavour)
           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  File "/usr/lib/python3.11/pathlib.py", line 335, in __init__
    _Selector.__init__(self, child_parts, flavour)
  File "/usr/lib/python3.11/pathlib.py", line 307, in __init__
    self.successor = _make_selector(child_parts, flavour)
                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  File "/usr/lib/python3.11/pathlib.py", line 289, in _make_selector
    raise ValueError("Invalid pattern: '**' can only be an entire path component")
ValueError: Invalid pattern: '**' can only be an entire path component
```

### 3. Corrected relevant file/artifact inventory

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
def matches_for(pat):
    if pat == 'tests/**artifact**':
        return sorted([p for p in (root/'tests').rglob('*') if p.is_file() and 'artifact' in p.name])
    if pat == 'tests/**replay**':
        return sorted([p for p in (root/'tests').rglob('*') if p.is_file() and 'replay' in p.name])
    return sorted([p for p in root.glob(pat) if p.is_file()])
patterns=[
 'scripts/replay_*','scripts/extract_run_metrics.*','scripts/build_domain_dashboard.*','scripts/package_artifact_bundle.*',
 'tests/**artifact**','tests/**replay**','artifacts/phase7/**',
 'artifacts/phase2/request-plan-runs/**/artifact_manifest.json','artifacts/phase4/**/artifact_manifest.json','artifacts/phase5/**/artifact_manifest.json','artifacts/phase6/**/artifact_manifest.json'
]
for pat in patterns:
    matches=matches_for(pat)
    print(f'{pat}: {len(matches)}')
    for p in matches[:12]:
        print('  '+str(p.relative_to(root)))
PY
```

Output:

```text
scripts/replay_*: 1
  scripts/replay_failed_requests.ps1
scripts/extract_run_metrics.*: 1
  scripts/extract_run_metrics.ps1
scripts/build_domain_dashboard.*: 1
  scripts/build_domain_dashboard.ps1
scripts/package_artifact_bundle.*: 1
  scripts/package_artifact_bundle.ps1
tests/**artifact**: 0
tests/**replay**: 0
artifacts/phase7/**: 0
artifacts/phase2/request-plan-runs/**/artifact_manifest.json: 2
  artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json
artifacts/phase4/**/artifact_manifest.json: 1
  artifacts/phase4/browser-fallback-service-local/artifact_manifest.json
artifacts/phase5/**/artifact_manifest.json: 1
  artifacts/phase5/extraction_rows/artifact_manifest.json
artifacts/phase6/**/artifact_manifest.json: 10
  artifacts/phase6/adaptive-scheduler-local/artifact_manifest.json
  artifacts/phase6/adaptive-scheduler-local/jobs/job_0000_local_status_dde5485177de/artifact_manifest.json
  artifacts/phase6/adaptive-scheduler-local/jobs/job_0001_local_graphql_a73f2242244c/artifact_manifest.json
  artifacts/phase6/adaptive-scheduler-local/jobs/job_0002_local_retry_644b9687eb42/artifact_manifest.json
  artifacts/phase6/blocked-proof/artifact_manifest.json
  artifacts/phase6/dlq-proof/artifact_manifest.json
  artifacts/phase6/dlq-proof/jobs/job_0000_always500_9495b3b59f60/artifact_manifest.json
  artifacts/phase6/resume-proof/artifact_manifest.json
  artifacts/phase6/resume-proof/jobs/job_0000_resume_one_07dbda735754/artifact_manifest.json
  artifacts/phase6/resume-proof/jobs/job_0001_resume_two_070467d74c33/artifact_manifest.json
```

### 4. Prior artifact schema/summary probe

Command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
paths=[
'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json',
'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json',
'artifacts/phase4/browser-fallback-service-local/decision-report.json',
'artifacts/phase4/browser-fallback-service-local/artifact_manifest.json',
'artifacts/phase5/extraction_rows/validation_report.json',
'artifacts/phase5/extraction_rows/artifact_manifest.json',
'artifacts/phase6/adaptive-scheduler-local/queue_run_report.json',
'artifacts/phase6/adaptive-scheduler-local/artifact_manifest.json',
]
for rel in paths:
    p=root/rel
    print(f'-- {rel} --')
    if not p.exists():
        print('missing')
        continue
    try:
        obj=json.loads(p.read_text())
    except Exception as e:
        print(f'invalid_json {type(e).__name__}: {e}')
        continue
    print('schema_version=', obj.get('schema_version'))
    if 'summary' in obj:
        print('summary=', obj.get('summary'))
    if 'aggregate' in obj:
        print('aggregate_keys=', sorted(obj.get('aggregate',{}).keys()))
    files=obj.get('files') or obj.get('items') or []
    if files:
        print('files=', len(files))
PY
```

Output:

```text
-- artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json --
schema_version= tallow.request_plan_run_report.v1
summary= {'attempts': 4, 'blocked': 0, 'duration_ms': 14, 'executed': 3, 'failed': 0, 'planned': 3, 'succeeded': 3, 'unsupported': 0}
-- artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json --
schema_version= tallow.artifact_manifest.v1
files= 12
-- artifacts/phase4/browser-fallback-service-local/decision-report.json --
schema_version= tallow.browser_fallback_decision_report.v1
-- artifacts/phase4/browser-fallback-service-local/artifact_manifest.json --
schema_version= tallow.artifact_manifest.v1
files= 5
-- artifacts/phase5/extraction_rows/validation_report.json --
schema_version= tallow.extraction_row_validation_report.v1
-- artifacts/phase5/extraction_rows/artifact_manifest.json --
schema_version= tallow.artifact_manifest.v1
files= 4
-- artifacts/phase6/adaptive-scheduler-local/queue_run_report.json --
schema_version= tallow.queue.scheduler_run_report.v1
summary= {'attempts': 4, 'blocked': 0, 'completed': 3, 'dead_letter': 0, 'deferred': 0, 'executed': 3, 'planned': 3}
-- artifacts/phase6/adaptive-scheduler-local/artifact_manifest.json --
schema_version= tallow.artifact_manifest.v1
files= 12
```

Important interpretation: Phase 6 artifacts exist, but Phase 6 acceptance is blocked in `.hermes/phase-autopilot.yaml`; the Phase 7 closure slice should use Phase 2/4/5 artifacts as accepted inputs and treat Phase 6 as optional/diagnostic only.
