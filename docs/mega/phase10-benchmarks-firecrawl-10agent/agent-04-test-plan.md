# Agent 04 — Phase 10 TDD test plan and regression design

Phase: `phase10-benchmarks-firecrawl`  
Agent: `agent-04`  
Scope: report-only; no test or script edits performed  
Output: `docs/mega/phase10-benchmarks-firecrawl-10agent/agent-04-test-plan.md`

## Executive summary

Current benchmark coverage has no benchmark-specific Python unittest file, and the benchmark scripts do not yet emit the official protocol artifact set. The next TDD slice should add local/mock/offline tests first, then implement enough validator/generator/comparator tooling to make those tests pass without live crawling, paid APIs, Firecrawl startup, secrets, or Windows-only assumptions.

Recommended first test files:

1. `tests/test_phase10_benchmark_protocol.py` — protocol artifact validator/generator tests.
2. `tests/test_phase10_firecrawl_comparison.py` — offline Tallow-vs-Firecrawl fixture comparator tests.

Recommended first scripts under test:

1. `scripts/benchmark_protocol_validator.py` — validates `config.json`, `raw.jsonl`, `summary.json`, `kpi.csv`, `errors.csv`, `system-metrics.json`, manifest/window/retry/protocol fields, and bootstrap baseline status.
2. `scripts/benchmark_protocol_generator.py` — converts existing run reports or fixture rows into the official artifact set.
3. `scripts/compare_firecrawl_offline.py` — compares normalized local fixture outputs for Tallow and Firecrawl and refuses live/API mode unless a future human-approved flag exists.

These names are proposed for TDD clarity; implementation agents can choose equivalent names if the tests consistently define the CLI contract.

## Evidence inspected

### Official benchmark requirements

`docs/benchmarks/benchmark-protocol.md` requires:

- fixed target manifest: `benchmarks/targets/v1-targets.json`;
- fixed windows: `A` and `B`;
- retry policy: max 3 attempts total, backoff `500ms`, `1500ms`, retryable `timeout`, `429`, `5xx`, non-retryable `401`, `403`, validation failures, malformed config;
- per-attempt JSONL fields including `run_id`, `protocol_version`, `manifest_version`, `window_id`, `timestamp_utc`, `target_id`, `url`, `attempt`, `status_code`, `success`, `duration_ms`, `bytes_received`, `error_class`, `validation_passed`, `worker_id`, `concurrency_level`;
- required run artifacts: `config.json`, `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, `system-metrics.json`;
- regression gates against stable baseline, or explicit `N/A (bootstrap)` when no baseline exists.

`docs/benchmarks/benchmark-corpus.md` adds quality/unit-economics columns: `tier`, `target_class`, `attempts_total`, `success_count`, `success_rate`, `p50_latency_ms`, `p95_latency_ms`, `retries_total`, `retries_per_success`, `cost_total_usd`, and `cost_per_1k_success_usd`.

### Current gaps relevant to TDD

- `scripts/benchmark_batch_http.tl` writes `*_report.json`, `*_responses.csv`, and `*_summary.txt`; it does not contain protocol fields such as `protocol_version`, `manifest_version`, `window_id`, `raw.jsonl`, or `system-metrics.json`.
- `scripts/benchmark_all_sites.ps1` writes aggregate report/uplift artifacts with `bench.report.v1`, `bench.baseline.v1`, and `bench.targets.v1`; it does not contain literal official artifact names `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, or `system-metrics.json`.
- No `tests/*benchmark*.py` files currently exist; unittest discovery for benchmark-pattern tests runs zero tests.
- Firecrawl has offline contract material usable for fixture design (`README.md`, `SELF_HOST.md`, `apps/api/openapi.json`) without starting services. `SELF_HOST.md` explicitly says self-hosted Firecrawl lacks hosted Fire-engine anti-blocking features, which should be recorded in comparison non-claims.

## Existing Python unittest style to preserve

The repo's recent phase tests use:

