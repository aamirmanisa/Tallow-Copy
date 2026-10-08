# Agent 03 — Runtime Implementation Audit

Phase: `phase10-benchmarks-firecrawl`  
Agent: `agent-03-runtime-implementation`  
Scope: existing `scripts/benchmark_*`, `scripts/compare_*`, neighboring benchmark/runtime helper scripts, benchmark docs, and local Firecrawl harness references.  
Mode: report-only; no live scraping/crawling, no large benchmark run, no Firecrawl startup, no paid API use.

## Executive summary

Current benchmark runtime implementation is **not aligned with the official scraper benchmark protocol**.

The repository has several useful benchmark-related scripts, but they currently emit legacy/ad hoc reports such as `*_report.json`, `*_responses.csv`, `*_summary.txt`, aggregate uplift reports, copy-engine reports, compiler/parser reports, and baseline summaries. They do **not** emit the official per-run artifact contract: `config.json`, `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, and `system-metrics.json` under `artifacts/benchmarks/{yyyy-mm}/{run_id}/`.

There is also **no `scripts/compare_*` harness** and no benchmark tests under `tests/**benchmark**`. Firecrawl is present as a vendored self-hosted monorepo and has Docker/API/test-suite hooks, but the available load-test config points at an external staging service and live target URLs, so it is not an approved local/offline apples-to-apples comparator.

This keeps all three Phase 10 blockers open from this agent's runtime perspective:

- `BLK-013`: benchmark protocol/script mismatch remains open.
- `BLK-014`: current evidence still measures launcher/completion mechanics more than extraction quality.
- `BLK-016`: no apples-to-apples Tallow vs Firecrawl comparison harness exists.

## Protocol requirements audited against runtime scripts

From `docs/benchmarks/benchmark-protocol.md`, official scraper runs require:

- fixed manifest `benchmarks/targets/v1-targets.json` with target IDs, URLs, categories, expected content type, and validation rule IDs;
- fixed windows A/B and concurrency matrix `50`, `100`, `250`, `500` with 3 repetitions per cell;
- retry policy of 3 attempts total with fixed backoff and retryable error classes;
- JSONL rows containing fields including `run_id`, `protocol_version`, `manifest_version`, `window_id`, `timestamp_utc`, `target_id`, `url`, `attempt`, `status_code`, `success`, `duration_ms`, `bytes_received`, `error_class`, `validation_passed`, `worker_id`, and `concurrency_level`;
- required artifacts: `config.json`, `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, and `system-metrics.json`;
- metrics including throughput, P50/P95 latency, success rate, validation pass rate, error profile, RSS peak/p95, and CPU seconds per 1000 successes.

Additional Phase 10 plan requirements from `.hermes/phase-autopilot.yaml` prefer the first closure slice to include:

- benchmark output schema validator;
- local fixture benchmark with `summary/kpi/errors/raw/system metrics`;
- apples-to-apples Firecrawl harness design, run only if dependencies are local and approved.

## Current runtime inventory

### In-scope benchmark scripts

| Path | Current role | Current emitted artifacts | Protocol alignment |
|---|---|---|---|
| `scripts/benchmark_batch_http.tl` | Tallow batch HTTP script using `http.batch` and env-provided JSON config. Defaults to live external URLs. | `<prefix>_report.json`, `<prefix>_responses.csv`, `<prefix>_summary.txt`. | Not protocol-aligned. No official JSONL row schema, no `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, or `system-metrics.json`; no target IDs/manifest/window/retry telemetry. |
| `scripts/benchmark_all_sites.ps1` | Orchestrates T1/T2/T3/T4 transport-profile benchmark runs around `benchmark_batch_http.tl`; can fall back to deterministic synthetic artifacts. | Per-run `*_report.json`, `*_responses.csv`, `*_summary.txt`; aggregate `benchmark_all_sites_report.json`, `benchmark_all_sites_report.md`, `benchmark_all_sites_uplift.csv`; baseline snapshots and target uplift table. | Not protocol-aligned. Useful aggregation/fallback code, but artifact names/schema differ and includes uplift/10000x framing not suitable for truthful Phase 10 claims without workload-class proof. Defaults include live URLs. |
| `scripts/benchmark_scaling_s0s1.ps1` | Pilot scaling harness; starts local `line246_mock_server.py` by default, then invokes `benchmark_batch_http.tl` across worker counts. | `pilot_scaling_s0s1_report.json`, `pilot_scaling_s0s1_rows.csv`, plus per-run legacy batch artifacts if Tallow emits them. | Useful local/mock reference, but not official protocol. It focuses on near-linear scaling, not protocol matrix/KPIs/artifacts. Starts a local mock server; I did not run it. |
| `scripts/run_baseline_benchmark_500.ps1` | Runs `scripts/launch_tallow_parallel.ps1` at configurable workers/connections and aggregates launch summaries. | `baseline_benchmark_summary.json` plus sibling `<launch>_benchmark_summary.json`; reads `launch_report.json` and `*summary*.txt`. | Not protocol-aligned; potentially large/live/parallel and not safe for autonomous Phase 10 execution. Measures `targets_total`, `targets_success_json`, unresolved/L1 counts, not full protocol latency/resource/artifact contract. |
| `scripts/benchmark_compiler_parser.ps1` | Compiler/parser performance harness. | `benchmark_compiler_parser_report.json`, `benchmark_compiler_parser_summary.txt`. | Valuable non-scraper perf harness; not the scraper benchmark protocol. |
| `scripts/benchmark_copy_engine.ps1` | Copy engine benchmark against Tallow copy/delta-sync and robocopy if available. | `copy-benchmark-<run>.json`, `copy-benchmark-<run>.md`, command logs under bench run root. | Governed by `docs/benchmarks/copy-benchmark-protocol.md`, separate from scraper protocol. Do not use for scraper/Firecrawl claims. |
| `scripts/generate_copy_benchmark_dataset.ps1` | Deterministic copy benchmark dataset generator. | `dataset-manifest.json`, `.tallow-copy-benchmark-dataset.json`. | Copy benchmark support only. |

### Missing in scope

- `scripts/compare_*`: **none present**.
- `tests/**benchmark**`: **none present**.
- `benchmarks/targets/v1-targets.json`: **missing**, despite being named by the official protocol.
- `artifacts/phase10/**`: directory is currently missing; no Phase 10 proof artifacts exist yet.

## Firecrawl harness references

Firecrawl self-hosted assets inspected as references only; I did not build or start any Firecrawl services.

Relevant files:

- `firecrawl-self-hosted/SELF_HOST.md`
  - documents local Docker self-hosting with `docker compose build` and `docker compose up`;
  - states local API would be reachable at `http://localhost:3002`;
  - notes self-hosted limitations, especially lack of hosted Fire-engine anti-blocking features.
- `firecrawl-self-hosted/docker-compose.yaml`
  - defines API, Playwright service, Redis, RabbitMQ, and Postgres;
  - exposes API port `${PORT:-3002}:${INTERNAL_PORT:-3002}`;
  - sets resource limits around Playwright/API services.
- `firecrawl-self-hosted/apps/test-suite/load-test.yml`
  - Artillery config points at `https://staging-firecrawl-scraper-js.fly.dev/v0`;
  - active scenario posts `/crawl` for `https://rsseau.fr` and polls `/crawl/status/{{ job_id }}`;
  - `/scrape` and `/search` scenarios are commented;
  - uses placeholder `Authorization: Bearer YOUR_API_KEY`.
- `firecrawl-self-hosted/apps/test-suite/package.json`
  - defines `test:load` as `artillery run --output ./load-test-results/test-run-report.json load-test.yml`.

Conclusion: Firecrawl has enough API/service shape to design a comparator, but the existing test-suite load config is **not usable as-is** for Phase 10 autonomous proof because it is external/live, credential-shaped, and not Tallow-manifest/protocol-aligned.

## Runtime gaps by blocker

### `BLK-013` — official protocol mismatch

Specific gaps:

1. No benchmark runtime emits official artifact names:
   - `config.json`
   - `summary.json`
   - `kpi.csv`
   - `errors.csv`
   - `raw.jsonl`
   - `system-metrics.json`
2. No current scraper script emits the official JSONL row schema with required identity/control fields:
   - `protocol_version`, `manifest_version`, `window_id`, `target_id`, `attempt`, `status_code`, `duration_ms`, `bytes_received`, `error_class`, `validation_passed`, `worker_id`, `concurrency_level`.
3. Existing scripts use legacy names (`*_report.json`, `*_responses.csv`, `*_summary.txt`) and mixed schemas.
4. No benchmark output schema validator exists.
5. The official manifest path `benchmarks/targets/v1-targets.json` is missing.
6. Existing default targets include external URLs and do not enforce local/mock/offline safety.
7. No resource telemetry output exists for `rss_peak_mb`, `rss_p95_mb`, or `cpu_seconds / 1000 successes`.
8. Retry details are absent from benchmark row outputs; `benchmark_batch_http.tl` uses `http.batch` without per-attempt retry telemetry.

### `BLK-014` — benchmark truth / extraction quality

Specific gaps:

1. `docs/benchmarks/monthly-report-2026-04.md` explicitly records a calibration where 500-connection launch completed reliably but JSON/GraphQL success was `0%`.
2. Current scripts can mark status `PASS` when HTTP status/JSON parse checks pass, but they do not prove schema-defined extraction quality or valid row rates.
3. `benchmark_all_sites.ps1` computes uplift ratios from `records_per_min`, but its records are currently derived from expected-status/json parse counts, not validated extraction rows.
4. No local fixture corpus currently covers static/API/GraphQL/browser-fallback/crawl/map/structured-extraction workload classes under one protocol.
5. `no_regression_gate.ps1` gates success/unresolved legacy summaries, not official Phase 10 KPIs like validation pass rate, p95 latency, error budget, RSS ceiling, throughput CV, or cost per 1k valid pages.

### `BLK-016` — Firecrawl comparison harness absent

Specific gaps:

1. No `scripts/compare_firecrawl_*` or equivalent comparator exists.
2. No shared local fixture manifest maps Tallow operations to Firecrawl `/scrape`, `/crawl`, `/map`, and structured extraction modes.
3. No adapter normalizes Firecrawl results into the official Tallow benchmark row/artifact schema.
4. No offline/mock Firecrawl response adapter exists for approved autonomous proof.
5. Existing Firecrawl load-test config targets an external staging URL and live website, so it cannot be used without human approval and rewiring.
6. Self-hosted Firecrawl startup requires Docker services and is explicitly human-gated/resource-sensitive for this Phase 10 report pass.

## Concrete script/test targets for smallest closure slice

The smallest truthful closure slice should avoid large/live benchmarks and produce local/mock/offline artifacts only.

### 1. Add a protocol artifact validator

Target files:

- `scripts/benchmark_protocol_validate.py` or `scripts/benchmark_validate_protocol.py` under `scripts/benchmark_*`.
- `tests/test_phase10_benchmark_protocol.py` under `tests/**benchmark**`.

Required behavior:

- validate presence of `config.json`, `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, `system-metrics.json`;
- validate every `raw.jsonl` row has all official required fields and stable types;
- validate summary/KPI/error counts reconcile with raw rows;
- fail closed on missing `protocol_version`, `manifest_version`, `window_id`, `target_id`, validation fields, or resource metrics;
- support local fixture reports under `artifacts/phase10/**`.

### 2. Add a local/offline benchmark fixture runner

Target files:

- `scripts/benchmark_local_protocol_fixture.py` or `scripts/benchmark_protocol_fixture.py`.
- `tests/test_phase10_benchmark_protocol_fixture.py`.
- generated proof under `artifacts/phase10/local-protocol-fixture/`.

Required behavior:

- do not make external network calls;
- use deterministic local/mock target rows/classes: `static`, `dynamic`, `graphql`, `auth-wall`, `rate-limited`, malformed/validation-failed;
- emit official artifact set exactly:
  - `config.json`
  - `summary.json`
  - `kpi.csv`
  - `errors.csv`
  - `raw.jsonl`
  - `system-metrics.json`
- include exact control fields (`protocol_version`, `manifest_version`, `window_id`, `concurrency_level`, `run_id`);
- include quality metrics, especially `validation_passed`, valid row rate, invalid row rate, and validation failures by rule;
- mark performance claims as local/mock calibration only.

### 3. Add an offline Firecrawl comparator adapter before any service run

Target files:

- `scripts/compare_firecrawl_offline.py` under `scripts/compare_*`.
- `tests/test_phase10_firecrawl_compare_offline.py`.
- generated proof under `artifacts/phase10/firecrawl-offline-compare/`.

Required behavior:

- read local fixture output for both providers or a static Firecrawl mock response fixture;
- normalize both provider outputs into the same protocol KPI model;
- compare workload classes only (`static_http`, `api_graphql`, `crawl_map`, `structured_extraction`, and browser-fallback as unsupported/local-simulated unless separately approved);
- report `provider=tallow` and `provider=firecrawl_self_hosted_mock` without claiming live Firecrawl performance;
- explicitly set non-claims: no Firecrawl service started, no paid API, no live external crawl, no hosted Fire-engine comparison.

### 4. Keep existing scripts but do not use them for official Phase 10 claims until adapted

Specific targets:

- `scripts/benchmark_all_sites.ps1`: either wrap legacy output into protocol artifacts or demote it to legacy calibration. Remove/qualify uplift/10000x framing from official reports unless backed by workload-class proof.
- `scripts/benchmark_batch_http.tl`: if retained, add or wrap per-attempt protocol row output; otherwise use it only as legacy HTTP-batch implementation reference.
- `scripts/benchmark_scaling_s0s1.ps1`: keep as local scaling reference, but output should be separate from official protocol unless it writes official artifact set.
- `scripts/run_baseline_benchmark_500.ps1`: keep human-gated; do not run autonomously for Phase 10.

## Commands executed and exact outputs

### Inventory command

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
sets={
 'scripts/benchmark_*': sorted(root.joinpath('scripts').glob('benchmark_*')),
 'scripts/compare_*': sorted(root.joinpath('scripts').glob('compare_*')),
 'tests/**benchmark**': sorted(root.joinpath('tests').glob('**/*benchmark*')) if root.joinpath('tests').exists() else [],
 'docs/benchmarks/*': sorted(root.joinpath('docs/benchmarks').glob('*')),
 'firecrawl selected': [root/'firecrawl-self-hosted/SELF_HOST.md', root/'firecrawl-self-hosted/docker-compose.yaml', root/'firecrawl-self-hosted/apps/test-suite/load-test.yml', root/'firecrawl-self-hosted/apps/test-suite/package.json'],
}
for label, paths in sets.items():
    print(f'## {label} ({len(paths)})')
    for p in paths:
        print(p.relative_to(root))
