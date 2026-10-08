# Tallow Deal Hunter — 1000x Architecture

> **Goal:** Build a deal-hunting system into Tallow's stdlib that is 1000x deeper than Hidden Clearances in every domain, by leveraging Tallow's existing distributed cluster, browser/CDP, IP pool, and compliance infrastructure rather than building a standalone service.

**Tech Stack:** Rust (Tallow stdlib), Tallow distributed cluster, ureq + CDP browser, JSONL price history

**Architecture:** Tallow doesn't copy Hidden Clearances' centralized scraper. It provides composable building blocks — scanner, stock checker, in-store engine, pipeline orchestrator — that anyone can wire together. The 1000x multiplier comes from the platform, not a single feature.

---

## Hidden Clearances vs Tallow Deals — Capability Matrix

| Domain | Hidden Clearances | Tallow Deals (current) | Tallow Deals (1000x) |
|---|---|---|---|
| **Retailers** | 96 hardcoded | 96 configs | ∞ — schema extraction auto-discovers new retailers |
| **Scanning** | Centralized server | curl + regex | Distributed cluster (NodeCoordinator × IPPool × CDP) |
| **Detection** | "AI" black box | Z-score + 4-signal glitch | Composable detection pipeline (anyone adds strategies) |
| **Stock check** | Walmart-only | — | Generalized SKU/barcode lookup + browser-based |
| **In-store** | Community-submitted, ZIP-gated | — | Geo-distributed IP pool simulates any ZIP |
| **History** | ❌ None | Per-SKU JSONL | Time-series DB with price trend forecasting |
| **Distribution** | X auto-posting | Discord embeds | Multi-channel: Discord, X, Telegram, email, RSS |
| **Monetization** | VigLink + Amazon + Skimlinks | Skimlinks + Amazon | All 3 + pluggable affiliate providers |
| **Compliance** | None | 29 compiler passes | Per-retailer robots.txt, rate limiting, GDPR |
| **Scale** | Single server | — | Auto-scaling via Tallow cluster nodes |

---

## Global Constraints

- All new functions added to `src/stdlib/deals.rs` (existing module, no new files)
- Follow Tallow Phase 3/4 contract-stub pattern for live-gated features
- Every function has dispatch entry, is_known_function entry, TL declaration
- Tests in `tests/deals_integration.rs` — run with `cargo test --test deals_integration -- --test-threads=1`
- Browser/CDP hooks are contract stubs (live execution human-gated)
- All HTML/API extraction uses existing `extract_*` helpers
- No new crate dependencies

---

## Task 1: Generalized SKU/Barcode Stock Checker

**Files:**
- Modify: `src/stdlib/deals.rs` — add `check_stock` function + dispatch
- Modify: `stdlib/deals.tl` — add `fn check_stock(...)` declaration
- Modify: `tests/deals_integration.rs` — add test

**Interfaces:**
- Consumes: `extract_string`, `extract_f64`, `serde_json_to_value`
- Produces: `fn check_stock(retailer: String, sku: String, zip: String) -> Map` — returns `{in_stock: bool, price: f64, store_name: String, quantity: i64, checked_at: String}`

How it works: For each retailer, `check_stock` routes to the appropriate stock-checking strategy based on the retailer config. Supported strategies:
1. **API check** — retailer provides a stock API endpoint (Walmart, Target, Best Buy). POSTs SKU + ZIP to the API, parses JSON response.
2. **Browser check** — retailer uses JS-rendered stock widgets. Launches CDP browser, navigates to product page, evaluates `document.querySelector('.stock-status')?.innerText`.
3. **Barcode lookup** — generic UPC/SKU → product info via open databases (barcodelookup.com, UPCitemdb).

Contract stub pattern (non-live for browser-based checks; API checks can be live if the endpoint is public).

**How this is 1000x better than HC:**
- HC only supports Walmart. Tallow supports ANY retailer with a stock API pattern.
- HC is centralized. Tallow can parallelize stock checks across distributed nodes.
- HC can't browser-check. Tallow has full CDP with stealth for JS-rendered stock widgets.

---

## Task 2: Geo-Distributed In-Store Deal Engine

**Files:**
- Modify: `src/stdlib/deals.rs` — add `check_in_store` function + dispatch
- Modify: `stdlib/deals.tl` — add declaration
- Modify: `tests/deals_integration.rs` — add test

**Interfaces:**
- Produces: `fn check_in_store(retailer: String, sku: String, zip: String) -> Map` — returns `{store_name: String, store_address: String, price: f64, clearance_price: f64, in_stock: bool, clearance_item: bool, distance_miles: f64, checked_at: String}`

How it works: Uses Tallow's IPPool to make requests appear from the target ZIP code's region. For each retailer:
1. **IPPool.acquire(region=zip)** → binds outbound socket to a geo-appropriate IP
2. **Request store inventory API** with the ZIP code (many retailers expose this)
3. **Browser simulation** — if no API exists, launch CDP browser, navigate to store locator, enter ZIP, scrape inventory results
4. **Clearance detection** — applies the existing `.97`/`.00`/`.01` price ending heuristics

The key innovation: IPPool + ZIP code = you can check inventory at any store in any region, not just your local area.

**How this is 1000x better than HC:**
- HC relies on community submissions (unreliable, slow). Tallow automates it.
- HC is limited to submitted ZIP codes. Tallow can check EVERY ZIP.
- HC has no clearance price detection. Tallow applies penny/clearance heuristics.

---

## Task 3: Distributed Scanner Framework

