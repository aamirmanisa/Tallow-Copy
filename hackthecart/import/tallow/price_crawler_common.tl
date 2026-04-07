// hackthecart/import/tallow/price_crawler_common.tl
// Shared primitives for the HackTheCart tier crawler fleet (W5-T1).
//
// Every tier crawler (T1 hot ... T5 on-demand prime) imports this file
// and calls `crawl_sku_cell` on each row of its tier manifest. The
// @legal annotation propagates compile-time audit logging to every
// observation — the resulting audit trail is what /honesty-audit.json
// exposes publicly.

import tallow.http
import tallow.db
import tallow.time
import tallow.log
import tallow.json

// ---------- Types ----------

struct SkuCell {
    id:             u64,
    sku_id:         u64,
    store_id:       u64,
    domain:         String,
    url:            String,
    zip:            String,
    selector_chain: String,
    freshness_tier: String
}

struct PriceObservation {
    cell_id:       u64,
    sku_id:        u64,
    store_id:      u64,
    price_cents:   i64,
    on_sale:       bool,
    snap_eligible: bool,
    observed_at:   Timestamp,
    source_url:    String,
    confidence:    f64
}

struct CrawlReport {
    tier:         String,
    started_at:   Timestamp,
    finished_at:  Timestamp,
    cells_total:  u32,
    cells_ok:     u32,
    cells_failed: u32,
    observations: u32,
    errors:       []String,
    audit_id:     String
}

// ---------- Core crawl function ----------

@legal(
    basis:         .public_data,
    purpose:       "retail price observation for HackTheCart consumer comparison",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    90.days,
    robots_txt:    .respect,
    rate_limit:    2.per_second
)
fn crawl_sku_cell(cell: SkuCell) -> Result<PriceObservation> {
    let browser = StealthBrowser.open(cell.url)?
    defer browser.close()

    browser.set_zip(cell.zip)
    browser.wait_for_selector(".price, [data-price]", timeout: 5.seconds)?

    let chain = tallow.json.parse(cell.selector_chain)?
    let raw_price = browser.extract_by_chain(chain)?

    let price_cents = parse_price_to_cents(raw_price)?
    let on_sale = browser.query_exists(".on-sale, [data-sale=\"true\"]")
    let snap = browser.query_exists(".snap-eligible, [data-snap-eligible=\"true\"]")

    Ok(PriceObservation {
        cell_id:       cell.id,
        sku_id:        cell.sku_id,
        store_id:      cell.store_id,
        price_cents:   price_cents,
        on_sale:       on_sale,
        snap_eligible: snap,
        observed_at:   tallow.time.now(),
        source_url:    cell.url,
        confidence:    0.95
    })
}

// ---------- Tier runner ----------

fn run_tier(tier: String, pool_size: u32, rate: RateLimit) -> Result<CrawlReport> {
    let started_at = tallow.time.now()
    let audit_id = legal.begin_audit("crawler_{tier}")

    let cells = db_load_tier_manifest(tier)?
    let pool = IPPool {
        size:     pool_size,
        rotation: .per_request,
        backend:  .io_uring
    }

    var ok_count: u32 = 0
    var fail_count: u32 = 0
    var obs_count: u32 = 0
    var errors: []String = []

    let results = pool.map_ratelimited(cells, rate: rate) { cell ->
        crawl_sku_cell(cell)
    }

    for result in results {
        match result {
            Ok(obs) -> {
                db_insert_observation(obs)?
                ok_count = ok_count + 1
                obs_count = obs_count + 1
            }
            Err(e) -> {
                fail_count = fail_count + 1
                errors.push("{e}")
                tallow.log.warn("crawl failure: {e}")
            }
        }
    }

    let finished_at = tallow.time.now()
    let report = CrawlReport {
        tier:         tier,
        started_at:   started_at,
        finished_at:  finished_at,
        cells_total:  cells.len as u32,
        cells_ok:     ok_count,
        cells_failed: fail_count,
        observations: obs_count,
        errors:       errors,
        audit_id:     audit_id
    }

    legal.end_audit(audit_id, report.to_json())
    Ok(report)
}

// ---------- Helpers ----------

fn parse_price_to_cents(raw: String) -> Result<i64> {
    let cleaned = raw.trim().trim_start_matches('$').replace(",", "")
    let parts = cleaned.split('.')
    if parts.len == 1 {
        Ok(parts[0].parse::<i64>()? * 100)
    } else if parts.len == 2 {
        let dollars = parts[0].parse::<i64>()?
        let cents_raw = parts[1]
        let cents = if cents_raw.len == 1 {
            cents_raw.parse::<i64>()? * 10
        } else {
            cents_raw[0..2].parse::<i64>()?
        }
        Ok(dollars * 100 + cents)
    } else {
        bail "unparseable price: {raw}"
    }
}

fn db_load_tier_manifest(tier: String) -> Result<[]SkuCell> {
    let rows = tallow.db.query(
        "SELECT id, sku_id, store_id, domain, url, zip, selector_chain, freshness_tier
         FROM price_cell_manifest
         WHERE freshness_tier = $1
         ORDER BY id",
        [tier]
    )?
    Ok(rows.map { row -> row.to::<SkuCell>() })
}

fn db_insert_observation(obs: PriceObservation) -> Result<()> {
    tallow.db.execute(
        "INSERT INTO price_observation
         (canonical_id, store_id, observed_at, price_cents, on_sale,
          snap_eligible, observation_source)
         VALUES ($1, $2, $3, $4, $5, $6, 'crawler')",
        [obs.sku_id, obs.store_id, obs.observed_at, obs.price_cents,
         obs.on_sale, obs.snap_eligible]
    )?
    Ok(())
}