PY
```

Output:

```text
## scripts/benchmark_* (5)
scripts/benchmark_all_sites.ps1
scripts/benchmark_batch_http.tl
scripts/benchmark_compiler_parser.ps1
scripts/benchmark_copy_engine.ps1
scripts/benchmark_scaling_s0s1.ps1
## scripts/compare_* (0)
## tests/**benchmark** (0)
## docs/benchmarks/* (7)
docs/benchmarks/benchmark-corpus.md
docs/benchmarks/benchmark-protocol.md
docs/benchmarks/competitor-references.md
docs/benchmarks/copy-benchmark-protocol.md
docs/benchmarks/monthly-report-2026-04.md
docs/benchmarks/monthly-report-template.md
docs/benchmarks/no-regression-thresholds.md
## firecrawl selected (4)
firecrawl-self-hosted/SELF_HOST.md
firecrawl-self-hosted/docker-compose.yaml
firecrawl-self-hosted/apps/test-suite/load-test.yml
firecrawl-self-hosted/apps/test-suite/package.json
```

### Static artifact-emission command

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
files=[
 'scripts/benchmark_batch_http.tl',
 'scripts/benchmark_all_sites.ps1',
 'scripts/benchmark_scaling_s0s1.ps1',
 'scripts/run_baseline_benchmark_500.ps1',
 'scripts/benchmark_compiler_parser.ps1',
 'scripts/benchmark_copy_engine.ps1',
 'scripts/generate_copy_benchmark_dataset.ps1',
 'firecrawl-self-hosted/SELF_HOST.md',
 'firecrawl-self-hosted/docker-compose.yaml',
 'firecrawl-self-hosted/apps/test-suite/load-test.yml',
]
needles=('write_file(', 'Set-Content', 'Export-Csv', 'Write-Host', 'Write-Output', 'docker compose', 'target:', 'url:', 'ports:', 'summary.json', 'kpi.csv', 'errors.csv', 'raw.jsonl', 'system-metrics.json')
for rel in files:
    p=root/rel
    print(f'## {rel}')
    for i,line in enumerate(p.read_text(encoding='utf-8', errors='replace').splitlines(),1):
        if any(n in line for n in needles):
            text=line.strip()
            if len(text)>180:
                text=text[:177]+'...'
            print(f'{i}: {text}')
PY
```

