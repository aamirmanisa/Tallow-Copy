use anyhow::Result;
use sqlx::PgPool;
use tracing::{info, warn};

pub struct Tail {
    pub pool: PgPool,
    pub slot: String,
}

impl Tail {
    pub fn new(pool: PgPool, slot: String) -> Self {
        Self { pool, slot }
    }

    pub async fn ensure_slot(&self) -> Result<()> {
        let exists: Option<(String,)> = sqlx::query_as(
            "SELECT slot_name FROM pg_replication_slots WHERE slot_name = $1",
        )
        .bind(&self.slot)
        .fetch_optional(&self.pool)
        .await?;
        if exists.is_none() {
            warn!("creating logical replication slot {}", self.slot);
            sqlx::query("SELECT pg_create_logical_replication_slot($1, 'pgoutput')")
                .bind(&self.slot)
                .execute(&self.pool)
                .await?;
        } else {
            info!("slot {} already exists", self.slot);
        }
        Ok(())
    }

    pub async fn poll_changes(&self) -> Result<Vec<ChangeRow>> {
        let rows: Vec<ChangeRow> = sqlx::query_as(
            "SELECT equivalence_group_id::text, updated_at FROM equivalence_group
             WHERE updated_at > COALESCE(
               (SELECT last_seen FROM indexer_watermark WHERE slot = $1), to_timestamp(0))
             ORDER BY updated_at ASC LIMIT 1000",
        )
        .bind(&self.slot)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows)
    }

    pub async fn advance_watermark(&self, ts: chrono::DateTime<chrono::Utc>) -> Result<()> {
        sqlx::query(
            "INSERT INTO indexer_watermark (slot, last_seen) VALUES ($1, $2)
             ON CONFLICT (slot) DO UPDATE SET last_seen = EXCLUDED.last_seen",
        )
        .bind(&self.slot)
        .bind(ts)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

#[derive(sqlx::FromRow, Debug, Clone)]
pub struct ChangeRow {
    pub equivalence_group_id: String,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}
