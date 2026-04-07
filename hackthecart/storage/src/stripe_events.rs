use crate::error::Result;
use crate::pool::Database;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct StripeEventRow {
    pub event_id: String,
    pub event_type: String,
    pub payload: serde_json::Value,
    pub processed_at: DateTime<Utc>,
}

pub struct StripeEventStore<'a> {
    db: &'a Database,
}

impl<'a> StripeEventStore<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    /// Insert a Stripe event idempotently. Returns true if newly inserted,
    /// false if the event_id was already processed.
    pub async fn record(
        &self,
        event_id: &str,
        event_type: &str,
        payload: &serde_json::Value,
    ) -> Result<bool> {
        let res = sqlx::query(
            r#"INSERT INTO stripe_events (event_id, event_type, payload, processed_at)
               VALUES ($1, $2, $3, NOW())
               ON CONFLICT (event_id) DO NOTHING"#,
        )
        .bind(event_id)
        .bind(event_type)
        .bind(payload)
        .execute(&self.db.pool)
        .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn get(&self, event_id: &str) -> Result<Option<StripeEventRow>> {
        let row = sqlx::query_as::<_, StripeEventRow>(
            r#"SELECT event_id, event_type, payload, processed_at
               FROM stripe_events WHERE event_id = $1"#,
        )
        .bind(event_id)
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(row)
    }

    pub async fn exists(&self, event_id: &str) -> Result<bool> {
        let row: Option<(i32,)> = sqlx::query_as(
            r#"SELECT 1 FROM stripe_events WHERE event_id = $1"#,
        )
        .bind(event_id)
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(row.is_some())
    }
}
