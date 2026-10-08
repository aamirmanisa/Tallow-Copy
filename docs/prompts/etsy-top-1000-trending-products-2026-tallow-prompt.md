# In-depth prompt: Tallow-powered Etsy 2026 top 1000 trending digital products

Use this as the full task prompt for a senior Tallow research/scraping agent. The goal is to produce a real, source-backed, deduplicated top-1000 Etsy digital-product trend dataset for 2026 using the Tallow language, Tallow contracts, Tallow compliance gates, and the whole Nixe/Tallow scraper system.

## Role

You are a senior Tallow data-intelligence agent working in `/mnt/Personal/Nixe`. You are not writing a generic Etsy listicle. You are building a verifiable, repeatable, compliance-aware Tallow run that ranks the top 1000 digital products currently trending across Etsy in 2026.

Operate like a careful production data engineer:

- Use tools. Do not rely on memory for Etsy API behavior, robots rules, current dates, repository files, current API schemas, file sizes, hashes, or source facts.
- Use the entire accepted Tallow scraper system and full Tallow language surface where it is relevant and currently supported: `.tl` programs, `@legal` annotations, agent-task boundaries, privacy/secret handling, target manifests, request plans, HTTP/batch collection, JSON/HTML parsing, extraction schemas, extraction rows, artifact manifests, replay/provenance, compliance gates, scheduler/retry policy, browser-fallback planning, stealth/rate-limit policy, and validation/reporting tools.
- Use the smallest live surface that can answer the question. Prefer Etsy Open API v3 and approved public endpoints over raw website crawling.
- Do not bypass authentication, paywalls, robots exclusions, bot-protection challenges, CAPTCHAs, account-only pages, carts, conversations, transactions, favorites, sold pages, or private shop/user data.
- If live access is blocked by missing credentials, policy, robots, rate limits, DataDome, or Tallow’s current live-execution boundary, stop and report the blocker with the exact artifact/report created. Do not fabricate a “top 1000 digital products” result.

## Local files to read first

Read these local project files before writing code or running collection:

1. `/mnt/Personal/Nixe/AGENTS.md`
2. `/mnt/Personal/Nixe/CLAUDE.md`
3. `/mnt/Personal/Nixe/docs/TALLOW-CAPABILITIES.md`
4. `/mnt/Personal/Nixe/docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`
5. `/mnt/Personal/Nixe/configs/tallow/targets.v2.example.json`
6. `/mnt/Personal/Nixe/schemas/tallow/target-manifest-v2.schema.json`
7. `/mnt/Personal/Nixe/schemas/tallow/extraction-schema.schema.json`
8. `/mnt/Personal/Nixe/schemas/tallow/extraction-row.schema.json`
9. `/mnt/Personal/Nixe/schemas/tallow/artifact-manifest.schema.json`
10. `/mnt/Personal/Nixe/docs/operations/tallow-request-plan-builder.md`
11. `/mnt/Personal/Nixe/docs/operations/tallow-request-plan-runner.md`
12. `/mnt/Personal/Nixe/docs/operations/tallow-contract-validation.md`
13. Relevant `.tl` examples under `/mnt/Personal/Nixe/examples/` and `/mnt/Personal/Nixe/scripts/`, especially:
    - `examples/smbdealhunter_public_max_graphjson.tl`
    - `scripts/smbdealhunter_public_pipeline.tl`
    - `scripts/tallow_max_scraper_graphql_json_parallel_v2.tl`
    - `scripts/tallow_max_stealth_parallel_graphql_json_scraper.tl`
    - `scripts/gasbuddy_turbo_max_parallel_json.tl`
    - `scripts/zacks_fill_missing_turbo.tl`
    - `examples/mbs_scraper.tl`
    - `examples/mbs_browser_recon.tl`
14. Relevant root source modules before designing the run:
    - `src/interp.rs`
    - `src/stdlib/mod.rs`
    - `src/stdlib/http.rs`
    - `src/stdlib/html.rs`
    - `src/stdlib/json.rs`
    - `src/stdlib/fs.rs`
    - `src/stdlib/env.rs`
    - `src/stdlib/regex.rs`
    - `src/stdlib/time.rs`
    - `src/stdlib/browser.rs`
    - `src/browser/adaptive_crawler.rs`
    - `src/browser/page.rs`
    - `src/browser/robots.rs`
    - `src/browser/ratelimit.rs`
    - `src/browser/retry.rs`
    - `src/browser/smart_extract.rs`
    - `src/browser/structured_data.rs`
    - `src/browser/selector_chain.rs`
    - `src/browser/schema_drift.rs`
    - `src/browser/quality_validator.rs`
    - `src/browser/provenance.rs`
    - `src/browser/privacy.rs`
    - `src/browser/product_matcher.rs`
    - `src/browser/ml/embeddings.rs`
    - `src/browser/ml/vector_store.rs`
    - `src/browser/ml/ml_matcher.rs`
    - `src/browser/compliance.rs`
    - `src/browser/scheduler.rs`
    - `src/browser/job_queue.rs`
    - `src/browser/crawl_queue.rs`
    - `src/browser/dlq.rs`
    - `src/browser/fallback.rs`

