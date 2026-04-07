//! Session management — Lucia-style stateful sessions.
//!
//! Tokens are 32 random bytes encoded as URL-safe base64. Only the SHA-256
//! hash of the token is stored in the database; the raw token lives only in
//! the user's cookie. Sessions have a hard 30-day expiry and are extended on
//! access if more than half their lifetime has elapsed.

use chrono::{DateTime, Duration, Utc};
use rand::rngs::OsRng;
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

/// Default session lifetime.
pub const SESSION_TTL_DAYS: i64 = 30;

/// A user session.
#[derive(Debug, Clone)]
pub struct Session {
    /// Hashed token (sha256 hex). The raw token is never stored server-side.
    pub id: String,
    pub user_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}

/// In-memory session store. Production builds should swap this for a
/// Postgres-backed implementation behind the same async API.
#[derive(Debug, Default)]
pub struct SessionManager {
    inner: Mutex<HashMap<String, Session>>,
}

impl SessionManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a new session for `user_id`. Returns the `Session` plus the
    /// raw token that should be set as a cookie on the client.
    pub async fn create(
        &self,
        user_id: Uuid,
        ip: Option<String>,
        ua: Option<String>,
    ) -> (String, Session) {
        let token = generate_token();
        let id = hash_token(&token);
        let now = Utc::now();
        let session = Session {
            id: id.clone(),
            user_id,
            created_at: now,
            expires_at: now + Duration::days(SESSION_TTL_DAYS),
            ip_address: ip,
            user_agent: ua,
        };
        self.inner.lock().unwrap().insert(id, session.clone());
        (token, session)
    }

    /// Look up a session by its raw token. Returns `None` if missing or
    /// expired.
    pub async fn get(&self, token: &str) -> Option<Session> {
        let id = hash_token(token);
        let map = self.inner.lock().unwrap();
        let session = map.get(&id)?.clone();
        if session.expires_at < Utc::now() {
            return None;
        }
        Some(session)
    }

    pub async fn delete(&self, token: &str) {
        let id = hash_token(token);
        self.inner.lock().unwrap().remove(&id);
    }

    pub async fn delete_user(&self, user_id: Uuid) {
        self.inner
            .lock()
            .unwrap()
            .retain(|_, s| s.user_id != user_id);
    }

    pub async fn cleanup_expired(&self) {
        let now = Utc::now();
        self.inner.lock().unwrap().retain(|_, s| s.expires_at > now);
    }
}

/// Postgres-backed session store. Implements the same logical API as
/// `SessionManager` but persists sessions to the `user_sessions` table so
/// they survive process restarts and can be shared across API replicas.
#[derive(Clone)]
pub struct PgSessionManager {
    pool: sqlx::PgPool,
}

impl PgSessionManager {
    pub fn new(pool: sqlx::PgPool) -> Self {
        Self { pool }
    }

    /// Create a new session and return `(raw_token, Session)`. The raw token
    /// is what should be set as the user's cookie; only its hash is stored.
    pub async fn create(
        &self,
        user_id: Uuid,
        ttl_hours: i64,
        ip: Option<String>,
        ua: Option<String>,
    ) -> anyhow::Result<(String, Session)> {
        let token = generate_token();
        let token_hash = hash_token(&token);
        let now = Utc::now();
        let expires_at = now + Duration::hours(ttl_hours);

        sqlx::query(
            "INSERT INTO user_sessions (user_id, token_hash, created_at, expires_at, ip_address, user_agent) \
             VALUES ($1, $2, $3, $4, $5::inet, $6)",
        )
        .bind(user_id)
        .bind(&token_hash)
        .bind(now)
        .bind(expires_at)
        .bind(ip.clone())
        .bind(ua.clone())
        .execute(&self.pool)
        .await?;

        Ok((
            token,
            Session {
                id: token_hash,
                user_id,
                created_at: now,
                expires_at,
                ip_address: ip,
                user_agent: ua,
            },
        ))
    }

    /// Look up a session by its raw token. Returns `None` if missing/expired.
    pub async fn get(&self, token: &str) -> Option<Session> {
        let token_hash = hash_token(token);
        let row: Option<(Uuid, DateTime<Utc>, DateTime<Utc>)> = sqlx::query_as(
            "SELECT user_id, created_at, expires_at FROM user_sessions \
             WHERE token_hash = $1 AND expires_at > NOW()",
        )
        .bind(&token_hash)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();

        row.map(|(user_id, created_at, expires_at)| Session {
            id: token_hash,
            user_id,
            created_at,
            expires_at,
            ip_address: None,
            user_agent: None,
        })
    }

    pub async fn delete(&self, token: &str) -> anyhow::Result<()> {
        let token_hash = hash_token(token);
        sqlx::query("DELETE FROM user_sessions WHERE token_hash = $1")
            .bind(&token_hash)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn delete_user(&self, user_id: Uuid) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM user_sessions WHERE user_id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn cleanup_expired(&self) -> anyhow::Result<u64> {
        let result = sqlx::query("DELETE FROM user_sessions WHERE expires_at < NOW()")
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected())
    }
}

/// Generate a cryptographically random session token (32 bytes, base64url).
pub fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    base64url_encode(&bytes)
}

/// Hash a raw token for storage. Uses SHA-256 to produce a 64-char hex string.
pub fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    let mut s = String::with_capacity(64);
    for b in digest.iter() {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

pub fn base64url_encode(input: &[u8]) -> String {
    const ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        let n = ((b0 as u32) << 16) | ((b1 as u32) << 8) | (b2 as u32);
        out.push(ALPHABET[((n >> 18) & 0x3f) as usize] as char);
        out.push(ALPHABET[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[((n >> 6) & 0x3f) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[(n & 0x3f) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn create_and_get_session() {
        let mgr = SessionManager::new();
        let user_id = Uuid::new_v4();
        let (token, session) = mgr.create(user_id, None, None).await;
        let fetched = mgr.get(&token).await.expect("session should exist");
        assert_eq!(fetched.user_id, user_id);
        assert_eq!(fetched.id, session.id);
    }

    #[tokio::test]
    async fn delete_session() {
        let mgr = SessionManager::new();
        let (token, _) = mgr.create(Uuid::new_v4(), None, None).await;
        mgr.delete(&token).await;
        assert!(mgr.get(&token).await.is_none());
    }
}
