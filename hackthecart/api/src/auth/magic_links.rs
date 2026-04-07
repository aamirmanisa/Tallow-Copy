//! Magic link authentication.
//!
//! Generates short-lived signed tokens of the form `<payload>.<signature>`
//! where `payload` encodes the email and an expiry timestamp.

use chrono::{Duration, Utc};
use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

const DEFAULT_TTL_MINUTES: i64 = 15;

#[derive(Debug, thiserror::Error)]
pub enum MagicLinkError {
    #[error("malformed magic link token")]
    Malformed,
    #[error("magic link expired")]
    Expired,
    #[error("invalid signature")]
    BadSignature,
}

pub struct MagicLinkManager {
    secret: Vec<u8>,
    base_url: String,
    ttl: Duration,
}

impl MagicLinkManager {
    pub fn new(secret: impl Into<Vec<u8>>, base_url: impl Into<String>) -> Self {
        Self {
            secret: secret.into(),
            base_url: base_url.into(),
            ttl: Duration::minutes(DEFAULT_TTL_MINUTES),
        }
    }

    /// Build a `MagicLinkManager` using `SESSION_SIGNING_KEY` from the env,
    /// falling back to a random per-process key (with a warning) if missing.
    pub fn from_env(base_url: impl Into<String>) -> Self {
        let secret: Vec<u8> = match std::env::var("SESSION_SIGNING_KEY") {
            Ok(s) if !s.is_empty() => s.into_bytes(),
            _ => {
                if !cfg!(debug_assertions) {
                    panic!("SESSION_SIGNING_KEY must be set in release builds");
                }
                use rand::rngs::OsRng;
                use rand::RngCore;
                let mut bytes = [0u8; 32];
                OsRng.fill_bytes(&mut bytes);
                tracing::warn!(
                    "SESSION_SIGNING_KEY not set; using ephemeral random key. \
                     Magic links will be invalidated on restart."
                );
                bytes.to_vec()
            }
        };
        Self::new(secret, base_url)
    }

    pub fn with_ttl(mut self, ttl: Duration) -> Self {
        self.ttl = ttl;
        self
    }

    /// Build a verification URL containing a signed token for `email`.
    pub fn generate(&self, email: &str) -> String {
        let expires_at = (Utc::now() + self.ttl).timestamp();
        let payload = format!("{}|{}", email, expires_at);
        let payload_b64 = b64(payload.as_bytes());
        let sig = sign(&self.secret, payload_b64.as_bytes());
        let token = format!("{}.{}", payload_b64, sig);
        format!("{}/auth/magic-link/verify?token={}", self.base_url, token)
    }

    /// Verify a token, returning the email it was issued for.
    pub fn verify(&self, token: &str) -> Result<String, MagicLinkError> {
        let (payload_b64, sig) = token.split_once('.').ok_or(MagicLinkError::Malformed)?;
        let expected = sign(&self.secret, payload_b64.as_bytes());
        if !constant_time_eq(expected.as_bytes(), sig.as_bytes()) {
            return Err(MagicLinkError::BadSignature);
        }
        let payload_bytes = b64_decode(payload_b64).ok_or(MagicLinkError::Malformed)?;
        let payload = String::from_utf8(payload_bytes).map_err(|_| MagicLinkError::Malformed)?;
        let (email, exp_str) = payload.split_once('|').ok_or(MagicLinkError::Malformed)?;
        let exp: i64 = exp_str.parse().map_err(|_| MagicLinkError::Malformed)?;
        if Utc::now().timestamp() > exp {
            return Err(MagicLinkError::Expired);
        }
        Ok(email.to_string())
    }
}

fn sign(secret: &[u8], data: &[u8]) -> String {
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC accepts any key length");
    mac.update(data);
    let bytes = mac.finalize().into_bytes();
    let mut s = String::with_capacity(64);
    for b in bytes.iter() {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

fn b64(input: &[u8]) -> String {
    const ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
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

fn b64_decode(input: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'-' => Some(62),
            b'_' => Some(63),
            _ => None,
        }
    }
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let v0 = val(chunk[0])?;
        let v1 = val(chunk[1])?;
        let v2 = chunk.get(2).copied().and_then(val);
        let v3 = chunk.get(3).copied().and_then(val);
        let n = ((v0 as u32) << 18)
            | ((v1 as u32) << 12)
            | ((v2.unwrap_or(0) as u32) << 6)
            | (v3.unwrap_or(0) as u32);
        out.push((n >> 16) as u8);
        if v2.is_some() {
            out.push((n >> 8) as u8);
        }
        if v3.is_some() {
            out.push(n as u8);
        }
    }
    Some(out)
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
    fn round_trip() {
        let mgr = MagicLinkManager::new(b"secret".to_vec(), "https://hackthecart.app");
        let url = mgr.generate("user@example.com");
        let token = url.split("token=").nth(1).unwrap();
        let email = mgr.verify(token).unwrap();
        assert_eq!(email, "user@example.com");
    }
}
