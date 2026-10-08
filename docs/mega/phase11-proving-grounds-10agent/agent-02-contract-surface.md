# Agent 02 — Contract / Schema / API Surface Audit

Phase: `phase11-proving-grounds`  
Role: report-only contract/schema/API surface audit  
Scope audited: `tallow-search/**`, `hackthecart/**`, assigned docs output.  
Safety posture: no live scraping/crawling, no secrets, no remote writes, no DB writes, no deploy, no all-sites rollout.

## Executive summary

Existing surfaces are sufficient for a **local/offline serial proof fixture** showing how a Tallow Search artifact or extracted result can become a HackTheCart product/search document. I did **not** find an existing first-class `TallowArtifact -> HackTheCart product` importer/API; the proof should therefore be a local fixture/adapter contract, not a claimed production API.

Key findings:

1. **Tallow Search existing API surface** is job-oriented: `POST /jobs`, `POST /jobs/{id}/start`, `GET /jobs/{id}/results`, and export routes. Job creation stores an arbitrary JSON `config`, counts `config.urls`, and normalizes `config.level` / `config.max_concurrency` (`tallow-search/api/src/routes/jobs.rs:141-145`, `196-237`).
2. **Tallow Search artifact persistence** writes local files under `data/artifacts/<job_id>/...`; there is no inspected HTTP route that directly serves artifacts. The useful downstream contract surfaces are (a) `scrape_results.extracted` returned by `GET /jobs/{id}/results`, and (b) local artifact manifests/payloads written by `execute_artifacts.rs` (`tallow-search/api/src/routes/results.rs:16-42`, `80-106`; `tallow-search/api/src/routes/execute_artifacts.rs:11-17`, `153-179`, `327-346`, `471-484`).
3. **HackTheCart product/search contract** is centered on Meilisearch `products` documents shaped like `ProductDocument` / `GroupResult`, plus pipeline validation rules. Required indexed document fields are enumerated in `hackthecart/config/default_product_store_config.toml:11-27`; store breakdown required fields are in `:107-115`.
4. **Minimal proof shape** should map one Tallow artifact/extracted product into one HackTheCart `ProductDocument`-compatible JSON object plus provenance fields. It should run only against local JSON fixtures and Rust/JS validators; do not invoke `pipeline_process.mjs` upload paths because it contains SSH/remote Meilisearch upload logic (`hackthecart/pipeline_process.mjs:1313-1371`).

## Commands run and outputs

### Workspace/status check

Command:

```bash
git status --short -- docs/mega/phase11-proving-grounds-10agent/agent-02-contract-surface.md
```

Output:

```text
?? docs/mega/phase11-proving-grounds-10agent/agent-02-contract-surface.md
```

Note: a broader `git status --short -- tallow-search hackthecart ...` was also run first and showed a dirty working tree with many pre-existing modified/untracked files under `tallow-search/` and `hackthecart/`. I did not modify shared source files.

### Key surface existence check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
checks = [
 'tallow-search/api/src/routes/jobs.rs',
 'tallow-search/api/src/routes/execute.rs',
 'tallow-search/api/src/routes/execute_artifacts.rs',
 'tallow-search/api/src/routes/results.rs',
 'tallow-search/api/src/routes/export.rs',
 'hackthecart/api/src/lib.rs',
 'hackthecart/api/src/routes/search.rs',
 'hackthecart/api/src/routes/product_search.rs',
 'hackthecart/indexer/src/document.rs',
 'hackthecart/config/default_product_store_config.toml',
 'hackthecart/schema/postgres/25_pipeline_tables.sql',
 'hackthecart/pipeline_process.mjs',
]
for rel in checks:
    p = root / rel
    print(f'{rel}: exists={p.exists()} size={p.stat().st_size if p.exists() else "NA"}')
