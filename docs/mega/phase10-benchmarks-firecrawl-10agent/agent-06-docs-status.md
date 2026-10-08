# Agent 06 — Docs/status consistency audit

Phase: `phase10-benchmarks-firecrawl`  
Role: docs/status consistency audit  
Workspace: `/mnt/Personal/Nixe`  
Report-only output: `docs/mega/phase10-benchmarks-firecrawl-10agent/agent-06-docs-status.md`

## Scope and non-actions

Audited docs/status consistency for benchmark protocol, benchmark evidence, Firecrawl comparison language, stale wording, and acceptance boundaries across:

- `docs/benchmarks/**`
- phase/status docs under `docs/mega/**`
- Firecrawl self-hosted docs where needed for claim boundaries
- current scoped benchmark scripts only for docs/status cross-checks

I did **not** run live scraping/crawling, start Firecrawl, use paid APIs, access secrets, run large benchmarks, deploy/release, or edit shared docs. This report is the only file I modified.

## Executive finding

Current status docs are mostly truthful for Phase 10 pre-integration: BLK-013, BLK-014, and BLK-016 remain open; Phase 10 README has the correct local/mock/offline and no-performance-claim boundary. The main consistency risks to fix during serial integration are:

1. **Official protocol vs supporting docs/scripts drift**: `benchmark-protocol.md` requires protocol artifacts and a broad regression gate; `no-regression-thresholds.md` documents only success/unresolved gates; current `scripts/benchmark_*` do not contain the official artifact names or protocol-version fields.
2. **Benchmark taxonomy drift**: protocol uses target categories (`static`, `dynamic`, `graphql`, `auth-wall`, `rate-limited`); corpus uses difficulty classes (`easy`, `medium`, `hard`); system map says workload classes (`static HTTP`, `API/GraphQL`, `JS/browser fallback`, `crawl/map`, `structured extraction`). These need an explicit mapping before acceptance/status docs claim alignment.
3. **Prior evidence remains calibration only**: April report explicitly shows 500-connection launcher completion but `0%` JSON/GraphQL success and missing throughput/p95/rss KPIs. Do not close BLK-014 unless Phase 10 adds quality KPIs and keeps any baseline as bootstrap/local/mock unless approved live data exists.
4. **Firecrawl boundary is correctly present but fragile**: self-hosted Firecrawl docs state no Fire-engine anti-blocking layer; vendor README contains hosted product claims (`96%`, `P95 latency 3.4s`, “zero configuration”). Status docs must not import those hosted claims into local/self-hosted comparison results.
5. **No universal 1000x scraper claim found in scoped status docs**: copy benchmark docs include 100x/1000x wording, but they explicitly say not to advertise universal raw-throughput claims and are separate from scraper/Firecrawl acceptance.

## Detailed audit findings

### 1. Phase 10 README acceptance boundary is correct and should be preserved

`docs/mega/phase10-benchmarks-firecrawl-10agent/README.md` correctly says:

- objective is truthful protocol/comparison without inflated claims;
- BLK-013/014/016 are in scope;
- forbidden actions include live external scraping/crawling, paid APIs, large runs, Firecrawl startup, secrets, deploy/release, Windows work;
- default proof is local/mock/offline only;
- Phase 10 acceptance cannot claim live benchmarking, Firecrawl service readiness, paid API comparison, production scraper readiness, deploy/release readiness, or Windows support.

Recommendation: serial integration should reuse this language verbatim or nearly verbatim in final Phase 10 status updates.

### 2. BLK-013 remains valid: official protocol and current script/doc behavior still disagree

Evidence:

- `benchmark-protocol.md` requires per-run aggregates/artifacts: `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, `system-metrics.json`.
- Current `scripts/benchmark_*` files do not contain those exact official artifact names or `protocol_version` / `manifest_version` strings.
- Protocol references `benchmarks/targets/v1-targets.json`, but that file was not present in this checkout.
- `artifacts/benchmarks` and `artifacts/phase10` were not present before Phase 10 integration artifacts.

Implication: BLK-013 should not close unless serial integration adds or verifies protocol-grade artifact emission, at minimum for the accepted local/mock/offline slice.

### 3. Regression gate docs are narrower than the official protocol

`docs/benchmarks/no-regression-thresholds.md` documents a two-check `scripts/no_regression_gate.ps1` policy:

- success-rate regression;
- unresolved-count regression.

But `docs/benchmarks/benchmark-protocol.md` defines release blockers for:

- throughput;
- p95 latency;
- success rate;
- validation pass rate;
- error budget;
- memory ceiling;
- throughput stability CV.

Recommendation: after QA, either update no-regression docs to label the existing PowerShell gate as a legacy/partial gate, or add status language that Phase 10 only implemented a local/offline benchmark protocol gate and not full release-gating parity unless all protocol thresholds are covered.

### 4. Benchmark corpus/taxonomy mismatch needs integration mapping

Conflicting taxonomies found:

- Protocol target `category`: `static`, `dynamic`, `graphql`, `auth-wall`, `rate-limited`.
- Corpus difficulty classes: `easy`, `medium`, `hard`.
- System map workload classes: `static HTTP`, `API/GraphQL`, `JS/browser fallback`, `crawl/map`, `structured extraction`.
- BLK-016 next action asks for static scrape, browser scrape, crawl/map, and structured extraction.

Recommendation: serial integration should add a clear mapping, e.g. keep protocol categories as target traits, corpus difficulty as run tier/stratification, and Phase 10 comparison workloads as benchmark suites. Without this, “aligned protocol” claims are ambiguous.

### 5. BLK-014 evidence is calibration only; do not convert it into performance proof

`monthly-report-2026-04.md` is internally honest:

- status is `CALIBRATION`;
- 500-connection launch completed reliably;
- JSON/GraphQL success remained `0%`;
- current benchmark validates launcher mechanics more than extraction capability;
- throughput/p95/rss protocol KPIs are not emitted;
- re-baseline is needed before pass/fail gating.

Recommendation: if Phase 10 adds local/mock quality fixtures or schema validation, update BLK-014 as “local/mock quality KPI baseline added / live benchmark truth deferred” unless real approved data proves extraction quality. Do not claim speedup, production extraction readiness, or benchmark superiority.

### 6. Firecrawl comparison boundary: self-hosted baseline is not hosted Firecrawl proof

Consistent current mega-doc language:

- `tallow-1000x-system-map.md` says self-hosted Firecrawl is a strong API baseline, not hosted-equivalent magic.
- `tallow-1000x-docs-contract-map.md` cautions that self-hosted lacks hosted Fire-engine anti-blocking.
- `firecrawl-self-hosted/SELF_HOST.md` confirms limited Fire-engine access and manual configuration requirements.

Risk:

- `firecrawl-self-hosted/README.md` includes hosted/vendor claims: “Covers 96% of the web,” “P95 latency of 3.4s,” “zero configuration,” proxy orchestration, etc.

Recommendation: Phase 10 docs/status should treat Firecrawl README claims as vendor/product context only, not as local benchmark evidence. Any comparator harness that does not start Firecrawl should be described as an offline contract/API comparator, not Firecrawl service readiness.

### 7. Copy benchmark 100x/1000x language is adequately qualified

`docs/benchmarks/copy-benchmark-protocol.md` contains 100x/1000x language, but it is scoped to no-op, sparse/reflink/copy-range, manifest-cache, or tiny block-delta cases and explicitly says:

> Never advertise "1000x faster copy" as a universal raw-throughput result.

Recommendation: no immediate status correction needed, but serial integration should keep copy benchmark claims separate from scraper/Firecrawl claims.

## Status rows likely needing serial integration after QA

Do not update these until Phase 10 implementation gates and final independent QA pass. Suggested exact rows/sections:

1. `docs/mega/tallow-1000x-blocker-register.md`
   - Add a `## Phase 10 Status` section after Phase 9 status if accepted.
   - Update BLK-013 row only if benchmark scripts/tooling emit the accepted protocol artifact set; otherwise leave `Open`.
   - Update BLK-014 row only if quality metrics/baseline corpora are added and explicitly scoped; avoid “speedup” language.
   - Update BLK-016 row only if a comparator harness exists; distinguish `offline/local comparator harness` from `Firecrawl service benchmark`.

