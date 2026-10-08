# Agent 03 — Phase 11 runtime implementation audit

Generated: `2026-06-13T13:03:43Z`  
Repo: `/mnt/Personal/Nixe`  
Phase: `phase11-proving-grounds`  
Role: report-only runtime implementation audit  
Scope observed: Tallow Search API/runtime/in-memory adapters and HackTheCart API/importers, with no live scraping, no secrets, no production DB writes, and no source edits.

## Executive summary

Phase 11 can be implemented with a **small local/offline fixture hook**, but current code does **not** already contain a dedicated Phase 11 artifact consumer.

- **Tallow Search** currently has persisted runtime wiring around Postgres + optional Meilisearch and filesystem artifact writers. It has artifact persistence tests, policy/fallback/runtime tests, and Meilisearch/Postgres search fallback behavior, but I did **not** find an in-memory search/import adapter or Phase 11 fixture-artifact import utility. `AppState::new` requires Postgres before the API runtime can boot.
- **HackTheCart API** is closer to a local runtime hook because `AppState` already uses traits (`ProductSearchIndex`, `PriceHistoryEngine`, `StoreLocator`, etc.) and has test-only/stub/in-memory paths. However, the public `/api/v1/search` route is hardwired to Meilisearch -> Postgres -> static seed fallback, not to a pluggable Phase 11 fixture source.
- **HackTheCart importers** already include import utilities and tests for USDA/OFF/public import primitives and a separate SQLite-based `hackthecart/import` CLI with synthetic integration tests. These are useful patterns, but they do **not** consume Tallow/Phase 11 artifacts yet.
- **Smallest safe implementation path:** add pure local fixture consumers that parse a Phase 11 fixture artifact into preview/search-document contracts and write only temp/artifact files, not Postgres/Meilisearch. Avoid broad API rewiring unless later tests require an HTTP-level proof.

## Current runtime state

### Tallow Search API/runtime

Relevant files inspected:

- `tallow-search/api/src/state.rs`
- `tallow-search/api/src/config.rs`
- `tallow-search/api/src/routes/search.rs`
- `tallow-search/api/src/meili.rs`
- `tallow-search/api/src/routes/execute_artifacts.rs`
- `tallow-search/api/tests/execute_artifact_behavior.rs`
- `tallow-search/api/tests/runtime_wiring_smoke.rs`

Observed runtime shape:

- `AppState` contains `config`, `pg: PgPool`, `sqlite`, `progress_tx`, and `meili: Option<Client>`.
- `AppState::new(config)` calls `PgPool::connect(&config.database_url).await?` before optional Meilisearch fallback; no test-only constructor or fixture search backend was found in `state.rs`.
- `/search` behavior in `routes/search.rs` is:
  1. if `state.meili.is_some()`, try raw HTTP Meilisearch hybrid search;
  2. fall back to Meilisearch keyword search;
  3. fall back to Postgres `scrape_results` `ILIKE` queries.
- `meili.rs` can create/configure `scrape_results` and embedder settings, which is a remote/local service modification and should not be used for Phase 11 fixture proof unless explicitly run against a local temp service.
- `execute_artifacts.rs` has local filesystem artifact writers for HAR, screenshot, and full HTML archives under `data/artifacts/<job_id>/...`, with validation against stub markers. These are useful as implementation style but are capture persistence utilities, not fixture import utilities.
- Existing tests include artifact behavior and runtime wiring/fallback tests. I found no current Phase 11 fixture artifact consumer and no direct in-memory `SearchBackend`/`ScrapeResultStore` abstraction for `/search`.

Implication: the smallest Tallow Search hook should be **pure and local**, likely a new module/helper that consumes a Phase 11 route-mix fixture and emits a downstream-safe search/artifact preview. Rewiring `AppState` to abstract Postgres/Meili is larger and riskier.

### HackTheCart API/runtime

Relevant files inspected:

- `hackthecart/api/src/state.rs`
- `hackthecart/api/src/seed.rs`
- `hackthecart/api/src/routes/search.rs`
- `hackthecart/api/src/routes/product_search.rs`
- `hackthecart/api/src/routes/stores.rs`
- `hackthecart/api/tests/route_search.rs`
- `hackthecart/api/tests/routes.rs`

Observed runtime shape:

- `state.rs` defines trait seams: `ProductSearchIndex`, `PriceHistoryEngine`, `BasketOptimizer`, `StoreLocator`, `WatchlistStore`, `AlertStore`, `HealthCheck`, and `GdprStore`.
- `AppState::new()` attempts Postgres, falls back in debug builds to in-memory stubs for product/prices/basket/stores/health when DB is unavailable, and constructs Meilisearch/FastEmbed clients without doing network I/O at construction.
- `AppState::for_tests()` exists under `#[cfg(any(test, feature = "test-utils"))]` and wires all core dependencies to in-memory stubs. This is a strong candidate seam for local fixture tests.
- `stubs::Stub` uses static generated seed data from `crate::seed::SEED`; it is not currently parameterized by a Phase 11 fixture.
- `routes/search.rs` has a complete public search response shape and fallback chain: `search_meilisearch` / `search_meilisearch_hybrid` -> `search_postgres` -> `search_seed` when `state.pool` is `None`. The seed fallback is local but static.
- `routes/product_search.rs` tries Meilisearch per store, then falls back to `search_seed_store` if Meilisearch is empty/unavailable.
- `routes/stores.rs` delegates to the `StoreLocator` trait, so it is easier to fixture-swap than `/api/v1/search`.

Implication: HackTheCart already has runtime seams, but the main search route is still not fixture-pluggable. The smallest Phase 11 hook should be a pure `phase11_tallow_import` validator/preview module or a test-only fixture implementation swapped into `AppState` fields for routes that already use traits.

### HackTheCart importers/import utilities

Relevant files inspected:

- `hackthecart/importers/src/lib.rs`
- `hackthecart/importers/Cargo.toml`
- `hackthecart/import/src/main.rs`
- `hackthecart/import/src/db.rs`
- `hackthecart/import/src/usda.rs`
- `hackthecart/import/src/off.rs`
- `hackthecart/import/src/canonical_merger.rs`
- `hackthecart/import/tests/integration.rs`
- `hackthecart/import/README.md`

Observed importer shape:

- Workspace crate `hackthecart-importers` provides shared utilities: `canonical_id`, `normalize_brand`, `parse_size`, `CanonicalProduct`, and `merge_product`, plus tests in `src/lib.rs`.
- `hackthecart/importers` includes binaries for USDA, OpenFoodFacts, Wikidata brands, BLS CPI, and Common Crawl recipes. These are not Phase 11 Tallow-artifact importers and some are external-data oriented.
- Separate crate `hackthecart/import` is a SQLite importer CLI for USDA/OFF:
  - commands: `usda`, `off`, `merge`;
  - staging tables: `usda_branded_raw`, `off_products_raw`;
  - merge output: SQLite `canonical_products`.
- `hackthecart/import/tests/integration.rs` uses temp dirs and tiny synthetic samples; it verifies USDA import, OFF import, merge collision logic, canonical ID stability, and quantity parsing. This is the best existing pattern for Phase 11 fixture tests.
- No current importer consumes a `tallow.phase11.*` artifact, route-mix output, or Tallow extraction-row/product-observation fixture.

## Candidate implementation paths

### Path A — minimal, recommended: pure fixture-to-preview modules

**Tallow Search candidate hook**

- Add a pure local helper such as `tallow-search/api/src/phase11_route_mix.rs` or a private module under `routes/` that:
  - parses a local fixture artifact (`tallow.phase11.route_mix_artifact.v1` or equivalent);
  - validates controlled-scope fields (`offline-fixture`, no live scraping, no all-sites rollout, no credentials, no DB writes);
  - maps fixture rows into a route-mix/search-preview contract containing route class, fallback use, evidence hash, status, and optional extracted payload;
  - writes only to a caller-provided temp/artifact directory.