PY
```

Output:

```text
tallow-search/api/src/routes/jobs.rs: exists=True size=12363
tallow-search/api/src/routes/execute.rs: exists=True size=202577
tallow-search/api/src/routes/execute_artifacts.rs: exists=True size=29057
tallow-search/api/src/routes/results.rs: exists=True size=3205
tallow-search/api/src/routes/export.rs: exists=True size=27777
hackthecart/api/src/lib.rs: exists=True size=13621
hackthecart/api/src/routes/search.rs: exists=True size=69619
hackthecart/api/src/routes/product_search.rs: exists=True size=12453
hackthecart/indexer/src/document.rs: exists=True size=2365
hackthecart/config/default_product_store_config.toml: exists=True size=3888
hackthecart/schema/postgres/25_pipeline_tables.sql: exists=True size=11622
hackthecart/pipeline_process.mjs: exists=True size=97908
```

### Symbol/line discovery check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
queries={
 'tallow-search/api/src/routes/jobs.rs':['pub struct CreateJobRequest','pub fn routes()','normalize_config_level','normalize_config_max_concurrency','config.get("urls")'],
 'tallow-search/api/src/routes/execute.rs':['pub fn routes()','parse_artifact_sample_rate','should_capture_artifacts','persist_har_artifact','persist_full_html_archive_artifact','attach_route_tags'],
 'tallow-search/api/src/routes/execute_artifacts.rs':['pub struct HarArtifactCapture','pub struct FullHtmlArtifactCapture','pub fn persist_har_artifact','pub fn persist_full_html_archive_artifact','artifact_job_root'],
 'hackthecart/indexer/src/document.rs':['pub struct ProductDocument','pub struct StoreEntry','pub fn stub'],
 'hackthecart/config/default_product_store_config.toml':['[product.required]','[store.required]','[product.price_policy]'],
 'hackthecart/api/src/routes/search.rs':['pub struct SearchParams','pub struct GroupResult','let index = state.meilisearch_client.index("products")','pub struct StoreBreakdown'],
 'hackthecart/pipeline_process.mjs':['function enrichProduct','const doc = {','const REQUIRED_FIELDS','function exportCsv'],
 'hackthecart/schema/postgres/25_pipeline_tables.sql':['CREATE TABLE IF NOT EXISTS raw_store_sku','CREATE TABLE IF NOT EXISTS canonical_match'],
}
for rel, needles in queries.items():
    lines=(root/rel).read_text(errors='replace').splitlines()
    for needle in needles:
        hits=[i+1 for i,l in enumerate(lines) if needle in l]
        print(f'{rel} :: {needle} -> {hits[:5]}')
PY
```

Output:

```text
tallow-search/api/src/routes/jobs.rs :: pub struct CreateJobRequest -> [142]
tallow-search/api/src/routes/jobs.rs :: pub fn routes() -> [147]
tallow-search/api/src/routes/jobs.rs :: normalize_config_level -> [63, 202, 286, 311, 320]
tallow-search/api/src/routes/jobs.rs :: normalize_config_max_concurrency -> [91, 206, 286, 345, 353]
tallow-search/api/src/routes/jobs.rs :: config.get("urls") -> []
tallow-search/api/src/routes/execute.rs :: pub fn routes() -> [2667]
tallow-search/api/src/routes/execute.rs :: parse_artifact_sample_rate -> [606, 3181]
tallow-search/api/src/routes/execute.rs :: should_capture_artifacts -> [618, 3781]
tallow-search/api/src/routes/execute.rs :: persist_har_artifact -> [22, 3787, 4380, 4640]
tallow-search/api/src/routes/execute.rs :: persist_full_html_archive_artifact -> [22, 3812, 4402, 4664]
tallow-search/api/src/routes/execute.rs :: attach_route_tags -> [2533, 3915, 4054, 4141, 4630]
tallow-search/api/src/routes/execute_artifacts.rs :: pub struct HarArtifactCapture -> [121]
tallow-search/api/src/routes/execute_artifacts.rs :: pub struct FullHtmlArtifactCapture -> [145]
tallow-search/api/src/routes/execute_artifacts.rs :: pub fn persist_har_artifact -> [219]
tallow-search/api/src/routes/execute_artifacts.rs :: pub fn persist_full_html_archive_artifact -> [432]
tallow-search/api/src/routes/execute_artifacts.rs :: artifact_job_root -> [153, 166]
hackthecart/indexer/src/document.rs :: pub struct ProductDocument -> [4]
hackthecart/indexer/src/document.rs :: pub struct StoreEntry -> [34]
hackthecart/indexer/src/document.rs :: pub fn stub -> [49]
hackthecart/config/default_product_store_config.toml :: [product.required] -> [11]
hackthecart/config/default_product_store_config.toml :: [store.required] -> [107]
hackthecart/config/default_product_store_config.toml :: [product.price_policy] -> [69]
hackthecart/api/src/routes/search.rs :: pub struct SearchParams -> [22]
hackthecart/api/src/routes/search.rs :: pub struct GroupResult -> [71]
hackthecart/api/src/routes/search.rs :: let index = state.meilisearch_client.index("products") -> [301]
hackthecart/api/src/routes/search.rs :: pub struct StoreBreakdown -> [96]
hackthecart/pipeline_process.mjs :: function enrichProduct -> [975]
hackthecart/pipeline_process.mjs :: const doc = { -> [1035]
hackthecart/pipeline_process.mjs :: const REQUIRED_FIELDS -> [1771]
hackthecart/pipeline_process.mjs :: function exportCsv -> [1280]
hackthecart/schema/postgres/25_pipeline_tables.sql :: CREATE TABLE IF NOT EXISTS raw_store_sku -> [23]
hackthecart/schema/postgres/25_pipeline_tables.sql :: CREATE TABLE IF NOT EXISTS canonical_match -> [88]
```

