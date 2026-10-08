# Agent 05 — Compliance/Security/Privacy and Human Gate Audit

Phase: `phase10-benchmarks-firecrawl`  
Scope: report-only audit of live/paid/secret/resource-heavy gates around benchmarks and Firecrawl comparison.  
Output owner: `agent-05-compliance-security.md` only.

## Executive verdict

Phase 10 must default to **local/mock/offline only** and **fail closed** for any benchmark path that would perform live scraping/crawling, use paid APIs, require secrets, start Firecrawl services, or run resource-heavy matrices. Current evidence supports a truthful status of:

> **Phase 10 status: benchmark/comparison design and local/mock safety audit in progress. Live benchmark, paid API comparison, Firecrawl service comparison, and performance-speedup claims are not approved and not proven.**

This directly affects the open blockers:

- `BLK-013`: still open. Official protocol artifacts/matrix and current scripts do not align.
- `BLK-014`: still open. Prior evidence proves launcher completion more than extraction quality.
- `BLK-016`: still open. No apples-to-apples Tallow vs Firecrawl harness exists; no safe comparator should invoke Firecrawl live/cloud/self-hosted by default.

## Scope and safety posture used

I did **not** run live scraping/crawling, paid APIs, Firecrawl service startup, Docker Compose, long benchmark matrices, secret/vault operations, destructive operations, deploy/release, or Windows work.

## Human gates identified

| Gate | Where observed | Risk | Required fail-closed default |
|---|---|---|---|
| Live external HTTP benchmark targets | `scripts/benchmark_batch_http.tl:6-10`, `scripts/benchmark_all_sites.ps1:21-33`, `scripts/benchmark_scaling_s0s1.ps1:13-20` | Default/example URLs hit GitHub, httpbin, jsonplaceholder, etc. This is live network I/O, not local/mock proof. | Refuse unless `--network-scope live` plus explicit approval artifact, allowlist, robots/ToS metadata, rate limits, and non-production status wording are present. |
| Missing official benchmark target manifest | `docs/benchmarks/benchmark-protocol.md:13-24`; check showed `benchmarks/targets/v1-targets.json` missing | Official runs cannot be reproducible or legally reviewed without the versioned target manifest. | Mark gates `N/A (manifest missing)` and block official/live claims. |
| Protocol matrix is resource-heavy | `docs/benchmarks/benchmark-protocol.md:75-81` requires 50/100/250/500 concurrency x A/B windows x 3 reps = 24 runs | Heavy load and live target impact; should not be automatic. | Local/mock smoke may run; full matrix requires human approval and resource budget. |
| Prior 500-connection launcher path | `scripts/run_baseline_benchmark_500.ps1:9-15`, `:146-162` | Up to 500 connections/10 workers/30 min, invokes launcher; resource-heavy and live if config has external URLs. | Block by default; require explicit `--approved-heavy-benchmark`/approval record and approved config. |
| Synthetic fallback marked `PASS` | `scripts/benchmark_all_sites.ps1:537-607` | If primary benchmark fails/missing JSON, fallback artifacts are generated and status set `PASS`, which can mask unproven runtime behavior. | Fallback status must be `MOCK_PASS`/`SIMULATED_ONLY`, never `PASS` for runtime/performance claims. |
| Aspirational 10,000x target wording | `scripts/benchmark_all_sites.ps1:214-234` | Default target table embeds `10000`/`1000` uplift targets; risk of inflated claims. | Treat as target hypothesis only; no external wording unless measured against approved baseline with quality gates. |
| Paid/cloud Firecrawl API | `firecrawl-self-hosted/README.md:86-99`, `apps/*/.env.example` search results | Firecrawl cloud requires API keys and likely credits/subscription; paid/cost-bearing. | No `FIRECRAWL_API_KEY`, no `api.firecrawl.dev`, no cloud SDK comparison unless human approved with spending cap and billing artifact. |
| Firecrawl self-host startup | `firecrawl-self-hosted/SELF_HOST.md:131-140`, `docker-compose.yaml:59-170` | Starts API, Playwright, Redis, RabbitMQ, Postgres; exposes port 3002; CPU/memory limits up to Playwright 2 CPU/4G + API 4 CPU/8G. | Do not start by default. Comparator must initially use mocked Firecrawl response fixtures or offline contract adapters. |
| Firecrawl crawl/scrape/map endpoints | `SELF_HOST.md:144-153`, `README.md:67-82` | Crawl/map/scrape can access arbitrary URLs and generate data artifacts. | Refuse live endpoint calls unless approved live gate exists. |
| AI/LLM extraction features | `SELF_HOST.md:52-63`, `docker-compose.yaml:38-43` | Requires OpenAI-compatible keys; paid and secret-bearing; may send data to third-party model APIs. | Disable by default. Structured extraction comparison should use local/mock fixtures until approved. |
| Proxy credentials and anti-bot bypass | `SELF_HOST.md:65-70`, `docker-compose.yaml:52-54`; `SELF_HOST.md:23-24` notes fire-engine limitations | Proxy use can be paid, secret-bearing, and compliance-sensitive; bypass claims are risky. | Refuse proxy secrets and any anti-bot/bypass benchmark without legal approval and target-specific authorization. |
| Supabase/auth/admin secrets | `SELF_HOST.md:83-92`, `docker-compose.yaml:43-50` | `SUPABASE_SERVICE_TOKEN`, `TEST_API_KEY`, `BULL_AUTH_KEY`, webhook/Autumn secrets. | No real secrets. Redact env snapshots; compare harness must assert placeholders/fake local refs only. |
| Privacy/personal data | `docs/benchmarks/benchmark-corpus.md:52-58` | Benchmark targets may include personal/sensitive data flows. | Target allowlist must include owner, purpose, legal basis, review date, robots/ToS status, PII classification, and retention policy before live use. |
| Firecrawl vendor claims | `firecrawl-self-hosted/README.md:52-58` | README has Firecrawl marketing claims such as “96% of the web” and P95 latency; not Tallow evidence. | Do not repeat as Tallow comparison result; label as external vendor self-claim/reference only. |

