# HackTheCart Search Engine — Design Spec

**Date:** 2026-04-06
**Status:** Design-locked (pre-plan)
**Owner:** Aamir
**Scope:** Internal search engine for HackTheCart's Houston grocery launch — **full cross-store catalog (~80-200K canonical products)**, 12 stores

---

## 1. Strategic framing

Five parallel research streams converged on one opportunity: **trust is wide open**. In Dec 2025 Consumer Reports + Groundwork Collaborative showed Instacart's AI pricing inflated bills up to 23% (~$1,200/yr for a family of four); the FTC is investigating. Kroger's facial-recognition pricing is under state legislative review. Every major grocery search product personalizes price, hides unit math, and shows branded SKUs as flat grids.

HackTheCart's wedge is the opposite: **honest equivalence-group search with cross-store unit-economics, zero price personalization, and compile-time audit logs** — a story only Tallow's `@legal` system can credibly tell.

### Non-negotiables

1. Zero price personalization at launch. Same SERP for everyone. The audit log is public.
2. Equivalence-group clustering as the central SERP primitive (not flat SKU grids).
3. `$/unit` and `$/g protein` as first-class sortable metrics.
4. Spanish + English search from day 1 (Houston demographics require this).
5. SNAP EBT badge on every eligible card (federally mandated for online retailers).
6. Every scrape that feeds the index is `@legal`-annotated at compile time.
7. **Full cross-store catalog is searchable** — users can find any product any store carries, not just a hand-curated top list. Price freshness is tiered (hot items hourly, cold items weekly/on-demand), but discoverability is complete.

### Anti-goals

- No price personalization, ever (brand promise).
- No partner-walled recipe integrations (build URL ingestion, not deals with Tasty).
- No paid APIs in the stack. Period.
- No JVM (rules out OpenSearch/Elasticsearch).
- No ad placements polluting the SERP.
- No A/B price experiments (the thing Instacart got caught doing).

---

## 2. Research summary (condensed)

Full reports in the conversation log. Key facts driving this design:

| Finding | Source | Implication |
|---|---|---|
| 85% of Kroger search queries are non-branded | Mars United Digital Commerce | Equivalence groups > SKU grids |
| 23% of US households use GLP-1 drugs; 35% by 2030 | Circana, Numerator Nov 2025 | "GLP-1 Friendly" is a real Tier 1 filter |
| Cottage cheese +20% YoY three years running | Dairy Reporter Jan 2026 | Protein-economics sort is real demand |
| Instacart inflated prices up to 23% via hidden AI | Consumer Reports Dec 2025 | "We don't personalize prices" is the brand |
| H-E-B owns 25.2% of Houston, no loyalty program | Axios Houston 2025 | Unusual moat opening in Houston |
| 3.47M Texans on SNAP (Nov 2025 EBT crisis) | Every Texan SNAP Brief | SNAP filter is table stakes |
| Houston is a top US halal food hub | Halal Times 2024 | Halal certification field is Tier 1 |
| OFF Parquet has HEB (2,526 products) + Great Value (2,749) verified | Open Food Facts April 2026 | Free seed for 95% of launch catalog |
| Meilisearch v1.39 hybrid (BM25+vec) stable since v1.13 | Meilisearch blog Apr 2026 | Rust-native search winner |
| fastembed-rs > Candle for production embedding | dev.to Rust sentence-transformers guide | Sidecar pattern, BGE-small |
| Kefir +24.7%, over-indexes with Hispanic/Asian shoppers | Circana | Houston-specific category boost |
| Beef tallow vs seed oils: 60% preference gap in 18-34 | QSR Magazine 2025 | Tier 2 ingredient-avoidance facet |
| Sesame is now federally the 9th major allergen (FASTER Act) | eatrightPRO | Big 9 allergen exclusion, not Big 8 |
| Shopping = 9.8% of ChatGPT queries (Jun 2025, up 25%) | Digital Commerce 360 | MCP endpoint for v1.2 |
| 80% of shoppers compare unit prices; 82% fear shrinkflation | Consumer Reports, YouGov | Unit math on every card |

---

## 3. Scale targets + freshness tiers

### 3.1 Catalog size (full Houston cross-store)

| Store | Est. grocery SKU count | Source |
|---|---|---|
| HEB | ~40,000 | HEB online catalog 2025 |
| Kroger | ~40,000 | Kroger.com 2025 |
| Walmart (grocery) | ~50,000 | Walmart grocery 2025 |
| Target (grocery + essentials) | ~15,000 | Target.com |
| Aldi | ~1,400 | Aldi is private-label-only, deliberately small |
| Sam's Club (grocery) | ~5,000 | Members area |
| Costco (grocery) | ~4,000 | Costco.com |
| Whole Foods | ~25,000 | Amazon-owned |
| Sprouts | ~20,000 | Sprouts.com |
| Trader Joe's | ~4,000 | TJ's is deliberately curated |
| Fiesta Mart | ~15,000 | Hispanic-specialty, overlap with mainstream |
| H Mart | ~12,000 | Korean/Asian-specialty, overlap low |
| **Raw total (with overlap)** | **~231,000** | |
| **Estimated canonical products (after matching)** | **~80,000-120,000** | After UPC-based + attribute-based canonicalization |
| **Estimated equivalence groups** | **~8,000-15,000** | Commodity staples collapse 8-20× |

### 3.2 Freshness tiers (fits free-tier observation budget)

Discoverability is 100%. Price freshness is tiered:

| Tier | Definition | Count (est.) | Cells (×12 stores) | Update cadence | Daily observations |
|---|---|---|---|---|---|
| **T1 Hot** | Top 500 weekly-basket SKUs | 500 | 6,000 | hourly | 144,000 |
| **T2 Warm** | Next 5,000 frequent-buy SKUs | 5,000 | 60,000 | every 6hr | 240,000 |
| **T3 Cool** | Next ~25,000 long-tail branded | 25,000 | 300,000 | daily | 300,000 |
| **T4 Cold** | Long tail (~70-90K SKUs) | 80,000 | 960,000 | weekly | 137,000 |
| **T5 On-demand** | Any SKU, triggered by user click | ∞ | — | real-time | variable |
| | | | | **Total baseline** | **~820,000/day** |