- Do **not** call `AppState::new`, `PgPool::connect`, `meili::initialize`, or `/search` for the initial proof.

**HackTheCart candidate hook**

- Add a pure module such as `hackthecart/api/src/phase11_tallow_import.rs` or `hackthecart/importers/src/phase11_tallow.rs` that:
  - accepts a tiny local Tallow artifact JSON value/file;
  - validates non-claim fields and required product/store fields;
  - maps one or two product observations into a product/search document preview matching `GroupResult`/`StoreBreakdown` and config-required fields;
  - emits a report with `db_writes_performed = 0`, `products_preview`, `rejects`, and explicit null/reject reasons.
- Reuse `hackthecart-importers` primitives (`canonical_id`, `normalize_brand`, `parse_size`, `merge_product`) where possible.
- Keep output JSON-only or temp-dir-only; do not write Postgres, Meilisearch, Redis, or production SQLite.

Why this is smallest: it closes the Phase 11 contract gap without changing API startup, Meilisearch setup, or production persistence paths.

### Path B — HTTP-level local proof using existing HackTheCart trait seams

If a route-level proof is required:

- For HackTheCart routes that already use traits (`products`, `prices`, `stores`, basket), construct `AppState::for_tests()` and replace public fields such as `products`, `prices`, and `stores` with fixture-backed trait implementations.
- This can exercise Axum `oneshot` tests without DB writes.
- Caveat: `/api/v1/search` does not currently use `ProductSearchIndex`; it uses Meilisearch/Postgres/seed directly. Using it for Phase 11 fixture proof would require either:
  - adding a fixture branch to `search_postgres`/`search_seed`; or
  - refactoring search behind a trait. That is larger than Path A.

### Path C — broader Tallow Search state abstraction, not recommended as first slice

For Tallow Search, a proper in-memory adapter would likely require:

- adding a `SearchResultStore`/`ScrapeResultStore` trait;
- implementing `PostgresSearchStore`, optional `MeiliSearchStore`, and `FixtureSearchStore`;
- changing `AppState` to avoid mandatory `PgPool::connect` for test/fixture mode;
- updating route tests and startup validation.

This is cleaner long-term, but too broad for the smallest Phase 11 proving-ground closure.

## Risks and constraints

- **Tallow Search AppState hard dependency:** current `AppState::new` requires a live Postgres connection. Any Phase 11 proof that boots the real API risks DB connectivity failures or accidental local DB use.
- **Meilisearch writes/config:** `meili::initialize` creates/configures indexes and embedder settings. Avoid it for report/fixture proof unless explicitly using a local disposable service.
- **HackTheCart static seed fallback:** in-memory seed data is useful for local API tests but not evidence that a Tallow artifact was consumed. A Phase 11 hook must prove artifact-to-preview mapping explicitly.
- **Importer external-data bias:** existing importers are for USDA/OFF/Wikidata/Common Crawl/BLS and may download or expect external datasets. Use their pure utilities/tests, not full external import runs.
- **Dirty worktree:** many related paths are already modified/untracked. Keep implementation narrowly additive and avoid broad refactors unless coordinated.
- **Product truthfulness:** do not invent nutrition, allergens, dietary flags, or cross-store equivalence. Missing values should produce reject/null reasons.
- **Production DB writes:** avoid `PgProductSearch`, `PgPriceHistory`, `PgStoreLocator`, `PgBasketOptimizer`, `Database::connect`, and import CLI runs against non-temp DBs.

## Existing utilities/tests status

Current code already has useful utilities/tests:

- **Tallow Search**
  - `execute_artifacts.rs`: local artifact persistence helpers for HAR/screenshot/full-HTML.
  - `execute_artifact_behavior.rs`: temp-dir artifact behavior tests.
  - `runtime_wiring_smoke.rs`, `route_fallback_escalation.rs`, `policy_router_contracts.rs`, `execute_concurrency.rs`: related runtime/fallback/policy tests.
  - Gap: no Phase 11 fixture artifact consumer; no in-memory search adapter found.

- **HackTheCart API**
  - `AppState::for_tests()` and trait seams for many route dependencies.
  - Static generated seed data in `seed.rs` and fallback search paths.
  - `route_search.rs` and `routes.rs` provide route-shape tests.
  - Gap: `/api/v1/search` is not trait-backed and seed data is not fixture-derived.

- **HackTheCart importers/import**
  - `hackthecart-importers/src/lib.rs`: canonical ID, brand normalization, size parsing, merge utility, unit tests.
  - `hackthecart/import`: SQLite USDA/OFF CLI with temp-dir synthetic integration tests.
  - Gap: no Tallow artifact import contract or fixture consumer found.

## Verification performed

No live network, no secrets, no deploy/publish, no destructive operations, and no production DB writes were performed. I did not run cargo tests because this report-only assignment says to write only the assigned report path, and cargo tests would create/update build artifacts outside the assigned output path.

## Commands and observed outputs

### 1. Initial workspace/status command

Command:

```bash
pwd && git status --short
```

Workdir: `/mnt/Personal/Nixe`  
Exit code: `0`

Observed output was very large and tool-truncated. It began:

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
... [OUTPUT TRUNCATED - 10132 chars omitted out of 60132 total] ...
```

Interpretation: repo is heavily dirty; I used targeted inspections afterward.

### 2. Relevant runtime file existence/line-count audit

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
paths=[
 'tallow-search/api/src/state.rs','tallow-search/api/src/routes/search.rs','tallow-search/api/src/meili.rs','tallow-search/api/src/routes/execute_artifacts.rs','tallow-search/api/tests/execute_artifact_behavior.rs','tallow-search/api/tests/runtime_wiring_smoke.rs',
 'hackthecart/api/src/state.rs','hackthecart/api/src/routes/search.rs','hackthecart/api/src/routes/product_search.rs','hackthecart/api/src/routes/stores.rs','hackthecart/api/src/seed.rs','hackthecart/api/tests/route_search.rs','hackthecart/api/tests/routes.rs',
 'hackthecart/import/src/main.rs','hackthecart/import/src/db.rs','hackthecart/import/src/usda.rs','hackthecart/import/src/off.rs','hackthecart/import/src/canonical_merger.rs','hackthecart/import/tests/integration.rs','hackthecart/import/README.md'
]
for p in paths:
    q=root/p
    print(f'{p}: exists={q.exists()} lines={sum(1 for _ in q.open("rb")) if q.exists() else "NA"}')
PY
```

Output:

```text
tallow-search/api/src/state.rs: exists=True lines=67
tallow-search/api/src/routes/search.rs: exists=True lines=379
tallow-search/api/src/meili.rs: exists=True lines=72
tallow-search/api/src/routes/execute_artifacts.rs: exists=True lines=926
tallow-search/api/tests/execute_artifact_behavior.rs: exists=True lines=187
tallow-search/api/tests/runtime_wiring_smoke.rs: exists=True lines=353
hackthecart/api/src/state.rs: exists=True lines=805
hackthecart/api/src/routes/search.rs: exists=True lines=1918
hackthecart/api/src/routes/product_search.rs: exists=True lines=352
hackthecart/api/src/routes/stores.rs: exists=True lines=45
hackthecart/api/src/seed.rs: exists=True lines=598
hackthecart/api/tests/route_search.rs: exists=True lines=36
hackthecart/api/tests/routes.rs: exists=True lines=490
hackthecart/import/src/main.rs: exists=True lines=75
hackthecart/import/src/db.rs: exists=True lines=64
hackthecart/import/src/usda.rs: exists=True lines=155
hackthecart/import/src/off.rs: exists=True lines=200
hackthecart/import/src/canonical_merger.rs: exists=True lines=304
hackthecart/import/tests/integration.rs: exists=True lines=135
hackthecart/import/README.md: exists=True lines=74
```