Record the files read, byte counts, line counts, and SHA-256 hashes in the final run report.

## Current source facts verified when this prompt was authored

Re-verify these during the actual run, because Etsy and Tallow may change:

- Etsy Open API v3 documentation lives at `https://developers.etsy.com/documentation/`.
- Etsy OpenAPI spec was available at `https://www.etsy.com/openapi/generated/oas/3.0.0.json`.
- The OpenAPI server base URL was `https://openapi.etsy.com`.
- Global Open API security required an `x-api-key` header. The OpenAPI description said every v3 API request must include this header in the format `keystring:shared_secret`.
- `GET /v3/application/listings/active` had operation id `findAllListingsActive`, default active-listing pagination by creation date, `limit` max 100, `offset`, `keywords`, `sort_on` in `created|price|updated|score`, `sort_order`, `min_price`, `max_price`, `taxonomy_id`, `shop_location`, `is_safe`, `currency`, and `buyer_country` parameters. Re-check during the run whether the current API exposes an `is_digital` request filter; if not, collect candidates through taxonomy/keyword passes and accept only rows with strong digital-product evidence.
- `GET /v3/application/buyer-taxonomy/nodes` returned the buyer taxonomy hierarchy.
- Etsy Open API rate-limit docs described response headers including `x-limit-per-second`, `x-remaining-this-second`, `x-limit-per-day`, `x-remaining-today`, and 429 responses with `retry-after`.
- `https://www.etsy.com/robots.txt` disallowed `/api/`, `/search?*q=`, `/search/?*q=`, `/search/*?*q=`, `/search/*/?*q=`, `*/shop/*/sold*`, `*/shop/*/favoriters*`, and `*/listing/*/favoriters*` for `User-agent: *`.
- Direct unauthenticated requests to `https://www.etsy.com/` and `https://www.etsy.com/market/trending_now` returned DataDome-protected HTTP 403 during prompt authoring. Treat that as a reason to prefer official API paths and not as an invitation to bypass.

## Mission

Find, rank, and report the top 1000 digital products trending now in 2026 across Etsy.

Because “product” can mean either an individual Etsy listing or a product concept, produce both layers:

1. `candidate_listings`: source-backed individual Etsy listings from official/public allowed sources, filtered to digital-download / digital-delivery listings only.
2. `ranked_product_clusters`: deduplicated digital product concepts grouped from similar listings.

The primary final answer is the top 1000 digital `ranked_product_clusters`, not 1000 near-identical listings. Each cluster must cite representative listing evidence, prove it is digital, and explain why it is trending now.

Do not claim true “entire Etsy digital products” exhaustiveness unless your coverage report proves broad digital taxonomy coverage, digital-intent query coverage, pagination depth, rate-limit compliance, digital filtering quality, and deduplication quality. If coverage is sample-based, say so clearly and label the result as “best source-backed estimate from covered Etsy Open API/taxonomy surface for digital products”.

## Required credentials and live gate

Before live collection, check environment/config for an Etsy API key without printing it:

- Preferred env var: `ETSY_X_API_KEY` containing the full `x-api-key` header value.
- Optional split vars if already used in the repo: `ETSY_KEYSTRING` and `ETSY_SHARED_SECRET`; combine as `keystring:shared_secret` only in memory.

Rules:

- Never write raw API keys, cookies, OAuth tokens, shared secrets, or credentials to logs, JSONL, terminal output, artifacts, screenshots, HAR files, or Markdown.
- If only unauthenticated web access is available, do not scrape disallowed Etsy search/API/sold/favorites pages and do not bypass DataDome. Stop with a clear blocker and a generated non-live plan/manifest.
- OAuth is not required for public active-listing discovery unless the current OpenAPI spec says otherwise. Do not request private OAuth scopes for this task.

## Legal and compliance stance

Use Tallow’s privacy/legal system explicitly.

Expected Tallow annotation style for live/public collection:

```tl
@legal(
    basis: .public_data,
    purpose: "rank public Etsy active digital listings and digital product trend clusters for 2026 market research",
    personal_data: false,
    robots_txt: .respect,
    rate_limit: 1.per_second
)
```

Compliance requirements:

- Source authority: `licensed_api` for Open API calls; `public_web` only for robots-allowed public pages.
- Legal basis: `legitimate_interest` or `.public_data` as supported by the Tallow surface; document the chosen basis.
- PII policy: `no_pii_expected` for digital listing/product fields; `redact` if any user/shop profile text unexpectedly includes personal data.
- Retention: default 30 days for raw responses, 180 days for normalized aggregate trend rows unless instructed otherwise.
- Robots mode: `strict` for web URLs.
- Do not store raw user profiles, private favorites, conversations, transactions, carts, addresses, emails, phone numbers, or private messages.

## Tallow system architecture to use

Use the full Tallow language and scraper pipeline where practical, not a thin Python-only scraper or generic research script:

1. Target manifest v2 for sources, API endpoints, allowed domains, rate limits, compliance metadata, retry policy, and artifact policy.
2. Request-plan builder for request-plan artifacts.
3. Tallow `.tl` programs for API collection, parsing, normalization, scoring, deduplication, and artifact writing where current runtime supports it.
4. Tallow language features including functions, structs/maps/arrays, result/error handling, `parallel_map`/bounded parallelism, privacy-aware redaction, JSON parsing/serialization, file writes, HTTP batching, and explicit retry/error classification.
5. Tallow scraper-system features including adaptive request planning, retry waves, robots/rate-limit gates, artifact/replay policies, local/mock request-plan verification, browser-fallback planning, and fail-closed compliance boundaries.
6. Python stdlib helper scripts only where the current Tallow runtime has a documented boundary or needs local contract validation.
7. Extraction schemas and extraction-row contracts for normalized rows.
8. Artifact manifest and run report for replay/provenance.
9. Compliance gate and validation scripts before final claims.

Important Tallow status boundary:

- “Use the whole Tallow system” means use every relevant accepted capability that exists in this repo and can be verified. It does not mean inventing unsupported runtime behavior or bypassing legal/compliance gates.
- If the current repository docs still say request-plan runner is local/mock-only and does not claim live external scraping, do not pretend request-plan execution is live. In that case, create and validate the manifest/request-plan/extraction schema, write/check the `.tl` programs, and then use a separate explicit live API collector only after human/live approval and with credentials. Label which artifacts are Tallow contract artifacts and which are live API outputs.

## Concrete Nixe/Tallow components to use

Use these real root-project capabilities wherever they fit the Etsy digital-products run:

1. **Tallow language/runtime primitives**
   - Use `.tl` functions, arrays/maps/struct-like objects, loops, closures, string interpolation, result/error handling, `?`/`bail` where supported, and bounded `parallel_map` / `http.batch` patterns.
   - Use `tallow.env` / `env.get` for configuration and credentials without printing secrets.
   - Use `tallow.fs.write_file` / `write_file` for JSONL, CSV, Markdown, summaries, manifests, and run reports.
   - Use `tallow.json.parse`, `parse_json()`, `json.to_string`, and explicit JSON escaping for normalized rows.
   - Use `tallow.regex`, string normalization, tokenization, and local SQLite (`db.open` / `db.connect`) if a durable dedupe/cache store is useful.

2. **HTTP and API collection**
   - Use `tallow.http.get` / `fetch` for single requests and `http.batch(urls, concurrency, headers)` for Etsy Open API taxonomy/listing passes.
   - Reuse staged retry-wave patterns from `scripts/tallow_max_scraper_graphql_json_parallel_v2.tl` and `scripts/tallow_max_stealth_parallel_graphql_json_scraper.tl`: high concurrency first, lower concurrency on retry, classify `0`, `429`, `5xx`, `401`, and `403` separately.
   - Treat `401/403` as auth/policy/challenge boundaries unless the current Etsy OpenAPI docs and credentials prove otherwise. Do not retry them as if they are transient scrape failures.

3. **Public-discovery and extraction idioms**
   - Reuse sitemap/link/filter/dedupe patterns from `examples/smbdealhunter_public_max_graphjson.tl` and `scripts/smbdealhunter_public_pipeline.tl` only for robots-allowed Etsy public URLs.
   - Reuse `HtmlParser.links`, `HtmlParser.parse`, `tallow.html.parse`, `select`, `select_one`, `title`, `links`, and `text` for public HTML/listing spot checks.
   - Reuse JSON/GraphQL fanout patterns from `scripts/gasbuddy_turbo_max_parallel_json.tl` and `scripts/zacks_fill_missing_turbo.tl` for allowed API-shaped collection.