### Existing importer search

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe/hackthecart')
needles=('tallow artifact','tallow_artifact','TallowArtifact','artifact_to_product')
for p in root.rglob('*'):
    if not p.is_file() or any(part in {'target','.git','node_modules'} for part in p.parts):
        continue
    if p.suffix.lower() not in {'.rs','.mjs','.js','.ts','.tl','.toml','.md','.sql','.yaml','.yml','.json'}:
        continue
    try:
        text=p.read_text(errors='ignore')
    except Exception:
        continue
    hits=[]
    for i,line in enumerate(text.splitlines(),1):
        if any(n in line for n in needles):
            hits.append(i)
    if hits:
        print(f'{p.relative_to(root)}: {hits[:10]}')
PY
```

Output:

```text

```

Interpretation: no exact existing symbol/path for a Tallow artifact-to-product importer was found using these terms.

### Targeted local tests run

Command:

```bash
cargo test -p tallow-search-api --test execute_artifact_behavior
```

Output tail (warnings omitted from this report; command exited `0`):

```text
     Running tests/execute_artifact_behavior.rs (target/debug/deps/execute_artifact_behavior-b42189d044422bf3)

running 13 tests
test execute_artifacts::tests::persist_full_html_archive_artifact_requires_real_html ... ok
test execute_artifacts::tests::persist_har_artifact_rejects_invalid_status_code ... ok
test execute_artifacts::tests::persist_full_html_archive_artifact_rejects_stub_payload ... ok
test execute_artifacts::tests::persist_har_artifact_rejects_stub_body ... ok
test execute_artifacts::tests::persist_har_artifact_skips_when_disabled ... ok
test execute_artifacts::tests::persist_screenshot_artifact_requires_real_png ... ok
test execute_artifacts::tests::persist_screenshot_artifact_requires_source_url ... ok
test execute_artifacts::tests::persist_full_html_archive_artifact_writes_html ... ok
test execute_artifacts::tests::sanitize_path_segment_cleans_invalid_and_reserved_names ... ok
test execute_artifacts::tests::persist_screenshot_artifact_writes_png ... ok
test execute_artifacts::tests::persist_har_artifact_writes_real_har_entry ... ok
test full_html_archive_behavior_matches_level_matrix ... ok
test har_capture_behavior_matches_level_matrix ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

Command:

```bash
cargo test -p hackthecart-indexer test_document_from_row_minimal
```

Output:

