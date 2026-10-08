# EquityClock Commodity Seasonality Scanner — Tallow/Nixe Implementation Prompt

Use this prompt inside `/run/media/aamir/Personal/Nixe` when asking an agent to build the EquityClock commodity seasonality scanner on top of the existing Tallow scraper/request-plan stack.

## Repository context

You are working in the Nixe root project, which is the Tallow compiler/runtime workspace. Do not treat all of `/run/media/aamir/Personal/Nixe` as one product. Stay scoped to the root Tallow project unless a referenced file requires otherwise.

Relevant existing surfaces:

- `Cargo.toml` — root Rust crate `tallow`, version `0.4.0`.
- `src/main.rs` — CLI entry points.
- `src/request_plan.rs` — native request-plan execution/preflight/report logic.
- `scripts/build_tallow_request_plan.py` — builds `tallow.request_plan.v1` from `tallow.target_manifest.v2`.
- `scripts/run_tallow_request_plan.py` — Python compatibility runner for local/mock request plans.
- `schemas/tallow/target-manifest-v2.schema.json` — canonical source target manifest schema.
- `schemas/tallow/extraction-schema.schema.json` — schema-first extraction contract.
- `schemas/tallow/extraction-row.schema.json` — normalized output row contract.
- `examples/extraction_schema_html/` — local/mock HTML extraction example.
- `docs/operations/tallow-request-plan-builder.md` — request-plan builder docs.
- `docs/operations/tallow-request-plan-runner.md` — request-plan runner docs.
- `docs/operations/quickstart.md` — current operator quickstart.

Current CLI commands verified from the repo:

```bash
./target/debug/tallow --help
./target/debug/tallow run-plan --help
```

Important current limitation found by `./target/debug/tallow doctor --stdlib-scraper`:

- Runtime dispatch exists for scraper-critical stdlib surfaces, but stdlib declarations/tests are failing for `http.get`, `http.post`, `http.batch`, `Response.text`, `Response.json`, `json.parse`, `html.parse`, `HtmlDocument.select`, `HtmlDocument.text`, `HtmlElement.text`, `HtmlElement.attr`, and `time.now`.
- Therefore, for this project, prefer the request-plan/schema/artifact path first instead of writing a pure `.tl` scraper that depends on those stdlib declaration surfaces.

## Product goal

Build a commodity seasonality scanner using EquityClock commodity seasonal chart pages:

- Category URL: `https://charts.equityclock.com/category/commodities`
- Commodity pages include futures such as Platinum, Corn, Cotton, Wheat, Palladium, Cocoa, Copper, Silver, Lumber, and Soybean Oil.
- Each commodity page has a seasonal chart and a bottom table titled like `Monthly Averages for $CORN over past 20 years`.
- The important table rows are `% Return`, `Gain Frequency`, `Max Return`, and `Min Return`.
- The scanner must focus on the `Gain Frequency` row.

The app should refresh source data no more frequently than once every 6 months, cache extracted seasonality data locally, and dynamically highlight commodities for the current month and next month where:

- Bullish: `Gain Frequency > 65%`
- Bearish: `Gain Frequency < 40%`

Strict thresholds are required. Exactly `65%` is not bullish. Exactly `40%` is not bearish.

## Recommended architecture for this repo

Use a staged Tallow-native integration rather than a one-off scraper:

### Stage 1 — Source manifest and request plan

Create a dedicated fixture/package area such as:

```text
examples/equityclock_commodity_seasonality/
  README.md
  target-manifest.v2.json
  request-plan.v1.json              # generated
  extraction-schema.category.json
  extraction-schema.commodity.json
  sample-category.html              # local fixture if needed
  sample-corn-page.html             # local fixture if needed
  expected-seasonality.json
```

Add a `tallow.target_manifest.v2` for the category page first:

- One GET target for `https://charts.equityclock.com/category/commodities`.
- `browser_fallback.mode` should initially be `never`, because current native live browser fallback is fail-closed.
- `artifact_policy.capture_body` should be `redacted` or `none`.
- `screenshots`, `har`, and `dom` should be `never` for the first pass.
- Add compliance metadata with public-web/source-backed research purpose, no PII expected, strict robots mode, and a 180-day refresh schedule in docs/config.

Then generate a request plan using:

```bash
./target/debug/tallow validate-manifest examples/equityclock_commodity_seasonality/target-manifest.v2.json
./target/debug/tallow build-plan examples/equityclock_commodity_seasonality/target-manifest.v2.json \
  --output examples/equityclock_commodity_seasonality/request-plan.v1.json
./target/debug/tallow run-plan examples/equityclock_commodity_seasonality/request-plan.v1.json \
  --dry-run \
  --network-scope local \
  --report-path examples/equityclock_commodity_seasonality/dry-run-report.json
```

For live use, do not jump directly to ungated live scraping. Follow the current request-plan runner contract in `docs/operations/tallow-request-plan-runner.md`.

### Stage 2 — Extraction schema

Create extraction schemas for two levels:

1. Category page extraction:
   - Extract commodity chart links and link text.
   - Fields:
     - `commodity_name`
     - `symbol`
     - `source_url`

2. Commodity page extraction:
   - Extract monthly seasonality table fields.
   - Fields:
     - `commodity_name`
     - `symbol`
     - `month`
     - `average_return`
     - `gain_frequency`
     - `max_return`
     - `min_return`
     - `source_url`
     - `extracted_at`

Use `schemas/tallow/extraction-schema.schema.json` as the contract. The current selector kinds include `css`, `xpath`, `json_path`, `regex`, `meta`, `ld_json`, and `literal`.

Because EquityClock’s bottom table may be embedded in an image, implement a two-path extractor:

- HTML path: parse table text/HTML directly if available.
- Image/OCR path: download chart image and OCR/crop the bottom monthly table.