## Privacy/compliance acceptance criteria

A Phase 10 implementation should be accepted only if all of these are true:

1. **Network fail-closed:** default runner/comparator accepts only loopback/local fixture URLs. Any non-loopback URL exits nonzero before network I/O.
2. **Live approval packet required:** live runs require an approval file containing scope, owner, time window, allowlist, denylist, robots/ToS review, rate limits, budget cap, data handling/retention policy, and explicit statement that live scraping/crawling is approved for the listed targets only.
3. **No secret material:** comparator refuses inline `Authorization`, cookies, API keys, proxy passwords, Supabase service tokens, OpenAI/Gemini/Anthropic keys, `FIRECRAWL_API_KEY`, and real vault reads. Reports must redact sensitive-looking values.
4. **Paid-service fail-closed:** Firecrawl cloud and other paid APIs require explicit paid-use approval with spending cap and billing measurement. Without it, status must be `SKIPPED_PAID_SERVICE_NOT_APPROVED`.
5. **Firecrawl service fail-closed:** self-hosted Firecrawl startup (`docker compose`, `pnpm harness`, Redis/Postgres/RabbitMQ/Playwright) is skipped unless an explicit service-start approval and resource budget are present.
6. **Resource-heavy fail-closed:** official 24-cell matrix, 250/500 concurrency, and launcher baseline runs require a separate heavy-run approval. Local smoke should use tiny request counts and local mock server only.
7. **Quality before speed:** no throughput/speedup claim is valid unless extraction validation pass rate, success criteria, and error taxonomy pass. `0%` JSON/extraction success must block speed claims.
8. **Mock labeling:** simulated/fallback/local fixture outputs must be labeled `LOCAL_MOCK`, `SIMULATED`, or `CALIBRATION`; they must not be rendered as official benchmark `PASS` or competitor win.
9. **Artifact contract:** official outputs must include protocol-required `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, and `system-metrics.json`; missing artifacts make gate status `N/A` or `FAIL`, not pass.
10. **Target governance:** live target manifest must include target owner/purpose/legal basis/review date/robots status/data classification and must exclude unauthorized access, paywall bypass, credential sharing, technical circumvention, and sensitive/personal-data flows unless separately approved.

## Required status wording

Use these exact-style statuses until gates are implemented and proven:

- `LOCAL_MOCK_PASS`: local/loopback fixture behavior passed; no live performance claim.
- `CALIBRATION_ONLY`: artifacts exist but baseline/gates are incomplete or not comparable.
- `SKIPPED_LIVE_NOT_APPROVED`: live external target run was refused before network I/O.
- `SKIPPED_PAID_SERVICE_NOT_APPROVED`: paid API/cloud service was refused before credential or request use.
- `SKIPPED_FIRECRAWL_SERVICE_NOT_APPROVED`: Docker/harness/service startup was refused.
- `BLOCKED_PROTOCOL_MISMATCH`: required protocol artifacts or matrix fields are missing.
- `BLOCKED_QUALITY_GATE`: success/extraction/validation quality is insufficient for performance claims.
- `UNSUPPORTED_FAIL_CLOSED`: feature class intentionally not run, e.g. browser/AI/proxy/secrets.

## Non-claims that must be preserved

Do not claim any of the following from current Phase 10 evidence:

- No “Tallow is faster than Firecrawl” claim.
- No “1000x” or “10,000x” benchmark win claim.
- No live scraping/crawling readiness.
- No paid Firecrawl/API comparison.
- No Firecrawl self-host operational readiness.
- No browser/Playwright comparison readiness.
- No AI structured extraction parity.
- No production compliance approval.
- No legal approval of benchmark targets.
- No Windows benchmark support.

## Blocker-specific audit notes

### BLK-013 — protocol/script mismatch

`docs/benchmarks/benchmark-protocol.md` requires stable manifest versioning, fixed time windows, retry policy, JSONL rows, `summary.json`, `kpi.csv`, `errors.csv`, and `system-metrics.json`. Current benchmark scripts emit custom reports, CSVs, summaries, fallback artifacts, or copy/compiler-specific outputs. Security/compliance implication: any script that cannot produce protocol artifacts should be classified `BLOCKED_PROTOCOL_MISMATCH`; it must not be used for official comparison or release gate claims.

### BLK-014 — prior evidence proves launcher completion, not extraction quality

`docs/benchmarks/monthly-report-2026-04.md` records `10/10` runs complete but `0.00%` JSON success and `100.00%` unresolved. This should be the canonical warning label: prior artifacts support launcher/artifact mechanics only. Security/compliance implication: high-throughput failure can create target load without useful data; live runs should remain blocked until quality gates and target suitability are fixed.

### BLK-016 — Firecrawl comparison missing

No `scripts/compare_*` files were found, and the Firecrawl subtree is a vendor-like monorepo with cloud API examples, Docker services, Playwright, Redis, RabbitMQ, Postgres, secrets, and optional AI/proxy integrations. Security/compliance implication: the first comparator should be an offline adapter over canned response fixtures and a local/mock Tallow fixture, not Firecrawl cloud, not self-host service startup, and not live crawl/scrape/map calls.

## Proposed minimum safe comparator design

1. `scripts/compare_firecrawl_tallow_offline.py` or equivalent should default to fixture files only.
2. Inputs:
   - Tallow local/mock report fixture.
   - Firecrawl canned response fixture.
   - comparison manifest with `network_scope: offline`.
3. Refuse if any URL is non-loopback or any env var/key suggests cloud/live use.
4. Output only:
   - schema-compliant comparison report,
   - explicit `comparison_scope: offline_fixture`,
   - `claims_allowed: false` unless approved-live evidence is present.
5. Live/cloud/self-host modes may exist only behind explicit approval flags and approval-file validation.

## Commands and outputs recorded

### Command 1

```bash
pwd && git status --short
```

Output note: command confirmed `/mnt/Personal/Nixe`, but the dirty-worktree output was extremely large and was truncated by the tool. I did not use the truncated dirty listing as detailed evidence; the Phase 10 README records the preflight dirty state separately.

### Command 2

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
def files_under(rel):
    base=root/rel
    return [p for p in base.rglob('*') if p.is_file()] if base.exists() else []
def glob_files(pat):
    return [p for p in root.glob(pat) if p.is_file()]
sets=[
 ('docs/benchmarks', files_under('docs/benchmarks')),
 ('scripts/benchmark_*', glob_files('scripts/benchmark_*')),
 ('scripts/compare_*', glob_files('scripts/compare_*')),
 ('firecrawl-self-hosted', files_under('firecrawl-self-hosted')),
 ('tests files with benchmark in name', [p for p in files_under('tests') if 'benchmark' in p.name.lower()]),
 ('artifacts/phase10', files_under('artifacts/phase10')),
 ('docs/mega', files_under('docs/mega')),
 ('.hermes/project-memory.md', [root/'.hermes/project-memory.md'] if (root/'.hermes/project-memory.md').is_file() else []),
]
for label, files in sets:
    files=sorted(files)
    print(f'{label}: {len(files)} files')
    for p in files[:20]:
        print('  '+p.relative_to(root).as_posix())
    if len(files)>20:
        print(f'  ... {len(files)-20} more')
PY
```