```text
warning: profiles for the non root package will be ignored, specify profiles at the workspace root:
package:   /mnt/Personal/Nixe/hackthecart/fastembed/Cargo.toml
workspace: /mnt/Personal/Nixe/hackthecart/Cargo.toml
   Compiling hackthecart-indexer v0.1.0 (/mnt/Personal/Nixe/hackthecart/indexer)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1.85s
warning: the following packages contain code that will be rejected by a future version of Rust: sqlx-postgres v0.8.0
note: to see what the problems were, use the option `--future-incompat-report`, or run `cargo report future-incompatibilities --id 3`
     Running unittests src/lib.rs (target/debug/deps/hackthecart_indexer-38d0bfa61c77274e)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/main.rs (target/debug/deps/hackthecart_indexer-1e90529d3cdcb053)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/integration.rs (target/debug/deps/integration-0a6094c8f427eaeb)

running 1 test
test test_document_from_row_minimal ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s
```

## Tallow Search contract/API surface

### Job/config routes

- `CreateJobRequest` is only `{ name: String, config: serde_json::Value }` (`tallow-search/api/src/routes/jobs.rs:141-145`).
- Routes are `GET/POST /jobs` and `GET/DELETE /jobs/{id}` (`tallow-search/api/src/routes/jobs.rs:147-151`).
- Create normalizes `config.level` and `config.max_concurrency`, counts `config.urls` array length, inserts into `jobs`, and returns `JobResponse` (`tallow-search/api/src/routes/jobs.rs:196-237`).
- `start_job` is `POST /jobs/{id}/start` and only takes path state/user/job id; it loads the existing job config from DB, normalizes level again, sets status `running`, and spawns `run_job` (`tallow-search/api/src/routes/execute.rs:2667-2732`).

Minimal local job config for a proof should therefore be a normal job config object, e.g. `{"level":"L5Extreme","urls":["https://example.local/products.json"],"artifact_sample_rate":1.0}`. This is a contract inference from existing code, not a new API.

### Artifact write surface

- Artifact root constants: `ARTIFACTS_DIR = "data/artifacts"`, payload file names `har.json`, `screenshot.png`, `page.html`, plus `manifest.json` (`tallow-search/api/src/routes/execute_artifacts.rs:11-17`).
- `ArtifactKind` path names are `har`, `screenshots`, `full_html`; labels are `har`, `screenshot`, `full_html_archive` (`tallow-search/api/src/routes/execute_artifacts.rs:19-49`).
- `artifact_job_root(workspace_root, job_id)` returns `<workspace_root>/data/artifacts/<job_id>`; `artifact_paths` adds kind/capture/payload and manifest paths (`tallow-search/api/src/routes/execute_artifacts.rs:153-179`).
- HAR capture input fields are `source_url`, `request_method`, request headers/body, status code, response headers/body, latency, title, note (`tallow-search/api/src/routes/execute_artifacts.rs:120-132`). Full HTML capture input fields are `source_url`, `status_code`, `title`, `note`, `html` (`tallow-search/api/src/routes/execute_artifacts.rs:144-151`).
- HAR manifests contain `artifact_type`, `job_id`, `capture_name`, `created_at_unix_ms`, `payload_file`, `payload_mime_type`, `source`, and `capture` metadata (`tallow-search/api/src/routes/execute_artifacts.rs:327-346`). Full HTML manifests contain the same top-level shape with a smaller `source` object (`tallow-search/api/src/routes/execute_artifacts.rs:471-484`).
- The execute path samples artifacts via `artifact_sample_rate` (`default=0.05`, clamped 0..1) and always captures failure paths (`tallow-search/api/src/routes/execute.rs:606-632`, `3779-3829`).
- For Shopify-style JSON, Tallow extracts product-level JSON with fields including `title`, `handle`, `price`, `vendor`, `product_type`, `tags`, `images`, `variants`, `body_html`, timestamps, `source`, `source_url`, then adds route tags via `attach_route_tags` before inserting into `scrape_results` (`tallow-search/api/src/routes/execute.rs:3830-3944`). Route tag keys are added in `attach_route_tags` (`tallow-search/api/src/routes/execute.rs:2533-2624`).

### Result/export surfaces