### 3. Runtime symbol/utility scan

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
checks={
 'tallow-search/api/src/state.rs':['pub struct AppState','PgPool::connect','meili: Option','create_ingestion_run'],
 'tallow-search/api/src/routes/search.rs':['hybrid_search','meilisearch_keyword_fallback','Fallback: Postgres ILIKE','source: Some("postgres"'],
 'tallow-search/api/src/meili.rs':['create_index("scrape_results"','set_searchable_attributes','configure_embedders'],
 'tallow-search/api/src/routes/execute_artifacts.rs':['persist_har_artifact','persist_screenshot_artifact','persist_full_html_archive_artifact','ARTIFACTS_DIR'],
 'hackthecart/api/src/state.rs':['pub trait ProductSearchIndex','pub trait PriceHistoryEngine','pub trait StoreLocator','pub async fn new','pub async fn for_tests','pub struct Stub','PgProductSearch','PgPriceHistory','PgStoreLocator','InMemoryGdprStore'],
 'hackthecart/api/src/routes/search.rs':['search_meilisearch','search_meilisearch_hybrid','search_seed','search_postgres','pub async fn search'],
 'hackthecart/api/src/routes/product_search.rs':['search_store_products','search_meili','search_seed_store'],
 'hackthecart/import/src/main.rs':['Cmd::Usda','Cmd::Off','Cmd::Merge'],
 'hackthecart/import/src/db.rs':['rusqlite::Connection','ensure_schema','usda_branded_raw','off_products_raw'],
 'hackthecart/import/src/usda.rs':['UsdaImporter','import_branded','INSERT OR REPLACE INTO usda_branded_raw'],
 'hackthecart/import/src/off.rs':['OffImporter','MultiGzDecoder','INSERT OR REPLACE INTO off_products_raw'],
 'hackthecart/import/src/canonical_merger.rs':['CanonicalMerger','canonical_id','INSERT INTO canonical_products'],
 'hackthecart/import/tests/integration.rs':['tempdir','usda_imports_ten_rows','off_imports_ten_rows_with_country_filter','merge_combines_usda_and_off']
}
for rel, needles in checks.items():
    text=(root/rel).read_text(errors='ignore')
    found=[n for n in needles if n in text]
    missing=[n for n in needles if n not in text]
    print(rel)
    print('  found: '+', '.join(found))
    if missing:
        print('  missing: '+', '.join(missing))
PY
```

Output:

```text
tallow-search/api/src/state.rs
  found: pub struct AppState, PgPool::connect, meili: Option, create_ingestion_run