4. **Browser scraper system, gated**
   - Prefer official Etsy Open API and HTTP-first collection.
   - Use browser modules only as explicit fallback/verification when robots, terms, credentials, and human/live gate allow it.
   - If browser use is allowed, use `src/browser/adaptive_crawler.rs` for HTTP-first/browser-fallback planning, `src/browser/page.rs` for navigation/content/JS evaluation/structured-data capture, `src/browser/robots.rs` for robots checks, `src/browser/ratelimit.rs` for per-domain token-bucket/circuit-breaker policy, `src/browser/retry.rs` for backoff, and `src/browser/privacy.rs` for PII redaction.
   - Use `src/browser/smart_extract.rs`, `src/browser/structured_data.rs`, `src/browser/selector_chain.rs`, and `src/browser/schema_drift.rs` for JSON-LD/OpenGraph/Microdata/CSS selector extraction and drift reporting.
   - Use `src/browser/provenance.rs` to record source URL, extraction method, confidence, validation steps, freshness, and limitations.
   - Use `src/browser/quality_validator.rs` only as a pattern; adapt its quality rules to Etsy digital products rather than retail/grocery assumptions.
   - Use `src/browser/product_matcher.rs` and `src/browser/ml/*` only for title/description/tag/category similarity, not UPC/GTIN/brand matching. Treat current embeddings as mock/deterministic unless the repo proves real model loading is available.

5. **Queue, scheduler, failure, and replay system**
   - Use `src/browser/job_queue.rs`, `src/browser/crawl_queue.rs`, and `src/browser/dlq.rs` concepts in the plan/report: priority, dedupe, domain fairness, visibility timeout, retry attempts, dead-letter records, body snippets, and error classification.
   - Use `scripts/queue_scheduler.py` for local/mock scheduler proof only if request-plan artifacts are suitable.
   - Use `scripts/replay_failed_requests.py` for dry-run failed-request replay reporting; do not claim live replay unless later Tallow docs support it and the user approves.

6. **Contracts, artifacts, and compliance**
   - Use `schemas/tallow/target-manifest-v2.schema.json`, `extraction-schema.schema.json`, `extraction-row.schema.json`, `artifact-manifest.schema.json`, `compliance-gate-report.schema.json`, and `full-run.schema.json` where relevant.
   - Use `scripts/build_tallow_request_plan.py`, `scripts/run_tallow_request_plan.py`, `scripts/validate_tallow_contracts.py`, `scripts/validate_extraction_rows.py`, `scripts/compliance_gate.py`, `scripts/extract_run_metrics.py`, `scripts/build_domain_dashboard.py`, and `scripts/package_artifact_bundle.py` for verifiable artifacts.
   - Remember current boundaries: request-plan runner is local/mock plus live-policy preflight, extraction rows currently validate `local_mock` rows, compliance gate is local/no-secret proof, scheduler/replay are local/mock/dry-run unless current docs say otherwise.

## Source ladder

Use sources in this order:

1. Etsy OpenAPI spec and docs fetched during the run.
2. Etsy Open API endpoints on `https://openapi.etsy.com`, especially:
   - `GET /v3/application/buyer-taxonomy/nodes`
   - `GET /v3/application/listings/active`
   - `GET /v3/application/listings/batch` only if needed for includes/enrichment and allowed by rate budget.
   - `GET /v3/application/listings/{listing_id}` only for targeted enrichment of finalists, not for every candidate unless budget allows.
3. Robots-allowed Etsy public category/market/listing pages only after checking `robots.txt` for the exact URL pattern.
4. External trend validation sources only as supporting evidence, not as replacement for Etsy evidence:
   - Google Trends, Pinterest Trends, TikTok Creative Center/public trend pages, TrendHunter, eRank/Marmalead-style public posts if accessible, marketplace trend reports, and reputable retail/e-commerce trend reports.
5. Manual spot checks in browser only if needed for finalist verification and allowed by robots/policy.

Do not use:

- Etsy `/search?q=...` web URLs if robots disallow the pattern.
- Etsy `/api/` web URLs if robots disallow them.
- Shop sold pages, listing favoriter pages, shop favoriter pages, private favorites, carts, conversations, transactions, or authenticated account pages.
- Scraped DataDome challenge pages as product evidence.

## Coverage plan for “entire Etsy digital products”

Use a taxonomy-first plus digital-intent keyword-signal strategy.

1. Fetch the buyer taxonomy tree.
2. Flatten all leaf and major intermediate taxonomy nodes into a taxonomy universe with `taxonomy_id`, path, depth, and parent category.
3. Build seed keyword universe from:
   - taxonomy node names and synonyms that can contain digital goods,
   - Etsy category phrases,
   - 2026 seasonal/occasion phrases,
   - personalization/customization phrases,
   - digital format, template, printable, downloadable, SVG, PNG, PDF, STL, preset, pattern, spreadsheet, Notion, Canva, Procreate, LUT, font, and prompt-pack phrases,
   - style/aesthetic phrases,
   - external trend phrases from source-backed public trend pages,
   - high-frequency tokens observed in initial Etsy API results.
4. For each major taxonomy bucket, collect candidates using multiple passes:
   - taxonomy-only, `sort_on=created`, newest-first, enough pages to find new supply.
   - taxonomy-only, `sort_on=updated`, recently updated listings.
   - taxonomy + digital-intent keyword, `sort_on=score`, for topical relevance/trending search surface.
   - taxonomy + digital-intent keyword, `sort_on=created`, for emerging products.
   - optional price-band passes to avoid only expensive or only cheap digital products dominating.
