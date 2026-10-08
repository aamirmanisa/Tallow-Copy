# Phase 10 Agent 01 — Current Benchmark State and Blocker Audit

- Phase: `phase10-benchmarks-firecrawl`
- Agent: `agent-01-current-state`
- Generated UTC: `2026-06-13T09:09:59Z`
- Repo: `/mnt/Personal/Nixe`
- Commit/branch observed: `2f4c62c` on `master`
- Scope: report-only; no live scraping/crawling; no paid APIs; no Firecrawl services started.

## Executive status

Phase 10 is **not yet closable** on the current benchmark state.

The official benchmark protocol exists and is stricter than the current scraper benchmark scripts. Current scraper benchmark tooling mostly proves launcher/runtime mechanics, HTTP status/JSON parse rates, local/mock scaling, or compiler/copy performance. It does **not** yet emit the official scraper protocol artifact set (`raw.jsonl`, `summary.json`, `kpi.csv`, `errors.csv`, `system-metrics.json`) with the required per-attempt schema, fixed manifest/window matrix, validation pass rate, retry/error taxonomy, and resource telemetry. The April monthly report explicitly shows prior benchmark evidence completed launches but produced `0%` JSON/GraphQL success, so BLK-014 remains accurate.

Firecrawl is present as a vendored/self-hosted baseline with API, Docker/self-host docs, SDKs, and load-test hooks, but there is no current apples-to-apples Tallow-vs-Firecrawl harness under the allowed Phase 10 script scope. BLK-016 remains open.

## Evidence inspected

### Phase 10 workspace and blocker scope

`docs/mega/phase10-benchmarks-firecrawl-10agent/README.md` states:

- Objective: align benchmark scripts with official protocol and produce truthful local/mock or approved-live comparisons.
- Blockers:
  - `BLK-013`: official scraper benchmark protocol and current benchmark scripts do not yet match.
  - `BLK-014`: prior benchmark evidence proves launcher completion more than extraction quality.
  - `BLK-016`: no current apples-to-apples Tallow vs Firecrawl benchmark harness exists.
- Default allowed proof is local/mock/offline only.
- Phase 10 acceptance may not claim live benchmarking, Firecrawl service readiness, paid API comparison, production scraper readiness, deploy/release readiness, or Windows support.

`docs/mega/tallow-1000x-blocker-register.md` confirms:

- `BLK-013` is `Open`: protocol requires `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, `system-metrics.json`; current scripts mostly emit reports, CSVs, summaries, and aggregate files.
- `BLK-014` is `Open`: April 2026 report recorded 10 parallel runs complete but `0%` JSON/GraphQL success.
- `BLK-016` is `Open`: Firecrawl has Docker/API/SDK/test-suite hooks, but no unified comparator exists.

### Official scraper benchmark protocol

`docs/benchmarks/benchmark-protocol.md` requires:

- Fixed official target manifest: `benchmarks/targets/v1-targets.json`.
- Time windows: A `09:00-11:00` CT and B `21:00-23:00` CT.
- Retry policy: max 3 attempts total with fixed backoff and retryable/non-retryable error rules.
- Per-attempt JSONL schema with fields including `run_id`, `protocol_version`, `manifest_version`, `window_id`, `target_id`, `attempt`, `status_code`, `success`, `duration_ms`, `bytes_received`, `error_class`, `validation_passed`, `worker_id`, and `concurrency_level`.
- Required aggregates: `summary.json`, `kpi.csv`, `errors.csv`.
- Full matrix: concurrency `50`, `100`, `250`, `500`; windows `A`, `B`; 3 repetitions per cell; total 24 runs.
- Metrics: throughput, p50/p95 latency, success rate, validation pass rate, error class rates, RSS, CPU efficiency.
- Artifact set under `artifacts/benchmarks/{yyyy-mm}/{run_id}/`: `config.json`, `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, `system-metrics.json`.

`docs/benchmarks/benchmark-corpus.md` defines useful target difficulty classes and tiers, but it is not identical to the protocol matrix: it uses Easy/Medium/Hard classes and Smoke/Standard/Full tiers, while the official protocol uses static/dynamic/graphql/auth-wall/rate-limited target categories and fixed concurrency/window/repetition cells.

### Current benchmark docs

`docs/benchmarks/monthly-report-2026-04.md` is a calibration report, not a passing protocol report:

