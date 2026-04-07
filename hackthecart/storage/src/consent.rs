use crate::error::Result;
use crate::pool::Database;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ConsentLogRow {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub purpose: String,
    pub granted: bool,
    pub policy_version: String,
    pub ip_hash: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub struct ConsentLogStore<'a> {
    db: &'a Database,
}

impl<'a> ConsentLogStore<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub async fn record(
        &self,
        user_id: Option<Uuid>,
        purpose: &str,
        granted: bool,
        policy_version: &str,
        ip_hash: Option<&str>,
        user_agent: Option<&str>,
    ) -> Result<ConsentLogRow> {
        let row = sqlx::query_as::<_, ConsentLogRow>(
            r#"INSERT INTO consent_log
                  (id, user_id, purpose, granted, policy_version, ip_hash, user_agent, created_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
               RETURNING id, user_id, purpose, granted, policy_version, ip_hash, user_agent, created_at"#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(purpose)
        .bind(granted)
        .bind(policy_version)
        .bind(ip_hash)
        .bind(user_agent)
        .fetch_one(&self.db.pool)
        .await?;
        Ok(row)
    }

    pub async fn list_for_user(&self, user_id: Uuid) -> Result<Vec<ConsentLogRow>> {
        let rows = sqlx::query_as::<_, ConsentLogRow>(
            r#"SELECT id, user_id, purpose, granted, policy_version, ip_hash, user_agent, created_at
               FROM consent_log WHERE user_id = $1 ORDER BY created_at DESC"#,
        )
        .bind(user_id)
        .fetch_all(&self.db.pool)
        .await?;
        Ok(rows)
    }
}
