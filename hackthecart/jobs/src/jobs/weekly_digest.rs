use sqlx::PgPool;
use tracing::info;

pub async fn send_weekly_digest(_pool: &PgPool) -> anyhow::Result<()> {
    info!("Sending weekly digest emails");
    Ok(())
}