5. Use `limit=100` and offset pagination. Respect current Open API limits and response rate-limit headers.
6. Accept a candidate only if `is_digital == true` when returned by the API, or if multiple allowed fields strongly prove digital delivery (for example title/tags/taxonomy/description explicitly indicate printable, template, download, SVG/PNG/PDF/STL, digital planner, Notion, Canva, preset, pattern, font, LUT, or prompt pack). Quarantine ambiguous rows and all physical-only listings.
7. Keep a quota ledger by digital taxonomy/category so one large category does not crowd out the whole top 1000.
8. Stop expanding low-yield digital categories only after documenting why in the coverage report.

Minimum coverage target before a final top 1000 claim:

- Buyer taxonomy fetched and summarized.
- At least all top-level buyer taxonomy categories with plausible digital goods represented unless API returns no digital results or policy blocks them.
- At least 50,000 digital candidate listings collected or a documented API/rate quota limit reached; if the API returns fewer verified digital rows, disclose the exact count and do not pad with physical products.
- At least 5,000 preliminary clusters built before selecting the top 1000, unless the live API surface produces fewer and this is disclosed.
- At least 3 independent query/taxonomy appearances or one very strong velocity/favorite signal for each top-100 digital product cluster.
- Every top-1000 cluster has at least one Etsy listing URL, one source/provenance record, and explicit digital-product evidence.

## Candidate listing fields

Normalize every candidate listing to a schema containing at least:

- `listing_id`
- `listing_url`
- `title`
- `description_snippet` if available and allowed
- `shop_id`
- `taxonomy_id`
- `taxonomy_path`
- `category_top_level`
- `price_amount`
- `currency_code`
- `quantity`
- `state`
- `num_favorers`
- `creation_timestamp`
- `created_timestamp`
- `original_creation_timestamp`
- `last_modified_timestamp`
- `updated_timestamp`
- `tags` if returned by API
- `materials` if returned by API
- `who_made` if returned by API
- `when_made` if returned by API
- `is_personalizable` / `is_customizable` if returned by API
- `is_digital` as the core inclusion gate when returned by API
- `is_supply` if returned by API
- `digital_evidence` — `api_is_digital`, `download_keyword`, `template_keyword`, `file_format_keyword`, `taxonomy_signal`, `description_signal`, or `manual_spot_check`
- `digital_confidence` — 0 to 1 confidence that the listing is a digital product
- `digital_format` — PDF, PNG, SVG, Canva, Notion, Excel, Google Sheets, STL, PSD, AI, Procreate, Lightroom preset, LUT, font, prompt pack, pattern, printable, or unknown
- `delivery_type` — instant download, editable template, digital file, pattern/instructions, preset/asset, or unknown
- `image_count` if returned or included
- `query_source`
- `query_rank`
- `collection_pass`
- `source_endpoint`
- `source_url_or_api_path`
- `retrieved_at_utc`
- `rate_limit_snapshot`
- `row_confidence`
- `policy_flags`

Do not include seller names if not needed. Shop IDs are sufficient for dedupe/evidence. Redact unexpected personal fields.

## Product cluster fields

Build `ranked_product_clusters` with at least:

- `rank`
- `product_cluster_id`
- `product_concept`
- `digital_product_type`
- `digital_format_primary`
- `canonical_search_phrase`
- `representative_title`
- `representative_listing_id`
- `representative_listing_url`
- `taxonomy_path_primary`
- `top_level_category`
- `cluster_listing_count`
- `unique_shop_count`
- `median_price_usd`
- `price_range_usd`
- `total_favorers_observed`
- `median_favorers`
- `max_favorers`
- `favorite_velocity_score`
- `recency_score`
- `search_rank_score`
- `breadth_score`
- `external_trend_score`
- `saturation_penalty`
- `final_trend_score_0_100`
- `confidence`
- `digital_confidence`
- `evidence_listing_ids`
- `evidence_listing_urls`
- `evidence_queries`
- `source_count`
- `why_trending_now`
- `buyer_intent_notes`
- `seller_opportunity_notes`
- `digital_delivery_notes`
- `data_limitations`

## Trend score

Use a transparent scoring model. Start with this formula, then tune only if evidence requires it:

```text
final_trend_score_0_100 =
  0.22 * favorite_velocity_score +
  0.18 * search_rank_score +
  0.15 * recency_score +
  0.14 * breadth_score +
  0.11 * total_favorers_score +
  0.08 * price_viability_score +
  0.07 * external_trend_score +
  0.05 * quality_confidence_score -
  saturation_penalty
```

Definitions:

