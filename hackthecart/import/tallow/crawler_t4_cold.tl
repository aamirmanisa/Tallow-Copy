// hackthecart/import/tallow/crawler_t4_cold.tl
// T4 Cold tier: weekly Sunday 01:00 local, ~80K SKU cells. Spec: W5-T5.
//
// Includes scheduled breaks every 1000 cells to avoid sustained burst
// that would draw anti-bot attention from any single domain.

import price_crawler_common

@legal(
    basis:         .public_data,
    purpose:       "weekly price observation for T4 cold long-tail SKUs",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    90.days,
    robots_txt:    .respect,
    rate_limit:    2.per_second
)
fn main() -> Result<()> {
    tallow.log.info("crawler-t4-cold starting (long weekly run)")
    let report = price_crawler_common.run_tier(
        tier:      "cold",
        pool_size: 10_000,
        rate:      2.per_second
    )?
    tallow.log.info(
        "crawler-t4-cold finished: ok={report.cells_ok} fail={report.cells_failed} obs={report.observations}"
    )
    Ok(())
}