- Overall status: `CALIBRATION`.
- 500-connection parallel launch completed reliably.
- Artifact completeness: `10/10` runs.
- JSON success rate: `0.00%` (`targets_success_json=0 / 50`).
- Unresolved rate: `100.00%` (`50 / 50`).
- L1 HTTP success rate: `40.00%`.
- Validation availability: `Unavailable`.
- Risks explicitly say the benchmark validates launcher mechanics more than extraction capability and lacks protocol KPIs such as throughput/p95/RSS.

`docs/benchmarks/monthly-report-template.md` is closer to the official protocol and expects the 24-run matrix, KPI table, regression gates, error breakdown, resource usage, and evidence links.

`docs/benchmarks/no-regression-thresholds.md` documents a narrower gate around success-rate and unresolved-count regression only. It does not cover the full official protocol gates for throughput, p95 latency, validation pass rate, error budget, RSS ceiling, or throughput coefficient of variation.

`docs/benchmarks/competitor-references.md` has Firecrawl reference data for pricing/concurrency/batch scrape, but it is a reference sheet, not a benchmark harness or measured comparison.

### Current benchmark scripts

Observed under `scripts/benchmark_*`:

- `scripts/benchmark_batch_http.tl`
  - Synthetic HTTP batch benchmark.
  - Defaults to live external URLs (`https://api.github.com/`, `https://httpbin.org/json`, `https://jsonplaceholder.typicode.com/todos/1`) unless injected config changes them.
  - Emits `<prefix>_report.json`, `<prefix>_responses.csv`, and `<prefix>_summary.txt`.
  - Measures elapsed time, throughput, status counts, JSON parse count, bytes, and estimated cost.
  - Does **not** emit official `raw.jsonl`, `summary.json`, `kpi.csv`, `errors.csv`, or `system-metrics.json`.
  - Does **not** emit official per-attempt fields such as protocol/manifest/window IDs, retry attempt number, `validation_passed`, or official `error_class`.

- `scripts/benchmark_all_sites.ps1`
  - Wrapper around `benchmark_batch_http.tl` with transport profile defaults (`T1` api_http, `T2` static_http, `T3` rendered_http, `T4` browser) and optional S0/S1 pilot scaling.
  - Defaults still include live external URLs unless overridden.
  - Has fallback artifact mode that can mark fallback output `PASS` when the primary Tallow benchmark does not emit JSON.
  - Emits schema families like `bench.report.v1`, `bench.baseline.v1`, `bench.pilot_scaling.v1`, transport aggregates, baseline snapshots, and comparison/uplift rows.
  - Metrics are `urls_per_min`, `records_per_min`, `cost_per_1m_valid_records_usd`, `success_rate`, `completeness` rather than the official protocol KPI set.
  - Current uplift logic can produce comparison ratios, but those are not Firecrawl comparisons and are not official protocol regression gates.

- `scripts/benchmark_scaling_s0s1.ps1`
  - Local/mock capable by default through `-UseLocalMockServer = $true` and `scripts/line246_mock_server.py` on `127.0.0.1`.
  - Emits `pilot_scaling_s0s1_report.json` and `pilot_scaling_s0s1_rows.csv` plus per-run `_report.json`, `_responses.csv`, `_summary.txt`, command logs.
  - Useful as a safe offline scaling pilot, but still not official protocol-compliant.

- `scripts/benchmark_compiler_parser.ps1`
  - Benchmarks compiler parse/check/build/compile workloads.
  - Emits `benchmark_compiler_parser_report.json` and `benchmark_compiler_parser_summary.txt`.
  - Not a scraper benchmark and not relevant to closing BLK-013/014/016 except as general performance tooling.

- `scripts/benchmark_copy_engine.ps1` and `scripts/generate_copy_benchmark_dataset.ps1`
  - Copy-engine benchmark harness; relevant to copy protocol only, not scraper/Firecrawl Phase 10 closure.
  - Defaults use Windows paths and Robocopy comparisons, so they are outside the Linux/CachyOS scraper benchmark closure path.

No `scripts/compare_*` files exist in the scoped `scripts/` directory.

### Firecrawl baseline state

`firecrawl-self-hosted/` is present and appears vendor-like. Relevant inspected facts:

- `firecrawl-self-hosted/README.md` describes Firecrawl as an API for clean web data with Search, Scrape, Interact, Crawl, Map, and Batch Scrape endpoints.
- The README contains vendor claims such as `96%` web coverage and `P95 latency of 3.4s`; those are external/vendor claims and were **not** locally verified.
- `firecrawl-self-hosted/SELF_HOST.md` documents `docker compose build` / `docker compose up`, local service at `http://localhost:3002`, and an optional `/v1/crawl` cURL test. I did not run or start any of this.
- `firecrawl-self-hosted/apps/test-suite/load-test.yml` is an Artillery-style load test configured against a remote staging target (`https://staging-firecrawl-scraper-js.fly.dev/v0`) with an authorization bearer placeholder; it is not a local/offline apples-to-apples harness.
- Existing Firecrawl load-test result docs record historical Firecrawl load metrics, but they are not Tallow comparisons and not aligned to the official Tallow protocol.