- stdlib `unittest`, not pytest;
- `subprocess.run([sys.executable, "-B", str(SCRIPT), ...], cwd=ROOT, stdout=PIPE, stderr=PIPE, check=False)` to test CLI behavior;
- `tempfile.TemporaryDirectory()` for isolated fixtures and output directories;
- helper functions `write_json`, `read_json`, `sha256_file`;
- local loopback servers only when network behavior must be proven, bound to `127.0.0.1`;
- explicit schema version checks;
- fail-closed tests for live/network/destructive modes;
- artifact manifest hash checks where artifacts are produced.

Phase 10 tests should match that style and avoid requiring PowerShell in the Python test layer, because this Linux environment has `python3` but no `pwsh`/`powershell` in PATH.

## Proposed TDD suite

### A. `tests/test_phase10_benchmark_protocol.py`

#### Test A1 — CLI help exists for validator and generator

Purpose: establish Linux-native Python tooling surface before implementation.

Candidate assertions:

- `python3 -B scripts/benchmark_protocol_validator.py --help` returns `0` and contains `--run-dir` and `--report-path`.
- `python3 -B scripts/benchmark_protocol_generator.py --help` returns `0` and contains `--raw-jsonl`, `--output-dir`, `--protocol-version`, `--manifest-version`, `--window-id`.

Initial RED expectation: scripts do not exist yet, so subprocess return code is non-zero.

#### Test A2 — valid offline fixture produces required official artifacts

Fixture:

- Create a temp `raw.jsonl` with 3 terminal rows:
  - static success: `status_code=200`, `success=true`, `validation_passed=true`, `error_class=none`;
  - retryable 500 followed by terminal success for same target, attempts `1`, `2`;
  - validation failure row with `success=false`, `validation_passed=false`, `error_class=validation`.
- Use only `https://example.test/...` or `http://127.0.0.1/...` strings as data; do not request them.
- Create a minimal `config.json` with protocol `1.0`, manifest `v1`, window `A`, concurrency `50`, retry policy max attempts `3`, and local/mock non-claims.
- Create minimal `system-metrics.json` with deterministic fake telemetry: `rss_peak_mb`, `rss_p95_mb`, `cpu_seconds`, `host_fingerprint` marked `fixture`.

Candidate command under test:

```bash
python3 -B scripts/benchmark_protocol_generator.py \
  --raw-jsonl /tmp/.../raw-input.jsonl \
  --output-dir /tmp/.../official-run \
  --protocol-version 1.0 \
  --manifest-version v1 \
  --window-id A \
  --concurrency-level 50 \
  --network-scope offline-fixture
```

Candidate assertions:

- returns `0`;
- output directory contains exactly or at least the required official artifact names:
  - `config.json`
  - `summary.json`
  - `kpi.csv`
  - `errors.csv`
  - `raw.jsonl`
  - `system-metrics.json`
- `summary.json.schema_version == "tallow.benchmark.summary.v1"`;
- `summary.json.protocol_version == "1.0"`;
- `summary.json.manifest_version == "v1"`;
- `summary.json.window_id == "A"`;
- `summary.json.network_scope == "offline-fixture"`;
- `summary.json.non_claims.no_live_external_scraping == true`;
- `summary.json.non_claims.no_firecrawl_service_started == true`;
- `summary.json.non_claims.no_paid_api_used == true`;
- `kpi.csv` includes `success_rate`, `validation_pass_rate`, `p50_latency_ms`, `p95_latency_ms`, `throughput_req_s`, `retries_total`, `cost_per_1k_success_usd`;
- `errors.csv` includes error classes and counts;
- every generated `raw.jsonl` row has all fields required by `benchmark-protocol.md`.

Initial RED expectation: generator is missing and current benchmark scripts do not emit the required official artifact set.

#### Test A3 — validator accepts complete official local/mock run

Purpose: prove BLK-013 closure shape.

Fixture: use the artifact directory generated in A2, or build it directly in the test.

Candidate command under test:

```bash
python3 -B scripts/benchmark_protocol_validator.py \
  --run-dir /tmp/.../official-run \
  --report-path /tmp/.../validation-report.json
```

Candidate assertions:

- returns `0`;
- report exists with `schema_version == "tallow.benchmark.protocol_validation.v1"`;
- `passed == true`;
- `required_artifacts.present` contains all six official files;
- `raw_rows.rows_total == 3` or expected fixture terminal count;
- `protocol_alignment.retry_policy_matches == true`;
- `protocol_alignment.window_valid == true`;
- `protocol_alignment.concurrency_level_valid == true`;
- `regression_gate.status == "N/A (bootstrap)"` when no baseline is provided;
- report itself does not claim performance superiority.

#### Test A4 — validator fails closed on missing official artifacts

Purpose: prevent old report-only artifacts from satisfying protocol validation.

Fixture:

- temp dir with only `benchmark_batch_http_report.json`, `benchmark_batch_http_responses.csv`, `benchmark_batch_http_summary.txt`.

Candidate assertions:

- validator returns `2`;
- report lists missing `config.json`, `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, `system-metrics.json`;
- stderr/stdout includes `missing required benchmark artifacts` or equivalent;
- no live/network work performed.

#### Test A5 — validator rejects row schema drift and retry-policy violations

Fixture mutations:

- missing `protocol_version` or `window_id`;
- `attempt=4` for one target;
- `error_class="captcha"` not in official set unless protocol is updated;
- `status_code=403` with retry attempt greater than 1;
- mixed `manifest_version` values in one run.

Candidate assertions:

- return `2`;
- report `passed == false`;
- violations identify exact row index and field path;
- no secret/body payload leakage in violation messages.

#### Test A6 — quality metrics are computed from extraction validation, not launcher completion

Purpose: address BLK-014 directly.

Fixture:

- `raw.jsonl` has all HTTP statuses `200`, but one row has `validation_passed=false` and `error_class=validation`.

Candidate assertions:

- `summary.success_rate` may be high, but `summary.validation_pass_rate` is lower;
- validator/generator marks quality gate as not passable if validation pass rate is below configured threshold;
- report wording distinguishes transport success from extraction quality.

#### Test A7 — baseline comparison gates use same window/concurrency only

Fixture:

- current run: `window_id=A`, `concurrency_level=50`;
- baseline with rows for `A/50`, `B/50`, and `A/100`.

Candidate assertions:

- comparison uses only `A/50` baseline for primary claim;
- if only `B/50` exists, gate status is `N/A (no comparable baseline)` rather than pass/fail;
- throughput regression `>10%`, p95 increase `>15%`, success absolute drop `>1.0pp`, validation absolute drop `>0.5pp`, and stability CV `>0.12` fail closed.

### B. `tests/test_phase10_firecrawl_comparison.py`

#### Test B1 — CLI help exists and defaults to offline mode

Candidate command:

```bash
python3 -B scripts/compare_firecrawl_offline.py --help
```

Candidate assertions:

- return `0`;
- help includes `--tallow-run-dir`, `--firecrawl-fixture-dir`, `--output-dir`;
- help documents offline/mock mode and live mode refusal.

Initial RED expectation: comparator script is missing.

#### Test B2 — normalize Firecrawl scrape fixture and Tallow artifact into common comparison rows

Fixture strategy:

- `tests/fixtures/phase10/firecrawl/scrape-basic.json`:
  - shape inspired by Firecrawl `/scrape`: `{ "success": true, "data": { "markdown": "# Product A...", "html": "...", "metadata": { "sourceURL": "https://example.test/a" } } }`.
- `tests/fixtures/phase10/tallow/raw.jsonl` and `summary.json`:
  - one equivalent target row with extracted markdown/text and validation evidence.
- Both fixtures are local static files; no service startup and no HTTP requests.

Candidate assertions:

- comparator returns `0`;
- `comparison_report.json.schema_version == "tallow.firecrawl_comparison.v1"`;
- `comparison_mode == "offline_fixture"`;
- `providers.tallow.source == "local_artifact"`;
- `providers.firecrawl.source == "offline_fixture"`;
- report includes per-target normalized fields:
  - `target_id`
  - `url`
  - `provider`
  - `success`
  - `validation_passed`
  - `content_chars`
  - `markdown_chars`
  - `structured_fields_present`
  - `error_class`
- report includes `non_claims.no_live_firecrawl_api == true`, `no_firecrawl_service_started == true`, `no_paid_api_used == true`, `not_hosted_fire_engine_comparison == true`.

#### Test B3 — Firecrawl fixture failures are compared truthfully

Fixture:

- Firecrawl fixture with `success=false`, error `429` or `Payment required`.
- Tallow fixture with local success.

Candidate assertions:

- comparator does not discard Firecrawl failure;
- comparison includes `provider_result_status` for both providers;
- summary shows provider-specific success/validation counts;
- report does not claim Tallow superiority unless configured with a real approved benchmark mode; offline fixture mode should say `claim_status="fixture_only_no_performance_claim"`.

#### Test B4 — comparator refuses live URLs, API keys, and Firecrawl service startup

Candidate invocations:

```bash
python3 -B scripts/compare_firecrawl_offline.py \
  --tallow-run-dir /tmp/tallow \
  --firecrawl-base-url https://api.firecrawl.dev \
  --output-dir /tmp/out
