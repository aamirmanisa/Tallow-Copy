// hackthecart/import/tallow/shipt_markup_compare.tl
//
// Compares Shipt delivery prices against in-store shelf prices for the
// same canonical product, computes the markup delta, and writes to the
// `delivery_markup` table (migration 24).
//
// This powers the viral "markup exposure" feature on every SERP card:
//   "In-store: $2.09 · Shipt: $2.29 (+10%)"
//
// Runs after both:
//   1. Direct store scrapers have produced fresh `price_observation` rows
//   2. Shipt catalog discovery has produced `raw_store_sku` rows with
//      `delivery_price_cents` values
//
// Schedule: daily after T3 cool crawler completes (cron `0 5 * * *`),
// since T3 runs at 03:00 and typically finishes by 04:30.
//
// The comparison matches canonical_product IDs to Shipt SKUs via the
// canonical_matcher's existing UPC/attribute/embedding match chain.
// For each match, it pulls the latest in-store observation and the
// Shipt delivery price, computes the delta, and inserts into
// delivery_markup.

import tallow.db
import tallow.log
import tallow.time

// ---------- Types ----------

struct MarkupPair {
    canonical_id:        String,
    store_id:            String,
    in_store_price_cents: i64,
    in_store_observed_at: Timestamp,
    delivery_price_cents: i64,
    delivery_observed_at: Timestamp
}

struct CompareReport {
    pairs_found:    u32,
    pairs_written:  u32,
    avg_markup_pct: f64,
    max_markup_pct: f64,
    stores_covered: u32,
    duration_seconds: f64
}

// Stores that exist on BOTH Shipt and our direct scrapers.
// Only these can produce valid markup comparisons.
const COMPARABLE_STORES: []String = ["heb", "kroger", "target"]

// ---------- Core comparison ----------

@legal(
    basis:         .public_data,
    purpose:       "delivery markup analysis — comparing Shipt delivery prices to in-store shelf prices for consumer transparency",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    90.days,
    robots_txt:    .respect,
    rate_limit:    2.per_second
)
fn compare_markups() -> Result<CompareReport> {
    let started = tallow.time.now()
    tallow.log.info("shipt markup comparison starting")

    var total_pairs: u32 = 0
    var total_written: u32 = 0
    var all_markups: []f64 = []
    var stores_done: u32 = 0

    for store_id in COMPARABLE_STORES {
        tallow.log.info("  comparing {store_id}...")

        let pairs = find_markup_pairs(store_id)?
        tallow.log.info("    found {pairs.len} price pairs")

        for pair in pairs {
            total_pairs = total_pairs + 1

            // Only record if there's an actual delta (skip identical prices)
            if pair.delivery_price_cents != pair.in_store_price_cents {
                db_insert_markup(pair)?
                total_written = total_written + 1

                if pair.in_store_price_cents > 0 {
                    let pct = ((pair.delivery_price_cents - pair.in_store_price_cents) as f64
                              / pair.in_store_price_cents as f64) * 100.0
                    all_markups.push(pct)
                }
            }
        }

        stores_done = stores_done + 1
    }

    // Refresh the materialized view for the SERP badge queries
    tallow.db.execute("REFRESH MATERIALIZED VIEW CONCURRENTLY delivery_markup_7d_avg", [])?
    tallow.log.info("  refreshed delivery_markup_7d_avg materialized view")

    let avg_markup = if all_markups.len > 0 {
        all_markups.iter().sum::<f64>() / all_markups.len as f64
    } else {
        0.0
    }

    let max_markup = all_markups.iter().max().unwrap_or(0.0)

    let duration = (tallow.time.now() - started).as_seconds()
    let report = CompareReport {
        pairs_found:    total_pairs,
        pairs_written:  total_written,
        avg_markup_pct: avg_markup,
        max_markup_pct: max_markup,
        stores_covered: stores_done,
        duration_seconds: duration
    }

    tallow.log.info(
        "markup comparison done: {report.pairs_written} markups from {report.pairs_found} pairs "
        "across {report.stores_covered} stores. avg markup: {avg_markup:.1}%, max: {max_markup:.1}%"
    )

    Ok(report)
}

