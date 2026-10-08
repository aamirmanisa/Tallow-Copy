# Agent 01 — Phase 11 current-state and blocker audit

Generated: 2026-06-13T13:02:27Z  
Workspace: `/mnt/Personal/Nixe`  
Phase: `phase11-proving-grounds` — Tallow Search and HackTheCart controlled proving grounds  
Role: report-only current-state/blocker audit. No source/shared-doc edits, no live scraping, no secrets, no production DB writes.

## Executive verdict

- **BLK-017: FAIL / OPEN.** Tallow Search has route-tagging/report-writing code and related tests, but no Phase 11 tiny controlled route-mix proof artifact was found under `artifacts/phase11/**`; `artifacts/phase11` currently contains `0` files.
- **BLK-018: FAIL / OPEN.** HackTheCart has strong product/store/schema/API contract surfaces, but no formal Tallow artifact-to-product import mapping fixture/proof was found.
- **Human gate:** **not triggered by this audit**. I did not run live scraping/crawling, touch credentials/secrets, deploy, modify remote services, run paid APIs, write databases, or make destructive changes. Any live external crawl, production DB write, real vault/secret use, deploy/publish, all-sites rollout, or production legal/compliance decision would trigger a human gate.
- **Dirty-worktree risk: HIGH.** Focused scoped status has `503` entries. Key Phase 11 paths (`tallow-search/api/src/routes/execute.rs`, `hackthecart/api/src/routes/search.rs`, `hackthecart/import/tallow/*`, `hackthecart/config/`, `tallow-search/config/`, `tallow-search/api/tests/`) are already modified/untracked, so implementation agents should avoid broad edits and prefer new, isolated local fixtures/artifacts.

## Relevant AGENTS guidance found

### `tallow-search/AGENTS.md`

- Scope: Rust API plus Astro/Svelte frontend.
- Priority: **route contract correctness beats feature volume**.
- Do not claim live data behavior not verified.
- Keep API/web changes scoped because the tree has heavy experimental churn.
- Commands listed: `cargo test -p tallow-search-api`, `cd web && npm run check`, `cd web && npm run build`.
- Done means relevant checks ran, or the gap is stated; search/filter behavior verified narrowly.

### `tallow-search/api/AGENTS.override.md`

- Applies to API-only route/work under `tallow-search/api`.
- Key route for this phase: `src/routes/execute.rs` for authenticated job start/stop and provider-incident endpoints.
- Prefer narrow route/contract tests before full API suite, e.g. `policy_router_contracts`, `route_fallback_escalation`, `execute_concurrency`, `runtime_wiring_smoke`.
- Notes that non-dev startup may expect real secrets (`AUTH_SECRET`, `HTC_MEILI_KEY`); Phase 11 proof should therefore stay local/dev/fixture-only.

### `hackthecart/AGENTS.md`

- Scope: Rust workspace plus data/import pipelines and Astro/Svelte frontend.
- Priority: **product data correctness beats scrape throughput**.
- Do not invent product fields, dietary flags, nutrition, or cross-store matches.
- Preserve store provenance; review product checklist/config if pipeline logic changes.
- Key references: `config/default_product_store_config.toml`, `config/default_product_store_config.checklist.md`, `schema/postgres/25_pipeline_tables.sql`.
- Done means data validated against checklist/config, API changes covered or gap stated, web builds or blocker stated.

### `hackthecart/api/AGENTS.override.md`

- Applies to HTTP route work only.
- Prefer targeted route tests such as `cargo test -p hackthecart-api --test route_search -- --nocapture`.
- API surface changes should keep OpenAPI docs aligned.

### `hackthecart/import/AGENTS.override.md`

- Import directory is separate import/normalization work.
- Dataset correctness and attribution beat throughput.
- Prefer **small fixtures and targeted samples** over full external dataset runs.
- Do not pull/process large upstream dumps unless explicitly required.
- Prefer synthetic/reduced fixtures for tests.

## Current Phase 11/blocker source of truth

- `docs/mega/phase11-proving-grounds-10agent/README.md` states the objective: prove Tallow artifacts can feed controlled downstream products with strict contracts and no broad all-sites rollout.
- Same README lists completion boundary:
  - one tiny Tallow Search route-mix artifact proof;
  - one HackTheCart artifact-to-product import contract fixture;
  - no production writes, no broad all-sites rollout, no live/prod readiness claim unless approved gates are exercised.