## Blocker audit

### BLK-013 — Protocol/script mismatch

Status: **Open / confirmed.**

Evidence:

- Official protocol requires the fixed manifest/window/retry matrix and artifact set (`raw.jsonl`, `summary.json`, `kpi.csv`, `errors.csv`, `system-metrics.json`).
- Current scraper benchmark scripts emit custom report/csv/summary artifacts and custom schemas (`bench.report.v1`, `bench.pilot_scaling.v1`, etc.).
- Current script outputs lack required official fields such as `protocol_version`, `manifest_version`, `window_id`, `attempt`, `error_class`, `validation_passed`, and resource telemetry.
- Current docs include both `benchmark-protocol.md` and `benchmark-corpus.md`, but they are not fully reconciled into one executable contract.

Closure requirement:

- Add or adapt a Linux/CachyOS-safe local/mock protocol runner that emits official artifact names and schemas from a fixed mock manifest before any live/approved run is considered.

### BLK-014 — Prior benchmark truth proves launcher completion more than extraction quality

Status: **Open / confirmed.**

Evidence:

- April report says 10/10 runs completed and artifacts were complete, but JSON success was `0/50`, unresolved was `50/50`, validation availability was unavailable, and protocol KPIs like p95/RSS were missing.
- Existing scripts derive `valid_records` largely from expected HTTP status and `complete_records` from JSON parse success; that is weaker than schema-defined extraction quality.
- Phase 5 has local/mock extraction-row validation artifacts, but the current benchmark scripts are not wired to validate extraction rows or report validation pass rates under the official benchmark protocol.

Closure requirement:

- Treat launcher completion as operational evidence only.
- Add benchmark validation rules that consume expected extraction outcomes or `tallow.extraction_row.v1` validation reports and emit `validation_passed` per target/attempt plus aggregate validation pass rate.

### BLK-016 — No apples-to-apples Tallow vs Firecrawl harness

Status: **Open / confirmed.**

Evidence:

- Firecrawl self-hosted sources and load-test hooks exist.
- Tallow benchmark scripts exist.
- No scoped `scripts/compare_*` files exist.
- No current harness runs the same fixed manifest through both Tallow and Firecrawl and normalizes outputs to the same protocol artifacts.
- Firecrawl load-test YAML targets remote staging and uses bearer token placeholder, so it cannot be used as safe local/offline Phase 10 proof.

Closure requirement:

- Build a comparator that accepts a fixed local/mock manifest and provider adapters for Tallow and Firecrawl, where Firecrawl mode is default-disabled or pointed only at an already-running local/mock endpoint.
- Normalize both providers into the official `raw.jsonl` row format and aggregate reports.

## Dirty-scope and worktree risks

The worktree is intentionally dirty. Phase 10 README records a preflight dirty count of `1453` entries.

Scoped status observed now:

```text
?? .hermes/project-memory.md
?? docs/benchmarks/
?? docs/mega/
?? firecrawl-self-hosted/
?? scripts/benchmark_all_sites.ps1
?? scripts/benchmark_batch_http.tl
?? scripts/benchmark_compiler_parser.ps1
?? scripts/benchmark_copy_engine.ps1
?? scripts/benchmark_scaling_s0s1.ps1
```

Additional scoped facts:

- `artifacts/phase10` is missing.
- `docs/benchmarks` has 7 files.
- `scripts/benchmark_*` has 5 files.
- `scripts/compare_*` has 0 files.
- `firecrawl-self-hosted` has 1194 files.

Risks:

1. Most Phase 10-relevant files are untracked, so another agent could still be creating or replacing them.
2. `docs/mega/` is entirely untracked as a path in scoped status, so shared status docs must not be edited casually.
3. Firecrawl is a large untracked vendor-like subtree; avoid formatting, dependency installation, Docker startup, or broad searches/edits that could create churn.
4. Current scripts default to live external URLs in some paths. Any future verification must override these to local/mock targets unless Aamir explicitly approves live runs.
5. `scripts/benchmark_all_sites.ps1` fallback behavior can produce `PASS` artifacts after primary benchmark failure; that should be explicitly labeled as harness/fallback proof, not extraction-quality proof.