- `GET /jobs/{id}/results` returns `ResultsResponse { total, results }`; each result includes `id`, `url`, `status_code`, `body_hash`, `vendor`, `extracted`, `proxy_used`, `latency_ms`, `created_at` (`tallow-search/api/src/routes/results.rs:16-42`, `80-106`).
- `POST /jobs/{id}/export` pulls all `scrape_results.extracted` rows for a job (`tallow-search/api/src/routes/export.rs:269-301`) and supports formats in the export path; this is useful for proof extraction but still depends on DB-owned jobs/results.

## HackTheCart contract/schema/API surface

### Public API route surface

Public API v1 routes are mounted under `/api/v1` in `build_router` (`hackthecart/api/src/lib.rs:90-145`, `263-279`). Relevant endpoints:

- `GET /api/v1/search` -> `routes::search::search` (`hackthecart/api/src/lib.rs:109`).
- `GET /api/v1/product-search` -> `routes::product_search::product_search` (`hackthecart/api/src/lib.rs:130-133`).
- Product reads/prices/stores are also public (`hackthecart/api/src/lib.rs:114-121`).

### Product search document shape

HackTheCart has multiple product structs; the **search/index proof should use `ProductDocument`/`GroupResult`, not just the smaller API `models::Product`**.

- API model `Product` is minimal: `id`, `name`, `brand`, `category`, `upc` (`hackthecart/api/src/models/mod.rs:5-12`).
- Core product model includes DB-ish product fields such as `ProductId`, `upc`, `gtin`, `asin`, `name`, `brand`, `manufacturer`, `category`, size, image, timestamps (`hackthecart/core/src/product.rs:5-22`).
- `ProductDocument` is the indexed Meilisearch shape: `equivalence_group_id`, `name`, `name_es`, `category_path`, `brand_tags`, `dietary_tags`, `allergens`, `synonyms`, price fields, `snap_eligible`, `on_sale_stores`, freshness/trending/popularity/updated fields, image, `store_breakdown`, optional department/description/brand, quality fields, `_geo` (`hackthecart/indexer/src/document.rs:3-31`).
- `StoreEntry` requires `store_id`, `store_name`, `price_cents`, `on_sale`, `last_seen_unix` (`hackthecart/indexer/src/document.rs:33-40`).
- `GET /api/v1/search` expects/filter/sorts fields from the `products` index. It builds filters/sorts over `min_price_cents`, `max_price_cents`, `department`, `dietary_tags`, `brand`, and parses hits into `GroupResult` with `equivalence_group_id`, `name`, `brand`, `category_path`, `price_range`, `snap_eligible`, `dietary_tags`, `image_url`, `store_breakdown`, `size`, `unit_price` (`hackthecart/api/src/routes/search.rs:21-41`, `70-103`, `193-204`, `290-424`).
- `GET /api/v1/product-search` filters Meilisearch by `store_id = "<store>"`, sorts by `min_price_cents:asc`, and reads `name`, `min_price_cents`, `price_per_unit_cents`, `url`, `image_url` (`hackthecart/api/src/routes/product_search.rs:84-130`, `220-287`). For this endpoint, include top-level `store_id` as an array or filterable scalar compatible with Meilisearch, plus `store_breakdown`.

### Product/store config gates

`hackthecart/config/default_product_store_config.toml` is the most explicit contract file:

- Required product fields: `equivalence_group_id`, `name`, `category_path`, `min_price_cents`, `max_price_cents`, `snap_eligible`, `freshness_tier`, `trending_delta_7d`, `popularity_score`, `last_updated_unix`, `store_breakdown`, `has_image`, `data_quality_score` (`:11-27`).
- Optional supported fields include `brand_tags`, `dietary_tags`, `allergens`, `synonyms`, `price_per_unit_cents`, `on_sale_stores`, `image_url`, `department`, `description`, `brand`, `_geo` (`:29-45`).
- Price policy rejects zero/negative prices and requires min<=max (`:69-75`).
- Store required fields are `store_id`, `store_name`, `price_cents`, `on_sale`, `last_seen_unix` (`:107-115`), with store validation rejecting negative/zero price and dropping missing required store entries (`:127-133`).