Output:

```text
## scripts/benchmark_batch_http.tl
173: write_file(cfg_output_prefix + "_report.json", json.stringify(report))
174: write_file(cfg_output_prefix + "_responses.csv", rows.join("\n"))
192: write_file(cfg_output_prefix + "_summary.txt", summary.join("\n"))
## scripts/benchmark_all_sites.ps1
251: $json | Set-Content -LiteralPath $Path -Encoding UTF8
470: $rows | Export-Csv -LiteralPath $reportCsvPath -NoTypeInformation -Encoding UTF8
489: $summary | Set-Content -LiteralPath $reportSummaryPath -Encoding UTF8
1233: $mdLines | Set-Content -LiteralPath $aggregateMdPath -Encoding UTF8
1263: $csvRows | Export-Csv -LiteralPath $upliftCsvPath -NoTypeInformation -Encoding UTF8
1265: Write-Host "Benchmark report root: $reportRootPath"
1266: Write-Host "Aggregate JSON: $aggregateJsonPath"
1267: Write-Host "Aggregate MD:   $aggregateMdPath"
1268: Write-Host "Uplift CSV:     $upliftCsvPath"
1269: Write-Host "Baseline file:  $baselinePathForComparison"
1270: Write-Host "Target table:   $($targetResolution.path)"
1271: Write-Host ("Measured uplift ratio (avg transport): {0}" -f (Round-Nullable -Value $overallMeasuredUplift))
1272: Write-Host ("Baseline-vs-current performance ratio: {0}" -f $baselineVsCurrentRatio)
1273: Write-Host ("Uplift proven (> {0}x): {1}" -f $upliftProofThresholdRatio, $upliftProven)
1274: Write-Host ("Phase 7 threshold met (>= {0}x): {1}" -f $phase7UpliftThresholdRatio, $phase7UpliftThresholdMet)
1277: Write-Host ("{0}: {1} ({2} ms)" -f $run.run_label, $run.status, $run.duration_ms)
## scripts/benchmark_scaling_s0s1.ps1
492: $result | ConvertTo-Json -Depth 16 | Set-Content -LiteralPath $jsonPath -Encoding UTF8
493: $rows | Export-Csv -LiteralPath $csvPath -NoTypeInformation -Encoding UTF8
495: Write-Host "Output root: $OutputRoot"
496: Write-Host "Pilot scaling JSON: $jsonPath"
497: Write-Host "Pilot scaling CSV:  $csvPath"
498: Write-Host ("Near-linear scaling pass: {0}" -f $overallNearLinearPass)
499: Write-Host ("Evaluated rows: {0}" -f $evaluatedRows.Count)
500: Write-Host ("Pass rows: {0}" -f $nearLinearPassRows)
## scripts/run_baseline_benchmark_500.ps1
23: Write-Host "[INFO] $Message"
123: $stableSummaryPath = Join-Path -Path $benchmarkRoot -ChildPath 'baseline_benchmark_summary.json'
128: Get-Content -LiteralPath $stableSummaryPath -Raw | Write-Output
207: $siblingSummaryPath = Join-Path -Path $launchRootParent -ChildPath ("{0}_benchmark_summary.json" -f $launchRootName)
232: $summaryJson | Set-Content -LiteralPath $stableSummaryPath -Encoding UTF8
233: $summaryJson | Set-Content -LiteralPath $siblingSummaryPath -Encoding UTF8
237: Write-Output $summaryJson
## scripts/benchmark_compiler_parser.ps1
592: $report | ConvertTo-Json -Depth 18 | Set-Content -LiteralPath $jsonReportPath -Encoding UTF8
640: $summaryLines | Set-Content -LiteralPath $summaryPath -Encoding UTF8
642: Write-Host "Benchmark report root: $reportRunRoot"
643: Write-Host "JSON report: $jsonReportPath"
644: Write-Host "Summary report: $summaryPath"
645: Write-Host "Overall: $(Format-StatsLine -Stats $overallStats)"
649: Write-Host "Measured failures detected: $measuredFailures"
## scripts/benchmark_copy_engine.ps1
99: Set-Content -LiteralPath $LogPath -Value $output -Encoding UTF8
245: $report | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $jsonPath -Encoding UTF8
272: $markdown | Set-Content -LiteralPath $mdPath -Encoding UTF8
## scripts/generate_copy_benchmark_dataset.ps1
195: Set-Content -LiteralPath (Join-Path $rootFull "dataset-manifest.json") -Value $json -Encoding UTF8
196: Set-Content -LiteralPath $marker -Value $json -Encoding UTF8
## firecrawl-self-hosted/SELF_HOST.md
128: - **Keep the database port internal.** The provided `docker-compose.yaml` does not expose PostgreSQL to the host or the internet. Avoid adding a `ports` mapping for `nuq-postgre...
134: docker compose build
135: docker compose up
138: If you encounter an error, make sure you're using `docker compose` and not `docker-compose`.
## firecrawl-self-hosted/docker-compose.yaml
106: ports:
## firecrawl-self-hosted/apps/test-suite/load-test.yml
2: target: "https://staging-firecrawl-scraper-js.fly.dev/v0"
31: #         url: "/scrape"
33: #           url: "https://www.scrapethissite.com"
43: url: "/crawl"
45: url: "https://rsseau.fr"
55: url: "/crawl/status/{{ job_id }}"
70: #         url: "/search"
```

### Required-token presence command

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
required=['run_id','protocol_version','manifest_version','window_id','timestamp_utc','target_id','url','attempt','status_code','success','duration_ms','bytes_received','error_class','validation_passed','worker_id','concurrency_level','summary.json','kpi.csv','errors.csv','raw.jsonl','system-metrics.json']
files=sorted(root.joinpath('scripts').glob('benchmark_*'))+sorted(root.joinpath('scripts').glob('compare_*'))
print('required token presence in scripts/benchmark_* and scripts/compare_*')
print('file,'+','.join(required))
for p in files:
    txt=p.read_text(encoding='utf-8',errors='replace')
    vals=['yes' if token in txt else 'no' for token in required]
    print(str(p.relative_to(root))+','+','.join(vals))
PY
```

