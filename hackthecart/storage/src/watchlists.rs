use crate::error::Result;
use crate::pool::Database;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct WatchlistRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub product_id: i64,
    pub target_price_cents: Option<i64>,
    pub created_at: DateTime<Utc>,
}

pub struct WatchlistStore<'a> {
    db: &'a Database,
}

impl<'a> WatchlistStore<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub async fn list_for_user(&self, user_id: Uuid) -> Result<Vec<WatchlistRow>> {
        let rows = sqlx::query_as::<_, WatchlistRow>(
            r#"SELECT id, user_id, product_id, target_price_cents, created_at
               FROM watchlists WHERE user_id = $1 ORDER BY created_at DESC"#,
        )
        .bind(user_id)
        .fetch_all(&self.db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn create(
        &self,
        user_id: Uuid,
        product_id: i64,
        target_price_cents: Option<i64>,
    ) -> Result<WatchlistRow> {
        let row = sqlx::query_as::<_, WatchlistRow>(
            r#"INSERT INTO watchlists (id, user_id, product_id, target_price_cents, created_at)
               VALUES ($1, $2, $3, $4, NOW())
               RETURNING id, user_id, product_id, target_price_cents, created_at"#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(product_id)
        .bind(target_price_cents)
        .fetch_one(&self.db.pool)
        .await?;
        Ok(row)
    }

    pub async fn delete(&self, id: Uuid, user_id: Uuid) -> Result<bool> {
        let res = sqlx::query(r#"DELETE FROM watchlists WHERE id = $1 AND user_id = $2"#)
            .bind(id)
            .bind(user_id)
            .execute(&self.db.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }
}
