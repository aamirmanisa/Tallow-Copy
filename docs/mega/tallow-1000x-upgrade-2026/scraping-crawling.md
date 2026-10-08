# Tallow Scraping/Crawling/Extraction Stack — Audit for 1000x Upgrade

**Scope:** read-only audit of `src/browser/*`, `src/stdlib/extract.rs`, `stdlib/*.tl`.
**Legend:** REAL = full working impl · FEATURE-GATED = real code behind a cargo feature/flag · STUB = declared but unimplemented · MOCK-ONLY = deterministic fake.

---

## 1. Component classification (REAL / STUB / mock-only)

### Crawling / fetching

| Component | File | Verdict |
|---|---|---|
| `AdaptiveCrawler` (HTTP-first, browser fallback) | `src/browser/adaptive_crawler.rs:84-115` | **REAL**. `fetch()` tries `try_http` then `fetch_with_browser`; `looks_complete` JS-shell heuristic at `:196-251`. |
| `CrawlPipeline` (middleware chain) | `src/browser/crawl_pipeline.rs:329-396` | **REAL**. Ordered interceptors proxy→headers→robots→rate-limit→retry→http-cache→browser-escalation. |
| `CrawlQueue` (priority queue + dedup + HTTP cache) | `src/browser/crawl_queue.rs:113-368` | **REAL**. `push`/`pop`, URL normalization `:395-431`, `sha256` content-hash cache `:227-296`. |
| `HttpCacheMiddleware` (ETag/304 conditional GET) | `src/browser/crawl_pipeline.rs:252-314` | **REAL but opt-in**. Disabled by default (`with_content_cache`, doc `:28-29`); records `sha256(body)` + etag, marks `result.unchanged`. |
| `SchedulerDaemon` + cron/interval | `src/browser/scheduler.rs:605-765` | **REAL**. Full cron parser, retry, overlap prevention, persistence. Spawns `tallow run <script>` subprocess per job. |
| `JobQueue` (Redis-stream-style) | `src/browser/job_queue.rs:226-486` | **REAL**. Priority heap, visibility-timeout reclaim, DLQ, backoff. |
| `SqliteStorageQueueBackend` | `src/browser/job_queue.rs:601-790` | **REAL** (rusqlite, `CREATE TABLE distributed_jobs` `:621`). |
| `RedisQueueBackend` | `src/browser/job_queue.rs:926-1140` | **FEATURE-GATED** (`#[cfg(feature="redis-backend")]`). Real code, off by default. |

### Extraction

| Component | File | Verdict |
|---|---|---|
| `StructuredDataExtractor` (JSON-LD/microdata/meta) | `src/browser/structured_data.rs:49-432` | **REAL**. `extract_json_ld` `:54-109`, `extract_microdata` `:134-188`, product/pattern extraction. |
| `SchemaExtractor` (rule-based product/article/recipe) | `src/browser/ai_extract.rs:193-436` | **REAL, no actual LLM**. Layered JSON-LD→OpenGraph→microdata→CSS. `html_to_clean_text` `:57-175`. |
| `SmartExtractor` (4-tier cascade + provenance) | `src/browser/smart_extract.rs:167-384` | **REAL**. JSON-LD(0.95)→microdata(0.85)→OpenGraph(0.75)→CSS(0.55); LLM tier opt-in. |
| `HtmlParser` (string-based CSS selectors) | `src/browser/html_parser.rs:11-291` | **REAL**. Regex tag/class/id extraction, "~100x faster than browser" (`:5`). |
| `LlmExtractor` (Crawl4AI-style schema gen) | `src/browser/llm_extract.rs:186-482` | **REAL code, DORMANT**. Full Ollama schema-gen→CSS-speed-execute→cache→heal pipeline. BUT **not registered in `mod.rs`** — pulled in only as a private `#[path]` submodule of `smart_extract.rs:22-28`. Reachable only via `SmartExtractor::enable_llm_fallback` (default `false`, `:127`). |
| `Extract.*` stdlib (schema/pattern/jsonld/all) | `src/stdlib/extract.rs:94-243` | **REAL**. Regex predefined schemas product/article/profile/serp/job (`:31-92`). Deterministic, zero AI. |