## Recommended smallest closure path

1. **Freeze a local/mock protocol fixture first.**
   - Add `artifacts/phase10` only when implementation work is allowed.
   - Use loopback/static mock pages or pre-recorded fixtures; no external URLs.
   - Define a tiny manifest with the official fields: `target_id`, `url`, `category`, `expected_content_type`, `validation_rule_id`.

2. **Create a protocol-normalization runner instead of modifying all legacy scripts at once.**
   - Input: manifest + provider output.
   - Output: official artifact set: `config.json`, `raw.jsonl`, `summary.json`, `kpi.csv`, `errors.csv`, `system-metrics.json`.
   - Include `protocol_version`, `manifest_version`, `window_id`, `attempt`, `error_class`, `validation_passed`, `worker_id`, `concurrency_level`.

3. **Wire Tallow first in local/mock mode.**
   - Reuse `benchmark_batch_http.tl` only as a low-level executor if it can be forced to loopback URLs.
   - Do not rely on status/JSON parse alone; add validation rules tied to expected content/extraction rows.

4. **Add Firecrawl adapter as disabled/offline-safe.**
   - Do not start Firecrawl automatically.
   - Adapter should accept a base URL only if a local Firecrawl service is already running and explicitly approved, or operate against a mock Firecrawl-compatible response fixture.
   - Normalize Firecrawl outputs to the same `raw.jsonl` rows before comparison.

5. **Add a minimal comparator.**
   - Compare Tallow vs Firecrawl only from normalized artifacts with matching manifest, window label, retry policy, and concurrency.
   - Default comparison status should be `CALIBRATION` until enough approved data exists.

6. **Update docs/status only after gates.**
   - Until protocol artifacts are generated and independently QA-reviewed, keep BLK-013, BLK-014, and BLK-016 open.
   - Avoid performance superiority claims; use non-claim labels such as `local/mock harness proof` and `calibration`.

## Commands run

All commands were read-only/status/discovery commands. No live scraping/crawling or Firecrawl service startup was performed.

```bash
pwd && git status --short --branch
```

Relevant output:

```text
/mnt/Personal/Nixe
## master
... large dirty worktree output truncated by terminal ...
```

```bash
git status --short -- docs/benchmarks 'scripts/benchmark_*' 'scripts/compare_*' firecrawl-self-hosted 'tests/**benchmark**' artifacts/phase10 docs/mega .hermes/project-memory.md
```

Output:

```text
?? .hermes/project-memory.md
?? docs/benchmarks/
?? docs/mega/
?? firecrawl-self-hosted/
?? scripts/benchmark_all_sites.ps1
?? scripts/benchmark_batch_http.tl
?? scripts/benchmark_compiler_parser.ps1
?? scripts/benchmark_copy_engine.ps1
?? scripts/benchmark_scaling_s0s1.ps1
```

```bash
if [ -d artifacts/phase10 ]; then printf 'artifacts/phase10 exists\n'; else printf 'artifacts/phase10 missing\n'; fi
printf 'docs/benchmarks files: '; python3 - <<'PY'
from pathlib import Path
print(sum(1 for p in Path('docs/benchmarks').rglob('*') if p.is_file()) if Path('docs/benchmarks').exists() else 0)
PY
printf 'scripts/benchmark_* files: '; python3 - <<'PY'
from pathlib import Path
print(len(list(Path('scripts').glob('benchmark_*'))))
PY
printf 'scripts/compare_* files: '; python3 - <<'PY'
from pathlib import Path
print(len(list(Path('scripts').glob('compare_*'))))
PY
printf 'firecrawl-self-hosted files: '; python3 - <<'PY'
from pathlib import Path
root=Path('firecrawl-self-hosted')
print(sum(1 for p in root.rglob('*') if p.is_file()) if root.exists() else 0)
PY
```

Output:

```text
artifacts/phase10 missing
docs/benchmarks files: 7
scripts/benchmark_* files: 5
scripts/compare_* files: 0
firecrawl-self-hosted files: 1194
```

```bash
git rev-parse --short HEAD && git branch --show-current
```

Output:

```text
2f4c62c
master
```

```bash
date -u +%Y-%m-%dT%H:%M:%SZ
```

Output:

```text
2026-06-13T09:09:59Z
```

## Files written

- `/mnt/Personal/Nixe/docs/mega/phase10-benchmarks-firecrawl-10agent/agent-01-current-state.md`

No other files were modified by this agent.