// ---------- Pair-finding query ----------

fn find_markup_pairs(store_id: String) -> Result<[]MarkupPair> {
    // Join: canonical_product → raw_store_sku (shipt) on canonical match
    //      → price_observation (direct scraper) for in-store price
    //
    // We match on canonical_id which the canonical_matcher already
    // linked between direct scraper SKUs and Shipt-discovered SKUs.
    // Only include pairs where both observations are ≤ 7 days old.
    let rows = tallow.db.query(
        "WITH latest_in_store AS (
            SELECT DISTINCT ON (canonical_id, store_id)
                canonical_id,
                store_id,
                price_cents,
                observed_at
            FROM price_observation
            WHERE store_id = $1
              AND observed_at >= NOW() - INTERVAL '7 days'
            ORDER BY canonical_id, store_id, observed_at DESC
        ),
        shipt_prices AS (
            SELECT
                cm.canonical_id,
                rss.store_id,
                rss.delivery_price_cents,
                rss.discovered_at
            FROM raw_store_sku rss
            JOIN canonical_match cm ON cm.raw_sku_id = rss.external_id
                                   AND cm.store_id = rss.store_id
            WHERE rss.source = 'shipt'
              AND rss.store_id = $1
              AND rss.delivery_price_cents IS NOT NULL
              AND rss.discovered_at >= NOW() - INTERVAL '7 days'
        )
        SELECT
            lis.canonical_id,
            lis.store_id,
            lis.price_cents AS in_store_price_cents,
            lis.observed_at AS in_store_observed_at,
            sp.delivery_price_cents,
            sp.discovered_at AS delivery_observed_at
        FROM latest_in_store lis
        JOIN shipt_prices sp ON sp.canonical_id = lis.canonical_id
                            AND sp.store_id = lis.store_id
        WHERE lis.price_cents > 0
          AND sp.delivery_price_cents > 0",
        [store_id]
    )?

    Ok(rows.map { row ->
        MarkupPair {
            canonical_id:         row.get("canonical_id"),
            store_id:             row.get("store_id"),
            in_store_price_cents: row.get("in_store_price_cents"),
            in_store_observed_at: row.get("in_store_observed_at"),
            delivery_price_cents: row.get("delivery_price_cents"),
            delivery_observed_at: row.get("delivery_observed_at")
        }
    })
}

// ---------- DB write ----------

fn db_insert_markup(pair: MarkupPair) -> Result<()> {
    tallow.db.execute(
        "INSERT INTO delivery_markup
         (canonical_id, store_id, platform,
          in_store_price_cents, delivery_price_cents,
          in_store_observed_at, delivery_observed_at)
         VALUES ($1, $2, 'shipt', $3, $4, $5, $6)",
        [pair.canonical_id, pair.store_id,
         pair.in_store_price_cents, pair.delivery_price_cents,
         pair.in_store_observed_at, pair.delivery_observed_at]
    )?
    Ok(())
}

// ---------- Main ----------

fn main() -> Result<()> {
    tallow.log.info("=== Shipt markup comparison ===")
    let report = compare_markups()?

    // Print a summary table for operator visibility
    tallow.log.info("")
    tallow.log.info("--- 7-day average markup by store ---")
    let avg_rows = tallow.db.query(
        "SELECT store_id, platform, avg_markup_pct, median_markup_pct,
                max_markup_pct, sample_count
         FROM delivery_markup_7d_avg
         WHERE platform = 'shipt'
         ORDER BY avg_markup_pct DESC",
        []
    )?

    for row in avg_rows {
        tallow.log.info("  {row.get::<String>(\"store_id\")}: "
            "avg {row.get::<f64>(\"avg_markup_pct\")}% "
            "median {row.get::<f64>(\"median_markup_pct\")}% "
            "max {row.get::<f64>(\"max_markup_pct\")}% "
            "({row.get::<i64>(\"sample_count\")} samples)")
    }

    tallow.log.info("")
    tallow.log.info("=== Done. {report.pairs_written} markup records written. ===")
    Ok(())
}