The OCR path is probably outside current Tallow native extraction capability. Implement it as a bounded helper script first, then connect its output back into Tallow-compatible rows:

```text
scripts/equityclock_extract_ocr.py
scripts/equityclock_build_cache.py
```

Do not fabricate monthly values. If OCR/table extraction fails for a commodity, write a failed row with machine-readable error details and continue.

### Stage 3 — Cache format

Write a cache file, for example:

```text
artifacts/equityclock_commodity_seasonality/cache/seasonality-cache.json
```

Recommended schema:

```json
{
  "schema_version": "equityclock.commodity_seasonality_cache.v1",
  "source": "https://charts.equityclock.com/category/commodities",
  "last_updated_utc": "2026-06-29T00:00:00Z",
  "refresh_interval_days": 183,
  "commodities": [
    {
      "commodity_name": "Corn Futures",
      "symbol": "C",
      "source_url": "https://charts.equityclock.com/corn-futures-c-seasonal-chart",
      "months": {
        "Jan": { "average_return": 1.4, "gain_frequency": 65, "max_return": 13.0, "min_return": -14.0 },
        "Feb": { "average_return": 1.1, "gain_frequency": 60, "max_return": 11.4, "min_return": -7.5 }
      }
    }
  ],
  "failures": []
}
```

### Stage 4 — Dashboard/filter logic

Add a small CLI or static dashboard generator that reads the cache and emits highlighted results for current month and next month.

Required filtering:

```text
if gain_frequency > 65: Bullish
if gain_frequency < 40: Bearish
else: neutral and not highlighted
```

Output fields:

- Commodity name
- Symbol
- Month
- Gain Frequency
- Average Return
- Source URL
- Signal: Bullish or Bearish

Suggested CLI shape:

```bash
./target/debug/tallow commodity-seasonality \
  --cache artifacts/equityclock_commodity_seasonality/cache/seasonality-cache.json \
  --format text

./target/debug/tallow commodity-seasonality \
  --cache artifacts/equityclock_commodity_seasonality/cache/seasonality-cache.json \
  --format html \
  --output artifacts/equityclock_commodity_seasonality/dashboard/index.html
```

If adding a new CLI subcommand is too invasive, start with a Python helper:

```bash
python3 scripts/equityclock_dashboard.py \
  --cache artifacts/equityclock_commodity_seasonality/cache/seasonality-cache.json \
  --output artifacts/equityclock_commodity_seasonality/dashboard/index.html
```

Then migrate to Rust/Tallow CLI once behavior is locked down by tests.

### Stage 5 — 6-month refresh policy

Do not build a high-frequency crawler. Enforce refresh gating in the cache updater:

- If cache exists and `last_updated_utc` is less than 183 days old, skip live refresh by default.
- Add `--force-refresh` for manual override.
- Always allow dashboard generation from cached data.

Suggested commands:

```bash
python3 scripts/equityclock_build_cache.py --cache artifacts/equityclock_commodity_seasonality/cache/seasonality-cache.json
python3 scripts/equityclock_build_cache.py --force-refresh --cache artifacts/equityclock_commodity_seasonality/cache/seasonality-cache.json
```

## Tests to add first

Follow test-driven development.

Minimum tests:

1. Link extraction from a saved category-page fixture.
2. Commodity symbol/name parsing from links like `Corn Futures (C) Seasonal Chart`.
3. Monthly table parser from the Corn example values:
   - Jan 65
   - Feb 60
   - Mar 50
   - Apr 60
   - May 40
   - Jun 30
   - Jul 35
   - Aug 35
   - Sep 70
   - Oct 70
   - Nov 40
   - Dec 85
4. Strict threshold behavior:
   - `65` is neutral, not bullish.
   - `66` is bullish.
   - `40` is neutral, not bearish.
   - `39` is bearish.
5. Current/next month wraparound:
   - December -> December and January.
6. Cache freshness:
   - cache younger than 183 days skips refresh.
   - cache older than 183 days refreshes.
7. Failed extraction logs a failure and does not stop the whole run.

Suggested verification commands:

```bash
python3 -m unittest tests.test_equityclock_seasonality -v
python3 -m py_compile scripts/equityclock_build_cache.py scripts/equityclock_dashboard.py
./target/debug/tallow validate-manifest examples/equityclock_commodity_seasonality/target-manifest.v2.json
./target/debug/tallow build-plan examples/equityclock_commodity_seasonality/target-manifest.v2.json \
  --output examples/equityclock_commodity_seasonality/request-plan.v1.json
./target/debug/tallow run-plan examples/equityclock_commodity_seasonality/request-plan.v1.json \
  --dry-run \
  --network-scope local
```

## Acceptance criteria

The implementation is complete when:

1. It collects commodity chart links from EquityClock’s commodity category page.
2. It extracts monthly `Gain Frequency` and `% Return` values from each commodity page, using OCR fallback if needed.
3. It stores the extracted seasonality data locally with a timestamp.
4. It refuses to refresh more often than every 6 months unless `--force-refresh` is passed.
5. It dynamically detects current month and next month from runtime date.
6. It highlights only `gain_frequency > 65` and `gain_frequency < 40`.
7. It displays commodity name, symbol, month, gain frequency, average return, and source URL.
8. It clearly separates bullish and bearish results.
9. It logs unavailable/unreadable charts and continues.
10. It includes tests and local/mock fixture proof, not only a live scrape.

## Non-goals for first implementation

- No intraday refresh.
- No trading recommendations or financial advice language.
- No CAPTCHA bypass.
- No stealth/browser fallback claims until Tallow’s browser fallback path has local proof.
- No fabricated OCR/table values.
- No broad scan of unrelated Nixe subprojects.
