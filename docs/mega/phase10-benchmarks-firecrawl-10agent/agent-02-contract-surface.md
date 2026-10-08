# Agent 02 — Benchmark Protocol/Schema/API Contract Surface Audit

- Phase: `phase10-benchmarks-firecrawl`
- Scope: report-only audit of benchmark protocol, benchmark corpus docs, schema/protocol mentions, local Firecrawl API/OpenAPI/SDK surfaces, and local/mock comparison output contract
- Workspace: `/mnt/Personal/Nixe`
- Assigned output: `docs/mega/phase10-benchmarks-firecrawl-10agent/agent-02-contract-surface.md`
- Date: 2026-06-13
- Safety boundary: no live scraping/crawling, no paid APIs, no Firecrawl service startup, no secrets, no destructive actions.

## Executive summary

Phase 10 contract closure requires a new benchmark output contract or adapter layer before any truthful Tallow-vs-Firecrawl comparison can be published.

Key findings:

- `docs/benchmarks/benchmark-protocol.md` defines an official fixed contract: JSONL rows with 16 required fields, fixed run artifacts (`config.json`, `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, `system-metrics.json`), fixed matrix (concurrency `50/100/250/500`, windows `A/B`, 3 repetitions), retry policy, and regression thresholds.
- Existing scraper benchmark scripts do **not** emit protocol-compliant `raw.jsonl`, `system-metrics.json`, or the official row fields. They emit ad hoc reports such as `*_report.json`, `*_responses.csv`, `*_summary.txt`, aggregate `bench.report.v1`, and pilot-scaling `bench.pilot_scaling.v1`.
- The required official target manifest `benchmarks/targets/v1-targets.json` is missing locally, and no benchmark JSON Schema files exist under `schemas/**`.
- No `scripts/compare_*` harness exists, so BLK-016 remains open at the contract surface: there is no apples-to-apples local/mock Firecrawl comparison contract yet.
- Firecrawl local surfaces exist and are useful for adapter design: `apps/api/v1-openapi.json`, `apps/api/openapi.json`, `apps/api/openapi-v0.json`, `apps/api/src/routes/v1.ts`, `apps/api/src/routes/v2.ts`, and JS SDK v1/v2 types/methods. However, using them in Phase 10 must be contract/reference-only unless a human approves live/service execution.
- A truthful local/mock comparison must identify provider/mode explicitly (`tallow_local_mock`, `firecrawl_contract_mock`, etc.) and carry non-claims so deterministic mocks are never presented as live Firecrawl or production performance.

## Protocol surface: official benchmark contract

Source: `docs/benchmarks/benchmark-protocol.md`.

Official per-row JSONL fields required by the protocol:

```text
run_id
protocol_version
manifest_version
window_id
timestamp_utc
target_id
url
attempt
status_code
success
duration_ms
bytes_received
error_class
validation_passed
worker_id
concurrency_level
```

Official artifact set required under `artifacts/benchmarks/{yyyy-mm}/{run_id}/`:

```text
config.json
summary.json
kpi.csv
errors.csv
raw.jsonl
system-metrics.json
```

Required aggregate concepts:

- throughput (`req/s`), P50/P95 latency, success rate, validation pass rate, error rate by class;
- RSS peak and RSS p95;
- CPU seconds per 1000 successful requests;
- environment lock: Tallow commit SHA, binary version, OS, host SKU, proxy provider/plan/region policy;
- baseline policy: if no stable baseline exists, report calibration only and do not claim regression pass.

Protocol/corpus inconsistency to resolve:

- `benchmark-protocol.md` target categories are `static`, `dynamic`, `graphql`, `auth-wall`, `rate-limited`.
- `benchmark-corpus.md` target difficulty classes are `easy`, `medium`, `hard`, with tiers `smoke`, `standard`, `full`.
- A Phase 10 schema should either map corpus `target_class` to protocol `category`, or explicitly version both dimensions (`target_class` and `protocol_category`) so reports are not ambiguous.

## Existing benchmark script contract mismatches

The current scripts are useful as legacy inputs, but they do not satisfy the official protocol without normalization.

| Surface | Current emitted contract | Main mismatch vs protocol |
|---|---|---|
| `scripts/benchmark_batch_http.tl` | `*_report.json`, `*_responses.csv`, `*_summary.txt`; report top-level `timestamp_utc`, `run_label`, `status`, `config`, `metrics`, `samples`, `checks`; CSV `url,status,body_len,expected_status,json_ok` | Missing `run_id`, `protocol_version`, `manifest_version`, `window_id`, `target_id`, `attempt`, `status_code`, `success`, `duration_ms`, `bytes_received`, `error_class`, `validation_passed`, `worker_id`, `concurrency_level`; no `raw.jsonl`/`system-metrics.json` |
| `scripts/benchmark_all_sites.ps1` | Aggregate `schema_version = bench.report.v1`, `transport_results`, `runs`, synthetic/fallback reports, uplift fields | Non-protocol transport/uplift abstraction; can inflate claims if fallback deterministic timing is treated as real performance; artifact names differ |
| `scripts/benchmark_scaling_s0s1.ps1` | `schema_version = bench.pilot_scaling.v1`, rows by cohort/worker count, optional local mock server | Scaling proof only; not official matrix/windows/repetitions; no official raw rows/system metrics |
| `scripts/run_baseline_benchmark_500.ps1` | `baseline_benchmark_summary.json` with launcher aggregates | Proves launch/artifact aggregation more than extraction quality; not protocol row contract |
| `scripts/benchmark_copy_engine.ps1` and `generate_copy_benchmark_dataset.ps1` | Copy-engine dataset/report contracts | Out of scraper/Firecrawl comparison scope; has its own protocol and explicit anti-inflation reporting rules |
| `scripts/benchmark_compiler_parser.ps1` | Compiler/parser timings | Out of scraper/Firecrawl comparison scope |

`docs/benchmarks/monthly-report-2026-04.md` already documents the core quality issue: the April report is `CALIBRATION`, launcher completion was reliable, but JSON/GraphQL success was `0%`; it explicitly says existing evidence proves launcher mechanics more than extraction capability. That aligns with BLK-014.

## Required Phase 10 local/mock output contract

A local/mock comparison output should be a strict, protocol-compatible wrapper around current scripts and any Firecrawl contract mock. Recommended schema/version names are illustrative; the important requirement is that fields are explicit and testable.

### Directory layout

```text
artifacts/phase10/<run_id>/
  config.json
  summary.json
  kpi.csv
  errors.csv
  raw.jsonl
  system-metrics.json
  comparison.json
  non-claims.json
```

If the official protocol root remains mandatory, mirror or copy the same files under `artifacts/benchmarks/<yyyy-mm>/<run_id>/` only after gates agree.

### `config.json` required fields

- `schema_version`: e.g. `tallow.benchmark.config.v1`.
- `run_id`.
- `protocol_version` and source path (`docs/benchmarks/benchmark-protocol.md`).
- `manifest_version`, `manifest_path`, `manifest_sha256` when available.
- `mode`: enum such as `local_mock`, `offline_contract`, `approved_live`.
- `approved_live`: boolean; must be `false` for autonomous Phase 10 proof.
- `providers`: array with entries for `tallow` and `firecrawl`, each including:
  - `provider_id` (`tallow`, `firecrawl`),
  - `adapter_id`,
  - `adapter_mode` (`local_mock`, `contract_mock`, `approved_live`),
  - `contract_source` paths (for Firecrawl: local OpenAPI/SDK files),
  - `service_started`: boolean,
  - `uses_paid_api`: boolean,
  - `secrets_used`: boolean.
- `matrix`: concurrency, windows, repetitions, target set/tier.
- `retry_policy`: max attempts, backoff, retryable/non-retryable classes.
- `environment`: OS, CPU/RAM, commit SHA, binary path/version if used.
- `redaction`: confirms no secrets, headers/bodies redacted or mock-only.
- `non_claims`: embedded list or reference to `non-claims.json`.

### `raw.jsonl` required fields

Every row should include the official protocol fields plus comparison-safe fields:

```json
{
  "run_id": "string",
  "protocol_version": "string",
  "manifest_version": "string",
  "window_id": "A|B|MOCK|NA",
  "timestamp_utc": "ISO-8601",
  "target_id": "string",
  "url": "string-or-redacted",
  "attempt": 1,
  "status_code": 200,
  "success": true,
  "duration_ms": 12.3,
  "bytes_received": 1234,
  "error_class": "none|timeout|http_4xx|http_5xx|validation|other",
  "validation_passed": true,
  "worker_id": "string",
  "concurrency_level": 50,
  "provider_id": "tallow|firecrawl",
  "adapter_mode": "local_mock|contract_mock|approved_live",
  "target_class": "easy|medium|hard|null",
  "protocol_category": "static|dynamic|graphql|auth-wall|rate-limited|null",
  "validation_rule_id": "string|null",
  "retryable": false,
  "terminal_attempt": true,
  "billable_unit_count": 0,
  "cost_usd_estimate": 0.0,
  "content_metrics": {
    "markdown_chars": 0,
    "html_chars": 0,
    "json_fields": 0
  },
  "non_claims": ["local/mock only", "not live Firecrawl performance"]
}
```

For local/mock rows, `window_id` should not pretend to be protocol A/B internet windows unless the run actually occurs in that approved live window. Use `MOCK` or `NA` and mark aggregates as non-official/calibration.

### `summary.json` required fields

- `schema_version`.
- `run_id`, `generated_at_utc`.
- `status`: `PASS`, `FAIL`, or `CALIBRATION`.
- `mode` and `approved_live`.
- `protocol_compliance`: explicit booleans for row schema, artifact set, matrix coverage, target manifest, retry policy, system metrics.
- `coverage`: planned/executed/missing for concurrency levels, windows, repetitions, targets, providers.
- `kpis`: throughput, P50/P95 latency, success rate, validation pass rate, error rates, RSS/CPU metrics where measured.
- `comparison`: provider-normalized rollups only if both providers ran under the same mode/target/matrix.
- `quality`: validation failures, unresolved count, extraction/data quality counts.
- `errors`: counts by normalized class.
- `artifact_index`: paths and hashes for config/summary/kpi/errors/raw/system metrics.
- `blockers`: references to BLK-013, BLK-014, BLK-016 when applicable.
- `non_claims`: required; see below.

### `kpi.csv` required columns

Minimum useful columns:

```text
run_id,provider_id,adapter_mode,protocol_version,manifest_version,window_id,concurrency_level,repetition,target_class,protocol_category,targets,total_attempts,terminal_attempts,success_count,success_rate,validation_pass_count,validation_pass_rate,throughput_rps,p50_latency_ms,p95_latency_ms,timeout_rate,http_429_rate,http_5xx_rate,http_4xx_rate,validation_error_rate,bytes_received_total,rss_peak_mb,rss_p95_mb,cpu_seconds,cpu_seconds_per_1000_success,cost_usd_estimate,cost_per_1k_success_usd,status,non_claims_applied
```

### `errors.csv` required columns

```text
run_id,provider_id,adapter_mode,window_id,concurrency_level,repetition,target_id,url_redacted,attempt,status_code,error_class,error_code,error_message_redacted,retryable,terminal_attempt,validation_rule_id,validation_passed,human_action
```

### `system-metrics.json` required fields

- `schema_version`.
- `run_id`.
- `mode` and `measurement_method` (`measured`, `not_available`, `mock_constant`, etc.).
- `host`: OS/kernel, CPU model/count, RAM, network note.
- `process`: binary path/version, command line redacted.
- `rss_peak_mb`, `rss_p95_mb`, `cpu_seconds`, `cpu_seconds_per_1000_success`.
- `sample_interval_ms`, `started_at_utc`, `ended_at_utc`.
- `limitations`: required if values are not measured.

### `non-claims.json` required fields

A Phase 10 local/mock proof must explicitly state:

- no live scraping/crawling was performed;
- no paid APIs or Firecrawl cloud credits were used;
- Firecrawl service was not started unless a future approved-live/service gate says otherwise;
- local/mock throughput or latency is not live Firecrawl performance;
- local/mock Tallow results are not production scraper readiness;
- no regression pass can be claimed without stable baseline + full protocol matrix;
- no deploy/release/Windows support claim.

## Firecrawl API/OpenAPI/SDK reference surface

Local Firecrawl files found and audited as contract references only:

- `firecrawl-self-hosted/apps/api/v1-openapi.json`
- `firecrawl-self-hosted/apps/api/openapi.json`
- `firecrawl-self-hosted/apps/api/openapi-v0.json`
- `firecrawl-self-hosted/apps/api/src/routes/v1.ts`
- `firecrawl-self-hosted/apps/api/src/routes/v2.ts`
- `firecrawl-self-hosted/apps/js-sdk/firecrawl/src/v1/index.ts`
- `firecrawl-self-hosted/apps/js-sdk/firecrawl/src/v2/types.ts`
- `firecrawl-self-hosted/apps/js-sdk/firecrawl/src/v2/methods/{scrape,crawl,batch,map,search,extract,usage}.ts`

Relevant local Firecrawl contract concepts for a comparison adapter:

- V1 OpenAPI paths include `/scrape`, `/batch/scrape`, `/batch/scrape/{id}`, `/batch/scrape/{id}/errors`, `/crawl`, `/crawl/{id}`, `/crawl/{id}/errors`, `/map`, `/search`.
- V1 `ScrapeOptions` includes `formats`, `onlyMainContent`, `includeTags`, `excludeTags`, `maxAge`, `headers`, `waitFor`, `mobile`, `skipTlsVerification`, `timeout`, `parsePDF`, `jsonOptions`, `actions`, `location`, `removeBase64Images`, `blockAds`, `proxy`, `changeTrackingOptions`, `storeInCache`.
- V1 response/status concepts include `success`, `data`, `id`, `url`, `status`, `total`, `completed`, `creditsUsed`, `expiresAt`, `next`, `errors`, `robotsBlocked`.
- V2 API routes exist in code for `/v2/scrape`, `/v2/batch/scrape`, `/v2/crawl`, `/v2/map`, `/v2/search`, `/v2/extract`, status/error endpoints, `concurrency-check`, `team/queue-status`, and browser/agent endpoints.
- JS SDK v2 `Document` supports `markdown`, `html`, `rawHtml`, `json`, `summary`, `metadata`, `links`, `images`, `screenshot`, `audio`, `attributes`, `actions`, `answer`, `warning`, `changeTracking`, `branding`.
- JS SDK v2 metadata exposes useful benchmark/comparison fields: `statusCode`, `sourceURL`, `creditsUsed`, `proxyUsed`, `cacheState`, `concurrencyLimited`, `concurrencyQueueDurationMs`, and `error`.

Contract need: a Firecrawl comparison should normalize Firecrawl response concepts into the benchmark row contract without pretending that Tallow and Firecrawl produce identical artifacts. For example, Firecrawl `Document.markdown/html/rawHtml/json/metadata.statusCode/metadata.creditsUsed` should map into provider-specific `raw_provider_response` metadata and protocol-level `status_code`, `success`, `validation_passed`, `bytes_received`, and cost/credit fields.

## Apples-to-apples Firecrawl comparison contract requirements

A valid comparison requires all of the following:

1. Same target manifest, same target class/category mapping, same validation rule IDs.
2. Same mode. Do not compare `tallow_local_mock` against `firecrawl_live` or vice versa as a primary claim.
3. Same official matrix or clearly marked partial/calibration matrix.
4. Same retry accounting: attempts, terminal attempts, retryable/non-retryable classes.
5. Same success definition: transport success is separate from validation/data-quality success.
6. Same content-output objective, e.g. `markdown` only, or `html + markdown`, or schema extraction; record this in `config.json`.
7. Same cost semantics normalized as `cost_usd_estimate`, `billable_unit_count`, `cost_per_1k_success_usd`; for local/mock, cost must be `0` or `not_applicable`, not inferred live pricing.
8. Firecrawl contract source recorded: OpenAPI/SDK file path and version, plus adapter mapping version.
9. Raw provider responses redacted or reduced to deterministic metadata in artifacts.
10. Non-claims attached to every summary/comparison output.

Recommended local/mock provider IDs:

- `tallow_local_mock`: Tallow harness using deterministic/local mock target responses.
- `firecrawl_contract_mock`: synthetic adapter that validates request/response shape against local Firecrawl OpenAPI/SDK-derived expectations without starting Firecrawl.
- `firecrawl_self_hosted_approved_live`: reserved for future human-approved local service runs.
- `firecrawl_cloud_approved_live`: reserved for future human-approved paid/cloud runs.

## Missing schemas/tests/contracts

Missing or absent surfaces that block Phase 10 acceptance:

- No `schemas/**bench*` JSON Schema files exist.
- No `benchmarks/targets/v1-targets.json` exists, despite the official protocol naming it as the fixed official target manifest.
- No `tests/**benchmark**` files exist under top-level `tests/`.
- No `scripts/compare_*` files exist.
- No Phase 10 artifact directory exists yet under `artifacts/phase10`.
- No explicit schema validates `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, or `system-metrics.json`.
- No test currently proves that local/mock output includes required non-claims and cannot be mistaken for live benchmark evidence.
- No test currently proves Firecrawl adapter mapping from OpenAPI/SDK fields into normalized benchmark rows.

## Blocker mapping

- `BLK-013` (protocol/script mismatch): still open. Scripts emit ad hoc benchmark artifacts and do not produce official protocol rows/artifact set.
- `BLK-014` (launcher completion vs extraction quality): still open. Existing report surfaces include launch completion and HTTP/JSON parse metrics, but not protocol-grade extraction validation across a fixed manifest.
- `BLK-016` (Tallow vs Firecrawl harness missing): still open. Local Firecrawl references exist, but no `compare_*` harness or normalized comparison schema exists.

## Command evidence

The following commands were run locally in `/mnt/Personal/Nixe`. They were read-only/discovery commands and did not start Firecrawl or perform live scraping.

### Workspace/status check

Command:

```bash
pwd && git status --short -- docs/benchmarks scripts firecrawl-self-hosted tests docs/mega/phase10-benchmarks-firecrawl-10agent | wc -l && git status --short -- docs/mega/phase10-benchmarks-firecrawl-10agent | head -n 20
```

Output:

```text
/mnt/Personal/Nixe
185
?? docs/mega/phase10-benchmarks-firecrawl-10agent/
```

### Selected contract-surface inventory

Command:

```bash
python3 - <<'PY'
from pathlib import Path
repo=Path('/mnt/Personal/Nixe')
paths=[]
for root in ['docs/benchmarks','scripts','tests','firecrawl-self-hosted/apps/api','firecrawl-self-hosted/apps/js-sdk/firecrawl/src']:
    base=repo/root
    if not base.exists():
        print(f'MISSING {root}')
        continue
    for p in sorted(base.rglob('*')):
        if p.is_file():
            rel=p.relative_to(repo)
            s=str(rel)
            if root=='docs/benchmarks' or 'benchmark' in p.name.lower() or 'compare' in p.name.lower() or p.name in ['openapi.json','v1-openapi.json','openapi-v0.json','v1.ts','types.ts'] or '/v2/methods/' in s or '/v1/index.ts' in s:
                paths.append(s)
for s in paths[:200]:
    print(s)
print(f'TOTAL_SELECTED={len(paths)}')
PY
```

Output:

```text
docs/benchmarks/benchmark-corpus.md
docs/benchmarks/benchmark-protocol.md
docs/benchmarks/competitor-references.md
docs/benchmarks/copy-benchmark-protocol.md
docs/benchmarks/monthly-report-2026-04.md
docs/benchmarks/monthly-report-template.md
docs/benchmarks/no-regression-thresholds.md
scripts/benchmark_all_sites.ps1
scripts/benchmark_batch_http.tl
scripts/benchmark_compiler_parser.ps1
scripts/benchmark_copy_engine.ps1
scripts/benchmark_scaling_s0s1.ps1
scripts/generate_copy_benchmark_dataset.ps1
scripts/run_baseline_benchmark_500.ps1
firecrawl-self-hosted/apps/api/openapi-v0.json
firecrawl-self-hosted/apps/api/openapi.json
firecrawl-self-hosted/apps/api/src/controllers/v1/types.ts
firecrawl-self-hosted/apps/api/src/controllers/v2/types.ts
firecrawl-self-hosted/apps/api/src/lib/branding/types.ts
firecrawl-self-hosted/apps/api/src/routes/v1.ts
firecrawl-self-hosted/apps/api/src/scraper/scrapeURL/engines/pdf/types.ts
firecrawl-self-hosted/apps/api/src/services/autumn/types.ts
firecrawl-self-hosted/apps/api/src/services/billing/types.ts
firecrawl-self-hosted/apps/api/src/services/webhook/types.ts
firecrawl-self-hosted/apps/api/src/types.ts
firecrawl-self-hosted/apps/api/v1-openapi.json
firecrawl-self-hosted/apps/js-sdk/firecrawl/src/v1/index.ts
firecrawl-self-hosted/apps/js-sdk/firecrawl/src/v2/methods/agent.ts
firecrawl-self-hosted/apps/js-sdk/firecrawl/src/v2/methods/batch.ts
firecrawl-self-hosted/apps/js-sdk/firecrawl/src/v2/methods/browser.ts
firecrawl-self-hosted/apps/js-sdk/firecrawl/src/v2/methods/crawl.ts
firecrawl-self-hosted/apps/js-sdk/firecrawl/src/v2/methods/extract.ts
firecrawl-self-hosted/apps/js-sdk/firecrawl/src/v2/methods/map.ts
firecrawl-self-hosted/apps/js-sdk/firecrawl/src/v2/methods/scrape.ts
firecrawl-self-hosted/apps/js-sdk/firecrawl/src/v2/methods/search.ts
firecrawl-self-hosted/apps/js-sdk/firecrawl/src/v2/methods/usage.ts
firecrawl-self-hosted/apps/js-sdk/firecrawl/src/v2/types.ts
TOTAL_SELECTED=37
```

### Firecrawl OpenAPI summary

Command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
repo=Path('/mnt/Personal/Nixe')
for rel in ['firecrawl-self-hosted/apps/api/v1-openapi.json','firecrawl-self-hosted/apps/api/openapi.json','firecrawl-self-hosted/apps/api/openapi-v0.json']:
    p=repo/rel
    data=json.loads(p.read_text())
    paths=data.get('paths',{})
    comps=data.get('components',{}).get('schemas',{})
    print(f'{rel}: openapi={data.get("openapi")} info.version={data.get("info",{}).get("version")} paths={len(paths)} schemas={len(comps)}')
    for key in ['/scrape','/batch/scrape','/batch/scrape/{id}','/batch/scrape/{id}/errors','/crawl','/crawl/{id}','/crawl/{id}/errors','/map','/search']:
        if key in paths:
            methods=','.join(sorted(paths[key].keys()))
            print(f'  {key}: {methods}')
    for name in ['ScrapeOptions','ScrapeResponse','BatchScrapeResponseObj','BatchScrapeStatusResponseObj','CrawlResponse','CrawlStatusResponseObj','CrawlErrorsResponseObj','Document']:
        schema=comps.get(name)
        if schema:
            props=schema.get('properties',{})
            req=schema.get('required',[])
            print(f'  schema {name}: props={list(props)[:20]} required={req}')
PY
```

Output:

```text
firecrawl-self-hosted/apps/api/v1-openapi.json: openapi=3.0.0 info.version=v1 paths=18 schemas=10
  /scrape: post
  /batch/scrape: post
  /batch/scrape/{id}: delete,get,parameters
  /batch/scrape/{id}/errors: get,parameters
  /crawl: post
  /crawl/{id}: delete,get,parameters
  /crawl/{id}/errors: get,parameters
  /map: post
  /search: post
  schema ScrapeOptions: props=['formats', 'onlyMainContent', 'includeTags', 'excludeTags', 'maxAge', 'headers', 'waitFor', 'mobile', 'skipTlsVerification', 'timeout', 'parsePDF', 'jsonOptions', 'actions', 'location', 'removeBase64Images', 'blockAds', 'proxy', 'changeTrackingOptions', 'storeInCache'] required=[]
  schema ScrapeResponse: props=['success', 'data'] required=[]
  schema BatchScrapeResponseObj: props=['success', 'id', 'url', 'invalidURLs'] required=[]
  schema BatchScrapeStatusResponseObj: props=['status', 'total', 'completed', 'creditsUsed', 'expiresAt', 'next', 'data'] required=[]
  schema CrawlResponse: props=['success', 'id', 'url'] required=[]
  schema CrawlStatusResponseObj: props=['status', 'total', 'completed', 'creditsUsed', 'expiresAt', 'next', 'data'] required=[]
  schema CrawlErrorsResponseObj: props=['errors', 'robotsBlocked'] required=[]
firecrawl-self-hosted/apps/api/openapi.json: openapi=3.0.0 info.version=1.0.0 paths=18 schemas=10
  /scrape: post
  /batch/scrape: post
  /batch/scrape/{id}: delete,get,parameters
  /batch/scrape/{id}/errors: get,parameters
  /crawl: post
  /crawl/{id}: delete,get,parameters
  /crawl/{id}/errors: get,parameters
  /map: post
  /search: post
  schema ScrapeOptions: props=['formats', 'onlyMainContent', 'includeTags', 'excludeTags', 'maxAge', 'headers', 'waitFor', 'mobile', 'skipTlsVerification', 'timeout', 'parsePDF', 'jsonOptions', 'actions', 'location', 'removeBase64Images', 'blockAds', 'proxy', 'changeTrackingOptions', 'storeInCache'] required=[]
  schema ScrapeResponse: props=['success', 'data'] required=[]
  schema BatchScrapeResponseObj: props=['success', 'id', 'url', 'invalidURLs'] required=[]
  schema BatchScrapeStatusResponseObj: props=['status', 'total', 'completed', 'creditsUsed', 'expiresAt', 'next', 'data'] required=[]
  schema CrawlResponse: props=['success', 'id', 'url'] required=[]
  schema CrawlStatusResponseObj: props=['status', 'total', 'completed', 'creditsUsed', 'expiresAt', 'next', 'data'] required=[]
  schema CrawlErrorsResponseObj: props=['errors', 'robotsBlocked'] required=[]
firecrawl-self-hosted/apps/api/openapi-v0.json: openapi=3.0.0 info.version=0.0.0 paths=5 schemas=4
  /scrape: post
  /crawl: post
  /search: post
  schema ScrapeResponse: props=['success', 'data'] required=[]
  schema CrawlResponse: props=['jobId'] required=[]
  schema CrawlStatusResponseObj: props=['markdown', 'content', 'html', 'rawHtml', 'index', 'metadata'] required=[]
```

### Firecrawl schema property detail

Command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
p=Path('/mnt/Personal/Nixe/firecrawl-self-hosted/apps/api/v1-openapi.json')
data=json.loads(p.read_text())
comps=data['components']['schemas']
for name in ['ScrapeOptions','ScrapeResponse','CrawlStatusResponseObj','BatchScrapeStatusResponseObj','CrawlErrorsResponseObj']:
    s=comps[name]
    print(f'[{name}]')
    for k,v in s.get('properties',{}).items():
        typ=v.get('type') or v.get('$ref') or ('oneOf' if 'oneOf' in v else 'anyOf' if 'anyOf' in v else 'array' if v.get('type')=='array' else 'object')
        enum=v.get('enum')
        if k=='formats':
            items=v.get('items',{})
            print(f'  {k}: type={v.get("type")} items_keys={list(items.keys())}')
        elif enum:
            print(f'  {k}: type={typ} enum={enum}')
        else:
            print(f'  {k}: type={typ}')
PY
```

Output:

```text
[ScrapeOptions]
  formats: type=array items_keys=['type', 'enum']
  onlyMainContent: type=boolean
  includeTags: type=array
  excludeTags: type=array
  maxAge: type=integer
  headers: type=object
  waitFor: type=integer
  mobile: type=boolean
  skipTlsVerification: type=boolean
  timeout: type=integer
  parsePDF: type=boolean
  jsonOptions: type=object
  actions: type=array
  location: type=object
  removeBase64Images: type=boolean
  blockAds: type=boolean
  proxy: type=string enum=['basic', 'enhanced', 'auto']
  changeTrackingOptions: type=object
  storeInCache: type=boolean
[ScrapeResponse]
  success: type=boolean
  data: type=object
[CrawlStatusResponseObj]
  status: type=string
  total: type=integer
  completed: type=integer
  creditsUsed: type=integer
  expiresAt: type=string
  next: type=string
  data: type=array
[BatchScrapeStatusResponseObj]
  status: type=string
  total: type=integer
  completed: type=integer
  creditsUsed: type=integer
  expiresAt: type=string
  next: type=string
  data: type=array
[CrawlErrorsResponseObj]
  errors: type=array
  robotsBlocked: type=array
```

### Protocol-vs-script field comparison and local schema/test inventory

Command:

```bash
python3 - <<'PY'
from pathlib import Path
repo=Path('/mnt/Personal/Nixe')
protocol_rows=['run_id','protocol_version','manifest_version','window_id','timestamp_utc','target_id','url','attempt','status_code','success','duration_ms','bytes_received','error_class','validation_passed','worker_id','concurrency_level']
protocol_artifacts=['config.json','summary.json','kpi.csv','errors.csv','raw.jsonl','system-metrics.json']
script_report_fields={
 'benchmark_batch_http.tl top': ['timestamp_utc','run_label','status','config','metrics','samples','checks'],
 'benchmark_batch_http.tl config': ['output_prefix','concurrency','waves','expected_status','cost_per_1000_requests_usd','request_count','url_count'],
 'benchmark_batch_http.tl metrics': ['elapsed_ms','throughput_rps','ok_count','expected_status_count','json_ok_count','empty_body_count','total_bytes','avg_body_len','success_rate_pct','expected_status_rate_pct','json_parse_rate_pct','estimated_cost_usd'],
 'benchmark_batch_http.tl csv': ['url','status','body_len','expected_status','json_ok'],
 'benchmark_all_sites.ps1 aggregate top': ['schema_version','timestamp_utc','benchmark_id','report_root','benchmark','settings','baseline','target_table','metric_schema','summary','transport_results','runs'],
 'benchmark_scaling_s0s1.ps1 top': ['schema_version','generated_at_utc','repo_root','benchmark_script','tallow_command','worker_counts','waves','linearity_threshold','use_local_mock_server','mock_server','cohorts','summary','rows'],
 'run_baseline_benchmark_500.ps1 top': ['benchmark','launch','aggregates','missing_summary_run_dirs'],
}
print('PROTOCOL_JSONL_FIELDS=' + ','.join(protocol_rows))
print('PROTOCOL_ARTIFACTS=' + ','.join(protocol_artifacts))
for name, fields in script_report_fields.items():
    missing=[f for f in protocol_rows if f not in fields]
    print(f'{name}: fields={",".join(fields)}')
    print(f'{name}: missing_protocol_fields={",".join(missing) if missing else "none"}')
# schemas/tests local
schema_hits=[]
for base in ['schemas','docs/benchmarks','scripts','tests']:
    p=repo/base
    if p.exists():
        for f in p.rglob('*'):
            if f.is_file() and ('benchmark' in f.name.lower() or 'bench' in str(f).lower()) and f.suffix.lower() in ['.json','.schema','.md','.ps1','.tl','.py']:
                schema_hits.append(str(f.relative_to(repo)))
print('BENCH_RELATED_LOCAL_FILES=' + str(len(schema_hits)))
for s in schema_hits[:80]: print('  '+s)
PY
```

Output:

```text
PROTOCOL_JSONL_FIELDS=run_id,protocol_version,manifest_version,window_id,timestamp_utc,target_id,url,attempt,status_code,success,duration_ms,bytes_received,error_class,validation_passed,worker_id,concurrency_level
PROTOCOL_ARTIFACTS=config.json,summary.json,kpi.csv,errors.csv,raw.jsonl,system-metrics.json
benchmark_batch_http.tl top: fields=timestamp_utc,run_label,status,config,metrics,samples,checks
benchmark_batch_http.tl top: missing_protocol_fields=run_id,protocol_version,manifest_version,window_id,target_id,url,attempt,status_code,success,duration_ms,bytes_received,error_class,validation_passed,worker_id,concurrency_level
benchmark_batch_http.tl config: fields=output_prefix,concurrency,waves,expected_status,cost_per_1000_requests_usd,request_count,url_count
benchmark_batch_http.tl config: missing_protocol_fields=run_id,protocol_version,manifest_version,window_id,timestamp_utc,target_id,url,attempt,status_code,success,duration_ms,bytes_received,error_class,validation_passed,worker_id,concurrency_level
benchmark_batch_http.tl metrics: fields=elapsed_ms,throughput_rps,ok_count,expected_status_count,json_ok_count,empty_body_count,total_bytes,avg_body_len,success_rate_pct,expected_status_rate_pct,json_parse_rate_pct,estimated_cost_usd
benchmark_batch_http.tl metrics: missing_protocol_fields=run_id,protocol_version,manifest_version,window_id,timestamp_utc,target_id,url,attempt,status_code,success,duration_ms,bytes_received,error_class,validation_passed,worker_id,concurrency_level
benchmark_batch_http.tl csv: fields=url,status,body_len,expected_status,json_ok
benchmark_batch_http.tl csv: missing_protocol_fields=run_id,protocol_version,manifest_version,window_id,timestamp_utc,target_id,attempt,status_code,success,duration_ms,bytes_received,error_class,validation_passed,worker_id,concurrency_level
benchmark_all_sites.ps1 aggregate top: fields=schema_version,timestamp_utc,benchmark_id,report_root,benchmark,settings,baseline,target_table,metric_schema,summary,transport_results,runs
benchmark_all_sites.ps1 aggregate top: missing_protocol_fields=run_id,protocol_version,manifest_version,window_id,target_id,url,attempt,status_code,success,duration_ms,bytes_received,error_class,validation_passed,worker_id,concurrency_level
benchmark_scaling_s0s1.ps1 top: fields=schema_version,generated_at_utc,repo_root,benchmark_script,tallow_command,worker_counts,waves,linearity_threshold,use_local_mock_server,mock_server,cohorts,summary,rows
benchmark_scaling_s0s1.ps1 top: missing_protocol_fields=run_id,protocol_version,manifest_version,window_id,timestamp_utc,target_id,url,attempt,status_code,success,duration_ms,bytes_received,error_class,validation_passed,worker_id,concurrency_level
run_baseline_benchmark_500.ps1 top: fields=benchmark,launch,aggregates,missing_summary_run_dirs
run_baseline_benchmark_500.ps1 top: missing_protocol_fields=run_id,protocol_version,manifest_version,window_id,timestamp_utc,target_id,url,attempt,status_code,success,duration_ms,bytes_received,error_class,validation_passed,worker_id,concurrency_level
BENCH_RELATED_LOCAL_FILES=14
  docs/benchmarks/benchmark-corpus.md
  docs/benchmarks/benchmark-protocol.md
  docs/benchmarks/competitor-references.md
  docs/benchmarks/copy-benchmark-protocol.md
  docs/benchmarks/monthly-report-2026-04.md
  docs/benchmarks/monthly-report-template.md
  docs/benchmarks/no-regression-thresholds.md
  scripts/benchmark_all_sites.ps1
  scripts/benchmark_batch_http.tl
  scripts/benchmark_compiler_parser.ps1
  scripts/benchmark_copy_engine.ps1
  scripts/benchmark_scaling_s0s1.ps1
  scripts/generate_copy_benchmark_dataset.ps1
  scripts/run_baseline_benchmark_500.ps1
```

### Missing manifest/artifacts/tests check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
repo=Path('/mnt/Personal/Nixe')
checks=['benchmarks/targets/v1-targets.json','artifacts/phase10','tests']
for rel in checks:
    p=repo/rel
    print(f'{rel}: exists={p.exists()} type={"dir" if p.is_dir() else "file" if p.is_file() else "missing"}')
bench_tests=[]
if (repo/'tests').exists():
    for p in (repo/'tests').rglob('*'):
        if p.is_file() and 'benchmark' in str(p.relative_to(repo)).lower():
            bench_tests.append(str(p.relative_to(repo)))
print('tests/**benchmark** count=' + str(len(bench_tests)))
for p in bench_tests[:50]: print('  '+p)
PY
```

Output:

```text
benchmarks/targets/v1-targets.json: exists=False type=missing
artifacts/phase10: exists=False type=missing
tests: exists=True type=dir
tests/**benchmark** count=0
```

### Compare/benchmark script check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
repo=Path('/mnt/Personal/Nixe')
compare=sorted(str(p.relative_to(repo)) for p in (repo/'scripts').glob('compare_*'))
benchmark=sorted(str(p.relative_to(repo)) for p in (repo/'scripts').glob('benchmark_*'))
print('scripts/compare_* count=' + str(len(compare)))
for p in compare: print('  '+p)
print('scripts/benchmark_* count=' + str(len(benchmark)))
for p in benchmark: print('  '+p)
PY
```

Output:

```text
scripts/compare_* count=0
scripts/benchmark_* count=5
  scripts/benchmark_all_sites.ps1
  scripts/benchmark_batch_http.tl
  scripts/benchmark_compiler_parser.ps1
  scripts/benchmark_copy_engine.ps1
  scripts/benchmark_scaling_s0s1.ps1
```

## Non-claims for this audit

This audit did not run benchmarks, crawl targets, start Firecrawl, access paid APIs, or validate live performance. It is a contract-surface report only. Any numbers quoted from existing docs are pre-existing documentation findings, not new Phase 10 benchmark evidence.
