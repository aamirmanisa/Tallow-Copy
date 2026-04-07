use crate::error::Result;
use crate::pool::Database;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct SessionRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub token_hash: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

pub struct SessionStore<'a> {
    db: &'a Database,
}

impl<'a> SessionStore<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub async fn create(
        &self,
        user_id: Uuid,
        token_hash: String,
        ttl_hours: i64,
    ) -> Result<SessionRow> {
        let expires_at = Utc::now() + Duration::hours(ttl_hours);
        let row = sqlx::query_as::<_, SessionRow>(
            r#"INSERT INTO sessions (id, user_id, token_hash, created_at, expires_at)
               VALUES ($1, $2, $3, NOW(), $4)
               RETURNING id, user_id, token_hash, created_at, expires_at"#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(token_hash)
        .bind(expires_at)
        .fetch_one(&self.db.pool)
        .await?;
        Ok(row)
    }

    pub async fn get(&self, token_hash: &str) -> Result<Option<SessionRow>> {
        let row = sqlx::query_as::<_, SessionRow>(
            r#"SELECT id, user_id, token_hash, created_at, expires_at
               FROM sessions
               WHERE token_hash = $1 AND expires_at > NOW()"#,
        )
        .bind(token_hash)
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(row)
    }

    pub async fn delete(&self, token_hash: &str) -> Result<()> {
        sqlx::query(r#"DELETE FROM sessions WHERE token_hash = $1"#)
            .bind(token_hash)
            .execute(&self.db.pool)
            .await?;
        Ok(())
    }

    pub async fn delete_user(&self, user_id: Uuid) -> Result<()> {
        sqlx::query(r#"DELETE FROM sessions WHERE user_id = $1"#)
            .bind(user_id)
            .execute(&self.db.pool)
            .await?;
        Ok(())
    }

    pub async fn cleanup_expired(&self) -> Result<u64> {
        let res = sqlx::query(r#"DELETE FROM sessions WHERE expires_at <= NOW()"#)
            .execute(&self.db.pool)
            .await?;
        Ok(res.rows_affected())
    }
}