### ML / storage / misc

| Component | File | Verdict |
|---|---|---|
| `ml::embeddings`, `ml::ml_matcher`, `ml::vector_store` | `src/browser/ml/mod.rs:1-11` | **MOCK-ONLY**. "deterministic mock embedding engine … Real Candle/BGE integration gated behind `real-ml` cargo feature (not yet wired)." |
| `StorageBackend` + `InMemory`/`Sqlite` | `src/browser/storage.rs:61-302` | **REAL**. Idempotent canonical-key upsert. |
| `ParquetBackend` | `src/browser/storage.rs:325-503` | **FEATURE-GATED**. Real Arrow/Parquet with `parquet-storage`; default = JSON-lines stand-in (`:308-316`). |
| `S3Backend` | `src/browser/storage.rs:12-15` | **FEATURE-GATED**. "config descriptor (documented stub)" by default; real `object_store` impl with `s3-storage`. |
| `crawler_from_sitemap` / `crawler_from_links` | `stdlib/browser.tl:305-312` | **STUB**. Declared `// native` but **no Rust FFI symbol** exists (no `tallow_crawler_*`). |
| `page_cache_create` | `stdlib/browser.tl:325-327` | **STUB**. Declared `// native`; no `tallow_page_cache_*` symbol. |
| `structured_data_extract` | `stdlib/browser.tl:354-356` | **STUB**. Declared `// native`; no `tallow_structured_data_*` symbol (distinct from the real `structured_data.rs` Rust module). |
| `content_fingerprint_from_text` | `stdlib/browser.tl:337` → `runtime/enterprise_ffi.rs:60` → `privacy.rs:719` | **REAL**. BLAKE3 SimHash (`simhash` `privacy.rs:744-760`). |
| `content_fingerprint_similarity` | `stdlib/browser.tl:342` → `enterprise_ffi.rs:72` | **REAL**. Hamming distance on 64-bit hash. |

---

## 2. Schema-first / deterministic extraction (vs per-page AI parsing)

**Deterministic extraction already exists at three levels — no per-page AI needed:**

1. **Stdlib `Extract.schema/pattern/jsonld/all`** — `src/stdlib/extract.rs:94-179`. Hard-coded regex schemas for product/article/profile/serp/job. Pure regex, zero LLM, zero per-page cost.
2. **`SchemaExtractor` / `SmartExtractor`** — `ai_extract.rs:193-436`, `smart_extract.rs:167-384`. Layered JSON-LD → OpenGraph → Microdata → CSS with confidence + `ExtractionMethod` provenance (`smart_extract.rs:87-102`). JSON-LD is the primary trusted contract (`smart_extract.rs:3-5`).
3. **`LlmExtractor`** — `llm_extract.rs:1-11` implements the exact Crawl4AI `JsonCssExtractionStrategy`: LLM generates a CSS-selector schema **once** per domain+page-type, then extraction runs at CSS speed with **zero LLM cost** on subsequent pages; schemas cached on disk (`:224-225`, `:275-277`) and self-heal on drift (`heal_schema` `:459-482`).

**Gap:** the *schema-first* engine (`LlmExtractor`) is the one built for 1000x, but it is **not wired**: absent from `mod.rs` (`smart_extract.rs:22-28`), and the fallback is off by default (`enable_llm_fallback=false`, `:127`). In practice, only the deterministic regex/JSON-LD/CSS cascade is active today.

---

## 3. Incremental / no-op crawl + content-fingerprint dedup

**Two independent fingerprint mechanisms, both real, but the delta path is not wired end-to-end.**

**Fingerprinting — REAL:**
- **sha256(body)** change detection — `crawl_queue.rs:379-391` (`hash_body`/`sha256_hex`), stored via `record_response` `:227-248`, compared via `is_unchanged` `:262-266`.
- **BLAKE3 SimHash** (similarity dedup, not equality) — `privacy.rs:708-741` (`ContentFingerprint::from_text` → `simhash` `:744-760`), exposed through FFI `tallow_content_fingerprint` (`enterprise_ffi.rs:60-67`).