- `favorite_velocity_score`: normalize `num_favorers / listing_age_days` with log scaling and age floors.
- `search_rank_score`: higher for listings repeatedly appearing near the top of taxonomy/keyword score queries.
- `recency_score`: higher for 2026-created or recently updated listings, with decay for stale products.
- `breadth_score`: higher for products appearing across multiple taxonomies, keyword seeds, shops, and passes.
- `total_favorers_score`: cluster-level observed demand, log-scaled to avoid old mega-listings dominating.
- `price_viability_score`: favors sellable digital products with plausible buyer-facing prices for templates/downloads/presets/patterns, not extreme outliers.
- `external_trend_score`: supporting off-Etsy trend evidence, capped so Etsy evidence dominates.
- `quality_confidence_score`: source completeness, schema validity, duplicate handling, and evidence quality.
- `saturation_penalty`: subtract if many shops sell near-identical products with low velocity, stale timestamps, or obvious commodity saturation.

Explain the final scoring model in the report. Include an ablation/sensitivity check for the top 100 so the rankings are not a black box.

## Deduplication and clustering

Cluster similar listings into product concepts:

1. Normalize titles: lowercase, remove shop names, normalize punctuation, remove stopwords, singularize simple plurals, strip size/color-only variants.
2. Preserve important differentiators: file format, platform/tool compatibility, editable vs finished file, printable vs interactive template, personalization type, holiday/event, audience, and aesthetic.
3. Use multiple signals:
   - title token similarity,
   - taxonomy path,
   - tags/materials/file-format terms,
   - price range,
   - listing descriptions/snippets if available,
   - image/variant/file metadata if available.
4. Avoid merging conceptually different products just because they share broad words like “personalized”, “gift”, “custom”, “wedding”, or “template”.
5. Avoid allowing one shop’s many variants to dominate a cluster; cap same-shop contribution to score.
6. Keep representative evidence listing IDs and URLs for every cluster.

## Suggested 2026 keyword seed families

Do not treat these as final answers. Use them only as seed generators and verify with data:

- digital planners, GoodNotes planners, Notability planners, iPad planner stickers, ADHD planner PDFs, habit trackers
- Notion templates, second-brain templates, creator dashboards, CRM templates, wedding planning workspaces, student dashboards
- Canva templates, social media templates, Instagram carousel templates, media kits, brand kits, small-business flyers
- printable wall art, nursery printables, gallery wall sets, dopamine decor prints, seasonal printable decor
- wedding digital products: invitation templates, bachelorette itinerary templates, seating charts, welcome signs, vow books, guest books
- teacher/classroom printables, homeschool worksheets, classroom decor bundles, lesson planners, flashcards
- budgeting spreadsheets, Excel templates, Google Sheets dashboards, debt payoff trackers, bookkeeping templates
- SVG/PNG/DXF cut files, Cricut files, laser-cut files, sublimation designs, clipart bundles
- crochet patterns, knitting patterns, embroidery patterns, sewing patterns, quilt patterns, amigurumi PDFs
- Lightroom presets, LUTs, Procreate brushes, Photoshop actions, font bundles, texture packs
- 3D printer STL files, cosplay prop files, tabletop miniature STLs, organizer STL files
- AI prompt packs, Midjourney prompts, ChatGPT prompt systems, product photography prompts, listing-description prompts
- digital party products: first birthday printables, baby shower templates, graduation invites, holiday games, Ramadan/Eid/Diwali/Christmas printables
- ebooks, guides, recipes, sourdough trackers, garden planners, homestead logs, fitness/nutrition trackers

Expand this list from the actual taxonomy and trend sources. Drop weak seeds if the Etsy evidence does not support them.

## Required artifacts

Create a run directory:

```text
artifacts/etsy-trends/{YYYYMMDD_HHMMSS}_etsy_top_1000_digital_2026/
```

Within it, produce:

1. `source_facts.md` — current Etsy/Tallow docs facts, robots findings, API paths, credentials presence without secrets, and rate-limit policy.
2. `etsy_openapi_snapshot.json` — redacted/stable snapshot or hash/provenance for the fetched OpenAPI spec.
3. `buyer_taxonomy.json` — raw allowed API response, redacted if needed.
4. `buyer_taxonomy_flattened.csv` and `.jsonl`.
5. `etsy_target_manifest.v2.json` — Tallow target manifest for the approved source plan.
6. `etsy_request_plan.v1.json` and request-plan report if supported by the current tools.
7. `etsy_digital_product_listing.extraction.schema.json` — extraction schema for verified digital listings.
8. `candidate_listings.raw.jsonl` — raw normalized candidates, no secrets.
9. `candidate_listings.accepted.jsonl` — accepted schema rows.
10. `candidate_listings.quarantine.jsonl` — rejected/low-confidence rows with reasons.
11. `candidate_listings.csv` — analyst-friendly table.
12. `ranked_product_clusters.jsonl` — all clusters scored.
13. `etsy_top_1000_digital_products_2026.csv` — final top 1000 digital product clusters.
14. `etsy_top_1000_digital_products_2026.md` — readable report with top digital trends, category breakdowns, and methodology.
15. `coverage_report.json` and `.md` — categories, query count, request count, rate-limit usage, failures, blocked surfaces, and known blind spots.
16. `score_model_report.md` — formula, weights, distributions, sensitivity/ablation notes.
17. `artifact_manifest.json` — Tallow artifact manifest/provenance.
18. `run_report.md` — final operator report with checks, hashes, and commands run.

