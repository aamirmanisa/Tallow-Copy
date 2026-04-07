//! API key authentication for B2B integrations.
//!
//! Keys look like `hackthecart_live_<32 random chars>`. The full key is shown
//! exactly once at creation time. Only the SHA-256 hash is stored.

use chrono::{DateTime, Utc};
use uuid::Uuid;

pub const KEY_PREFIX_LIVE: &str = "hackthecart_live_";
pub const KEY_PREFIX_TEST: &str = "hackthecart_test_";

#[derive(Debug, Clone)]
pub struct ApiKey {
    pub id: Uuid,
    pub user_id: Uuid,
    pub prefix: String,
    pub hash: String,
    pub name: String,
    pub tier: String,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
    pub scopes: Vec<String>,
}

impl ApiKey {
    /// Generate a new API key. Returns `(full_key_shown_to_user, stored_record)`.
    pub fn generate(user_id: Uuid, name: impl Into<String>, tier: impl Into<String>) -> (String, Self) {
        let secret = super::sessions::generate_token();
        let full = format!("{}{}", KEY_PREFIX_LIVE, secret);
        let hash = super::sessions::hash_token(&full);
        let key = ApiKey {
            id: Uuid::new_v4(),
            user_id,
            prefix: KEY_PREFIX_LIVE.to_string(),
            hash,
            name: name.into(),
            tier: tier.into(),
            created_at: Utc::now(),
            last_used_at: None,
            expires_at: None,
            scopes: Vec::new(),
        };
        (full, key)
    }

    /// Constant-time verification of a full key against a stored hash.
    pub fn verify(full_key: &str, stored_hash: &str) -> bool {
        let computed = super::sessions::hash_token(full_key);
        constant_time_eq(computed.as_bytes(), stored_hash.as_bytes())
    }

    pub fn is_expired(&self) -> bool {
        matches!(self.expires_at, Some(exp) if exp < Utc::now())
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_and_verify() {
        let (full, stored) = ApiKey::generate(Uuid::new_v4(), "ci", "pro");
        assert!(full.starts_with(KEY_PREFIX_LIVE));
        assert!(ApiKey::verify(&full, &stored.hash));
        assert!(!ApiKey::verify("hackthecart_live_wrong", &stored.hash));
    }
}