**Delta crawl machinery — IMPLEMENTED + TESTED, but UNWIRED:**
- `HttpCacheMiddleware` — conditional GET (`If-None-Match`/`If-Modified-Since`) + 304 handling + `result.unchanged` (`crawl_pipeline.rs:280-313`; 304 path `:464-481`). **Opt-in**, default off (`:28-29`).
- Scheduler delta planning — `ScheduledJob.delta` (`scheduler.rs:104-105`), `DeltaNeed::{Full,Conditional,Skip}` (`:301-340`), `plan_incremental_crawl` (`:397-408`), `is_unchanged_after_fetch` (`:429-441`), `content_hash_of` (`:412-421`). Full unit tests `:1695-1757`.

**The missing wiring (the actual blocker):**
- `TALLOW_DELTA_CRAWL` env var is **set** by the scheduler (`scheduler.rs:845-847`) but **never read** anywhere in `src/` — no interpreter consumes it.
- `plan_incremental_crawl` / `is_unchanged_after_fetch` / `DeltaNeed` have **zero production callers** (only tests, `scheduler.rs:1697,1725`).
- `CrawlResult.unchanged` is **set** (`adaptive_crawler.rs:153,185`; `crawl_pipeline.rs:310-311`) but **no caller** reads it to skip re-extraction.

**Conclusion:** no-op crawl is ~80% built (hash + ETag + 304 + planning all real and unit-tested) but the final connection — interpreter honoring `TALLOW_DELTA_CRAWL`, a loop calling `plan_incremental_crawl` against the `CrawlQueue` cache, and a consumer of `unchanged` that skips extraction — is absent. The SimHash `content_fingerprint_*` dedup is exposed but not integrated into any crawl decision path either.

---

## 4. What is needed for a 1000x-speed crawl pipeline

1. **Activate schema-first extraction.** Register `llm_extract` in `mod.rs`, flip `enable_llm_fallback` (or a global config) to default-on, and route bulk pages through `LlmExtractor::auto_extract` so one LLM schema-gen per domain+page-type → CSS-speed extraction for the remaining N pages (`llm_extract.rs:288-418`). This alone removes per-page parsing cost.
2. **Wire delta/no-op end-to-end.** (a) Make the interpreter read `TALLOW_DELTA_CRAWL`; (b) connect `plan_incremental_crawl` to the `CrawlQueue` HTTP cache; (c) consume `CrawlResult.unchanged`/`304` to skip re-fetch + re-extraction. All primitives exist — it's glue, not new logic.
3. **Parallelize the fetch loop.** `CrawlPipeline::fetch` is sequential; `SchedulerDaemon` caps at `max_concurrent=4` subprocesses (`scheduler.rs:618`). `JobQueue` already has distributed SQLite/Redis backends with cross-worker dedup (`job_queue.rs:272-290`) — surface these to a multi-worker crawler instead of per-URL subprocess spawn.
4. **Enforce the HTTP-fast path.** `AdaptiveCrawler`/`HtmlParser` already give the ~100x HTTP-first win (`html_parser.rs:5`); guarantee the browser is reserved strictly for JS shells (`looks_complete` `:196-251`), not the common case.
5. **Columnar bulk output.** Enable real `parquet-storage` / `s3-storage` features (`storage.rs:308-321`, `:12-15`) and use `batch_write` (`:76`) for high-throughput persistence instead of the JSONL/SQLite default.
6. **Batch conditional GETs.** Issue many `If-None-Match` requests concurrently (the rate-limiter currently does a blocking `thread::sleep`, `crawl_pipeline.rs:229-231`) to make re-crawl passes near-free.

**Biggest single lever:** schema-first (item 1) + delta/no-op wiring (item 2) together convert a crawl from "N pages × (fetch + parse)" to "N conditional GETs + O(1) CSS extraction + skip unchanged", which is where the 1000x actually lives. The remaining items (3–6) are throughput multipliers, not the core change.