**Observation budget implications:**

**RESOLVED 2026-04-06:** Host on **Oracle Cloud Always Free ARM Ampere A1** (4 OCPU + 24 GB RAM + 200 GB storage + 10 TB egress/month, permanently free). Supports full 820K obs/day baseline with ~5 GB RAM headroom. Home region: **`us-ashburn-1`** (primary) or **`us-chicago-1`** (fallback). The prior "Oracle free tier = 144K/day" constraint came from misreading the original T1.6 decision — the AMD micro tier is 1 GB, but the **ARM Ampere free tier gives 24 GB** which is plenty. See §16 for provisioning recipe.

### 3.3 Storage estimates

| Dataset | Row count | Row size | Total |
|---|---|---|---|
| `canonical_product` | ~100K | ~2KB (incl. nutrition JSONB) | ~200MB |
| `equivalence_group` | ~12K | ~1KB | ~12MB |
| `store_product` (SKU per store) | ~230K | ~500B | ~115MB |
| `price_observation` (90 day retention) | ~74M rows (820K/day × 90) | ~100B | **~7.4GB** |
| `price_history` (compact daily aggregates) | ~100K × 365 × 12 = 438M | ~60B | **~26GB/yr** |
| `synonym` | ~200K | ~100B | ~20MB |
| `recipe` (harvested) | ~500K | ~3KB | ~1.5GB |
| **Postgres total (active working set)** | | | **~35GB @ 1yr** |

Meilisearch index size (estimated):
- ~12K equivalence groups × ~5KB JSON + embeddings (384-dim fp16 = 768B per doc) = ~70MB
- ~500K recipes × ~3KB = ~1.5GB
- Full-text lexical index overhead: ~30% of source
- **Meilisearch total: ~2.5-4GB working set, mmap-backed** — well within v1.39 capability

### 3.4 Revised latency targets (full catalog)

- Search p50 < 40ms, p95 < 150ms, p99 < 300ms on ~12K equivalence groups
- Typeahead p95 < 60ms
- Freshness: T1 items ≤60s stale, T2 ≤6hr, T3 ≤24hr, T4 ≤7d, displayed on card

### 3.5 SKU coverage tradeoffs

**The honest deal with the user:**
- "Search everything" — yes, any product any Houston store carries is findable
- "Live prices everything" — no, T3/T4 prices are displayed with an "as-of" timestamp; user can tap "prime this" to trigger an immediate fresh scrape
- "Ground-truthable" — only T1 (500 SKUs) is verified in person at launch. T2-T4 rely on automated canary + schema drift detection

This preserves the HackTheCart thesis (honest, weekly-basket optimization) while expanding discoverability to match user expectations.

---

## 4. Architecture

```
                    Astro + Svelte frontend (Web + PWA)
                              │  /api/v1/search
                              ▼
                    ┌─────────────────────────┐
                    │  Axum API (Rust)        │
                    │  /search                │
                    │  /search/typeahead      │
                    │  /search/voice          │
                    │  /search/image          │
                    │  /recipe-to-basket      │
                    │  /equivalents/:id       │
                    │  /honesty-audit.json    │
                    └──┬─────────┬────────┬───┘
           sqlx        │         │        │ meilisearch-rust
                       ▼         │        ▼
              ┌──────────────┐   │  ┌────────────────────────┐
              │  Postgres    │   │  │  Meilisearch v1.39     │
              │  + pgvector  │◀──┼──│  products index        │
              │  + PostGIS   │   │  │  equivalence_groups    │
              │  canonical,  │   │  │  recipes index         │
              │  prices,     │   │  │  synonyms (ES+EN)      │
              │  history,    │   │  │  _geoRadius            │
              │  audits      │   │  │  hybrid embedder       │
              └──────┬───────┘   │  └──────────┬─────────────┘
                     │           │             │
             logical replication │             │ HTTP
                     ▼           │             ▼
              ┌──────────────┐   │   ┌────────────────────────┐
              │  Rust        │───┘   │  fastembed-rs sidecar  │
              │  Indexer     │       │  BGE-small-en-v1.5     │
              │  (Tokio)     │       │  ONNX, CPU, 384-dim    │
              └──────┬───────┘       └────────────────────────┘
                     │
                     │ triggers + consumes
                     ▼
              ┌────────────────────────────────────────┐
              │  Tallow enrichment + scraping fleet    │
              │  (.tl scripts, IPPool, @legal audit)   │
              │  - price_crawler.tl                    │
              │  - enrichment_importer.tl              │
              │  - recipe_harvester.tl (Common Crawl)  │
              │  - synonym_builder.tl (Wikidata)       │
              │  - canary_watcher.tl                   │
              └────────────────────────────────────────┘
```

### Layer responsibilities

| Layer | Language | Rationale |
|---|---|---|
| Frontend (Web + PWA) | Astro + Svelte | Already chosen, minimal JS, islands architecture |
| API + hot search path | Rust (Axum + meilisearch-rust) | Sub-millisecond latency requirement |
| Embedding inference | fastembed-rs sidecar (ONNX) | Faster than Candle, model isolation, independent restart |
| Search index | Meilisearch v1.39 | Rust native, hybrid stable since v1.13, monthly releases, ~1-2GB for 50K |
| Canonical store | Postgres 17 + pgvector + PostGIS | Single source of truth, logical replication → indexer |
| Indexer worker | Rust + Tokio | Tails Postgres WAL, diff-upserts into Meilisearch |
| Scraping + enrichment fleet | **Tallow (.tl)** | IPPool, stealth browser, compile-time `@legal`, 144K/day budget |
| Recipe extraction | Tallow + Common Crawl | SIMD HTML parsing + schema.org recipe harvesting |

### Why Tallow for the data fleet (and not the hot path)

- **Hot path stays Rust** because Meilisearch/fastembed/Axum are already Rust-native — swapping in Tallow would add cost with zero speed gain.
- **Data fleet uses Tallow** because:
  - `IPPool` primitive handles 10K+ concurrent connections with `rotate_ip: true` — no Rust equivalent this clean.
  - `@legal` annotation generates court-ready audit logs per scrape. This IS the "we never personalize" story's proof.
  - Stealth browser modules (20+ fingerprinting vectors) are already mature in `src/browser/`.
  - Scripts compile to native binaries; zero startup cost; drop-in on a Tokio worker.