tallow-search/api/src/routes/search.rs
  found: hybrid_search, meilisearch_keyword_fallback, Fallback: Postgres ILIKE, source: Some("postgres"
tallow-search/api/src/meili.rs
  found: create_index("scrape_results", set_searchable_attributes, configure_embedders
tallow-search/api/src/routes/execute_artifacts.rs
  found: persist_har_artifact, persist_screenshot_artifact, persist_full_html_archive_artifact, ARTIFACTS_DIR
hackthecart/api/src/state.rs
  found: pub trait ProductSearchIndex, pub trait PriceHistoryEngine, pub trait StoreLocator, pub async fn new, pub async fn for_tests, pub struct Stub, PgProductSearch, PgPriceHistory, PgStoreLocator, InMemoryGdprStore
hackthecart/api/src/routes/search.rs
  found: search_meilisearch, search_meilisearch_hybrid, search_seed, search_postgres, pub async fn search
hackthecart/api/src/routes/product_search.rs
  found: search_store_products, search_meili, search_seed_store
hackthecart/import/src/main.rs
  found: Cmd::Usda, Cmd::Off, Cmd::Merge
hackthecart/import/src/db.rs
  found: rusqlite::Connection, ensure_schema, usda_branded_raw, off_products_raw
hackthecart/import/src/usda.rs
  found: UsdaImporter, import_branded, INSERT OR REPLACE INTO usda_branded_raw
hackthecart/import/src/off.rs
  found: OffImporter, MultiGzDecoder, INSERT OR REPLACE INTO off_products_raw
hackthecart/import/src/canonical_merger.rs
  found: CanonicalMerger, canonical_id, INSERT INTO canonical_products
hackthecart/import/tests/integration.rs
  found: tempdir, usda_imports_ten_rows, off_imports_ten_rows_with_country_filter, merge_combines_usda_and_off
```

### 4. Phase 11 artifact/report directory check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
for rel in ['artifacts/phase11','docs/mega/phase11-proving-grounds-10agent']:
    p=Path('/mnt/Personal/Nixe')/rel
    print(f'{rel}: exists={p.exists()} is_dir={p.is_dir()}')
    if p.exists() and p.is_dir():
        items=sorted([x.relative_to(p).as_posix() for x in p.rglob('*') if x.is_file()])[:50]
        print('  files=' + (', '.join(items) if items else '(none)'))
PY
```

Output:

```text
artifacts/phase11: exists=True is_dir=True
  files=(none)
docs/mega/phase11-proving-grounds-10agent: exists=True is_dir=True
  files=README.md, agent-01-current-state.md, agent-02-contract-surface.md, agent-04-test-plan.md, agent-05-compliance-security.md, agent-06-docs-status.md, agent-07-artifacts-observability.md, agent-09-validation-matrix.md, gate-failure-report.md, preflight-git-status-short.txt
```

### 5. HackTheCart workspace importer utility check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
paths=['hackthecart/importers/src/lib.rs','hackthecart/importers/Cargo.toml','hackthecart/importers/src/bin/import_usda.rs','hackthecart/importers/src/bin/import_openfoodfacts.rs','hackthecart/importers/src/bin/import_common_crawl_recipes.rs']
for rel in paths:
    p=root/rel
    print(f'{rel}: exists={p.exists()} lines={len(p.read_text(errors="ignore").splitlines()) if p.exists() else 0}')
text=(root/'hackthecart/importers/src/lib.rs').read_text(errors='ignore')
for needle in ['canonical_id','normalize_brand','parse_size','Database::connect','CanonicalProduct','merge_product','#[cfg(test)]']:
    print(f'importers/lib contains {needle}: {needle in text}')
PY
```

Output:

```text
hackthecart/importers/src/lib.rs: exists=True lines=193
hackthecart/importers/Cargo.toml: exists=True lines=40
hackthecart/importers/src/bin/import_usda.rs: exists=True lines=673
hackthecart/importers/src/bin/import_openfoodfacts.rs: exists=True lines=569
hackthecart/importers/src/bin/import_common_crawl_recipes.rs: exists=True lines=145
importers/lib contains canonical_id: True
importers/lib contains normalize_brand: True
importers/lib contains parse_size: True
importers/lib contains Database::connect: False
importers/lib contains CanonicalProduct: True
importers/lib contains merge_product: True
importers/lib contains #[cfg(test)]: True
```

### 6. Report timestamp

Command:

```bash
date -u +%Y-%m-%dT%H:%M:%SZ
```

Output:

```text
2026-06-13T13:03:43Z
```

### 7. Assigned-output status check

Command:

```bash
git status --short -- docs/mega/phase11-proving-grounds-10agent/agent-03-runtime-implementation.md
```

Output:

```text
?? docs/mega/phase11-proving-grounds-10agent/agent-03-runtime-implementation.md
```