2. `docs/mega/tallow-1000x-capability-matrix.md`
   - Row `Benchmarks and release gates`: update evidence from Phase 10 artifacts/scripts/tests; likely status remains `Partial` unless full official release gates are implemented.
   - Row `Firecrawl self-hosted comparison baseline`: update to offline harness/local comparator if built; do not mark production/live benchmarked unless Firecrawl actually ran under approval.
   - Row `Firecrawl API/SDK ergonomics reference`: can remain `Implemented` as reference only.

3. `docs/mega/tallow-1000x-system-map.md`
   - `Tests, Benchmarks, And Verification` section: update lines describing scripts and benchmark signal.
   - `Firecrawl Self-Hosted Baseline` section: preserve self-host limitation and avoid hosted Fire-engine claims.

4. `docs/mega/tallow-1000x-docs-contract-map.md`
   - Benchmark Evidence rows for protocol/corpus/no-regression/monthly report.
   - External baseline rows for Firecrawl README/SELF_HOST.
   - Add Phase 10 report/artifact locations once finalized.

5. `docs/mega/tallow-1000x-phase-execution-log.md`
   - Add a Phase 10 acceptance entry only after serial integration/QA.
   - Replace “next pending phase is Phase 10” language in next-step section if Phase 10 is accepted.

6. `.hermes/project-memory.md`
   - Add Phase 10 checkpoint only after QA.
   - Current handoff should say whether Phase 10 is accepted for local/mock/offline benchmark tooling only, and what remains deferred.

7. `docs/mega/m1-m5-release-plan.md`
   - Treat as historical/roadmap unless explicitly refreshing release readiness. Its M4/M5 benchmark-release gates should not be interpreted as currently satisfied.

8. `docs/benchmarks/no-regression-thresholds.md`
   - Likely needs a later doc correction or “partial/legacy gate” note because it is narrower than `benchmark-protocol.md`.
   - This is a shared benchmark doc; update only in serial integration if allowed by QA.

## Commands run and exact outputs

### Scoped dirty-state check

Command:

```bash
git status --short -- docs/benchmarks docs/mega 'scripts/benchmark_*' 'scripts/compare_*' firecrawl-self-hosted 'tests/*benchmark*' 'tests/**/*benchmark*' artifacts/phase10 .hermes/project-memory.md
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

### Existence check for key paths

Command:

```bash
python3 - <<'PY'
from pathlib import Path
checks = [
    'benchmarks/targets/v1-targets.json',
    'artifacts/benchmarks',
    'artifacts/phase10',
    'scripts/no_regression_gate.ps1',
    'firecrawl-self-hosted/SELF_HOST.md',
]
for rel in checks:
    p = Path(rel)
    print(f'{rel}: exists={p.exists()} type={"dir" if p.is_dir() else "file" if p.is_file() else "missing"}')
PY
```

Output:

```text
benchmarks/targets/v1-targets.json: exists=False type=missing
artifacts/benchmarks: exists=False type=missing
artifacts/phase10: exists=False type=missing
scripts/no_regression_gate.ps1: exists=True type=file
firecrawl-self-hosted/SELF_HOST.md: exists=True type=file
```

### Benchmark script protocol-token check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
scripts = sorted(Path('scripts').glob('benchmark_*')) + sorted(Path('scripts').glob('compare_*'))
required = ['summary.json','kpi.csv','errors.csv','raw.jsonl','system-metrics.json','protocol_version','manifest_version']
for p in scripts:
    text = p.read_text(errors='replace').lower()
    hits = [r for r in required if r.lower() in text]
    print(f'{p}: hits={hits if hits else []}')
PY
```

Output:

```text
scripts/benchmark_all_sites.ps1: hits=[]
scripts/benchmark_batch_http.tl: hits=[]
scripts/benchmark_compiler_parser.ps1: hits=[]
scripts/benchmark_copy_engine.ps1: hits=[]
scripts/benchmark_scaling_s0s1.ps1: hits=[]
```

### Focused docs/status audit snippets

Command:

```bash
python3 - <<'PY'
from pathlib import Path
checks = [
('protocol_required_artifacts','docs/benchmarks/benchmark-protocol.md',[70,71,72,73,120,124,125,126,127,128,129,130]),
('protocol_gates','docs/benchmarks/benchmark-protocol.md',[94,97,98,99,100,101,102,103,105,108,109]),
('protocol_manifest','docs/benchmarks/benchmark-protocol.md',[13,14,18,21,22,23,24]),
('corpus_taxonomy','docs/benchmarks/benchmark-corpus.md',[6,7,8,9,10,11,13,16,17,18]),
('monthly_calibration','docs/benchmarks/monthly-report-2026-04.md',[10,11,12,13,14,56,57,58,59,60,62,67]),
('no_regression_scope','docs/benchmarks/no-regression-thresholds.md',[3,4,6,7,8,19,20,21,29]),
('firecrawl_refs','docs/benchmarks/competitor-references.md',[3,26,29,30,31]),
('blockers_phase10','docs/mega/tallow-1000x-blocker-register.md',[67,68,70]),
('capability_rows','docs/mega/tallow-1000x-capability-matrix.md',[58,59,60]),
('system_benchmark_rows','docs/mega/tallow-1000x-system-map.md',[293,294,295,300,301,318,332]),
('docs_contract_rows','docs/mega/tallow-1000x-docs-contract-map.md',[87,88,89,90,97,98]),
('phase10_boundary','docs/mega/phase10-benchmarks-firecrawl-10agent/README.md',[21,25,26,27,44,45,46,47,48,49,55,80]),
('firecrawl_self_host_limit','firecrawl-self-hosted/SELF_HOST.md',[21,23,24,26]),
('firecrawl_vendor_claims','firecrawl-self-hosted/README.md',[42,54,55,57]),
('copy_claim_boundary','docs/benchmarks/copy-benchmark-protocol.md',[143,151,153,154,159,160]),
]
for name,path,lines in checks:
    p=Path(path)
    print(f'## {name} :: {path}')
    text=p.read_text(errors='replace').splitlines()
    for n in lines:
        if 1 <= n <= len(text):
            print(f'{n}: {text[n-1]}')
    print()
PY
```

Output:

```text
## protocol_required_artifacts :: docs/benchmarks/benchmark-protocol.md
70: Required aggregates per run:
71: - `summary.json`
72: - `kpi.csv`
73: - `errors.csv`
120: ## Run Artifacts
124: Minimum artifact set:
125: - `config.json`
126: - `summary.json`
127: - `kpi.csv`
128: - `errors.csv`
129: - `raw.jsonl`
130: - `system-metrics.json`

## protocol_gates :: docs/benchmarks/benchmark-protocol.md
94: ## Regression Gating Thresholds
97: - Throughput regression: fail if decrease is `> 10%`.
98: - P95 latency regression: fail if increase is `> 15%`.
99: - Success rate regression: fail if absolute drop is `> 1.0 percentage point`.
100: - Validation pass regression: fail if absolute drop is `> 0.5 percentage point`.
101: - Error budget breach: fail if `timeout + 5xx + 429` increases by `> 20%` relative.
102: - Memory ceiling breach: fail if `rss_peak_mb` exceeds approved ceiling by any amount.
103: - Stability breach: fail if coefficient of variation for throughput across 3 repetitions is `> 0.12`.
105: ## Baseline Policy
108:   - Use current month as calibration only.
109:   - Mark all gates as `N/A (bootstrap)` and do not claim regression pass.

## protocol_manifest :: docs/benchmarks/benchmark-protocol.md
13: ### 1) Targets (Fixed Set)
14: - Use the same target manifest file for all official runs: `benchmarks/targets/v1-targets.json`.
18:   - `category` (`static`, `dynamic`, `graphql`, `auth-wall`, `rate-limited`)
21: - Any target additions/removals require:
22:   - New manifest version (`v2`, `v3`, ...)
23:   - Changelog entry
24:   - One month overlap reporting (old + new manifests side by side)

## corpus_taxonomy :: docs/benchmarks/benchmark-corpus.md
6: ## Target Difficulty Classes
7: | Class | Definition | Typical Site Traits | Expected Scraper Behavior |
8: |---|---|---|---|
9: | Easy | Low-friction public pages with stable HTML and minimal bot defenses. | Static HTML, predictable paths, no JS requirement, permissive rate limits. | Near-max success with low retries and low variance latency. |
10: | Medium | Moderately protected targets requiring headers/session handling and occasional JS rendering. | Dynamic endpoints, occasional WAF checks, inconsistent markup, soft throttling. | High success with controlled retries; moderate p95 latency spread. |
11: | Hard | High-friction targets with strong anti-bot controls and frequent structure/flow changes. | Aggressive WAF/challenges, auth walls, rotating fingerprints, strict per-IP limits. | Lower success ceiling, higher retries, and higher p95 latency/cost unless specialized bypass is used. |
13: ## Dataset Size Tiers
16: | Smoke | 10 | 5 | 2 | 17 | Fast validation of regressions after code/config changes. |
17: | Standard | 40 | 25 | 10 | 75 | Daily health/performance tracking and tuning. |
18: | Full | 120 | 80 | 40 | 240 | Weekly release-gate benchmark and major architecture comparison. |

## monthly_calibration :: docs/benchmarks/monthly-report-2026-04.md
10: ## Executive Summary
11: - Overall status: `CALIBRATION`
12: - Primary finding: 500-connection parallel launch completed reliably (artifacts generated for all runs), but JSON/GraphQL success remained `0%`.
13: - Biggest improvement: Launcher stability and artifact completeness at scale (`10/10` runs complete with summary/csv/full artifacts).
14: - Biggest regression: No functional extraction gain (`targets_success_json` still `0/50`).
56: ## Risks
57: 1. `Functional risk`: sustained `0%` JSON success means benchmark currently validates launcher mechanics more than extraction capability.
58: 2. `Benchmark quality risk`: all runs use a narrow 5-URL Apollo-focused set, so month-over-month signal may be biased and low-diversity.
59: 3. `Metric coverage risk`: protocol KPIs like throughput/p95/rss are not yet emitted in current artifacts, blocking full gate evaluation.
60: 4. `Endpoint drift risk`: high `404` share (60%) suggests stale or unsuitable target endpoints for GraphQL success goals.
62: ## Next Actions
67: 5. Re-baseline once diversified target set and telemetry are in place; then switch from `CALIBRATION` to pass/fail gating.

## no_regression_scope :: docs/benchmarks/no-regression-thresholds.md
3: ## Purpose
4: `scripts/no_regression_gate.ps1` blocks release promotion when benchmark quality regresses versus a baseline summary JSON.
6: The gate evaluates two required checks:
7: - success-rate regression
8: - unresolved-count regression
19: ## Threshold Parameters
20: - `-MaxSuccessRateDropPctPoints` (default: `1.0`)
21: - `-MaxUnresolvedIncreaseCount` (default: `0`)
29: Release gate fails if either condition is violated.

## firecrawl_refs :: docs/benchmarks/competitor-references.md
3: Last verified: 2026-04-27 (America/Chicago)
26: ## Firecrawl
29: | https://www.firecrawl.dev/pricing | Plan concurrency examples shown: Free `2`, Hobby `5`, Standard `50`, Growth `100`, Scale `150` concurrent requests/browsers. | Concurrency baseline for plan-tier comparisons. |
30: | https://docs.firecrawl.dev/billing | Billing model states `Scrape = 1 credit/page` and plans are subscription + credit based. | Convert credits to effective per-page cost in monthly KPI reports. |
31: | https://docs.firecrawl.dev/features/batch-scrape | Batch scrape supports concurrent processing for URL lists in one job. | Use as multi-URL batch benchmark mode vs single-request loops. |

## blockers_phase10 :: docs/mega/tallow-1000x-blocker-register.md
67: | BLK-013 | P1 | Benchmarks | Official scraper benchmark protocol and current benchmark scripts do not yet match. | `docs/benchmarks/benchmark-protocol.md` requires `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, `system-metrics.json`; current scripts mostly emit reports, CSVs, summaries, and aggregate files. | Phase 10 | Align benchmark scripts to official protocol and report by workload class. | Open |
68: | BLK-014 | P1 | Benchmark truth | Prior scraper benchmark evidence proves launcher completion more than extraction quality. | `docs/benchmarks/monthly-report-2026-04.md` recorded 10 parallel runs completed but 0 percent JSON/GraphQL success. | Phase 10 | Establish baseline corpora and extraction-quality KPIs before claiming speedups. | Open |
70: | BLK-016 | P2 | Firecrawl comparison | Firecrawl is a strong baseline, but no current apples-to-apples Tallow vs Firecrawl benchmark harness exists. | Firecrawl has Docker/API/SDK/test-suite hooks under `firecrawl-self-hosted/`; Tallow has benchmark docs/scripts, but no unified comparator. | Phase 10 | Build comparison harness for static scrape, browser scrape, crawl/map, and structured extraction. | Open |