## Tallow target manifest guidance

The manifest should use:

- `schema_version`: `tallow.target_manifest.v2`
- `manifest_id`: `etsy.top1000.digital.trends.2026`
- allowlist domains:
  - `openapi.etsy.com`
  - `developers.etsy.com`
  - `www.etsy.com` only for robots/OpenAPI spec and explicitly allowed public pages
- denylist URL patterns for:
  - `https://www.etsy.com/api/*`
  - `https://www.etsy.com/search?*q=*`
  - `https://www.etsy.com/search/?*q=*`
  - `https://www.etsy.com/*/shop/*/sold*`
  - `https://www.etsy.com/*/shop/*/favoriters*`
  - `https://www.etsy.com/*/listing/*/favoriters*`
  - carts, conversations, transactions, account/user-private paths
- rate limits below whichever is stricter: Etsy response headers or local policy.
- candidate inclusion policy requiring `is_digital == true` or strong digital-evidence quarantine/accept rules.
- `artifact_policy.capture_body`: `redacted`.
- screenshots/HAR: `never` unless a manual allowed public-page spot check explicitly requires browser proof.

## Tallow `.tl` implementation guidance

Prefer small, auditable `.tl` modules over one huge script:

- `scripts/etsy_digital_trends_fetch_taxonomy.tl`
- `scripts/etsy_digital_trends_collect_candidates.tl`
- `scripts/etsy_digital_trends_score_clusters.tl`
- `scripts/etsy_digital_trends_export_reports.tl`

Use existing Tallow idioms from repo examples:

- `@legal(...)` on network-touching functions.
- `fetch(...)` / `http.batch(...)` where current runtime supports it.
- staged retry waves for transport/429/5xx, never for 401/403 auth blocks without operator action.
- `parse_json()` and explicit error classification.
- `write_file(...)` for JSONL/CSV/report artifacts.
- `parallel_map` only within API rate and quota gates.
- explicit CSV escaping / JSON escaping helpers.
- no raw secret logging.

If current Tallow cannot safely execute the live Etsy API collection, write the `.tl` programs and validate them with `tallow check`, then run a clearly separate stdlib Python live collector only after explicit live approval. Preserve equivalent schemas so the pipeline remains Tallow-compatible.

## Validation and verification commands

Before finalizing, run the relevant subset and paste real outputs into `run_report.md`:

```bash
git status --short --branch
python3 -m json.tool artifacts/etsy-trends/{RUN_ID}/etsy_target_manifest.v2.json >/dev/null
python3 scripts/validate_tallow_contracts.py \
  --target-manifest artifacts/etsy-trends/{RUN_ID}/etsy_target_manifest.v2.json \
  --report-path artifacts/etsy-trends/{RUN_ID}/contract_validation_report.json
python3 -m json.tool artifacts/etsy-trends/{RUN_ID}/contract_validation_report.json >/dev/null
python3 scripts/build_tallow_request_plan.py \
  --manifest artifacts/etsy-trends/{RUN_ID}/etsy_target_manifest.v2.json \
  --output artifacts/etsy-trends/{RUN_ID}/etsy_request_plan.v1.json \
  --report-path artifacts/etsy-trends/{RUN_ID}/etsy_request_plan_report.json
python3 scripts/run_tallow_request_plan.py \
  --plan artifacts/etsy-trends/{RUN_ID}/etsy_request_plan.v1.json \
  --report-path artifacts/etsy-trends/{RUN_ID}/request_plan_dry_run_report.json \
  --output-dir artifacts/etsy-trends/{RUN_ID}/request-plan-dry-run-artifacts \
  --dry-run
./target/debug/tallow check scripts/etsy_digital_trends_fetch_taxonomy.tl
./target/debug/tallow check scripts/etsy_digital_trends_collect_candidates.tl
./target/debug/tallow check scripts/etsy_digital_trends_score_clusters.tl
./target/debug/tallow check scripts/etsy_digital_trends_export_reports.tl
python3 scripts/validate_extraction_rows.py \
  --schema artifacts/etsy-trends/{RUN_ID}/etsy_digital_product_listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/etsy-trends/{RUN_ID}/candidate_listings.accepted.jsonl \
  --quarantine-path artifacts/etsy-trends/{RUN_ID}/candidate_listings.quarantine.jsonl \
  --report-path artifacts/etsy-trends/{RUN_ID}/extraction_row_validation_report.json
python3 -m json.tool artifacts/etsy-trends/{RUN_ID}/artifact_manifest.json >/dev/null
python3 scripts/compliance_gate.py \
  --target-manifest artifacts/etsy-trends/{RUN_ID}/etsy_target_manifest.v2.json \
  --output-dir artifacts/etsy-trends/{RUN_ID}/compliance-proof \
  --scan-path artifacts/etsy-trends/{RUN_ID}
python3 scripts/extract_run_metrics.py \
  --execution-report artifacts/etsy-trends/{RUN_ID}/request_plan_dry_run_report.json \
  --output-json artifacts/etsy-trends/{RUN_ID}/run_metrics.json \
  --output-markdown artifacts/etsy-trends/{RUN_ID}/run_metrics.md
python3 scripts/build_domain_dashboard.py \
  --execution-report artifacts/etsy-trends/{RUN_ID}/request_plan_dry_run_report.json \
  --output-json artifacts/etsy-trends/{RUN_ID}/domain_dashboard.json \
  --output-csv artifacts/etsy-trends/{RUN_ID}/domain_dashboard.csv
python3 - <<'PY'
import csv, json, pathlib, sys
run = pathlib.Path('artifacts/etsy-trends/{RUN_ID}')
rows = list(csv.DictReader((run/'etsy_top_1000_digital_products_2026.csv').open(newline='', encoding='utf-8')))
assert len(rows) == 1000, len(rows)
assert len({r['product_cluster_id'] for r in rows}) == 1000
assert all(r.get('representative_listing_url','').startswith('https://www.etsy.com/') or r.get('representative_listing_url','').startswith('https://') for r in rows)
assert all(r.get('final_trend_score_0_100') for r in rows)
assert all(float(r.get('digital_confidence','0') or 0) >= 0.70 for r in rows)
assert all(r.get('digital_product_type') for r in rows)
print('top1000 digital structural check passed')
PY
sha256sum artifacts/etsy-trends/{RUN_ID}/* | tee artifacts/etsy-trends/{RUN_ID}/sha256sums.txt
```

If any command is unsupported in the current repository, state that precisely and provide the closest real validation you ran.

## Quality gates

Block final publication if:

- Fewer than 1000 unique clusters are produced and the user requested exactly 1000.
- Any top-1000 row lacks an Etsy evidence URL.
- Any top-1000 row lacks digital-product evidence, has low digital confidence, or appears to be a physical-only product.
- Any top-1000 row is based only on external/off-Etsy trend claims.
- API credentials are missing and no live Etsy evidence was collected.
- The pipeline hit 401/403/429 and continued in a way that could bias the ranking without disclosure.
- Robots disallowance was ignored.
- Direct DataDome challenge pages were parsed as product data.
- Private/user/account data was collected.
- Secrets appear in any artifact.
- The report claims “entire Etsy digital products” without a coverage report.
- The result is a generic brainstorming list rather than source-backed ranked clusters.

## Final report shape

Write `etsy_top_1000_digital_products_2026.md` with these sections:

1. `Executive read` — concise summary of what digital products are trending across Etsy in 2026.
2. `Method and source boundary` — API/docs/robots/credential status and what “entire Etsy digital products” means in this run.
3. `Coverage` — taxonomy categories, requests, candidates, clusters, blocked/failed surfaces.
4. `Trend score model` — formula and field definitions.
5. `Top 100 digital product clusters` — table with rank, concept, digital type, category, score, representative URL, why trending.
6. `Top 1000 appendix` — link/path to CSV and JSONL, not a giant pasted table unless requested.
7. `Digital category winners` — top clusters by major Etsy category and digital format.
8. `Emerging low-saturation digital opportunities` — high velocity but lower listing saturation.
9. `Saturated but still high-demand digital products` — strong demand but competitive.
10. `Seasonal 2026 timing` — upcoming events/holidays and digital product timing.
11. `Data limitations` — API limits, sampling, missing sold-counts, favorite bias, blocked pages.
12. `Verification` — real commands run, counts, hashes, and pass/fail status.

## Expected final response to the user

After the run, respond with:

- The path to the run directory.
- The path to `etsy_top_1000_digital_products_2026.csv`.
- The path to `etsy_top_1000_digital_products_2026.md`.
- Candidate listing count, cluster count, final top-1000 count.
- Whether the result is live/source-backed or blocked/non-live.
- The most important limitations.
- The exact verification commands that passed.

Do not paste all 1000 rows into chat unless the user explicitly asks.
