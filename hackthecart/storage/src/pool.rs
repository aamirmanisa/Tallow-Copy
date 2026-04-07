use crate::error::{Result, StorageError};
use sqlx::postgres::{PgPool, PgPoolOptions};
use std::time::Duration;

pub struct Database {
    pub pool: PgPool,
}

pub async fn create_pool(database_url: &str) -> Result<Database> {
    let pool = PgPoolOptions::new()
        .max_connections(20)
        .min_connections(2)
        .acquire_timeout(Duration::from_secs(10))
        .idle_timeout(Duration::from_secs(600))
        .connect(database_url)
        .await
        .map_err(StorageError::Sqlx)?;

    Ok(Database { pool })
}

impl Database {
    pub async fn health_check(&self) -> Result<()> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }
}