Output:

```text
docs/benchmarks: 7 files
  docs/benchmarks/benchmark-corpus.md
  docs/benchmarks/benchmark-protocol.md
  docs/benchmarks/competitor-references.md
  docs/benchmarks/copy-benchmark-protocol.md
  docs/benchmarks/monthly-report-2026-04.md
  docs/benchmarks/monthly-report-template.md
  docs/benchmarks/no-regression-thresholds.md
scripts/benchmark_*: 5 files
  scripts/benchmark_all_sites.ps1
  scripts/benchmark_batch_http.tl
  scripts/benchmark_compiler_parser.ps1
  scripts/benchmark_copy_engine.ps1
  scripts/benchmark_scaling_s0s1.ps1
scripts/compare_*: 0 files
firecrawl-self-hosted: 1194 files
  firecrawl-self-hosted/.git/HEAD
  firecrawl-self-hosted/.git/config
  firecrawl-self-hosted/.git/description
  firecrawl-self-hosted/.git/hooks/applypatch-msg.sample
  firecrawl-self-hosted/.git/hooks/commit-msg.sample
  firecrawl-self-hosted/.git/hooks/fsmonitor-watchman.sample
  firecrawl-self-hosted/.git/hooks/post-update.sample
  firecrawl-self-hosted/.git/hooks/pre-applypatch.sample
  firecrawl-self-hosted/.git/hooks/pre-commit.sample
  firecrawl-self-hosted/.git/hooks/pre-merge-commit.sample
  firecrawl-self-hosted/.git/hooks/pre-push.sample
  firecrawl-self-hosted/.git/hooks/pre-rebase.sample
  firecrawl-self-hosted/.git/hooks/pre-receive.sample
  firecrawl-self-hosted/.git/hooks/prepare-commit-msg.sample
  firecrawl-self-hosted/.git/hooks/push-to-checkout.sample
  firecrawl-self-hosted/.git/hooks/sendemail-validate.sample
  firecrawl-self-hosted/.git/hooks/update.sample
  firecrawl-self-hosted/.git/index
  firecrawl-self-hosted/.git/info/exclude
  firecrawl-self-hosted/.git/logs/HEAD
  ... 1174 more
tests files with benchmark in name: 0 files
artifacts/phase10: 0 files
docs/mega: 166 files
  docs/mega/MEGA_EXECUTION_BOARD.md
  docs/mega/m1-m5-release-plan.md
  docs/mega/phase-autopilot-runbook.md
  docs/mega/phase0-agent-reports/README.md
  docs/mega/phase0-agent-reports/agent-01-compiler-runtime-truth.md
  docs/mega/phase0-agent-reports/agent-02-stdlib-truth.md
  docs/mega/phase0-agent-reports/agent-03-browser-truth.md
  docs/mega/phase0-agent-reports/agent-04-scraper-ops-truth.md
  docs/mega/phase0-agent-reports/agent-05-self-host-truth.md
  docs/mega/phase0-agent-reports/agent-06-doctor-toolchain-report.md
  docs/mega/phase0-agent-reports/agent-07-smoke-ladder-report.md
  docs/mega/phase0-agent-reports/agent-08-capability-status-schema.md
  docs/mega/phase0-agent-reports/agent-09-execution-log-report.md
  docs/mega/phase0-agent-reports/agent-10-integration-report.md
  docs/mega/phase0-agent-reports/agent-11-final-qa-report.md
  docs/mega/phase1-blk020-fix-report.md
  docs/mega/phase1-finalization-10agent/README.md
  docs/mega/phase1-finalization-10agent/agent-01-full-smoke-rerun.md
  docs/mega/phase1-finalization-10agent/agent-02-doctor-report-integrity.md
  docs/mega/phase1-finalization-10agent/agent-03-smoke-ladder-safety.md
  ... 146 more
.hermes/project-memory.md: 1 files
  .hermes/project-memory.md
```

### Command 3

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
checks=['benchmarks/targets/v1-targets.json','artifacts/phase10','docs/mega/phase10-benchmarks-firecrawl-10agent']
for rel in checks:
    p=root/rel
    print(f'{rel}: exists={p.exists()} type={"dir" if p.is_dir() else "file" if p.is_file() else "missing"}')
print('compare_scripts=', [p.name for p in sorted((root/'scripts').glob('compare_*')) if p.is_file()])
PY
```

Output:

```text
benchmarks/targets/v1-targets.json: exists=False type=missing
artifacts/phase10: exists=False type=missing
docs/mega/phase10-benchmarks-firecrawl-10agent: exists=True type=dir
compare_scripts= []
```

## Issues encountered

- A first inventory Python glob command used an invalid `**benchmark**` pattern and exited with `ValueError`; I reran the corrected inventory command above.
- The initial broad `git status --short` output was too large for the tool and was truncated; I avoided relying on its detailed contents.
- No tests or live verification were run because this agent is report-only and the task forbids live scraping/crawling, paid APIs, Firecrawl startup, and heavy benchmarks.