## capability_rows :: docs/mega/tallow-1000x-capability-matrix.md
58: | Benchmarks and release gates | Performance/observability | Partial | `docs/benchmarks/benchmark-protocol.md`; `docs/benchmarks/benchmark-corpus.md`; `scripts/benchmark_all_sites.ps1`; `scripts/benchmark_scaling_s0s1.ps1` | Benchmark protocol exists; scripts do not yet emit all protocol artifacts | Convert benchmark claims to reproducible current runs after toolchain stabilization; report by workload class. | Medium |
59: | Firecrawl self-hosted comparison baseline | Comparison | Partial | `firecrawl-self-hosted/README.md`; `SELF_HOST.md`; `docker-compose.yaml`; `apps/api/`; `apps/test-suite/` | Self-hosted stack and test hooks exist; not yet benchmarked locally against Tallow | Create apples-to-apples benchmark harness for API, queue, extraction, browser, and self-host limits. | Medium |
60: | Firecrawl API/SDK ergonomics reference | Comparison/developer experience | Implemented | `firecrawl-self-hosted/apps/api/openapi.json`; JS/Python/Rust/Java/Elixir SDK READMEs | OpenAPI and SDK packages are present | Use as reference for future Tallow scraper API and SDK packaging. | Medium |

## system_benchmark_rows :: docs/mega/tallow-1000x-system-map.md
293: - Linux cargo test/check evidence is no longer blocked by BLK-020 after the Phase 1 fix; targeted non-live browser/compiler tests now pass, while broader benchmark/live-browser claims remain gated.
294: - Scraper benchmark docs are more mature than current benchmark scripts.
295: - A recorded April calibration had 10 parallel runs complete but 0 percent JSON/GraphQL success, so the current benchmark signal proves launch mechanics more than extraction quality.
300: - Benchmark scripts must produce the official protocol artifacts: `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, and `system-metrics.json`.
301: - Benchmarks must report by workload class: static HTTP, API/GraphQL, JS/browser fallback, crawl/map, and structured extraction.
318: - A vendored Firecrawl monorepo with Express/TypeScript API, queue workers, Playwright browser microservice, Redis, RabbitMQ, Postgres, SDKs, OpenAPI, tests, and load-test helpers.
332: - Self-hosted Firecrawl does not include the hosted Fire-engine anti-blocking layer unless the operator wires external services. Treat it as a strong self-hosted API baseline, not a magic hosted-equivalent competitor.

## docs_contract_rows :: docs/mega/tallow-1000x-docs-contract-map.md
87: | `docs/benchmarks/benchmark-protocol.md` | Contract | Official scraper benchmark artifact protocol. | Scripts must be aligned to emit required artifacts. |
88: | `docs/benchmarks/benchmark-corpus.md` | Contract | Defines smoke/standard/full benchmark classes. | Needs current corpus proof after runtime fix. |
89: | `docs/benchmarks/no-regression-thresholds.md` | Contract | Defines release gates. | Thresholds need current baseline data. |
90: | `docs/benchmarks/monthly-report-2026-04.md` | Evidence | Records a real calibration run. | Shows 10 completed parallel runs but 0 percent JSON/GraphQL success. |
97: | `firecrawl-self-hosted/README.md` | External baseline | Firecrawl product/API overview. | Vendored subtree; do not modify casually. |
98: | `firecrawl-self-hosted/SELF_HOST.md` | External baseline | Self-host limitations and setup. | Self-hosted lacks hosted Fire-engine anti-blocking layer. |

## phase10_boundary :: docs/mega/phase10-benchmarks-firecrawl-10agent/README.md
21: Align benchmark scripts with the official protocol and produce truthful local/mock or approved-live comparisons without inflated performance claims.
25: - `BLK-013`: official scraper benchmark protocol and current benchmark scripts do not yet match.
26: - `BLK-014`: prior benchmark evidence proves launcher completion more than extraction quality.
27: - `BLK-016`: no current apples-to-apples Tallow vs Firecrawl benchmark harness exists.
44: Autonomous work must not perform:
45: 
46: - live external scraping or crawling;
47: - paid API use or cost-bearing external services;
48: - large benchmark runs;
49: - starting Firecrawl services if resource-heavy or network-exposed;
55: Default allowed benchmark proof is local/mock/offline only.
80: Phase 10 can be accepted only for reproducible benchmark protocol/tooling and local/mock/offline proof artifacts. Performance claims require actual approved benchmark data. This phase must not claim live benchmarking, Firecrawl service readiness, paid API comparison, production scraper readiness, deploy/release readiness, or Windows support.

## firecrawl_self_host_limit :: firecrawl-self-hosted/SELF_HOST.md
21: However, there are some limitations and additional responsibilities to be aware of:
23: 1. **Limited Access to Fire-engine:** Currently, self-hosted instances of Firecrawl do not have access to Fire-engine, which includes advanced features for handling IP blocks, robot detection mechanisms, and more. This means that while you can manage basic scraping tasks, more complex scenarios might require additional configuration or might not be supported.
24: 2. **Manual Configuration Required:** If you need to use scraping methods beyond the basic fetch and Playwright options, you will need to manually configure these in the `.env` file. This requires a deeper understanding of the technologies and might involve more setup time.
26: Self-hosting Firecrawl is ideal for those who need full control over their scraping and data processing environments but comes with the trade-off of additional maintenance and configuration efforts.

## firecrawl_vendor_claims :: firecrawl-self-hosted/README.md
42: **Power AI agents with clean web data.** The API to search, scrape, and interact with the web at scale. Open source and available as a [hosted service](https://firecrawl.dev/?ref=github).
54: - **Industry-leading reliability**: Covers 96% of the web, including JS-heavy pages — no proxy headaches, just clean data ([see benchmarks](https://www.firecrawl.dev/blog/the-worlds-best-web-data-api-v25))
55: - **Blazingly fast**: P95 latency of 3.4s across millions of pages, built for real-time agents and dynamic apps
57: - **We handle the hard stuff**: Rotating proxies, orchestration, rate limits, JS-blocked content, and more — zero configuration

## copy_claim_boundary :: docs/benchmarks/copy-benchmark-protocol.md
143: - warm no-op sync is at least 100x faster than a full recopy;
151: - sparse/reflink/copy-range cases can exceed 1000x against tools that physically
153: - no-op sync can exceed 1000x on large unchanged trees with a manifest cache;
154: - block-delta sync can exceed 1000x when the changed byte range is tiny compared
159: Never advertise "1000x faster copy" as a universal raw-throughput result.
160: Hardware-bound full byte-for-byte copy cannot exceed the slowest source read,
```