- `docs/mega/tallow-1000x-blocker-register.md` keeps both blockers open:
  - **BLK-017:** start with tiny controlled Tallow Search job and route-mix artifact proof before expanding.
  - **BLK-018:** define formal Tallow artifact-to-product import contract before data-quality proof.
- `docs/mega/phase-autopilot-runbook.md` says Phase 11 acceptance is a tiny local controlled proof with no all-sites rollout or production data writes by default.
- `docs/mega/tallow-1000x-system-map.md` identifies Tallow Search as the execution/platform proving ground and HackTheCart as the strict product-data correctness proving ground.

## Tallow Search readiness audit — BLK-017

### PASS / present assets

- `tallow-search/api/src/routes/execute.rs` contains route-observability/reporting machinery:
  - `RoutingStats::record()` increments `total_routed_urls`, transport/depth distributions, domain totals, fallback count, and browser-budget count.
  - `RoutingStats::report_json()` emits `job_id`, `generated_at`, `total_routed_urls`, `transport_distribution`, `depth_distribution`, `fallback_used_count`, `browser_budget_used_count`, and `pilot_metrics` with `t1_t2_share`, `target_min_share: 0.80`, and `target_met`.
  - `attach_route_tags()` adds route metadata to extracted rows, including `route_domain`, `route_depth`, `route_transport`, `route_budget`, `route_fallback_chain`, `route_ladder`, `route_signature`, `route_attempts`, `route_fallback_used`, and `browser_budget_used`.
  - `write_routing_distribution_report()` writes `data/artifacts/<job_id>/routing_distribution_report.json`.
  - job completion logs include `routing_report=<path>` and `extractor_report=<path>`.
- Existing test files under `tallow-search/api/tests/` include related surfaces: `execute_artifact_behavior.rs`, `route_fallback_escalation.rs`, `policy_router_contracts.rs`, `runtime_wiring_smoke.rs`, `execute_concurrency.rs`, `quality_gate_regressions.rs`, `level_contract_wiring.rs`, and others.
- `tallow-search/config/` exists in the worktree and appears intended for controlled site registry/policy data, but it is untracked in git status and should be treated as concurrent dirty work.

### FAIL / open gaps

- No Phase 11 proof artifact exists: `artifacts/phase11` has `0` files.
- No direct test match was found in `tallow-search/api/tests` for `routing_distribution_report`, `transport_distribution`, `pilot_metrics`, `t1_t2_share`, `route_mix`, or `route-mix`.
- The code can write `data/artifacts/<job_id>/routing_distribution_report.json`, but no tiny controlled local job proof was found under the Phase 11 artifact path.
- The first proof must not use live external crawling or all-sites rollout under the current task gates.

### Smallest safe BLK-017 proving opportunity

**Recommendation: PASS if implemented as fixture-only; FAIL if live/all-sites.**

Use a tiny local/no-network route-mix proof:

1. Define 2–3 local fixture targets representing route classes (for example fixture/local mock targets for T1/T2 and one controlled fallback path), not live domains.
2. Exercise only route planning/reporting with no external HTTP crawl.
3. Emit `artifacts/phase11/tallow-search-route-mix-local/` containing:
   - input fixture/manifest;
   - command log;
   - `routing_distribution_report.json`;
   - schema/field validation result;
   - explicit non-claims: no live crawl, no credentials, no all-sites rollout.
4. Add/require a narrow test or validator that asserts the route-mix artifact fields and `pilot_metrics.t1_t2_share` semantics.

## HackTheCart readiness audit — BLK-018

### PASS / present assets

- `hackthecart/config/default_product_store_config.toml` defines a strict product/store document contract:
  - required product fields include `equivalence_group_id`, `name`, `category_path`, `min_price_cents`, `max_price_cents`, `snap_eligible`, `freshness_tier`, `trending_delta_7d`, `popularity_score`, `last_updated_unix`, `store_breakdown`, `has_image`, and `data_quality_score`.
  - required store fields include `store_id`, `store_name`, `price_cents`, `on_sale`, and `last_seen_unix`.
  - price policy rejects zero/negative prices, caps max price at `250000` cents, and requires min <= max.
  - store recency max stale days is `14`.
