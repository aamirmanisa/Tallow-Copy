//! POST /api/v1/prime/:id — on-demand fresh price observation (T5 tier).
//!
//! Spec: docs/superpowers/plans/2026-04-06-hackthecart-search-engine.md (W3-T8).
//!
//! Flow:
//! 1. Enqueue a high-priority scrape job into `prime_queue` (Postgres LISTEN/NOTIFY).
//! 2. Hold the HTTP request up to 15 seconds polling the queue for completion.
//! 3. If the T5 crawler (see Wave 5) completes the scrape in time, return
//!    `status = "fresh"` with the refreshed price range.
//! 4. Otherwise return `status = "stale"` with the last-known price range
//!    from the equivalence_group view and `priming_in_background = true`.
//!
//! Rate limiting is applied at the router layer (30 primes/hour/IP via
//! tower_governor in `lib.rs`).
//!
//! NOTE: `prime_queue` is the T5 queue table owned by Wave 5. Until that
//! migration lands and the T5 crawler is wired up, this handler returns
//! an HTTP 202 Accepted with `priming_in_background = true` and no fresh
//! observation — the contract for clients is preserved. Once the queue
//! table exists, swap the stub block for the real enqueue + poll loop
//! shown in the TODO comment below.

use std::sync::Arc;
use std::time::Duration;

use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

/// Maximum time the handler will hold a client request waiting for the
/// T5 crawler to produce a fresh observation.
const PRIME_WAIT_BUDGET: Duration = Duration::from_secs(15);

#[derive(Debug, Serialize)]
pub struct PrimeResponse {
    pub equivalence_group_id: String,
    pub status: String,
    pub freshly_observed: bool,
    pub min_price_cents: Option<i64>,
    pub max_price_cents: Option<i64>,
    pub priming_in_background: bool,
    pub wait_budget_ms: u64,
}

pub async fn prime(
    State(_state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    if id.trim().is_empty() {
        return Err(ApiError::BadRequest("missing equivalence_group_id".into()));
    }

    // TODO(W5 coordination): replace this stub block with the real enqueue
    // and poll loop once the `prime_queue` table and T5 crawler exist:
    //
    //     let pool = state.pool.as_ref().ok_or_else(|| {
    //         ApiError::Internal(anyhow::anyhow!("database unavailable"))
    //     })?;
    //     let job_id = uuid::Uuid::new_v4();
    //     sqlx::query(
    //         "INSERT INTO prime_queue (job_id, equivalence_group_id, priority,
    //          enqueued_at, status) VALUES ($1, $2, 'T5', NOW(), 'pending')",
    //     )
    //     .bind(job_id)
    //     .bind(&id)
    //     .execute(pool)
    //     .await
    //     .map_err(|e| ApiError::Internal(anyhow::anyhow!("queue enqueue: {}", e)))?;
    //
    //     let deadline = tokio::time::Instant::now() + PRIME_WAIT_BUDGET;
    //     let mut fresh = false;
    //     let mut latest: Option<(i64, i64)> = None;
    //     while tokio::time::Instant::now() < deadline {
    //         let row: Option<(String, Option<i64>, Option<i64>)> = sqlx::query_as(
    //             "SELECT status, min_price_cents, max_price_cents
    //              FROM prime_queue WHERE job_id = $1",
    //         )
    //         .bind(job_id)
    //         .fetch_optional(pool)
    //         .await
    //         .map_err(|e| ApiError::Internal(anyhow::anyhow!("queue poll: {}", e)))?;
    //         if let Some((status, lo, hi)) = row {
    //             if status == "complete" {
    //                 fresh = true;
    //                 latest = Some((lo.unwrap_or(0), hi.unwrap_or(0)));
    //                 break;
    //             }
    //         }
    //         tokio::time::sleep(Duration::from_millis(250)).await;
    //     }
    //     if !fresh {
    //         let fallback: Option<(i64, i64)> = sqlx::query_as(
    //             "SELECT min_price_cents, max_price_cents
    //              FROM equivalence_group_view WHERE id = $1",
    //         )
    //         .bind(&id)
    //         .fetch_optional(pool)
    //         .await
    //         .ok()
    //         .flatten();
    //         latest = fallback;
    //     }

    // Stub: accept the request, tell the client the prime is running in
    // the background, and return 202 Accepted. The response shape matches
    // the final contract so the frontend doesn't need conditional handling.
    let body = Json(PrimeResponse {
        equivalence_group_id: id,
        status: "stale".into(),
        freshly_observed: false,
        min_price_cents: None,
        max_price_cents: None,
        priming_in_background: true,
        wait_budget_ms: PRIME_WAIT_BUDGET.as_millis() as u64,
    });
    Ok((StatusCode::ACCEPTED, body).into_response())
}