Output:

```text
required token presence in scripts/benchmark_* and scripts/compare_*
file,run_id,protocol_version,manifest_version,window_id,timestamp_utc,target_id,url,attempt,status_code,success,duration_ms,bytes_received,error_class,validation_passed,worker_id,concurrency_level,summary.json,kpi.csv,errors.csv,raw.jsonl,system-metrics.json
scripts/benchmark_all_sites.ps1,no,no,no,no,yes,no,yes,no,no,yes,yes,no,no,no,no,no,no,no,no,no,no
scripts/benchmark_batch_http.tl,no,no,no,no,yes,no,yes,no,no,yes,no,no,no,no,no,no,no,no,no,no,no
scripts/benchmark_compiler_parser.ps1,yes,no,no,no,no,no,no,no,no,yes,yes,no,no,no,no,no,no,no,no,no,no
scripts/benchmark_copy_engine.ps1,yes,no,no,no,no,no,no,no,no,yes,no,no,no,no,no,no,no,no,no,no,no
scripts/benchmark_scaling_s0s1.ps1,no,no,no,no,no,no,yes,no,no,yes,no,no,no,no,no,no,no,no,no,no,no
```

### Missing Phase 10 artifact/manifest command

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
for rel in ['artifacts/phase10','benchmarks/targets/v1-targets.json','docs/mega/phase10-benchmarks-firecrawl-10agent']:
    p=root/rel
    print(f'{rel}: exists={p.exists()} type={"dir" if p.is_dir() else "file" if p.is_file() else "missing"}')
