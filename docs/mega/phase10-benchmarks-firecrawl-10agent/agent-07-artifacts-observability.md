# Agent 07 — Artifacts, Metrics, Observability Audit

Phase: `phase10-benchmarks-firecrawl`  
Role: artifacts, metrics, observability audit  
Scope: report-only; no live scraping/crawling, no Firecrawl startup, no paid APIs, no artifact generation.  
Assigned output: `docs/mega/phase10-benchmarks-firecrawl-10agent/agent-07-artifacts-observability.md`

## Executive summary

The official benchmark protocol requires each official run to emit `config.json`, `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, and `system-metrics.json` under `artifacts/benchmarks/{yyyy-mm}/{run_id}/`. The current repo has the protocol docs and older benchmark tooling, but no `artifacts/phase10` or `artifacts/benchmarks` bundle exists yet. Existing benchmark scripts do **not** currently emit the official artifact names or row schema as a complete bundle.

Phase 7 provides the strongest local pattern for integrity and observability: `artifact_manifest.json`, `bundle_manifest.json`, hash-checked file entries, redaction status, retention, replay safety flags, run metrics, domain dashboard, dry-run replay report, and command log. Phase 9 adds a useful `manifest_hash_verification.json` pattern that should be carried into Phase 10.

Main audit conclusion: Phase 10 should define a benchmark artifact bundle contract that wraps the protocol-minimum files with a manifest, hash verification report, command log, and human-readable report. It should also enforce metrics invariants that derive every KPI from `raw.jsonl` and `system-metrics.json`, preventing BLK-014-style evidence that proves launcher completion without proving extraction quality.

## Protocol artifact contract observed

From `docs/benchmarks/benchmark-protocol.md`:

- Output row schema is JSONL with fields including `run_id`, `protocol_version`, `manifest_version`, `window_id`, `timestamp_utc`, `target_id`, `url`, `attempt`, `status_code`, `success`, `duration_ms`, `bytes_received`, `error_class`, `validation_passed`, `worker_id`, and `concurrency_level`.
- Required aggregates per run are `summary.json`, `kpi.csv`, and `errors.csv`.
- Minimum artifact set is:
  - `config.json`
  - `summary.json`
  - `kpi.csv`
  - `errors.csv`
  - `raw.jsonl`
  - `system-metrics.json`
- Official runs must cover concurrency levels `50`, `100`, `250`, `500`; windows `A`, `B`; and three repetitions per cell.
- Resource metrics include `rss_peak_mb`, `rss_p95_mb`, and `cpu_seconds / 1000 successful requests`.

## Current artifact/tooling state

### Existing Phase 10 artifacts

No Phase 10 artifact root exists yet:

- `artifacts/phase10`: missing
- `artifacts/benchmarks`: missing

Therefore, there is currently no local/mock/offline bundle containing the required Phase 10 files.

### Current benchmark scripts vs official names

Observed fixed output names in current benchmark-related scripts:

- `scripts/benchmark_all_sites.ps1` emits per-run:
  - `<prefix>_report.json`
  - `<prefix>_responses.csv`
  - `<prefix>_summary.txt`
- `scripts/benchmark_all_sites.ps1` emits aggregate:
  - `benchmark_all_sites_report.json`
  - `benchmark_all_sites_report.md`
  - `benchmark_all_sites_uplift.csv`
- `scripts/run_baseline_benchmark_500.ps1` emits:
  - `baseline_benchmark_summary.json`
  - `<launch_root_name>_benchmark_summary.json`
- `scripts/extract_run_metrics.py` emits caller-selected `run_metrics.json` / `run_metrics.md`, but not official Phase 10 `summary.json` / `kpi.csv` / `errors.csv` / `system-metrics.json`.
- `scripts/package_artifact_bundle.py` emits `bundle_manifest.json` and optional `artifact_manifest.json`, but is Phase 7-specific in defaults and metadata.

This leaves BLK-013 open from the artifact perspective: protocol and benchmark scripts are not aligned on required output file names, per-attempt raw JSONL schema, matrix coverage, or system metrics.

## Phase 7 / Phase 9 artifact patterns to reuse

### Phase 7 integrity pattern

`artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json` uses schema `tallow.artifact_manifest.v1` and records:

- `artifact_id`, `launch_id`, `run_id`
- generated timestamp
- file list with `path`, `artifact_class`, `exists`, `size_bytes`, `sha256`, `redaction_status`
- `redaction` status/policy/notes
- `retention` days and delete-after timestamp
- `replay.safe_to_replay=false`, `requires_approval=true`

Hash verification of the Phase 7 manifest entries passed locally during this audit.

### Phase 7 observability pattern

Phase 7 artifacts include:

- `run_metrics.json` / `.md` with success rate, retry rate, method/status/error counts, p95 latency, and explicit non-claims.
- `domain_dashboard.json` / `.csv` for domain-level rollups.
- `failure_replay_report.json` defaulting to dry-run and no network I/O.
- `command-log.txt` for reproducibility.
- `bundle_manifest.json` that copies a source run and validates source-vs-bundled hashes.

### Phase 9 hash verification pattern

`artifacts/phase9/local-no-secret-compliance-proof/manifest_hash_verification.json` is a useful extra artifact. It records the same file entries and a top-level `passed: true`. Phase 10 should include a benchmark equivalent, e.g. `manifest_hash_verification.json` with schema `tallow.phase10_benchmark_manifest_hash_verification.v1`.

## Recommended Phase 10 artifact bundle

For each local/mock/offline benchmark run directory, use:

`artifacts/phase10/{run_id}/`

Required protocol files:

1. `config.json`
2. `summary.json`
3. `kpi.csv`
4. `errors.csv`
5. `raw.jsonl`
6. `system-metrics.json`

Recommended integrity/reporting files:

7. `artifact_manifest.json`
8. `manifest_hash_verification.json`
9. `command-log.txt`
10. `report.md`
11. Optional `bundle_manifest.json` if files are copied into a release/evidence bundle.

Recommended `artifact_manifest.json` additions beyond Phase 7:

- `schema_version: "tallow.benchmark_artifact_manifest.v1"`
- `benchmark.protocol_version`
- `benchmark.manifest_version`
- `benchmark.mode: local_mock|offline|approved_live`
- `benchmark.non_claims`, including no live scraping when applicable
- `environment.commit_sha`, `runtime_binary_version`, `os_version`, `host_sku`, `network_scope`
- `matrix.window_id`, `concurrency_level`, `repetition`, and `run_id`
- `inputs.target_manifest_path` and SHA-256
- `files[]` entries for all required protocol files plus logs/reports
- `derived_from` references showing that `summary.json`, `kpi.csv`, and `errors.csv` were derived from `raw.jsonl` and `system-metrics.json`

## Recommended metrics invariants

These invariants should be enforced by a local/offline validator before any Phase 10 artifact is accepted.

### File presence and integrity

- All six protocol-required files exist and are non-empty unless explicitly allowed by protocol (`errors.csv` may contain only header if no errors).
- Every manifest entry has `exists=true`, correct `size_bytes`, and a SHA-256 matching file contents.
- `manifest_hash_verification.json.passed == true` only if every listed hash matches.
- `command-log.txt` includes exact command, cwd, exit code, start/end timestamps, and non-claim flags.

### `raw.jsonl` row invariants

- Every line parses as JSON and has the official required fields.
- `run_id`, `protocol_version`, `manifest_version`, `window_id`, and `concurrency_level` are consistent with `config.json` and manifest metadata.
- `window_id` is only `A` or `B` for official matrix cells; local/mock runs must mark calibration/offline mode if not run in approved windows.
- `concurrency_level` is in `{50,100,250,500}` for official protocol runs; smoke/mock values must not be reported as official matrix coverage.
- `attempt` is integer `1..3`; no target exceeds the protocol retry budget of one initial attempt plus two retries.
- `duration_ms >= 0`, `bytes_received >= 0`.
- `error_class` is one of the protocol enums (`none`, `timeout`, `http_4xx`, `http_5xx`, `validation`, `other`) or the protocol must be version-bumped if adding `http_429` separately.
- `success=true` implies `error_class=none`, a 2xx-compatible `status_code`, and `validation_passed=true` unless explicitly documenting transport success vs validation failure as separate fields.
- Non-retryable statuses (`401`, `403`, validation-failed payloads, malformed config) must not show retry attempts beyond `1`.

### `summary.json` invariants

- Total raw rows equals summary attempt count.
- Terminal target count equals unique `target_id` terminal outcomes, not merely launcher starts.
- `success_count` equals count of terminal successful target outcomes.
- `success_rate` equals `success_count / terminal_target_count` or the documented denominator; denominator must be explicit.
- Validation pass rate equals validated successes divided by successful terminal outcomes.
- Any calibration/bootstrap run has regression gates marked `N/A`, not `PASS`.
- Summary includes `mode` and non-claims so local/mock evidence cannot be read as live Firecrawl or production scraper performance.

### `kpi.csv` invariants

- Rows are keyed by `run_id`, `window_id`, `concurrency_level`, and `repetition`.
- Official coverage has 24 cells (`4 concurrency x 2 windows x 3 repetitions`); local/mock subsets must report missing official cells.
- P50/P95 latency are derived from successful request `duration_ms` samples only, with `p95 >= p50 >= 0`.
- Throughput equals completed attempts or terminal targets divided by measured wall-clock seconds; the denominator must be recorded and not inferred from a deterministic model unless marked `mock`.
- Stability coefficient of variation for throughput is computed across the three repetitions per same window/concurrency cell.
- Cost metrics must state whether cost is estimated, self-hosted infra proxy, or vendor credit model.

### `errors.csv` invariants

- Error counts by class sum to failed terminal outcomes, or to failed attempts if the file explicitly says attempt-level denominator.
- Retryable error classes (`timeout`, `http_5xx`, `429` if represented) reconcile with retry attempt counts in `raw.jsonl`.
- `http_4xx` non-retryable errors are separated from validation errors if possible.
- Each row includes `error_class`, `count`, `rate`, `retryable`, and `top_target_ids` or equivalent drilldown.

### `system-metrics.json` invariants

- Collection window covers benchmark start/end timestamps.
- `rss_peak_mb >= rss_p95_mb >= 0`.
- `cpu_seconds >= 0` and `cpu_seconds_per_1000_successes == cpu_seconds / max(success_count, 1) * 1000`.
- CPU/memory source is identified (`psutil`, `/proc`, container stats, OS sampler, etc.).
- Host/environment metadata matches protocol environment lock requirements: commit SHA, runtime binary version, OS, CPU/RAM, network/proxy policy.
- If metrics are unavailable in local/mock mode, file must still exist with `status: unavailable`, reason, and gates marked `N/A` rather than silently omitted.

## Firecrawl comparison observability notes

Firecrawl self-hosted contains an Artillery load-test config and historical Artillery JSON. That evidence is useful for understanding Firecrawl-style counters (`http.requests`, `http.codes.*`, response-time p50/p95/p99), but it is not apples-to-apples with the Tallow protocol because:

- It targets a staging URL and includes `Authorization: Bearer YOUR_API_KEY` placeholder.
- It uses Artillery phases/rates instead of the official 50/100/250/500 concurrency matrix.
- It reports aggregate Artillery histograms/counters, not the official per-attempt `raw.jsonl` schema.
- It does not include the Phase 10 artifact bundle files, manifest, or system metrics JSON in the required form.
- Historical load-test markdown embeds resource observations/screenshots, but not machine-readable `system-metrics.json`.

For BLK-016 closure, a Firecrawl comparison harness should normalize Firecrawl results into the same `raw.jsonl`, `summary.json`, `kpi.csv`, `errors.csv`, and `system-metrics.json` contract, clearly marking `provider=firecrawl-self-hosted|firecrawl-hosted|tallow` and `mode=offline|approved_live`. No current audited artifact does that.

## Blocker impact

- `BLK-013` remains open: current benchmark scripts/docs do not yet produce or validate the official artifact bundle and schema end-to-end.
- `BLK-014` remains open: current scripts can prove request/launcher summaries, but Phase 10 still needs raw row validation and extraction/validation pass evidence derived from `raw.jsonl`.
- `BLK-016` remains open: Firecrawl has separate load-test artifacts, but no normalized, apples-to-apples Tallow vs Firecrawl artifact bundle exists.

## Recommended smallest artifact closure slice

For the first truthful Phase 10 offline/local proof:

1. Create a tiny local/mock benchmark input with no external network.
2. Emit one run directory under `artifacts/phase10/{run_id}/` containing all six protocol-required files.
3. Emit `artifact_manifest.json`, `manifest_hash_verification.json`, `command-log.txt`, and `report.md`.
4. Add/extend a validator test that checks all invariants above against the fixture run directory.
5. Ensure report wording says `CALIBRATION` / `LOCAL MOCK` and explicitly does not claim live scraping, Firecrawl readiness, paid API parity, or production benchmark results.

## Commands and outputs

### Command: concise existence audit

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
paths=[
 'docs/benchmarks/benchmark-protocol.md',
 'docs/benchmarks/benchmark-corpus.md',
 'docs/benchmarks/monthly-report-template.md',
 'scripts/benchmark_all_sites.ps1',
 'scripts/run_baseline_benchmark_500.ps1',
 'scripts/extract_run_metrics.py',
 'scripts/package_artifact_bundle.py',
 'tests/test_phase7_artifacts_replay.py',
 'artifacts/phase10',
 'artifacts/benchmarks',
 'artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json',
 'firecrawl-self-hosted/apps/test-suite/load-test.yml',
 'firecrawl-self-hosted/apps/test-suite/load-test-results/tests-1-5/assets/test-run-report.json',
]
for rel in paths:
    p=root/rel
    print(f'{rel}: exists={p.exists()} type={"dir" if p.is_dir() else "file" if p.is_file() else "missing"}')
PY
```