The checklist confirms expected QA gates for names, weights/units, ingredients/nutrition/allergens/dietary tags, department/category/brand/UPC, prices, store breakdown, filters, Playwright checks, and per-store rollout gates (`hackthecart/config/default_product_store_config.checklist.md:5-40`, `72-89`, `107-121`).

### Import/landing schema

For a DB-backed future integration, the local proof should align with (but not write to) these tables:

- `raw_store_sku`: landing fields include `store_id`, `source`, `external_id`, `name`, `brand`, `size`, `upc`, `image_url`, `category`, `in_stock`, `source_url`, `price_cents`, `delivery_price_cents`; unique on `(store_id, source, external_id)` (`hackthecart/schema/postgres/25_pipeline_tables.sql:23-51`).
- `canonical_match`: links `raw_sku_id`, `store_id`, `canonical_id`, `match_stage`, `confidence` (`hackthecart/schema/postgres/25_pipeline_tables.sql:88-103`).
- Importers also define a minimal `CanonicalProduct` with `id`, `upc`, `brand`, `name`, size/category/image/source/trust/extra (`hackthecart/importers/src/lib.rs:105-119`).

## Exact minimal local fixture shape recommended

This is a **fixture contract**, not an existing API. It uses only fields already present in cited Tallow/HackTheCart code.

```json
{
  "tallow": {
    "job_id": "00000000-0000-4000-8000-000000000011",
    "capture_name": "req-000001",
    "artifact_manifest": {
      "artifact_type": "har",
      "payload_file": "har.json",
      "payload_mime_type": "application/json",
      "source": {
        "source_url": "https://example.local/products.json",
        "status_code": 200,
        "request_method": "GET",
        "title": "Phase 11 fixture",
        "note": "source=fixture"
      },
      "capture": {
        "entries": 1,
        "response_body_truncated": false,
        "response_body_size_bytes": 256
      }
    },
    "extracted": {
      "title": "Phase 11 Fixture Oats",
      "handle": "phase11-fixture-oats",
      "price": "3.49",
      "vendor": "Fixture Farms",
      "product_type": "Breakfast & Cereal",
      "tags": ["organic"],
      "images": ["https://example.local/images/phase11-oats.png"],
      "variants": [
        {
          "id": "phase11-variant-1",
          "sku": "012345678905",
          "barcode": "012345678905",
          "price": "3.49"
        }
      ],
      "body_html": "<p>Fixture only; do not crawl.</p>",
      "source": "shopify_api",
      "source_url": "https://example.local/products.json",
      "route_domain": "example.local",
      "route_depth": "D1",
      "route_transport": "T1",
      "route_transport_name": "http",
      "route_budget_within_cap": true,
      "route_fallback_used": false,
      "browser_budget_used": false
    }
  },
  "hackthecart_raw_store_sku_candidate": {
    "store_id": "target",
    "source": "tallow-phase11-fixture",
    "external_id": "phase11-fixture-oats",
    "name": "Phase 11 Fixture Oats",
    "brand": "Fixture Farms",
    "size": "12 oz",
    "upc": "012345678905",
    "image_url": "https://example.local/images/phase11-oats.png",
    "category": "Breakfast & Cereal",
    "in_stock": true,
    "source_url": "https://example.local/products/phase11-fixture-oats",
    "price_cents": 349
  },
  "hackthecart_product_document_candidate": {
    "id": "phase11-fixture-oats-target",
    "equivalence_group_id": "012345678905",
    "name": "Phase 11 Fixture Oats",
    "name_es": "",
    "brand": "Fixture Farms",
    "brand_tags": ["fixture farms"],
    "upc": "012345678905",
    "category_path": "Breakfast & Cereal",
    "department": "Breakfast & Cereal",
    "dietary_tags": ["organic"],
    "allergens": [],
    "synonyms": ["oats", "oatmeal"],
    "min_price_cents": 349,
    "max_price_cents": 349,
    "price_per_unit_cents": 29,
    "price_per_g_protein_cents": 0,
    "snap_eligible": false,
    "on_sale_stores": [],
    "freshness_tier": "shelf_stable",
    "trending_delta_7d": 0.0,
    "popularity_score": 0.0,
    "last_updated_unix": 1770000000,
    "image_url": "https://example.local/images/phase11-oats.png",
    "has_image": true,
    "description": "Local fixture only; derived from a Tallow artifact contract proof.",
    "store_id": ["target"],
    "store_breakdown": [
      {
        "store_id": "target",
        "store_name": "Target",
        "price_cents": 349,
        "on_sale": false,
        "last_seen_unix": 1770000000
      }
    ],
    "data_quality_score": 75,
    "_geo": null
  }
}
```