```

```bash
python3 -B scripts/compare_firecrawl_offline.py \
  --tallow-run-dir /tmp/tallow \
  --firecrawl-fixture-dir /tmp/firecrawl \
  --firecrawl-api-key fc-test-secret \
  --output-dir /tmp/out
```

Candidate assertions:

- return `2`;
- error says live Firecrawl/API mode requires human approval;
- raw API key string is not echoed to stdout/stderr/report;
- `non_claims.no_paid_api_used == true` remains present if a report is written.

#### Test B5 — self-hosted limitation is recorded in local comparison

Purpose: prevent apples-to-oranges claims.

Fixture/config:

- comparison config declares `firecrawl_mode="self_hosted_fixture"`.

Candidate assertions:

- report includes limitation note from `SELF_HOST.md`: self-hosted instances do not have hosted Fire-engine anti-blocking features;
- `claim_boundaries.firecrawl_self_hosted_not_hosted_cloud == true`;
- `claim_boundaries.no_anti_blocking_parity_claim == true`.

## Fixture layout proposal

Keep fixtures small, deterministic, and purely local:

```text
tests/fixtures/phase10/
  benchmark-protocol/
    valid-raw.jsonl
    invalid-missing-window.raw.jsonl
    invalid-retry-policy.raw.jsonl
    config.valid.json
    system-metrics.fixture.json
    baseline.same-window-concurrency.json
    baseline.mismatched-window.json
  firecrawl-comparison/
    firecrawl-scrape-success.json
    firecrawl-scrape-429.json
    firecrawl-extract-success.json
    tallow-official-run/
      config.json
      summary.json
      kpi.csv
      errors.csv
      raw.jsonl
      system-metrics.json
```

Rules for all fixtures:

- Use `example.test`, `example.invalid`, or `127.0.0.1` as strings only.
- No real API keys; if secret-like canaries are needed, assert they are redacted.
- Tiny payloads only; enough rows to exercise success, validation failure, retry, 4xx, 5xx, and timeout classes.
- Do not include screenshots, HAR, credentials, personal data, or live target content.
- Sort JSON keys and end files with newline for stable hashing.

## RED candidate commands

Run these immediately after adding the tests, before implementation. They should fail because the validator/generator/comparator scripts and fixtures do not exist yet.

```bash
cd /mnt/Personal/Nixe
python3 -m unittest tests.test_phase10_benchmark_protocol -v
python3 -m unittest tests.test_phase10_firecrawl_comparison -v
python3 -m unittest discover -s tests -p '*benchmark*.py' -v
```

Expected RED failure shape:

- `FileNotFoundError` or non-zero subprocess result for `scripts/benchmark_protocol_validator.py` / `scripts/benchmark_protocol_generator.py` / `scripts/compare_firecrawl_offline.py`;
- assertion failures for missing official artifact names if implementation tries to validate old `*_report.json`-only outputs.

## GREEN candidate commands

After implementation, use only local/mock/offline commands:

```bash
cd /mnt/Personal/Nixe
python3 -m unittest tests.test_phase10_benchmark_protocol -v
python3 -m unittest tests.test_phase10_firecrawl_comparison -v
python3 -m unittest discover -s tests -p '*benchmark*.py' -v
python3 scripts/benchmark_protocol_validator.py \
  --run-dir tests/fixtures/phase10/firecrawl-comparison/tallow-official-run \
  --report-path artifacts/phase10/protocol-validation-smoke.json