Output:

```text
docs/benchmarks/benchmark-protocol.md: exists=True type=file
docs/benchmarks/benchmark-corpus.md: exists=True type=file
docs/benchmarks/monthly-report-template.md: exists=True type=file
scripts/benchmark_all_sites.ps1: exists=True type=file
scripts/run_baseline_benchmark_500.ps1: exists=True type=file
scripts/extract_run_metrics.py: exists=True type=file
scripts/package_artifact_bundle.py: exists=True type=file
tests/test_phase7_artifacts_replay.py: exists=True type=file
artifacts/phase10: exists=False type=missing
artifacts/benchmarks: exists=False type=missing
artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json: exists=True type=file
firecrawl-self-hosted/apps/test-suite/load-test.yml: exists=True type=file
firecrawl-self-hosted/apps/test-suite/load-test-results/tests-1-5/assets/test-run-report.json: exists=True type=file
```

### Command: required artifact-name search in current scripts

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
need=['summary.json','kpi.csv','errors.csv','raw.jsonl','system-metrics.json','config.json','artifact_manifest.json','manifest_hash_verification.json']
for rel in ['scripts/benchmark_all_sites.ps1','scripts/run_baseline_benchmark_500.ps1','scripts/extract_run_metrics.py','scripts/package_artifact_bundle.py','scripts/extract_run_metrics.ps1','scripts/package_artifact_bundle.ps1']:
    text=(root/rel).read_text(encoding='utf-8', errors='ignore')
    hits=[n for n in need if n in text]
    print(f'{rel}: required-name-hits={hits if hits else "NONE"}')
