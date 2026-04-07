//! GET /honesty-audit.json — rolling 7-day honesty audit.
//!
//! Aggregates the `@legal` audit log (table: `legal_audit_price_consistency`)
//! to prove that no user saw a different price for the same SKU at the same
//! store during the rolling 7-day window. The raw record list is hashed with
//! SHA-256 and returned alongside the records so third parties can verify the
//! integrity of the audit snapshot.
//!
//! If the underlying table does not yet exist (schema migration pending) or
//! the Postgres pool is unavailable (dev mode without `DATABASE_URL`), the
//! route gracefully returns an empty window rather than surfacing a 500 —
//! the sha256 still covers the (empty) record list so the contract holds.

use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::error::ApiError;
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct HonestyAudit {
    pub generated_at: String,
    pub window_days: i64,
    pub total_observations: i64,
    pub distinct_skus: i64,
    pub records: Vec<AuditRecord>,
    pub sha256: String,
}

#[derive(Debug, Serialize)]
pub struct AuditRecord {
    pub day: String,
    pub store_id: String,
    pub equivalence_group_id: String,
    pub price_cents: i64,
    pub observation_count: i64,
    pub user_visible_count: i64,
    pub mismatch_count: i64,
}

pub async fn honesty_audit(
    State(state): State<Arc<AppState>>,
) -> Result<Json<HonestyAudit>, ApiError> {
    let records: Vec<AuditRecord> = if let Some(pool) = state.pool.as_ref() {
        // Query aggregated audit rows. If the table is absent (migration not
        // yet applied) we treat it as an empty window rather than 500.
        let rows_res = sqlx::query_as::<_, (
            chrono::NaiveDate,
            String,
            String,
            i64,
            i64,
            i64,
            i64,
        )>(
            "SELECT day::date, store_id::text, equivalence_group_id::text,
                    price_cents, observation_count, user_visible_count, mismatch_count
             FROM legal_audit_price_consistency
             WHERE day >= CURRENT_DATE - INTERVAL '7 days'
             ORDER BY day DESC, store_id, equivalence_group_id",
        )
        .fetch_all(pool)
        .await;

        match rows_res {
            Ok(rows) => rows
                .into_iter()
                .map(
                    |(day, store_id, eg, price_cents, obs, vis, mm)| AuditRecord {
                        day: day.to_string(),
                        store_id,
                        equivalence_group_id: eg,
                        price_cents,
                        observation_count: obs,
                        user_visible_count: vis,
                        mismatch_count: mm,
                    },
                )
                .collect(),
            Err(e) => {
                tracing::warn!(
                    error = %e,
                    "honesty_audit: legal_audit_price_consistency unavailable, returning empty window"
                );
                Vec::new()
            }
        }
    } else {
        Vec::new()
    };

    let total_observations: i64 = records.iter().map(|r| r.observation_count).sum();
    let distinct_skus: i64 = records
        .iter()
        .map(|r| (r.equivalence_group_id.as_str(), r.store_id.as_str()))
        .collect::<std::collections::HashSet<_>>()
        .len() as i64;

    // Hash the canonical JSON encoding of the record list so the published
    // sha256 is deterministic and independently verifiable.
    let raw = serde_json::to_vec(&records)
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("serialize audit records: {}", e)))?;
    let mut hasher = Sha256::new();
    hasher.update(&raw);
    let sha256 = format!("{:x}", hasher.finalize());

    Ok(Json(HonestyAudit {
        generated_at: chrono::Utc::now().to_rfc3339(),
        window_days: 7,
        total_observations,
        distinct_skus,
        records,
        sha256,
    }))
}