python3 scripts/compare_firecrawl_offline.py \
  --tallow-run-dir tests/fixtures/phase10/firecrawl-comparison/tallow-official-run \
  --firecrawl-fixture-dir tests/fixtures/phase10/firecrawl-comparison \
  --output-dir artifacts/phase10/firecrawl-offline-comparison-smoke
```

Optional final integration gate, if Phase 10 acceptance is attempted:

```bash
cd /mnt/Personal/Nixe
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Do not add PowerShell-dependent Python tests unless guarded/skipped by platform and shell availability; the current Linux environment does not have `pwsh`/`powershell` in PATH.

## Regression design by blocker

### BLK-013 — benchmark scripts/protocol mismatch

Regression tests should fail unless official artifacts exist and validate:

- `config.json` records protocol, manifest, window, concurrency, retry policy, environment lock, and non-claims.
- `raw.jsonl` rows conform exactly to protocol fields.
- `summary.json` and `kpi.csv` derive metrics from `raw.jsonl` rather than independent ad hoc summaries.
- `errors.csv` derives error counts by class.
- `system-metrics.json` exists even in fixture mode, clearly marked as fixture/local telemetry.

### BLK-014 — launcher completion vs extraction quality

Regression tests should distinguish:

- request/launcher completion;
- HTTP success;
- extraction/validation pass;
- structured field completeness;
- cost proxy per valid result.

A run with 100% HTTP `200` and 0% `validation_passed` must be a quality failure, not a benchmark pass.

### BLK-016 — missing Firecrawl comparison harness

Regression tests should enforce an apples-to-apples offline comparator:

- both providers normalized into the same per-target schema;
- Firecrawl fixture source and mode recorded;
- self-hosted vs hosted/cloud limitations recorded;
- live API, API key, service startup, and paid paths fail closed by default;
- offline fixture comparisons never produce performance/superiority claims.

## Exact commands run by agent-04

### Command 1

```bash
pwd && git status --short
```

Captured output began:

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
...
```

The tool output was truncated after 10,001 characters out of approximately 60,001 total characters due the pre-existing dirty worktree. I did not modify or revert unrelated files.

### Command 2

```bash
python3 -c "from pathlib import Path
for root in ['docs/benchmarks','scripts','tests']:
    pats=['*benchmark*'] if root!='scripts' else ['benchmark_*','compare_*']
    out=[]
    for p in pats:
        out.extend(Path(root).glob(p))
    print(root)
    for path in sorted(set(out)):
        print('  '+str(path))"
```

Output:

```text
docs/benchmarks
  docs/benchmarks/benchmark-corpus.md
  docs/benchmarks/benchmark-protocol.md
  docs/benchmarks/copy-benchmark-protocol.md
scripts
  scripts/benchmark_all_sites.ps1
  scripts/benchmark_batch_http.tl
  scripts/benchmark_compiler_parser.ps1
  scripts/benchmark_copy_engine.ps1
  scripts/benchmark_scaling_s0s1.ps1
tests
```

### Command 3

```bash
python3 -c "from pathlib import Path
for root in ['docs/benchmarks','scripts','tests']:
    out=list(Path(root).glob('*benchmark*'))
    if root=='scripts': out += list(Path(root).glob('compare_*'))
    print(root)
    for path in sorted(set(out)):
        print('  '+str(path))"
```

Output:

```text
docs/benchmarks
  docs/benchmarks/benchmark-corpus.md
  docs/benchmarks/benchmark-protocol.md
  docs/benchmarks/copy-benchmark-protocol.md
scripts
  scripts/benchmark_all_sites.ps1
  scripts/benchmark_batch_http.tl
  scripts/benchmark_compiler_parser.ps1
  scripts/benchmark_copy_engine.ps1
  scripts/benchmark_scaling_s0s1.ps1
  scripts/generate_copy_benchmark_dataset.ps1
  scripts/run_baseline_benchmark_500.ps1