Minimum invariants for that fixture:

- `hackthecart_product_document_candidate` must contain every `[product.required]` field from `default_product_store_config.toml`.
- `min_price_cents > 0`, `max_price_cents > 0`, and `min_price_cents <= max_price_cents`.
- `store_breakdown[0]` must contain every `[store.required]` field and `price_cents > 0`.
- `image_url` is a URL-shaped string but must not be fetched during local proof.
- Tallow provenance must retain at least `job_id`, `capture_name`, `source_url`, and route tags if using `scrape_results.extracted`.

## Files likely needed for serial integration

Recommended exact files/areas for a later implementation, in order:

1. `artifacts/phase11/tallow-hackthecart-contract-fixture.json` — local fixture using the shape above.
2. `hackthecart/import/tallow/phase11_artifact_to_product.*` or `hackthecart/infra/scripts/phase11_artifact_to_product.*` — a local-only adapter that reads the fixture and emits `raw_store_sku_candidate` + `ProductDocument` JSON; no DB writes or remote upload.
3. `hackthecart/indexer/src/document.rs` — keep `ProductDocument` / `StoreEntry` as the typed target contract, or add a test-only parser around it.
4. `hackthecart/config/default_product_store_config.toml` — validation source of truth for required fields and price/store policies.
5. `hackthecart/api/src/routes/search.rs` and `hackthecart/api/src/routes/product_search.rs` — route-level consumers of the indexed doc shape.
6. `tallow-search/api/src/routes/execute_artifacts.rs` and `tallow-search/api/src/routes/results.rs` — upstream source contracts for artifact manifests and extracted JSON.
7. Avoid direct use of `hackthecart/pipeline_process.mjs` upload path in Phase 11 proof unless it is split to isolate local validation from SSH/remote Meilisearch upload (`pipeline_process.mjs:1313-1371`).

## Required tests/gates for serial integration

Local-only gates recommended before any handoff:

1. `cargo test -p tallow-search-api --test execute_artifact_behavior` — confirms artifact persistence rejects stubs and writes real HAR/full-html fixtures; this passed in this audit.
2. `cargo test -p hackthecart-indexer test_document_from_row_minimal` — confirms indexer document test surface still builds; this passed in this audit.
3. Add a new local fixture test that deserializes `artifacts/phase11/tallow-hackthecart-contract-fixture.json` into a `ProductDocument`-compatible struct and asserts the TOML required fields and price/store invariants.
4. Add a search contract test using the fixture JSON to exercise `GroupResult` parsing expectations without Meilisearch or network.
5. Explicit negative tests: missing `name`, zero `min_price_cents`, missing `store_breakdown`, missing/empty `store_id`, and missing Tallow `source_url` should fail.
6. Keep all Phase 11 proof commands offline; no `pipeline_process.mjs` upload, no SSH/SCP, no live crawling, no database writes outside temp/local fixtures.

## Issues / gaps found

- No existing importer/API named or shaped as `TallowArtifact -> HackTheCart ProductDocument` was found by local symbol search.
- Tallow artifact files are local filesystem outputs; audited code does not expose a direct artifact download route. Use `GET /jobs/{id}/results` for extracted JSON when using API, or local artifact files for offline fixture tests.
- `pipeline_process.mjs` combines useful normalization/verification logic with remote upload logic; a Phase 11 proof should factor or avoid it to satisfy no remote modifications/no secrets.
- Working tree was already dirty before this report, including many source and data files. I only wrote the assigned report path.
