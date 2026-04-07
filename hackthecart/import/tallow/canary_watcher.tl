// hackthecart/import/tallow/canary_watcher.tl
// Wraps the existing Rust canary.rs module (240 Houston canaries).
// Spec: W5-T7.
//
// Runs every 15 minutes via systemd timer `canary-watcher.timer`. For
// each canary, verifies the selector chain still returns the expected
// match. On drift, writes to the DLQ and the canary_alert Postgres
// table so operators get paged.

import tallow.db
import tallow.log
import tallow.time

@legal(
    basis:         .public_data,
    purpose:       "crawler drift detection via canonical canaries",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    30.days,
    robots_txt:    .respect,
    rate_limit:    1.per_second
)
fn main() -> Result<()> {
    let started_at = tallow.time.now()
    tallow.log.info("canary-watcher starting 240-canary sweep")

    // Dispatches to the Rust `src/browser/canary.rs` module via the
    // Tallow interpreter's hackthecart dispatch layer.
    let canaries = CanarySet.houston()
    var drifts: u32 = 0

    for canary in canaries {
        match canary.verify() {
            Ok(match_found) -> {
                if !match_found {
                    drifts = drifts + 1
                    record_drift(canary, "selector_returned_no_match")?
                }
            }
            Err(e) -> {
                drifts = drifts + 1
                record_drift(canary, "{e}")?
            }
        }
    }

    let duration = tallow.time.now() - started_at
    tallow.log.info(
        "canary-watcher finished: {canaries.len} checked, {drifts} drifts in {duration}"
    )

    if drifts > 0 {
        dlq.emit("canary_drift", {drift_count: drifts, timestamp: tallow.time.now()})?
    }

    Ok(())
}

fn record_drift(canary: Canary, reason: String) -> Result<()> {
    tallow.db.execute(
        "INSERT INTO canary_alert (canary_id, store_id, domain, reason, detected_at)
         VALUES ($1, $2, $3, $4, NOW())",
        [canary.id, canary.store_id, canary.domain, reason]
    )?
    tallow.log.warn("canary drift: id={canary.id} store={canary.store_id} reason={reason}")
    Ok(())
}