---

## 5. Data model

### 5.1 Canonical product (already in Postgres via migration 001)

```sql
canonical_product (
  id              text primary key,    -- hackthecart:canonical:large-white-eggs-12ct-a
  name            text not null,       -- "Large White Eggs, 12ct, Grade A"
  name_es         text,                -- Spanish label
  category_path   text[] not null,     -- ['food', 'dairy', 'eggs', 'large-white']
  size_class      text not null,       -- '12ct', '18ct', '1dozen', '1lb', '12oz'
  unit_type       text not null,       -- 'each', 'oz', 'lb', 'fl_oz', 'g'
  normalized_unit numeric not null,    -- 12 (for 12ct), 473 (for 16fl oz → mL)
  attributes      jsonb,               -- {organic: true, cage_free: true, grade: 'A'}
  nutrition       jsonb,               -- protein_g, fiber_g, sugar_g, sodium_mg, ...
  allergens       text[],              -- ['milk', 'wheat'] (Big 9 vocabulary)
  dietary_tags    text[],              -- ['vegan', 'keto', 'glp1_friendly']
  certifications  jsonb,               -- [{type: 'halal', body: 'IFANCA', expires: ...}]
  ingredient_list text,
  nova_class      smallint,            -- 1..4
  contains_dyes   text[],
  contains_oils   text[],
  image_url       text,
  upc_list        text[],              -- every UPC known for this canonical
  created_at      timestamptz,
  updated_at      timestamptz
);
```

### 5.2 Equivalence group (new — central to this design)

```sql
equivalence_group (
  id              text primary key,         -- hackthecart:eqv:large-white-eggs-12ct
  name            text not null,            -- "Large White Eggs, 12ct"
  name_es         text,
  category_path   text[] not null,
  defining_attrs  jsonb not null,           -- {size_class: '12ct', type: 'large', color: 'white'}
  canonical_ids   text[] not null,          -- members
  brand_count     integer generated always as (array_length(canonical_ids, 1)) stored,
  created_at      timestamptz,
  updated_at      timestamptz
);
```