- `hackthecart/config/default_product_store_config.checklist.md` expands this into validation gates for product names, weight/quantity/unit, ingredients, nutrition, allergens, dietary/category/brand/UPC, pricing, store breakdowns, filters, samples/full validation, and store-by-store signoff.
- `hackthecart/schema/postgres/25_pipeline_tables.sql` includes `raw_store_sku` as a landing table with `store_id`, `source`, `external_id`, `name`, `brand`, `size`, `upc`, `image_url`, `category`, `in_stock`, `source_url`, `price_cents`, `delivery_price_cents`, and a uniqueness constraint on `(store_id, source, external_id)`.
- Same schema defines `canonical_match` and review/queue/legal tables; comments explicitly connect raw SKU discovery to Tallow scripts and canonical matching.
- `hackthecart/api/src/routes/search.rs` exposes downstream search/card shapes: `GroupResult`, `PriceRange`, and `StoreBreakdown`, including `equivalence_group_id`, `name`, `brand`, `category_path`, `price_range`, `snap_eligible`, `dietary_tags`, `image_url`, and `store_breakdown`.
- `hackthecart/import/tallow/` contains Tallow import/crawl scripts and concepts relevant to SKU/price provenance, delivery-vs-shelf distinction, and canonical matching.

### FAIL / open gaps

- No formal `Tallow artifact -> HackTheCart product/store/listing/price/search document` mapping fixture was found.
- Multiple product/data shapes coexist: config document fields, Postgres pipeline tables, API response structs, `.tl` import structs/scripts, and frontend search/card expectations.
- Current Tallow import scripts include live-store/browser/DB-oriented operations and are not safe to run as Phase 11 proof without a local fixture adapter.
- `hackthecart/import/AGENTS.override.md` specifically prefers small/synthetic fixtures; Phase 11 should not use full external dataset/import runs.

### Smallest safe BLK-018 proving opportunity

**Recommendation: PASS if implemented as local JSON/temp fixture; FAIL if it writes production DB or invents product facts.**

Define one explicit fixture contract, such as `TallowProductObservationFixture`, and map it to:

1. `raw_store_sku`: `store_id`, `source`, `external_id`, `name`, `brand`, `size`, `upc`, `image_url`, `category`, `source_url`, `price_cents`, `delivery_price_cents`.
2. canonical/listing/price concepts: canonical product ID/equivalence group, store listing, observed price, sale/unit price if present, `in_stock`, source/provenance, confidence, raw artifact reference.
3. search document fields required by `default_product_store_config.toml`: min/max price, SNAP flag, freshness, store breakdown, image flag, and data quality score.
4. validation cases:
   - 1 canonical product;
   - 2 store observations;
   - one delivery-marked price that **must not** become the displayed shelf price;
   - no invented dietary/nutrition/cross-store equivalence claims;
   - all provenance preserved.

Proof should emit `artifacts/phase11/hackthecart-import-contract-local/` with input fixture, mapped output, validation/reject log, and manifest. Use JSON-only or temp/local fixture outputs; no production DB writes.

## Dirty-worktree collision risks

Focused scoped status count: `503` entries.

High-risk modified/untracked paths observed:

- **Tallow Search:**
  - Modified: `tallow-search/api/src/routes/execute.rs`.
  - Untracked: `tallow-search/api/tests/`, `tallow-search/config/`, many `tallow-search/**` experimental assets.
  - Risk: route-mix/report work will collide with large uncommitted execute-route/test/config changes if edited directly.
- **HackTheCart:**
  - Modified: `hackthecart/api/src/routes/search.rs`, `hackthecart/api/src/state.rs`, `hackthecart/api/tests/route_search.rs`.
  - Modified import scripts: `hackthecart/import/tallow/canonical_matcher.tl`, `common_crawl_recipes.tl`, `equivalence_clusterer.tl`, `observability.tl`, `price_crawler_common.tl`, `shipt_markup_compare.tl`, `store_sources.tl`.
  - Untracked: `hackthecart/config/`, many `hackthecart/import/tallow/*`, `hackthecart/pipeline_process.mjs`.
  - Risk: formal mapping work should avoid rewriting existing import/search paths until concurrent dirty work is reconciled.
