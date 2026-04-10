// hackthecart/import/tallow/fallback_scraper.tl
//
// Multi-source fallback scraper orchestrator. For each store, tries
// sources in priority order: primary → fallback1 → fallback2. If a
// source fails (selector drift, HTTP block, timeout, parse error),
// it falls to the next source automatically. If ALL sources fail,
// the SKU is written to the DLQ and a canary alert is raised.
//
// This means zero downtime when a store redesigns, blocks one IP
// range, or temporarily goes offline. The crawler fleet (T1-T5)
// calls `scrape_with_fallback()` instead of directly calling
// `crawl_sku_cell()` — same interface, automatic resilience.
//
// Source types:
//   "direct"    — scrape the store's own website
//   "shipt"     — scrape via Shipt's catalog page for that store
//   "instacart" — scrape via Instacart's listing for that store
//   "api"       — structured API endpoint (Kroger, Walmart)
//
// Markup tracking: when a fallback source (Shipt/Instacart) succeeds
// but the primary (direct) failed, the observation is tagged with
// `source_type` and `is_delivery_price=true` so the SERP can show
// the honesty badge: "Price from Shipt — in-store may differ."

import tallow.db
import tallow.log
import tallow.time
import tallow.json
import price_crawler_common

// ---------- Source definition ----------

struct ScraperSource {
    source_type:     String,    // "direct" | "shipt" | "instacart" | "api"
    url_template:    String,    // URL pattern with {product_id}, {zip}, {store_slug} placeholders
    selector_chain:  String,    // JSON selector chain for this source
    is_delivery:     bool,      // true if this source shows delivery-markup prices
    timeout_seconds: u32,       // per-source timeout
    stealth_profile: String     // "standard" | "aggressive" | "tor"
}

struct StoreSourceConfig {
    store_id:  String,
    store_name: String,
    sources:   []ScraperSource  // ordered by priority: index 0 = primary
}

// ---------- Fallback orchestrator ----------

@legal(
    basis:         .public_data,
    purpose:       "retail price observation with multi-source fallback for reliability",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    90.days,
    robots_txt:    .respect,
    rate_limit:    2.per_second
)
fn scrape_with_fallback(
    cell: SkuCell,
    config: StoreSourceConfig
) -> Result<PriceObservation> {
    let started = tallow.time.now()
    var last_error: String = "no sources configured"
    var source_index: u32 = 0

    for source in config.sources {
        source_index = source_index + 1
        let source_label = "{config.store_name}/{source.source_type} (source {source_index}/{config.sources.len})"

        tallow.log.debug("trying {source_label} for SKU {cell.sku_id}")

        match try_source(cell, source) {
            Ok(mut obs) -> {
                obs.source_type = source.source_type
                obs.is_delivery_price = source.is_delivery

                // PRICING RULE: delivery-platform prices (Shipt/Instacart)
                // are NEVER written to the main price_observation table as
                // shelf prices. They go to delivery_markup for comparison
                // only. If only a delivery source succeeded, we treat this
                // as "price unavailable" for SERP display and use the last
                // known shelf price instead.
                if source.is_delivery {
                    tallow.log.info(
                        "delivery source {source_label} returned ${obs.price_cents/100} "
                        "but NOT writing as shelf price — delivery prices are untrusted. "
                        "Writing to delivery_markup only."
                    )
                    db_insert_delivery_observation(obs)?
                    // Continue to next source — maybe a direct source exists
                    last_error = "delivery source succeeded but price is marked up (not shelf price)"
                    continue
                }

                if source_index > 1 {
                    // A non-delivery fallback succeeded — log which primary failed
                    tallow.log.info(
                        "fallback succeeded: {source_label} for SKU {cell.sku_id} "
                        "(primary failed: {last_error})"
                    )
                    record_source_failure(config.store_id, config.sources[0].source_type, cell.sku_id, last_error)?
                }

                return Ok(obs)
            }
            Err(e) -> {
                last_error = "{e}"
                tallow.log.warn(
                    "source failed: {source_label} for SKU {cell.sku_id}: {e}"
                )
                record_source_failure(config.store_id, source.source_type, cell.sku_id, "{e}")?
            }
        }
    }

    // All sources exhausted — write to DLQ + raise canary alert
    let elapsed = (tallow.time.now() - started).as_seconds()
    tallow.log.error(
        "ALL {config.sources.len} sources failed for {config.store_name} SKU {cell.sku_id} "
        "after {elapsed}s. Last error: {last_error}"
    )

    write_to_dlq(cell, config, last_error)?
    raise_canary_alert(cell, config, last_error)?

    Err("all {config.sources.len} sources exhausted for {config.store_name} SKU {cell.sku_id}")
}

// ---------- Per-source attempt ----------