PY
```

Output:

```text
scripts/benchmark_all_sites.ps1: required-name-hits=NONE
scripts/run_baseline_benchmark_500.ps1: required-name-hits=['summary.json']
scripts/extract_run_metrics.py: required-name-hits=NONE
scripts/package_artifact_bundle.py: required-name-hits=NONE
scripts/extract_run_metrics.ps1: required-name-hits=NONE
scripts/package_artifact_bundle.ps1: required-name-hits=['summary.json', 'artifact_manifest.json']
```

### Command: current script output names

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
for rel in ['scripts/benchmark_all_sites.ps1','scripts/run_baseline_benchmark_500.ps1','scripts/extract_run_metrics.py','scripts/package_artifact_bundle.py']:
    text=(root/rel).read_text(encoding='utf-8', errors='ignore').splitlines()
    print('\n##', rel)
    for i,line in enumerate(text,1):
        if any(tok in line for tok in ['_report.json','_responses.csv','_summary.txt','baseline_benchmark_summary.json','bundle_manifest.json','artifact_manifest.json','run_metrics.json','run_metrics.md','summary.json','kpi.csv','errors.csv','raw.jsonl','system-metrics.json']):
            print(f'{i}: {line.strip()}')
PY
```

Output:

```text
## scripts/benchmark_all_sites.ps1
325: $reportJsonPath = Join-Path $RunDir ($OutputPrefix + "_report.json")
326: $reportCsvPath = Join-Path $RunDir ($OutputPrefix + "_responses.csv")
327: $reportSummaryPath = Join-Path $RunDir ($OutputPrefix + "_summary.txt")
579: $reportJsonPath = Join-Path $RunDir ($OutputPrefix + "_report.json")
580: $reportCsvPath = Join-Path $RunDir ($OutputPrefix + "_responses.csv")
581: $reportSummaryPath = Join-Path $RunDir ($OutputPrefix + "_summary.txt")
1184: $aggregateJsonPath = Join-Path $reportRootPath "benchmark_all_sites_report.json"

## scripts/run_baseline_benchmark_500.ps1
99: $candidate = Get-ChildItem -LiteralPath $BenchmarkRoot -Recurse -File -Filter 'launch_report.json' -ErrorAction SilentlyContinue |
104: throw "No launch_report.json found under benchmark root: $BenchmarkRoot"
123: $stableSummaryPath = Join-Path -Path $benchmarkRoot -ChildPath 'baseline_benchmark_summary.json'
207: $siblingSummaryPath = Join-Path -Path $launchRootParent -ChildPath ("{0}_benchmark_summary.json" -f $launchRootName)

## scripts/extract_run_metrics.py

## scripts/package_artifact_bundle.py
121: "manifest_path": str((bundle_dir / "bundle_manifest.json").resolve()),
126: "has_launch_report": (source_dir / "launch_report.json").exists(),
127: "launch_report_path": str((source_dir / "launch_report.json").resolve()) if (source_dir / "launch_report.json").exists() else None,
138: manifest_path = bundle_dir / "bundle_manifest.json"
```