- **Docs/artifacts:**
  - `docs/mega/phase11-proving-grounds-10agent/` is untracked.
  - `artifacts/phase11` exists but contains `0` files.

## PASS/FAIL recommendations

| Item | Recommendation | Rationale |
| --- | --- | --- |
| Accept Phase 11 now | **FAIL** | Required proof artifacts/fixtures are absent; blockers remain open. |
| Close BLK-017 now | **FAIL** | Route-report code exists, but no tiny controlled Phase 11 route-mix proof artifact was found. |
| Close BLK-018 now | **FAIL** | Product contracts exist, but no formal Tallow artifact-to-product fixture/mapping proof was found. |
| Proceed with local fixture-only Tallow Search proof | **PASS** | Safe if no network/live crawl and artifact emitted under `artifacts/phase11/**`. |
| Proceed with local JSON/temp HackTheCart mapping fixture | **PASS** | Safe if no production DB writes, no invented fields, provenance preserved. |
| Run live external scrape/all-sites rollout | **FAIL / HUMAN GATE** | Explicitly forbidden without approval. |
| Update shared blocker/status docs as closed | **FAIL** | Integration proof and gates have not passed. |

## Commands run and concise outputs

### 1. Repository/root and full dirty-state preflight

```bash
pwd && git status --short --branch
```

Concise output:

```text
/mnt/Personal/Nixe
## master
[very large dirty worktree output; truncated by tool]
Includes many modified root/crate/docs files, many deleted .playwright-mcp artifacts, and many untracked directories/files including tallow-search/**, hackthecart/**, docs/mega/**, docs/operations/**, .hermes/**.
```

### 2. Focused scoped status

```bash
git status --short -- tallow-search hackthecart docs/mega docs/operations artifacts/phase11 .hermes/project-memory.md
```

Concise output:

```text
Many modified/untracked Phase 11-relevant paths.
Examples: M hackthecart/api/src/routes/search.rs, M hackthecart/import/tallow/*.tl, M tallow-search/api/src/routes/execute.rs, ?? docs/mega/, ?? docs/operations/, ?? hackthecart/config/, ?? tallow-search/api/tests/, ?? tallow-search/config/.
```

### 3. Timestamp, focused count, Phase 11 status, artifacts directory

```bash
date -u +%Y-%m-%dT%H:%M:%SZ && printf '\n-- focused status count --\n' && git status --short -- tallow-search hackthecart docs/mega docs/operations artifacts/phase11 .hermes/project-memory.md | wc -l && printf '\n-- phase11 status --\n' && git status --short -- docs/mega/phase11-proving-grounds-10agent artifacts/phase11 && printf '\n-- artifacts phase11 dir --\n' && if [ -d artifacts/phase11 ]; then python3 - <<'PY'
from pathlib import Path
p=Path('artifacts/phase11')
files=sorted(x.as_posix() for x in p.rglob('*') if x.is_file())
print(f'files={len(files)}')
for f in files[:40]: print(f)
PY
else echo 'artifacts/phase11 missing'; fi
```

Output:

```text
2026-06-13T13:02:27Z

-- focused status count --
503

-- phase11 status --
?? docs/mega/phase11-proving-grounds-10agent/

-- artifacts phase11 dir --
files=0
```

### 4. High-risk subset status and diff stat

```bash
printf '%s\n' '-- focused high-risk status subset --' && git status --short -- tallow-search/api/src/routes/execute.rs tallow-search/api/tests tallow-search/config hackthecart/api/src/routes/search.rs hackthecart/api/src/state.rs hackthecart/api/tests/route_search.rs hackthecart/import/tallow hackthecart/config hackthecart/schema/postgres/01_canonical_product_pg.sql hackthecart/schema/postgres/25_pipeline_tables.sql hackthecart/pipeline_process.mjs docs/mega/phase11-proving-grounds-10agent artifacts/phase11 && printf '%s\n' '-- diff stat subset --' && git diff --stat -- tallow-search/api/src/routes/execute.rs hackthecart/api/src/routes/search.rs hackthecart/api/src/state.rs hackthecart/api/tests/route_search.rs hackthecart/import/tallow/price_crawler_common.tl hackthecart/import/tallow/store_sources.tl hackthecart/import/tallow/canonical_matcher.tl hackthecart/import/tallow/equivalence_clusterer.tl hackthecart/import/tallow/observability.tl
```

