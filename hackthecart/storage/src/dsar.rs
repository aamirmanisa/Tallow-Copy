use crate::error::Result;
use crate::pool::Database;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct DsarRequestRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub kind: String, // "access" | "delete" | "rectify" | "portability"
    pub status: String, // "pending" | "in_progress" | "completed" | "rejected"
    pub requested_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub notes: Option<String>,
}

pub struct DsarRequestStore<'a> {
    db: &'a Database,
}

impl<'a> DsarRequestStore<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub async fn create(&self, user_id: Uuid, kind: &str) -> Result<DsarRequestRow> {
        let row = sqlx::query_as::<_, DsarRequestRow>(
            r#"INSERT INTO dsar_requests
                  (id, user_id, kind, status, requested_at, completed_at, notes)
               VALUES ($1, $2, $3, 'pending', NOW(), NULL, NULL)
               RETURNING id, user_id, kind, status, requested_at, completed_at, notes"#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(kind)
        .fetch_one(&self.db.pool)
        .await?;
        Ok(row)
    }

    pub async fn get(&self, id: Uuid) -> Result<Option<DsarRequestRow>> {
        let row = sqlx::query_as::<_, DsarRequestRow>(
            r#"SELECT id, user_id, kind, status, requested_at, completed_at, notes
               FROM dsar_requests WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(row)
    }

    pub async fn list_for_user(&self, user_id: Uuid) -> Result<Vec<DsarRequestRow>> {
        let rows = sqlx::query_as::<_, DsarRequestRow>(
            r#"SELECT id, user_id, kind, status, requested_at, completed_at, notes
               FROM dsar_requests WHERE user_id = $1 ORDER BY requested_at DESC"#,
        )
        .bind(user_id)
        .fetch_all(&self.db.pool)
        .await?;
        Ok(rows)
    }

    pub async fn update_status(
        &self,
        id: Uuid,
        status: &str,
        notes: Option<&str>,
    ) -> Result<()> {
        let completed_at = if status == "completed" || status == "rejected" {
            Some(Utc::now())
        } else {
            None
        };
        sqlx::query(
            r#"UPDATE dsar_requests
               SET status = $1, notes = COALESCE($2, notes), completed_at = COALESCE($3, completed_at)
               WHERE id = $4"#,
        )
        .bind(status)
        .bind(notes)
        .bind(completed_at)
        .bind(id)
        .execute(&self.db.pool)
        .await?;
        Ok(())
    }
}