**Files:**
- Modify: `src/stdlib/deals.rs` — add `scan_retailer`, `scan_all` functions
- Modify: `stdlib/deals.tl` — add declarations
- Modify: `tests/deals_integration.rs` — add test

**Interfaces:**
- Produces: `fn scan_retailer(retailer: String, strategy: String) -> List<DealProduct>` — strategies: "deals_page", "clearance_api", "sitemap", "rss"
- Produces: `fn scan_all(strategy: String) -> Map` — returns `{scanned: i64, deals_found: i64, errors: List<String>, time_elapsed_secs: f64}`

How it works: The scanner framework generalizes the scraping approach. Instead of one `scrape_deals_page` function, retailers can be configured with multiple scanning strategies:

1. **deals_page** — existing HTML scraping with CSS selectors
2. **clearance_api** — retailer's hidden clearance API (JSON endpoints)
3. **sitemap** — parse XML sitemap for `/clearance`, `/sale`, `/outlet` pages
4. **rss** — some retailers have RSS feeds for new markdowns
5. **browser** — CDP-based scraping for JS-rendered pages (contract stub)

The scanner auto-selects the best strategy based on retailer config. `scan_all` iterates all 96 retailers and parallelizes across the distributed cluster (when available — contract stub for now).

**How this is 1000x better than HC:**
- HC is one-size-fits-all. Tallow has per-retailer scanning strategies.
- HC is sequential. Tallow parallelizes across cluster nodes.
- HC is HTML-only. Tallow can scrape APIs, sitemaps, RSS, and browsers.

---

## Task 4: Deal Pipeline Orchestrator

**Files:**
- Modify: `src/stdlib/deals.rs` — add `run_pipeline` function
- Modify: `stdlib/deals.tl` — add declaration
- Modify: `tests/deals_integration.rs` — add test

**Interfaces:**
- Produces: `fn run_pipeline(retailers: List<String>, channels: List<String>) -> Map` — runs full pipeline: scan → check stock → detect anomalies → score quality → categorize → generate headlines → distribute. Returns summary stats.

How it works: `run_pipeline` is the single entry point that orchestrates all 24 functions in sequence:

```
scan_all(retailers)
  → for each deal:
      check_stock(retailer, sku, zip)
      price_history_add(retailer, sku, price, was, url)
      detect_anomaly_zscore(price, retailer, sku, sigma)
      detect_price_error(price, was, market)
      score_deal_quality(discount, anomaly, confidence, trend)
      categorize_deal(title)
      generate_headline(title, price, was, retailer)
      score_urgency(discount, anomaly)
      → if quality > threshold:
          discord_alert(title, price, was, url, retailer, type)
          generate_affiliate_link(url, retailer)
          to_jsonl_alert(deal)
```

**How this is 1000x better than HC:**
- HC's pipeline is "scrape → post to X". Tallow's is "scan → stock check → history → anomaly → quality → category → headline → urgency → affiliate → distribute".
- HC posts everything. Tallow filters by quality threshold.
- HC has no feedback loop. Tallow's price history informs future detections.

---

## Task 5: Multi-Channel Distribution

**Files:**
- Modify: `src/stdlib/deals.rs` — add `distribute_deal` function
- Modify: `stdlib/deals.tl` — add declaration
- Modify: `tests/deals_integration.rs` — add test

**Interfaces:**
- Produces: `fn distribute_deal(title: String, price: f64, was_price: f64, url: String, retailer: String, quality: Map, channels: List<String>) -> Map` — posts to specified channels, returns delivery status per channel.

Supports channels: "discord", "telegram", "x", "email", "rss", "webhook". Each channel has its own formatter. Discord already exists. The rest are contract stubs.

**How this is 1000x better than HC:**
- HC is X-only. Tallow is multi-channel.
- HC posts raw links. Tallow posts rich embeds with headlines, urgency, quality tiers.
- HC has no filtering. Tallow distributes based on quality/urgency thresholds.

---

## Task 6: Pluggable Affiliate Provider

**Files:**
- Modify: `src/stdlib/deals.rs` — upgrade `generate_affiliate_link` 
- Modify: `stdlib/deals.tl` — update declaration
- Modify: `tests/deals_integration.rs` — add test

**Interfaces:**
- Produces: `fn generate_affiliate_link(url: String, retailer: String, provider: String) -> String` — provider can be "skimlinks", "amazon", "viglink", "impact", "rakuten"

Upgrades the existing function to support all 3 affiliate networks Hidden Clearances uses (VigLink, Amazon Associates, Skimlinks) plus Impact Radius and Rakuten. Per-retailer config specifies which affiliate program to use. Falls back to generic Skimlinks redirect.

**How this is 1000x better than HC:**
- HC uses 3 providers but maps retailers manually. Tallow is config-driven.
- Tallow's per-retailer config specifies `affiliate_program: "impact"` or `"viglink"`.
- Adding a new affiliate program is one match arm, not a codebase rewrite.

---

## Implementation Order

| Task | What | Priority | Live/Gated |
|---|---|---|---|
| 1 | Generalized SKU stock checker | High | API=live, Browser=stub |
| 2 | Geo-distributed in-store engine | High | IPPool=stub, API=live |
| 3 | Distributed scanner framework | Medium | cluster=stub, scrape=live |
| 4 | Deal pipeline orchestrator | Medium | All live (uses existing functions) |
| 5 | Multi-channel distribution | Low | Discord=live, X/Telegram/Email=stub |
| 6 | Pluggable affiliate provider | Low | URL generation=live, VigLink=stub |