### Command: Phase 7 manifest hash verification spot-check

```bash
python3 - <<'PY'
import hashlib,json
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
manifest_path=root/'artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json'
manifest=json.loads(manifest_path.read_text())
print('manifest_schema=', manifest.get('schema_version'), sep='')
print('files_total=', len(manifest.get('files', [])), sep='')
fail=[]
classes={}
for item in manifest['files']:
    p=root/item['path']
    classes[item['artifact_class']]=classes.get(item['artifact_class'],0)+1
    ok=p.exists() and p.stat().st_size==item['size_bytes'] and hashlib.sha256(p.read_bytes()).hexdigest()==item['sha256']
    print(f"{item['path']} class={item['artifact_class']} size={item['size_bytes']} hash_ok={ok}")
    if not ok: fail.append(item['path'])
print('class_counts=', classes, sep='')
print('hash_failures=', fail, sep='')
PY
```

Output:

```text
manifest_schema=tallow.artifact_manifest.v1
files_total=7
artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/bundle_manifest.json class=manifest size=10806 hash_ok=True
artifacts/phase7/local-artifacts-replay-observability/run_metrics.json class=metrics size=1066 hash_ok=True
artifacts/phase7/local-artifacts-replay-observability/run_metrics.md class=metrics size=404 hash_ok=True
artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.json class=metrics size=1160 hash_ok=True
artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.csv class=metrics size=143 hash_ok=True
artifacts/phase7/local-artifacts-replay-observability/failure_replay_report.json class=metrics size=785 hash_ok=True
artifacts/phase7/local-artifacts-replay-observability/command-log.txt class=logs size=2825 hash_ok=True
class_counts={'manifest': 1, 'metrics': 5, 'logs': 1}
hash_failures=[]
```

### Command: initial workspace check

```bash
pwd && git status --short
```

Output note: `pwd` returned `/mnt/Personal/Nixe`. The worktree status output was extremely large and Hermes truncated it (`[OUTPUT TRUNCATED - 10001 chars omitted out of 60001 total]`). I did not rely on the full dirty-state listing for this audit; the Phase 10 workspace README already records the preflight dirty state.
