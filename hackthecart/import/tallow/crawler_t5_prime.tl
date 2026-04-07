// hackthecart/import/tallow/crawler_t5_prime.tl
// T5 On-demand prime: reads from `prime_queue` table, processes FIFO.
// Spec: W5-T6.
//
// Invoked by the Axum /api/v1/prime/:id route via Postgres LISTEN/NOTIFY
// on channel `prime_queue_new`. Each row is crawled within a 15-second
// budget to match the API's response deadline.

import price_crawler_common

@legal(
    basis:         .public_data,
    purpose:       "on-demand price refresh requested by client",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    90.days,
    robots_txt:    .respect,
    rate_limit:    4.per_second
)
fn main() -> Result<()> {
    tallow.log.info("crawler-t5-prime listening on prime_queue_new")
    let listener = tallow.db.listen("prime_queue_new")?

    loop {
        let notification = listener.recv()?
        let job_id = notification.payload

        let cell = db_load_prime_cell(job_id)?
        let started = tallow.time.now()

        match price_crawler_common.crawl_sku_cell(cell) {
            Ok(obs) -> {
                price_crawler_common.db_insert_observation(obs)?
                mark_prime_complete(job_id, obs.price_cents)?
                tallow.log.info("prime {job_id} complete in {tallow.time.now() - started}")
            }
            Err(e) -> {
                mark_prime_failed(job_id, "{e}")?
                tallow.log.warn("prime {job_id} failed: {e}")
            }
        }
    }
}

fn db_load_prime_cell(job_id: String) -> Result<SkuCell> {
    let row = tallow.db.query_one(
        "SELECT c.id, c.sku_id, c.store_id, c.domain, c.url, c.zip,
                c.selector_chain, 'prime' AS freshness_tier
         FROM prime_queue q
         JOIN price_cell_manifest c ON c.sku_id = q.equivalence_group_id
         WHERE q.job_id = $1 AND q.status = 'pending'",
        [job_id]
    )?
    Ok(row.to::<SkuCell>())
}

fn mark_prime_complete(job_id: String, price_cents: i64) -> Result<()> {
    tallow.db.execute(
        "UPDATE prime_queue
         SET status='complete', min_price_cents=$2, max_price_cents=$2, completed_at=NOW()
         WHERE job_id = $1",
        [job_id, price_cents]
    )?
    Ok(())
}

fn mark_prime_failed(job_id: String, error: String) -> Result<()> {
    tallow.db.execute(
        "UPDATE prime_queue
         SET status='failed', error=$2, completed_at=NOW()
         WHERE job_id = $1",
        [job_id, error]
    )?
    Ok(())
}