An equivalence group is the unit shown in the SERP. Each grouping rule is category-specific (commodity categories cluster; branded categories don't). Clustering rules live in `hackthecart/core/src/clustering/` as declarative JSON per category.

### 5.3 Store + price (already exists)

Reuse `store`, `price`, `price_history` from migrations 001-006. New computed columns for the index:

- `price_per_unit_cents` (from `price_cents / normalized_unit`)
- `price_per_g_protein_cents` (computed via nutrition join)
- `price_per_g_fiber_cents`

### 5.4 Meilisearch document (products index)

One doc per `(equivalence_group, geo_cluster)` pair. Geo cluster = ZIP + 5mi radius so the same group resolves differently for users in different parts of Houston metro.

```json
{
  "id": "hackthecart:eqv:large-white-eggs-12ct@77406",
  "equivalence_group_id": "hackthecart:eqv:large-white-eggs-12ct",
  "name": "Large White Eggs, 12ct",
  "name_es": "Huevos Blancos Grandes, 12ct",
  "category_path": ["food", "dairy", "eggs"],
  "brand_count": 8,
  "min_price_cents": 249,
  "max_price_cents": 399,
  "median_price_cents": 299,
  "cheapest_store_id": "aldi:77406:1",
  "cheapest_store_name": "Aldi",
  "cheapest_distance_mi": 1.2,
  "price_per_unit_cents": 21,
  "unit_label": "egg",
  "price_per_g_protein_cents": 42,
  "protein_g_per_serving": 6,
  "fiber_g_per_serving": 0,
  "snap_eligible": true,
  "on_sale_stores": ["aldi:77406:1"],
  "multi_buy_offers": [],
  "dietary_tags": ["keto_ok", "vegetarian"],
  "allergens": ["egg"],
  "certifications_by_store": {
    "heb:77406:2": ["grade_a"]
  },
  "popularity_score": 0.87,
  "trending_delta_7d": 0.12,
  "_geo": {"lat": 29.75, "lng": -95.36},
  "_vectors": {
    "bge_small": [0.013, -0.214, ...]
  }
}
```

### 5.5 Synonym structure

```sql
synonym (
  canonical_id    text not null,  -- FK to canonical_product.id or eqv group
  locale          text not null,  -- 'en', 'es', 'es-mx', 'es-pr'
  surface_form    text not null,  -- 'cilantro', 'culantro', 'coriander leaf'
  region_tag      text,           -- 'mx', 'pr', 'cu' for disambiguation
  source          text,           -- 'wikidata', 'conceptnet', 'manual', 'tex-mex-gotcha'
  primary key (canonical_id, locale, surface_form)
);
```

Bootstrap with the 30-term Tex-Mex gotcha list from research. Feed into Meilisearch `synonyms` setting (bidirectional for commodity staples, one-way for ambiguous terms like "manteca"/"habichuelas" where locale matters).

---

## 6. Enrichment pipeline (Tallow .tl)

All scripts live in `hackthecart/import/tallow/`. Each is an independently schedulable Tallow program. Pipeline is split into three concerns: **catalog discovery** (find what each store sells), **enrichment** (nutrition/allergens/synonyms), and **price observation** (tiered freshness).

### 6.1 `catalog_discovery.tl` (new — full catalog requires this)

Crawls each store's sitemap, category tree, and search endpoints to enumerate the complete SKU list per store. Runs weekly for the full tree, daily for "new product" diffs. This is how we go from 500 hand-picked SKUs to ~230K raw SKUs discovered automatically.

```tallow
@legal(
    basis: .public_data,
    jurisdiction: [.us],
    personal_data: false,
    purpose: "grocery catalog enumeration for consumer price comparison",
    retain_for: 90.days,
    robots_txt: .respect,
    rate_limit: 1.per_second
)
fn discover_store_catalog(store: StoreSpec) -> Result<[]RawSKU> {
    let pool = IPPool { size: 200, rotation: .per_request }
    let sitemap = fetch(store.sitemap_url)?
    let category_urls = parse_sitemap(sitemap.body).filter { u -> u.contains(store.category_prefix) }

    let all_skus = pool.map_ratelimited(category_urls, rate: 1.per_second) { url ->
        let page = StealthBrowser.open(url)?
        page.set_zip(store.zip)
        page.scroll_to_end()  // triggers infinite-scroll catalogs
        page.extract_all(selector: store.sku_card_selector)
    }?
    Ok(all_skus.flatten.dedupe_by { s -> s.upc.unwrap_or(s.store_id) })
}
```

### 6.2 `canonical_matcher.tl` (new — turns raw SKUs into canonical products)

Matches raw SKUs across stores into ~80-120K canonical products. Strategy:
1. **UPC match** — if two raw SKUs share a UPC, they are the same canonical product (trivial)
2. **Attribute match** — for private-label and no-UPC items, use `(brand, normalized_name, size, attributes)` tuple matching
3. **Embedding match** — for ambiguous cases, embed the raw SKU name + image alt text via fastembed-rs and cluster by cosine similarity (threshold 0.92+)
4. **Manual adjudication queue** — sub-threshold matches go to a review queue; confirmed matches feed back into training data

Runs nightly in incremental mode, full re-match weekly. Already have `product_matcher.rs` as the starting point — wrap and orchestrate from Tallow.

### 6.3 `equivalence_clusterer.tl` (new — canonical products → equivalence groups)

Collapses canonical products into equivalence groups using declarative per-category rules:

```jsonc
// hackthecart/core/data/clustering_rules/eggs.json
{
  "category": "food.dairy.eggs",
  "defining_attrs": ["size_class", "grade", "color", "count"],
  "ignore_attrs": ["brand", "packaging", "promo_label"],
  "normalizations": {
    "count": {"1dozen": 12, "half_dozen": 6, "18pack": 18},
    "size_class": {"lg": "large", "xl": "extra_large"}
  }
}
```

Commodity categories (eggs, milk, bread, produce, chicken breast, rice, flour, sugar) cluster aggressively. Branded categories (cereal, snacks, condiments) cluster only by size.

### 6.4 `price_crawler.tl`

Tiered observation runner. Reads the current T1-T4 manifest from Postgres each cycle and dispatches.

```tallow
@legal(
    basis: .public_data,
    jurisdiction: [.us],
    personal_data: false,
    purpose: "grocery price observation for consumer comparison",
    retain_for: 90.days,
    robots_txt: .respect,
    rate_limit: 2.per_second
)
fn crawl_tier(tier: Tier, stores: []StoreSpec) -> Result<CrawlReport> {
    let pool_size = match tier {
        .hot    -> 1_000
        .warm   -> 2_000
        .cool   -> 5_000
        .cold   -> 10_000
        .on_demand -> 50
    }
    let pool = IPPool { size: pool_size, rotation: .per_request, backend: .io_uring }
    let sku_cells = load_tier_manifest(tier, stores)

    let observations = pool.map_ratelimited(sku_cells, rate: 2.per_second) { cell ->
        let browser = StealthBrowser.open(cell.product_url)?
        browser.set_zip(cell.store_zip)
        browser.extract_price(selector: cell.selector_chain)
    }?

    Ok(CrawlReport {
        tier: tier,
        observations: observations,
        audit: legal.emit_audit_log()
    })
}
```

**Schedule (systemd timers or GSD cron):**
- T1 Hot: every hour (cron `0 * * * *`)
- T2 Warm: every 6 hours (cron `0 */6 * * *`)
- T3 Cool: daily at 03:00 (cron `0 3 * * *`)
- T4 Cold: weekly Sunday 01:00 (cron `0 1 * * 0`)
- T5 On-demand: triggered by API call `POST /api/v1/prime/:equivalence_group_id`, responds in ≤15s

Emits to Postgres `price_observation` → logical replication → Meilisearch indexer.

### 6.5 `enrichment_importer.tl`

One-shot import from Open Food Facts Parquet + USDA FDC API. At full-catalog scale, OFF coverage drops from ~95% (curated 500) to ~50-70%; gaps get filled via USDA FDC Branded DB search, then fall back to a per-store detail-page scrape for the ingredient list + nutrition panel image (OCR'd with Tesseract via `ocr/` module).

```tallow
@legal(basis: .public_data, purpose: "nutrition enrichment from public databases")
fn import_enrichment(upcs: []String) -> Result<[]EnrichedProduct> {
    let off = fetch("https://static.openfoodfacts.org/data/openfoodfacts-products.jsonl.gz")?
    let parsed = parse_jsonl(off.body)
    let matched = parsed.filter { p -> upcs.contains(p.code) }
    let usda_gaps = upcs.filter { u -> !matched.any { m -> m.code == u } }
    let usda = usda_gaps.parallel_map { upc ->
        fetch("https://api.nal.usda.gov/fdc/v1/foods/search?query={upc}&api_key={env.USDA_KEY}")?
    }
    let still_gaps = usda_gaps.filter { u -> !usda.any { m -> m.code == u } }
    let ocr_fallback = still_gaps.parallel_map { upc ->
        let page = StealthBrowser.open(detail_url_for(upc))?
        let nutrition_img = page.extract_image(selector: ".nutrition-panel img")?
        ocr.extract_nutrition_facts(nutrition_img)
    }
    Ok(merge_enrichment(matched, usda, ocr_fallback))
}
```

### 6.6 `recipe_harvester.tl`

Streams Common Crawl WARC files from free S3 (us-east-1), extracts `schema.org/Recipe` JSON-LD blobs. Runs as a one-time batch during v1 data bootstrap.

```tallow
@legal(basis: .public_data, purpose: "recipe aggregation from web crawl")
fn harvest_recipes(warc_urls: []URL) -> Result<[]Recipe> {
    let pool = IPPool.distributed(
        nodes: env.crawler_nodes,
        total_connections: 10_000,
        coordination: .gossip
    )
    pool.map(warc_urls) { url ->
        let warc = fetch(url)?
        extract_json_ld_recipes(warc.body, schema: "https://schema.org/Recipe")
    }?.flatten
}
```

### 6.7 `synonym_builder.tl`

Wikidata SPARQL + ConceptNet + Tex-Mex gotcha list → Postgres synonym table → Meilisearch sync.

### 6.8 `canary_watcher.tl`

Uses existing `canary.rs` canary set (240 Houston canaries) to detect selector drift per store. Emits alerts to DLQ. Already built — wraps existing Rust via Tallow FFI.

---

## 7. API surface

### 7.1 `GET /api/v1/search`

Primary SERP endpoint.

**Query params:**
- `q` — query string (accepts ES + EN)
- `zip` — user ZIP for geo ranking (default 77406)
- `radius_mi` — default 15
- `sort` — `cheapest` | `per_unit` | `per_g_protein` | `per_g_fiber` | `closest` | `sale` | `private_label_first` | `relevance` (default)
- `filter` — bracket syntax: `filter[dietary]=glp1_friendly,halal&filter[allergen_exclude]=peanut,sesame&filter[store]=heb,aldi`
- `limit` (default 24)
- `offset` (default 0)
- `locale` — `en` | `es` (default `en`)

**Response:**
```json
{
  "query": "eggs",
  "locale": "en",
  "total_groups": 6,
  "groups": [
    {
      "id": "hackthecart:eqv:large-white-eggs-12ct",
      "name": "Large White Eggs, 12ct",
      "brand_count": 8,
      "price_range": {"min_cents": 249, "max_cents": 399, "median_cents": 299},
      "cheapest": {
        "store_id": "aldi:77406:1",
        "store_name": "Aldi",
        "distance_mi": 1.2,
        "price_cents": 249,
        "on_sale": false
      },
      "per_unit": {"value_cents": 21, "label": "$/egg"},
      "per_g_protein_cents": 42,
      "snap_eligible": true,
      "stores": [
        {"store_id": "aldi:77406:1", "store_name": "Aldi", "price_cents": 249, "snap": true},
        {"store_id": "hcf:77406:1", "store_name": "Hill Country Fare", "price_cents": 269, "snap": true},
        ...
      ],
      "price_history_7d": [299, 299, 289, 249, 249, 249, 249],
      "trending_delta_7d_pct": -16.7,
      "aisle_location": {"store_id": "heb:77406:2", "aisle": "Dairy", "note": "Back wall"},
      "image_url": "https://images.openfoodfacts.org/..."
    }
  ],
  "facets": {
    "dietary": [{"value": "glp1_friendly", "count": 4}, ...],
    "brand": [{"value": "aldi", "count": 8}, ...],
    "on_sale": 2,
    "snap_eligible": 6
  },
  "honesty": {
    "prices_personalized": false,
    "results_personalized": false,
    "audit_log_url": "/honesty-audit.json"
  },
  "timing_ms": 14
}
```

### 7.2 `GET /api/v1/search/typeahead`

Sub-50ms response. Returns category cards, recipe cards, suggested searches, and buy-it-again (once auth lands).

### 7.3 `POST /api/v1/recipe-to-basket`

Accepts a URL (TikTok, IG, YouTube description, blog), returns optimized cross-store basket. Uses existing `basket_optimizer.rs` + new ingredient resolver.

### 7.4 `GET /api/v1/equivalents/:id`

Full breakdown of one equivalence group: all brands, all stores, all prices, full nutrition, allergens, certifications, price history graph data.

### 7.5 `POST /api/v1/prime/:equivalence_group_id`

On-demand T5 refresh. User taps "prime this" on a stale card (e.g., a T4 Cold item last priced 5 days ago). The API:
1. Enqueues a high-priority scrape job to `price_crawler.tl` T5 tier
2. Holds the HTTP request up to 15s for the freshest observation
3. If the scrape completes in time, returns the refreshed card; otherwise returns the last-known state with a "priming in background" flag
4. Rate-limited per IP (30 primes/hour/IP) to prevent abuse
5. Every prime call is `@legal`-audited and visible in `/honesty-audit.json`

### 7.6 `GET /honesty-audit.json`

Public endpoint: rolling 7-day audit log proving no user saw a different price for the same SKU at the same store. Compile-time generated from `@legal` annotations.

---

## 8. Frontend (SERP card spec)

Rebuild `hackthecart/web/src/components/SearchResults.svelte` around the equivalence-group card. Existing `SearchBox.svelte` stays mostly intact; `SearchShell.svelte` gets the layout.

### 8.1 Desktop layout

```
┌─────────────────────────────────────────────────────────────────┐
│  [HackTheCart logo]  [Search all 12 Houston stores ⌨️ ⌘K]  [EN|ES]    │
├─────────────────────────────────────────────────────────────────┤
│ FILTERS                 │  6 groups · 14ms · honest prices     │
│                         │  Sort: [Cheapest ▾]                  │
│ Smart sort              ├──────────────────────────────────────┤
│ ○ Cheapest              │ ┌──────────────────────────────────┐ │
│ ○ $/egg                 │ │ 🥚 Large White Eggs, 12ct        │ │
│ ○ $/g protein           │ │    8 brands                      │ │
│ ○ Closest               │ │    from $2.49 @ Aldi (1.2mi)     │ │
│                         │ │    $0.21/egg  $0.042/g protein   │ │
│ Health                  │ │    ✓ SNAP   📉 -16.7% vs 7d      │ │
│ ☐ GLP-1 friendly        │ │    📍 Dairy · Back wall (HEB)    │ │
│ ☐ High protein ≥10g     │ │  [Aldi $2.49][HCF $2.69][+6]     │ │
│ ☐ High fiber            │ └──────────────────────────────────┘ │
│ ☐ Halal certified       │                                       │
│ ☐ Kosher certified      │ ┌──────────────────────────────────┐ │
│ ☐ Gluten-free           │ │ 🥚 Large Brown Eggs, 12ct        │ │
│ ☐ Vegan                 │ │    5 brands · from $3.49 @Kroger │ │
│ ☐ Organic               │ └──────────────────────────────────┘ │
│                         │                                       │
│ Exclude allergens       │ (4 more groups...)                    │
│ ☐ Peanut  ☐ Tree nut    │                                       │
│ ☐ Milk  ☐ Egg  ☐ Wheat  │                                       │
│ ☐ Soy  ☐ Fish ☐Shellfsh │                                       │
│ ☐ Sesame                │                                       │
│                         │                                       │
│ Value                   │                                       │
│ ☐ On sale only          │                                       │
│ ☐ Has coupon            │                                       │
│ ☐ Multi-buy deal        │                                       │
│ ☐ Private label only    │                                       │
│ ☐ SNAP EBT only         │                                       │
│                         │                                       │
│ Store                   │                                       │
│ ☐ HEB      ☐ Kroger     │                                       │
│ ☐ Walmart  ☐ Target     │                                       │
│ ☐ Aldi     ☐ Sam's      │                                       │
│ ☐ Costco   ☐ W. Foods   │                                       │
│ ☐ Sprouts  ☐ Trader J.  │                                       │
│ ☐ Fiesta   ☐ H Mart     │                                       │
└─────────────────────────┴──────────────────────────────────────┘
```

### 8.2 Card interaction

- **Tap card** → drill-in view (all brands, all stores, price history graph, nutrition, allergens, certifications)
- **Tap per-store chip** → zoom to that single store's entry
- **Tap "+6" overflow** → expand all 12 store chips inline
- **Long-press / right-click** → copy canonical ID (for power users + sharing)

### 8.3 Honesty strip

Fixed footer on every SERP page:
> *"We never personalize prices. Every user sees these results. [Verify the audit log →](/honesty-audit.json)"*

### 8.4 Input affordances

- Text input is primary (Ctrl/Cmd+K from anywhere)
- Microphone button → Web Speech API (free, no API)
- Camera button → camera capture → fastembed vision model over the sidecar
- Locale toggle EN/ES in the header; persists in localStorage + URL param

---

## 9. Parallel execution model (Claude Code 1000x)

The implementation plan (next document, produced by writing-plans skill) will be structured for massive parallel agent execution. Phases are independent wherever possible:

| Wave | Phases (run in parallel) | Agents |
|---|---|---|
| **Wave 1** | Postgres migrations · Meilisearch deployment · fastembed sidecar · canonical schema refinement · Tallow crawler scaffolding | 5 |
| **Wave 2** | OFF Parquet enrichment · USDA FDC enrichment · Wikidata synonyms · Tex-Mex gotcha seeds · Google Taxonomy import · Common Crawl recipe harvest | 6 |
| **Wave 3** | Equivalence clustering rules · Meilisearch indexer worker · synonym sync · price observation → index pipeline · Axum search routes · typeahead route | 6 |
| **Wave 4** | Svelte SERP card rebuild · filter sidebar · sort menu · honesty strip · typeahead UI · voice/camera input · ES/EN i18n | 7 |
| **Wave 5** | Recipe URL ingester · ingredient resolver · basket optimizer wiring · integration tests · E2E tests · honesty audit endpoint | 6 |
| **Wave 6** | Performance tests (<50ms typeahead, <200ms search) · load tests · accessibility audit · visual QA · legal audit run | 5 |

**Total: 6 waves, 35 phases, ~35 independent agent tasks.**

Sequential wall-clock time for a solo dev: estimated in weeks. With wave-parallel Claude Code agents: compressed to days because every phase within a wave runs simultaneously, and dependencies only block wave transitions.

Governance: each phase writes its own `PLAN.md`, executes atomic commits per task, verifies against phase-level success criteria, and a `gsd-verifier` sub-agent audits goal achievement before the wave closes.

---

## 10. Success criteria

### 10.1 Quantitative

- **Catalog completeness:** ≥95% of all SKUs each of the 12 stores carries is discoverable via search at launch
- **Canonical product count:** ~80-120K after matching (full catalog, all 12 stores)
- **Equivalence group count:** ~8-15K after clustering
- **Search latency:** p50 < 40ms, p95 < 150ms, p99 < 300ms on ~12K equivalence groups
- **Typeahead latency:** p95 < 60ms
- **Index freshness:** T1 price observations appear in SERP within 60s of Postgres commit
- **Tier coverage:** T1-T4 schedules run on time, no tier more than 20% overdue at any point in the first 30 days
- **Enrichment coverage:** ≥60% of canonical products have full nutrition + allergens from OFF/USDA; ≥40% of the remaining gap is filled by OCR fallback; residual items show "nutrition unavailable" honestly rather than fabricating data
- **Synonym coverage:** 100% of the 30-term Tex-Mex gotcha list + ≥2,000 Wikidata-sourced ES/EN term pairs
- **Clustering accuracy:** ≥90% of commodity SKUs correctly grouped into equivalence classes (manual audit on 200 sample items, across commodity + branded categories)
- **On-demand prime latency:** p95 < 15s end-to-end
- **@legal audit:** 100% of scraping functions annotated; `tallow audit` passes with zero violations

### 10.2 Qualitative

- Typing "eggs" returns ≤8 equivalence groups (not 80 SKUs), covering every egg product any Houston store carries
- Typing a niche item ("ube extract", "za'atar", "chayote") finds the product at the specific stores that carry it (H Mart, Fiesta, HEB International aisle)
- Typing "huevos" returns the same egg groups as "eggs"
- Typing "high protein cheap" resolves to category: proteins, sort: `$/g protein`, threshold: ≥10g
- Typing a TikTok URL returns ingredients + optimized basket
- Every card shows: `$/unit`, cheapest store + distance, SNAP badge, at least 3 store chips, and a freshness indicator ("updated 14 min ago" / "last updated 4 days ago · [prime this]")
- Tapping "prime this" on a stale card refreshes the price within 15 seconds
- `/honesty-audit.json` returns a valid public audit log that any user can verify
- No card ever shows a price different from what another user would see for the same SKU at the same store

---

## 11. Out of scope (explicit)

Deferred to post-launch versions:

- **User auth + buy-it-again** (v1.1 after Lucia passkeys ship)
- **Aisle locator crowdsourcing** (v1.1)
- **Price-drop notifications / Web Push** (v1.1)
- **Cumulative-context AI** (v1.2 — needs user history)
- **MCP endpoint for ChatGPT/Claude** (v1.2)
- **Image search** (v1.2 — requires fastembed vision model)
- **Conversational NL query parser** (v1.2 — local LLM)
- **Multi-city expansion** (v2)
- **Tantivy embedded migration** (v0.5, when catalog > 10K SKUs)
- **BGE-base upgrade from BGE-small** (v0.5)

---

## 12. Risks + mitigations

| Risk | Severity | Mitigation |
|---|---|---|
| **Full-catalog observation budget exceeds free tier** | **H** | **Decision required (§14 #6).** Recommendation: move Postgres + indexer to user's own hardware OR a ~$5/mo Hetzner Ampere box. Oracle free tier is infeasible for full-catalog freshness. |
| **Enrichment coverage drops on long-tail SKUs** | **H** | OFF covers curated 95%, but long-tail drops to ~50-70%. Layered fallback: OFF → USDA FDC → per-store scrape + OCR → "nutrition unavailable" honestly shown |
| **Canonical matching accuracy at 100K+ scale** | **H** | Three-stage match (UPC → attribute → embedding) with a manual adjudication queue for ambiguous cases. Start conservative, audit weekly, retrain embedder on confirmed matches |
| **Catalog discovery crawlers get blocked** | **H** | Existing 20-vector stealth + IPPool rotation; 1 req/sec for enumeration (slower than price observation); detect via `ab_detector.rs` + route through Tor pool on block |
| **Store sitemaps incomplete or hide SKUs** | **M** | Fall back to category-tree enumeration + search-endpoint enumeration (paginate through search results for common terms); cross-validate with `canary_watcher.tl` |
| Meilisearch hybrid relevance disappoints on grocery queries | M | Research says v1.13+ is stable; fallback = Typesense v29 (API compatible surface) |
| Clustering rules wrong for certain categories | H | Ship declarative per-category rules; QA on 200 sample items; easy to edit without redeploy |
| Tallow runtime maturity for production scraping | H | Tallow is ~85-90% complete; scraping modules are the most mature (20+ stealth vectors, 240 canaries). Fallback: any .tl script can be rewritten as Rust in hours if blocked |
| HEB / Aldi detect crawler | H | Existing `antibot.rs`, `stealth_v2.rs`, `tor_stealth.rs`, `ab_detector.rs`, 20 fingerprint vectors; rate limit ≤2/sec; rotate IPs per request |
| SNAP EBT filter inaccurate | H | Cross-verify against FNS API + manual sample; over-filter rather than under-filter |
| GLP-1 filter composite rule diverges from Thrive Market's | M | Document our rule publicly; version it; update as standards firm up |
| ES/EN synonym ambiguity (manteca, habichuelas) | M | Use `region_tag` to disambiguate; default to Mexican Spanish for Houston; allow user override |
| Price personalization accusations | H | Publish audit log daily; open-source the search ranking code; never run A/B pricing experiments |
| Storage growth (price_history) exceeds disk | M | Aggregate to daily medians after 90d; compress with TimescaleDB or partitioned tables; 26GB/yr is manageable |
| Tantivy migration v0.5 breaks search | M | Not v1 concern; defer |
| fastembed-rs model updates break embeddings | L | Pin model version; rebuild index on model upgrade |

---

## 13. References

Research reports (conversation log, 2026-04-06):

1. Grocery shopping + search trends — Mars United Digital Commerce, Consumer Reports Dec 2025, NIQ Grocery Trends 2025, FMI 2025, Brick Meets Click Aug 2025, Axios Houston Apr 2025, Every Texan SNAP Brief 2025
2. Health + nutrition trends — Circana GLP-1 Nov 2025, Numerator, Food Business News, Dairy Reporter Jan 2026, Federal Register UPF RFI Jul 2025, QSR Magazine, EWG Chemical Tracker, PepsiCo/Poppi press May 2025, Mayo Clinic on fibermaxxing, eatrightPRO on sesame
3. Competitor search UX teardown — live Playwright navigation of HEB, Walmart, Instacart, Kroger from 77386; public docs for Target TAC, Instacart Smart Shop, Shoppable Recipes, Flipp, Basket Savings, Baymard faceted sorting; Stateline 2026-03-27 on pricing regulation
4. Search engine tech stacks — Typesense v29 docs, Meilisearch v1.39 release notes (Apr 2026), Tantivy GitHub, ParadeDB pg_search, Tiger Data pg_textsearch benchmarks, fastembed-rs, 4xxi vector DB comparison, dev.to Rust sentence-transformers guide
5. Free enrichment sources — Open Food Facts API v2, USDA FDC API, Overpass API, Wikidata SPARQL, ConceptNet 5.7, GDELT 2.0, TheMealDB, Common Crawl WARCs, Google Product Taxonomy; all verified live 2026-04-06

Screenshots: `e:\Nixe\docs\research\search-teardown\*.png`
Full competitor teardown: `e:\Nixe\docs\research\search-teardown\TEARDOWN.md`

---

## 14. Decisions locked

1. **Launch scope:** Full v1 (equivalence groups + Tier 1 filters + recipe→basket + voice/barcode + ES/EN)
2. **Search engine choice:** Meilisearch v1.39 at v1; Tantivy embedded at v0.5
3. **Personalization stance:** Zero personalization at launch. Same SERP for everyone. Public audit log. Buy-it-again deferred to v1.1
4. **Tallow usage:** Data/scraping fleet (`.tl` scripts with `@legal` + `IPPool` + stealth browser). Hot path stays Rust
5. **Parallel execution:** 6-wave plan, independent phases, Claude Code agent swarms per wave
6. **Catalog scope (REVISED 2026-04-06):** **Full cross-store catalog** (~80-120K canonical products, ~8-15K equivalence groups) — every product any Houston store carries is discoverable via search. Price freshness is tiered (T1 hot hourly → T4 cold weekly + T5 on-demand). Supersedes the T1.6 "top 500 SKUs" decision from project memory.

## 15. Decisions still needed

Before writing the implementation plan I need your call on these:

**#1 — Infrastructure: RESOLVED.** Oracle Cloud Always Free ARM Ampere A1 Flex (4 OCPU / 24 GB RAM / 200 GB disk / 10 TB egress/mo, permanently free). Home region `us-ashburn-1`. See §16.

**#2 — Catalog discovery cadence.** Full weekly catalog re-enumeration per store is ~230K browser page loads/week (~33K/day). Options:
  - **A.** Weekly full + daily diff (recommended, balances freshness with crawler footprint)
  - **B.** Monthly full + daily diff (lighter footprint, risk of missing new products longer)
  - **C.** Real-time via webhook/feed where available (HEB has no public feed; Instacart partner feed is paid; this is mostly aspirational)

**#3 — OCR fallback investment.** To get ≥60% nutrition coverage on long-tail SKUs we need Tesseract OCR on product nutrition panel images. Options:
  - **A.** Ship OCR fallback in v1 (extra ~2 weeks of work; gives full nutrition coverage; honest "unavailable" fallback when it fails)
  - **B.** Skip OCR in v1, show "nutrition unavailable" for gaps, add OCR in v1.1
  - **C.** Skip OCR entirely, only show nutrition where OFF/USDA has coverage

Answer #2/#3 (e.g. "2A, 3A") and I invoke writing-plans.

---

## 16. Oracle Cloud Always Free — provisioning recipe

Research completed 2026-04-06. Always Free is permanent (no time limit, unlike the $300 trial credit). Credit card required at signup for identity verification only, no charge unless you voluntarily upgrade.

### 16.1 Free tier resources (verified April 2026)

| Resource | Limit |
|---|---|
| ARM Ampere A1 Flex | 4 OCPU + 24 GB RAM sustained (splittable 1-4 VMs) |
| Block storage | 200 GB total across all instances |
| Outbound bandwidth | 10 TB/month |
| Object storage | 20 GB + 50K API req/month |
| Load balancer | 1× Flexible @ 10 Mbps |
| Autonomous DB | 2× 1 OCPU × 20 GB (bonus — not used by HackTheCart) |
| Email delivery | 3K/month (port 25 blocked by default) |
| Time limit | None — permanent |

### 16.2 Idle reclamation rule

Oracle reclaims A1 VMs if **all three** of the following hold over a 7-day rolling window: p95 CPU < 20%, p95 network < 20%, p95 memory < 20%. HackTheCart's hourly T1 scrape + Meilisearch + Postgres baseline clears this comfortably. No artificial load generator needed.

### 16.3 Region selection

Home region is **permanent** — chosen at signup, cannot change. Rankings for April 2026:

| Region | Houston RTT | Ampere capacity | Recommendation |
|---|---|---|---|
| `us-ashburn-1` (Virginia) | ~35 ms | ✅ Best | **Primary** |
| `us-chicago-1` (Illinois) | ~30 ms | ✅ Good | Fallback |
| `us-phoenix-1` (Arizona) | ~40 ms | ⚠️ OK after A4 rollout | Secondary fallback |
| `us-sanjose-1` (California) | ~45 ms | ❌ Chronically OOC | **Avoid** |

If "Out of host capacity" at signup, run [hitrov/oci-arm-host-capacity](https://github.com/hitrov/oci-arm-host-capacity) — a polling script that auto-provisions when a slot opens.

### 16.4 Provisioning steps

1. Sign up at [signup.oraclecloud.com](https://signup.oraclecloud.com/), set home region = `us-ashburn-1`
2. Compute → Create Instance:
   - Shape: **VM.Standard.A1.Flex** → 4 OCPU, 24 GB RAM
   - Image: **Ubuntu 24.04 LTS Minimal aarch64**
   - Boot volume: 150 GB
   - VCN: new, public subnet, assign IPv4
   - SSH: paste ed25519 pubkey
3. Block volume: 50 GB, attach as `/var/lib/postgresql`
4. Reserve public IP (Networking → Reserved Public IPs → assign)
5. **Open firewall in BOTH places** (common gotcha):
   - OCI Security List: Ingress `0.0.0.0/0:443` and `0.0.0.0/0:80`
   - Ubuntu iptables: `sudo iptables -I INPUT 6 -m state --state NEW -p tcp --dport 443 -j ACCEPT && sudo iptables -I INPUT 6 -m state --state NEW -p tcp --dport 80 -j ACCEPT && sudo netfilter-persistent save`
6. Install stack: Postgres 17, Meilisearch v1.39, fastembed-rs, Axum binary, Tallow scraper, Caddy (TLS reverse proxy)
7. Bind all internal services to `localhost` only; Caddy terminates TLS on :443 → `127.0.0.1:8080`
8. Nightly backups: `pg_dump | zstd` → OCI Object Storage via instance principals (no API keys needed)
9. Monitor: log in to OCI Console at least once per 30 days to prevent account-abandonment flag
10. Domain: point `hackthecart.yourdomain.com` A record → reserved IP → Caddy auto-TLS via Let's Encrypt

### 16.5 RAM budget on 24 GB Ampere

| Component | RAM | % |
|---|---|---|
| Postgres 17 | 8 GB | 33% |
| Meilisearch v1.39 | 4 GB | 17% |
| fastembed-rs sidecar (BGE-small) | 1 GB | 4% |
| Axum API | 512 MB | 2% |
| Indexer worker | 512 MB | 2% |
| Tallow scraper (full concurrency) | 4 GB | 17% |
| OCR fallback bursts | 1 GB | 4% |
| OS + page cache + headroom | 5 GB | 21% |
| **Total** | **~24 GB** | 100% |

### 16.6 AUP considerations

Oracle's Acceptable Use Policy does not prohibit web scraping of public data. It does prohibit "sustained high-volume operations beyond the tier's intended use." At ~820K outbound HTTPS requests/day (~9.5/sec average) HackTheCart is in visible-to-Oracle territory. Mitigations:
- Respect `robots.txt` (enforced by `@legal` at compile time)
- Rate-limit per domain (≤2 req/sec per store)
- Keep average CPU + bandwidth well under quotas
- Rotate User-Agent per request
- Publish the `/honesty-audit.json` endpoint so Oracle (or anyone) can see we operate in good faith

### 16.7 Fallback if yanked

Hetzner CAX21 — ~$8.60/mo (post-Apr-2026 price hike), 4 vCPU Ampere Altra, 8 GB RAM, 80 GB NVMe, 20 TB egress, EU only (~120 ms RTT Houston). Only seamless paid fallback. Stack runs on 8 GB with throttled Tallow concurrency (~3 concurrent Chromium instead of ~20).

Next step: invoke `superpowers:writing-plans` to produce the implementation plan once #2/#3 are answered.
