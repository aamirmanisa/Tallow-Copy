use crate::error::Result;
use crate::pool::Database;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub email: String,
    pub display_name: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub struct UserStore<'a> {
    db: &'a Database,
}

impl<'a> UserStore<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    pub async fn get_by_id(&self, id: Uuid) -> Result<Option<UserRow>> {
        let row = sqlx::query_as::<_, UserRow>(
            r#"SELECT id, email, display_name, created_at FROM users WHERE id = $1"#,
        )
        .bind(id)
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(row)
    }

    pub async fn get_by_email(&self, email: &str) -> Result<Option<UserRow>> {
        let row = sqlx::query_as::<_, UserRow>(
            r#"SELECT id, email, display_name, created_at FROM users WHERE email = $1"#,
        )
        .bind(email)
        .fetch_optional(&self.db.pool)
        .await?;
        Ok(row)
    }

    pub async fn find_or_create_by_email(&self, email: &str) -> Result<UserRow> {
        if let Some(u) = self.get_by_email(email).await? {
            return Ok(u);
        }
        let row = sqlx::query_as::<_, UserRow>(
            r#"INSERT INTO users (id, email, display_name, created_at)
               VALUES ($1, $2, NULL, NOW())
               ON CONFLICT (email) DO UPDATE SET email = EXCLUDED.email
               RETURNING id, email, display_name, created_at"#,
        )
        .bind(Uuid::new_v4())
        .bind(email)
        .fetch_one(&self.db.pool)
        .await?;
        Ok(row)
    }

    pub async fn delete(&self, id: Uuid) -> Result<()> {
        sqlx::query(r#"DELETE FROM users WHERE id = $1"#)
            .bind(id)
            .execute(&self.db.pool)
            .await?;
        Ok(())
    }
}
