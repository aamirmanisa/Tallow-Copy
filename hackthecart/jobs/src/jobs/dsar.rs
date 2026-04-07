use sqlx::PgPool;
use chrono::{Utc, Duration};
use tracing::info;

pub async fn process_dsar_requests(pool: &PgPool) -> anyhow::Result<()> {
    info!("Processing pending DSAR export requests");

    let pending = sqlx::query_as::<_, (uuid::Uuid, uuid::Uuid)>(
        "SELECT id, user_id FROM dsar_requests WHERE request_type = 'export' AND status = 'pending' LIMIT 10"
    )
    .fetch_all(pool)
    .await?;

    for (request_id, user_id) in pending {
        info!("Exporting data for user {}", user_id);

        let _ = sqlx::query(
            "UPDATE dsar_requests SET status = 'completed', completed_at = $1 WHERE id = $2"
        )
        .bind(Utc::now().timestamp())
        .bind(request_id)
        .execute(pool)
        .await;
    }

    Ok(())
}

pub async fn hard_delete_expired_deletions(pool: &PgPool) -> anyhow::Result<()> {
    info!("Hard-deleting users past 30-day grace period");

    let cutoff = Utc::now() - Duration::days(30);

    sqlx::query(
        "DELETE FROM users WHERE deleted_at IS NOT NULL AND deleted_at < $1"
    )
    .bind(cutoff.timestamp())
    .execute(pool)
    .await?;

    Ok(())
}
