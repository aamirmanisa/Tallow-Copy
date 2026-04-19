use sqlx_core::query::query;
use crate::state::PgPool;

pub async fn run_migrations(pool: &PgPool) -> anyhow::Result<()> {
    query("SELECT 1").execute(pool).await?;
    Ok(())
}
