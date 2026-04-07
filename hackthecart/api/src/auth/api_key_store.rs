//! Postgres-backed store for `api_keys`.
//!
//! Generates new keys (returning the full key exactly once), verifies
//! presented keys against stored SHA-256 hashes, and revokes keys. The
//! schema is defined in `hackthecart/schema/postgres/13_auth.sql`.

use sqlx::PgPool;
use uuid::Uuid;

use super::api_keys::KEY_PREFIX_LIVE;
use super::sessions::{generate_token, hash_token};

#[derive(Clone)]
pub struct ApiKeyStore {
    pool: PgPool,
}

impl ApiKeyStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Generate a new API key, store its hash, and return the
    /// `(full_key_shown_once, row_id)` tuple. The full key is the only place
    /// the caller can read the secret; only the hash is persisted.
    pub async fn create(
        &self,
        user_id: Uuid,
        name: String,
        tier: String,
        scopes: Vec<String>,
    ) -> anyhow::Result<(String, Uuid)> {
        let secret = generate_token();
        let full_key = format!("{}{}", KEY_PREFIX_LIVE, secret);
        let hash = hash_token(&full_key);
        let id = Uuid::new_v4();

        sqlx::query(
            r#"INSERT INTO api_keys (id, user_id, prefix, key_hash, name, tier, scopes)
               VALUES ($1, $2, $3, $4, $5, $6, $7)"#,
        )
        .bind(id)
        .bind(user_id)
        .bind(KEY_PREFIX_LIVE)
        .bind(&hash)
        .bind(&name)
        .bind(&tier)
        .bind(&scopes)
        .execute(&self.pool)
        .await?;

        Ok((full_key, id))
    }

    /// Verify a presented API key. Returns `(user_id, tier)` if the key is
    /// active (not revoked, not expired). Updates `last_used_at` in a
    /// detached task — fire and forget.
    pub async fn verify(&self, full_key: &str) -> Option<(Uuid, String)> {
        let hash = hash_token(full_key);

        let row: Option<(Uuid, String)> = sqlx::query_as(
            r#"SELECT user_id, tier
                 FROM api_keys
                WHERE key_hash = $1
                  AND revoked_at IS NULL
                  AND (expires_at IS NULL OR expires_at > NOW())"#,
        )
        .bind(&hash)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();

        if row.is_some() {
            let pool = self.pool.clone();
            let hash_clone = hash.clone();
            tokio::spawn(async move {
                let _ = sqlx::query("UPDATE api_keys SET last_used_at = NOW() WHERE key_hash = $1")
                    .bind(&hash_clone)
                    .execute(&pool)
                    .await;
            });
        }

        row
    }

    pub async fn revoke(&self, id: Uuid) -> anyhow::Result<()> {
        sqlx::query("UPDATE api_keys SET revoked_at = NOW() WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