PY
```

Output:

```text
artifacts/phase10: exists=False type=missing
benchmarks/targets/v1-targets.json: exists=False type=missing
docs/mega/phase10-benchmarks-firecrawl-10agent: exists=True type=dir
```

### Output file status command

Command:

```bash
git status --short -- docs/mega/phase10-benchmarks-firecrawl-10agent/agent-03-runtime-implementation.md
```

Output:

```text
?? docs/mega/phase10-benchmarks-firecrawl-10agent/agent-03-runtime-implementation.md
```

### Report verification command

Command:

```bash
python3 - <<'PY'
from pathlib import Path
p=Path('/mnt/Personal/Nixe/docs/mega/phase10-benchmarks-firecrawl-10agent/agent-03-runtime-implementation.md')
text=p.read_text(encoding='utf-8')
print(f'exists={p.exists()} bytes={p.stat().st_size} lines={len(text.splitlines())}')
print('contains_protocol_validator_target=', 'scripts/benchmark_protocol_validate.py' in text)
print('contains_compare_target=', 'scripts/compare_firecrawl_offline.py' in text)
print('contains_actions_not_performed=', '## Actions intentionally not performed' in text)
PY
```

Output:

```text
exists=True bytes=25483 lines=453
contains_protocol_validator_target= True
contains_compare_target= True
contains_actions_not_performed= True
```

## Actions intentionally not performed

- Did not run `benchmark_all_sites.ps1`, `run_baseline_benchmark_500.ps1`, Firecrawl load tests, Artillery, Docker Compose, or any large benchmark.
- Did not start `line246_mock_server.py`, Firecrawl API, Redis, RabbitMQ, Postgres, Playwright service, or any other service.
- Did not perform live external scraping/crawling or call paid APIs.
- Did not modify benchmark scripts, Firecrawl files, project memory, or artifacts.

## Final agent-03 verdict

Existing runtime pieces are useful references, especially the local mock scaling harness and legacy aggregation logic, but the official Phase 10 closure should start with a new small local/offline protocol fixture runner, validator, and offline Firecrawl comparator adapter rather than trying to make the current live/default PowerShell benchmarks official immediately.

The smallest safe closure is **tooling/protocol proof only**, not a performance claim.