tests
```

### Command 4

```bash
python3 -m unittest discover -s tests -p '*benchmark*.py' -v
```

Output:

```text
----------------------------------------------------------------------
Ran 0 tests in 0.000s

OK
```

### Command 5

```bash
python3 -c "from pathlib import Path
checks=[
('docs/benchmarks/benchmark-protocol.md',['summary.json','kpi.csv','errors.csv','raw.jsonl','system-metrics.json','protocol_version','manifest_version','window_id','concurrency_level']),
('scripts/benchmark_batch_http.tl',['_report.json','_responses.csv','_summary.txt','protocol_version','manifest_version','window_id','raw.jsonl','system-metrics.json']),
('scripts/benchmark_all_sites.ps1',['bench.report.v1','bench.baseline.v1','bench.targets.v1','benchmark_all_sites_report.json','benchmark_all_sites_uplift.csv','summary.json','kpi.csv','errors.csv','raw.jsonl','system-metrics.json']),
('firecrawl-self-hosted/apps/api/openapi.json',['/scrape','/batch/scrape','/crawl','/map','/extract'])]
for path, needles in checks:
    text=Path(path).read_text(encoding='utf-8',errors='replace')
    print(path)
    for needle in needles:
        print(f'  {needle}: {needle in text}')"
```

Output:

```text
docs/benchmarks/benchmark-protocol.md
  summary.json: True
  kpi.csv: True
  errors.csv: True
  raw.jsonl: True
  system-metrics.json: True
  protocol_version: True
  manifest_version: True
  window_id: True
  concurrency_level: True
scripts/benchmark_batch_http.tl
  _report.json: True
  _responses.csv: True
  _summary.txt: True
  protocol_version: False
  manifest_version: False
  window_id: False
  raw.jsonl: False
  system-metrics.json: False
scripts/benchmark_all_sites.ps1
  bench.report.v1: True
  bench.baseline.v1: True
  bench.targets.v1: True
  benchmark_all_sites_report.json: True
  benchmark_all_sites_uplift.csv: True
  summary.json: False
  kpi.csv: False
  errors.csv: False
  raw.jsonl: False
  system-metrics.json: False
firecrawl-self-hosted/apps/api/openapi.json
  /scrape: True
  /batch/scrape: True
  /crawl: True
  /map: True
  /extract: True
```

### Command 6

```bash
python3 -c "from pathlib import Path
for path in sorted(Path('tests').glob('test_phase*.py')):
    text=path.read_text(encoding='utf-8',errors='replace')
    count=text.count('def test_')
    uses_unittest='import unittest' in text
    uses_subprocess='subprocess.run' in text
    uses_tempfile='TemporaryDirectory' in text
    print(f'{path}: tests={count} unittest={uses_unittest} subprocess={uses_subprocess} tempfile={uses_tempfile}')"
```

Output:

```text
tests/test_phase2_request_plan_builder.py: tests=4 unittest=True subprocess=True tempfile=True
tests/test_phase2_request_plan_runner.py: tests=9 unittest=True subprocess=True tempfile=True
tests/test_phase2_stdlib_surface_manifest.py: tests=3 unittest=True subprocess=True tempfile=True
tests/test_phase5_extraction_rows.py: tests=4 unittest=True subprocess=True tempfile=True
tests/test_phase6_queue_scheduler.py: tests=7 unittest=True subprocess=True tempfile=True
tests/test_phase7_artifacts_replay.py: tests=4 unittest=True subprocess=True tempfile=True
tests/test_phase9_compliance_gate.py: tests=4 unittest=True subprocess=True tempfile=True
```

### Command 7

```bash
command -v pwsh || true; command -v powershell || true; command -v python3 || true
```

Output:

```text
/home/aamir/.hermes/hermes-agent/venv/bin/python3
```

### Command 8

```bash
git status --short docs/mega/phase10-benchmarks-firecrawl-10agent/agent-04-test-plan.md
```

Output:

```text
?? docs/mega/phase10-benchmarks-firecrawl-10agent/agent-04-test-plan.md
```

## Files modified

Only this report file was created/modified by agent-04:

- `docs/mega/phase10-benchmarks-firecrawl-10agent/agent-04-test-plan.md`
