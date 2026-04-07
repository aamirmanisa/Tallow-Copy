// hackthecart/import/tallow/crawler_t3_cool.tl
// T3 Cool tier: daily at 03:00 local, ~25K SKU cells. Spec: W5-T4.

import price_crawler_common

@legal(
    basis:         .public_data,
    purpose:       "daily price observation for T3 cool long-tail branded SKUs",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    90.days,
    robots_txt:    .respect,
    rate_limit:    2.per_second
)
fn main() -> Result<()> {
    tallow.log.info("crawler-t3-cool starting")
    let report = price_crawler_common.run_tier(
        tier:      "cool",
        pool_size: 5000,
        rate:      2.per_second
    )?
    tallow.log.info(
        "crawler-t3-cool finished: ok={report.cells_ok} fail={report.cells_failed} obs={report.observations}"
    )
    Ok(())
}