Output:

```text
-- focused high-risk status subset --
 M hackthecart/api/src/routes/search.rs
 M hackthecart/api/src/state.rs
 M hackthecart/api/tests/route_search.rs
 M hackthecart/import/tallow/canonical_matcher.tl
 M hackthecart/import/tallow/common_crawl_recipes.tl
 M hackthecart/import/tallow/equivalence_clusterer.tl
 M hackthecart/import/tallow/observability.tl
 M hackthecart/import/tallow/price_crawler_common.tl
 M hackthecart/import/tallow/shipt_markup_compare.tl
 M hackthecart/import/tallow/store_sources.tl
 M tallow-search/api/src/routes/execute.rs
?? docs/mega/phase11-proving-grounds-10agent/
?? hackthecart/config/
?? hackthecart/import/tallow/enrich_chunk.tl
?? hackthecart/import/tallow/enrich_off.tl
?? hackthecart/import/tallow/heb_extract.js
?? hackthecart/import/tallow/heb_set_store.js
?? hackthecart/import/tallow/kroger_api_catalog.tl
?? hackthecart/import/tallow/kroger_debug.tl
?? hackthecart/import/tallow/kroger_debug2.tl
?? hackthecart/import/tallow/kroger_full_enrich.tl
?? hackthecart/import/tallow/kroger_test.tl
?? hackthecart/import/tallow/scrape_heb_full.tl
?? hackthecart/import/tallow/test_batch.tl
?? hackthecart/import/tallow/test_fast_json.tl
?? hackthecart/import/tallow/test_kroger_detail.tl
?? hackthecart/pipeline_process.mjs
?? tallow-search/api/tests/
?? tallow-search/config/
-- diff stat subset --
 hackthecart/api/src/routes/search.rs               | 1772 ++++++-
 hackthecart/api/src/state.rs                       |   34 +-
 hackthecart/api/tests/route_search.rs              |    8 +-
 hackthecart/import/tallow/canonical_matcher.tl     |  325 +-
 hackthecart/import/tallow/equivalence_clusterer.tl |   22 +-
 hackthecart/import/tallow/observability.tl         |    8 +
 hackthecart/import/tallow/price_crawler_common.tl  |    9 +
 hackthecart/import/tallow/store_sources.tl         |  760 +--
 tallow-search/api/src/routes/execute.rs            | 5593 +++++++++++++++++---
 9 files changed, 7159 insertions(+), 1372 deletions(-)
```

## Tool inspections performed

Read/search inspections included:

- `docs/mega/phase11-proving-grounds-10agent/README.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `docs/mega/phase-autopilot-runbook.md`
- `docs/mega/tallow-1000x-system-map.md`
- `docs/mega/tallow-1000x-phase-execution-log.md`
- `tallow-search/AGENTS.md`
- `tallow-search/api/AGENTS.override.md`
- `tallow-search/api/src/routes/execute.rs`
- `tallow-search/api/tests/`
- `hackthecart/AGENTS.md`
- `hackthecart/api/AGENTS.override.md`
- `hackthecart/import/AGENTS.override.md`
- `hackthecart/config/default_product_store_config.toml`
- `hackthecart/config/default_product_store_config.checklist.md`
- `hackthecart/schema/postgres/25_pipeline_tables.sql`
- `hackthecart/api/src/routes/search.rs`
- `hackthecart/api/tests/`
- `hackthecart/import/tallow/`

## Tests/actions not run

- Did **not** run `cargo test -p tallow-search-api` or `cargo test -p hackthecart-api` in this report-only audit. These gates remain for implementation/integration agents; running them may create/modify build artifacts.
- Did **not** run live external scraping/crawling.
- Did **not** touch secrets/vault credentials.
- Did **not** perform production DB writes, destructive migrations/deletes/purges, deploy/publish/release operations, paid API calls, remote service modifications, or all-sites rollout.