fn try_source(cell: SkuCell, source: ScraperSource) -> Result<PriceObservation> {
    // Build the actual URL from the template
    let url = source.url_template
        .replace("{product_id}", cell.external_id)
        .replace("{zip}", cell.zip)
        .replace("{store_slug}", cell.store_slug)
        .replace("{upc}", cell.upc.unwrap_or(""))

    // Select stealth profile
    let browser = match source.stealth_profile {
        "aggressive" -> StealthBrowser.open_aggressive(url)?
        "tor"        -> StealthBrowser.open_tor(url)?
        _            -> StealthBrowser.open(url)?
    }
    defer browser.close()

    // Set ZIP for geo-localized pricing
    browser.set_zip(cell.zip)

    // Wait for price element with per-source timeout
    browser.wait_for_selector(
        ".price, [data-price], [data-testid='product-price']",
        timeout: source.timeout_seconds.seconds
    )?

    // Extract price using source-specific selector chain
    let chain = tallow.json.parse(source.selector_chain)?
    let raw_price = browser.extract_by_chain(chain)?

    let price_cents = price_crawler_common.parse_price_to_cents(raw_price)?
    bail_if price_cents <= 0, "parsed price is zero or negative: {raw_price}"
    bail_if price_cents > 100_000, "parsed price suspiciously high (>$1000): {raw_price}"

    let on_sale = browser.query_exists(".on-sale, [data-sale], .sale-price, .was-price")
    let snap = browser.query_exists(".snap-eligible, [data-snap], .ebt-badge")

    Ok(PriceObservation {
        cell_id:           cell.id,
        sku_id:            cell.sku_id,
        store_id:          cell.store_id,
        price_cents:       price_cents,
        on_sale:           on_sale,
        snap_eligible:     snap,
        observed_at:       tallow.time.now(),
        source_url:        url,
        confidence:        if source.is_delivery { 0.85 } else { 0.95 },
        source_type:       source.source_type,
        is_delivery_price: source.is_delivery
    })
}

// ---------- Delivery-only observation (markup tracking, NOT shelf price) ----------

fn db_insert_delivery_observation(obs: PriceObservation) -> Result<()> {
    // Write to delivery_markup table for the markup exposure feature.
    // This is NOT the main price_observation table — delivery prices
    // never appear as shelf prices on the SERP.
    tallow.db.execute(
        "INSERT INTO delivery_markup
         (canonical_id, store_id, platform,
          in_store_price_cents, delivery_price_cents,
          in_store_observed_at, delivery_observed_at)
         SELECT
            $1, $2, $3,
            COALESCE(
                (SELECT price_cents FROM price_observation
                 WHERE canonical_id = $1 AND store_id = $2
                 ORDER BY observed_at DESC LIMIT 1),
                0
            ),
            $4, NOW(), NOW()",
        [obs.sku_id, obs.store_id, obs.source_type, obs.price_cents]
    )?
    Ok(())
}

// ---------- Failure tracking ----------

fn record_source_failure(store_id: String, source_type: String, sku_id: u64, error: String) -> Result<()> {
    tallow.db.execute(
        "INSERT INTO scraper_source_failure
         (store_id, source_type, sku_id, error, failed_at)
         VALUES ($1, $2, $3, $4, NOW())",
        [store_id, source_type, sku_id, error]
    )?
    Ok(())
}

fn write_to_dlq(cell: SkuCell, config: StoreSourceConfig, error: String) -> Result<()> {
    tallow.db.execute(
        "INSERT INTO dead_letter_queue
         (store_id, sku_id, sources_tried, last_error, created_at)
         VALUES ($1, $2, $3, $4, NOW())",
        [config.store_id, cell.sku_id, config.sources.len, error]
    )?
    Ok(())
}

fn raise_canary_alert(cell: SkuCell, config: StoreSourceConfig, error: String) -> Result<()> {
    tallow.db.execute(
        "INSERT INTO canary_alert
         (canary_id, store_id, domain, reason, severity, detected_at)
         VALUES ($1, $2, $3, $4, 'critical', NOW())",
        ["fallback-exhausted-{cell.sku_id}", config.store_id,
         config.sources[0].url_template, "All {config.sources.len} sources failed: {error}"]
    )?
    Ok(())
}

// ---------- Health dashboard query ----------

fn get_source_health_summary() -> Result<[]SourceHealth> {
    let rows = tallow.db.query(
        "SELECT
            store_id,
            source_type,
            COUNT(*) FILTER (WHERE failed_at >= NOW() - INTERVAL '1 hour') AS failures_1h,
            COUNT(*) FILTER (WHERE failed_at >= NOW() - INTERVAL '24 hours') AS failures_24h,
            MAX(failed_at) AS last_failure
         FROM scraper_source_failure
         WHERE failed_at >= NOW() - INTERVAL '7 days'
         GROUP BY store_id, source_type
         ORDER BY failures_1h DESC",
        []
    )?
    Ok(rows.map { row -> row.to::<SourceHealth>() })
}

struct SourceHealth {
    store_id:      String,
    source_type:   String,
    failures_1h:   u32,
    failures_24h:  u32,
    last_failure:  Timestamp?
}
