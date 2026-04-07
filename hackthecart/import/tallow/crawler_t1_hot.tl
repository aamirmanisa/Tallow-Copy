// hackthecart/import/tallow/crawler_t1_hot.tl
// T1 Hot tier: hourly crawl of top 500 SKU cells. Spec: W5-T2.
//
// Invoked by systemd timer `crawler-t1.timer` at the top of every hour.
// Uses a 1000-IP pool with io_uring backend, io-bound concurrency ≈ 50.
// Rate-limited to 2 req/sec/domain per @legal annotation.

import price_crawler_common

@legal(
    basis:         .public_data,
    purpose:       "hourly price observation for T1 top-500 basket SKUs",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    90.days,
    robots_txt:    .respect,
    rate_limit:    2.per_second
)
fn main() -> Result<()> {
    tallow.log.info("crawler-t1-hot starting")
    let report = price_crawler_common.run_tier(
        tier:      "hot",
        pool_size: 1000,
        rate:      2.per_second
    )?
    tallow.log.info(
        "crawler-t1-hot finished: ok={report.cells_ok} fail={report.cells_failed} obs={report.observations}"
    )
    Ok(())
}
