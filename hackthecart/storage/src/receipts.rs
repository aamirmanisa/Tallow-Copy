use crate::error::Result;
use crate::pool::Database;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ReceiptRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub store_id: Option<i64>,
    pub total_cents: i64,
    pub currency: String,
    pub purchased_at: DateTime<Utc>,
    pub raw_ocr: Option<String>,
    pub parsed: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

pub struct ReceiptStore<'a> {
    db: &'a Database,
}

impl<'a> ReceiptStore<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub async fn create(
        &self,
        user_id: Uuid,
        store_id: Option<i64>,
        total_cents: i64,
        currency: &str,
        purchased_at: DateTime<Utc>,
        raw_ocr: Option<&str>,
        parsed: Option<&serde_json::Value>,
    ) -> Result<ReceiptRow> {
        let row = sqlx::query_as::<_, ReceiptRow>(
            r#"INSERT INTO receipts
                  (id, user_id, store_id, total_cents, currency, purchased_at, raw_ocr, parsed, created_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW())
               RETURNING id, user_id, store_id, total_cents, currency, purchased_at, raw_ocr, parsed, created_at"#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(store_id)
        .bind(total_cents)
        .bind(currency)
        .bind(purchased_at)
        .bind(raw_ocr)
        .bind(parsed)
        .fetch_one(&self.db.pool)
        .await?;
        Ok(row)
    }

    pub async fn get(&self, id: Uuid) -> Result<Option<ReceiptRow>> {
        let row = sqlx::query_as::<_, ReceiptRow>(
            r#"SELECT id, user_id, store_id, total_cents, currency, purchased_at, raw_ocr, parsed, created_at
               FROM receipts WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(row)
    }

    pub async fn list_for_user(&self, user_id: Uuid, limit: i64) -> Result<Vec<ReceiptRow>> {
        let rows = sqlx::query_as::<_, ReceiptRow>(
            r#"SELECT id, user_id, store_id, total_cents, currency, purchased_at, raw_ocr, parsed, created_at
               FROM receipts WHERE user_id = $1
               ORDER BY purchased_at DESC LIMIT $2"#,
        )
        .bind(user_id)
        .bind(limit)
        .fetch_all(&self.db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn delete(&self, id: Uuid, user_id: Uuid) -> Result<bool> {
        let res = sqlx::query(r#"DELETE FROM receipts WHERE id = $1 AND user_id = $2"#)
            .bind(id)
            .bind(user_id)
            .execute(&self.db.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }
}
