// hackthecart/import/tallow/crawler_t2_warm.tl
// T2 Warm tier: every 6 hours, ~5K SKU cells. Spec: W5-T3.

import price_crawler_common

@legal(
    basis:         .public_data,
    purpose:       "6-hourly price observation for T2 warm frequent-buy SKUs",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    90.days,
    robots_txt:    .respect,
    rate_limit:    2.per_second
)
fn main() -> Result<()> {
    tallow.log.info("crawler-t2-warm starting")
    let report = price_crawler_common.run_tier(
        tier:      "warm",
        pool_size: 2000,
        rate:      2.per_second
    )?
    tallow.log.info(
        "crawler-t2-warm finished: ok={report.cells_ok} fail={report.cells_failed} obs={report.observations}"
    )
    Ok(())
}
