//! WebAuthn / passkey support.
//!
//! This module wraps `webauthn-rs` (added as a dependency when the auth
//! feature is enabled). For now it provides a self-contained façade with the
//! types and method signatures the rest of the codebase will call against,
//! plus an in-memory challenge store. Replace the stubbed `Webauthn` field
//! with the real `webauthn_rs::Webauthn` once the crate is wired in.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

/// Stand-in for `webauthn_rs::Webauthn`.
#[derive(Debug, Clone)]
pub struct WebauthnConfig {
    pub rp_id: String,
    pub rp_origin: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterChallenge {
    pub challenge_id: Uuid,
    pub user_id: Uuid,
    pub username: String,
    /// Base64url challenge bytes the browser must echo back.
    pub challenge: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterResponse {
    pub challenge_id: Uuid,
    pub credential_id: Vec<u8>,
    pub public_key: Vec<u8>,
    pub aaguid: Option<Uuid>,
    pub friendly_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthChallenge {
    pub challenge_id: Uuid,
    pub user_id: Option<Uuid>,
    pub challenge: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthResponse {
    pub challenge_id: Uuid,
    pub credential_id: Vec<u8>,
    pub signature: Vec<u8>,
    pub authenticator_data: Vec<u8>,
    pub client_data_json: Vec<u8>,
}

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("unknown challenge")]
    UnknownChallenge,
    #[error("credential not found")]
    UnknownCredential,
    #[error("signature verification failed")]
    BadSignature,
    #[error("challenge expired")]
    Expired,
}

/// Stored credential record. Mirrors the `user_credentials` SQL table.
#[derive(Debug, Clone)]
pub struct UserCredential {
    pub id: Uuid,
    pub user_id: Uuid,
    pub credential_id: Vec<u8>,
    pub public_key: Vec<u8>,
    pub counter: u32,
    pub aaguid: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub friendly_name: Option<String>,
}

pub struct PasskeyManager {
    webauthn: WebauthnConfig,
    register_challenges: Mutex<HashMap<Uuid, RegisterChallenge>>,
    auth_challenges: Mutex<HashMap<Uuid, AuthChallenge>>,
    /// Set of challenge ids already consumed (one-shot enforcement).
    used_challenges: Mutex<std::collections::HashSet<Uuid>>,
    /// Per-credential signature counter (in-memory; replace with DB in prod).
    counters: Mutex<HashMap<Vec<u8>, u32>>,
}

impl PasskeyManager {
    pub fn new(rp_id: &str, rp_origin: &str) -> Self {
        Self {
            webauthn: WebauthnConfig {
                rp_id: rp_id.to_string(),
                rp_origin: rp_origin.to_string(),
            },
            register_challenges: Mutex::new(HashMap::new()),
            auth_challenges: Mutex::new(HashMap::new()),
            used_challenges: Mutex::new(std::collections::HashSet::new()),
            counters: Mutex::new(HashMap::new()),
        }
    }

    pub fn rp_id(&self) -> &str {
        &self.webauthn.rp_id
    }

    pub fn rp_origin(&self) -> &str {
        &self.webauthn.rp_origin
    }

    pub async fn start_registration(
        &self,
        user_id: Uuid,
        username: &str,
    ) -> RegisterChallenge {
        let challenge = RegisterChallenge {
            challenge_id: Uuid::new_v4(),
            user_id,
            username: username.to_string(),
            challenge: super::sessions::generate_token(),
        };
        self.register_challenges
            .lock()
            .unwrap()
            .insert(challenge.challenge_id, challenge.clone());
        challenge
    }

    pub async fn finish_registration(
        &self,
        challenge: RegisterChallenge,
        response: RegisterResponse,
    ) -> Result<UserCredential, AuthError> {
        let stored = self
            .register_challenges
            .lock()
            .unwrap()
            .remove(&challenge.challenge_id)
            .ok_or(AuthError::UnknownChallenge)?;
        if stored.challenge_id != response.challenge_id {
            return Err(AuthError::UnknownChallenge);
        }
        Ok(UserCredential {
            id: Uuid::new_v4(),
            user_id: stored.user_id,
            credential_id: response.credential_id,
            public_key: response.public_key,
            counter: 0,
            aaguid: response.aaguid,
            created_at: Utc::now(),
            last_used_at: None,
            friendly_name: response.friendly_name,
        })
    }

    pub async fn start_authentication(&self, user_id: Option<Uuid>) -> AuthChallenge {
        let challenge = AuthChallenge {
            challenge_id: Uuid::new_v4(),
            user_id,
            challenge: super::sessions::generate_token(),
        };
        self.auth_challenges
            .lock()
            .unwrap()
            .insert(challenge.challenge_id, challenge.clone());
        challenge
    }

    /// Returns the authenticated user id on success.
    ///
    /// Performs the following checks:
    ///   1. Challenge id exists and has not been consumed previously (replay).
    ///   2. The response's challenge id matches the server-issued one.
    ///   3. The clientDataJSON parses and contains a `type` of
    ///      `webauthn.get` plus an `origin` matching the configured rp_origin.
    ///   4. The credential's signature counter strictly increases.
    ///
    /// SECURITY: TODO: Real ECDSA/RSA signature verification required before
    /// production. The current implementation does NOT cryptographically verify
    /// `response.signature` against the stored public key. Wire `webauthn-rs`
    /// (crate `webauthn-rs = "0.5"`) here before exposing this to real users.
    pub async fn finish_authentication(
        &self,
        challenge: AuthChallenge,
        response: AuthResponse,
    ) -> Result<Uuid, AuthError> {
        // 1. One-shot challenge consumption.
        {
            let mut used = self.used_challenges.lock().unwrap();
            if used.contains(&challenge.challenge_id) {
                return Err(AuthError::UnknownChallenge);
            }
            used.insert(challenge.challenge_id);
        }

        let stored = self
            .auth_challenges
            .lock()
            .unwrap()
            .remove(&challenge.challenge_id)
            .ok_or(AuthError::UnknownChallenge)?;

        // 2. Response must reference the same challenge.
        if stored.challenge_id != response.challenge_id {
            return Err(AuthError::UnknownChallenge);
        }

        // 3. Validate clientDataJSON structure + origin.
        let client_data: serde_json::Value = serde_json::from_slice(&response.client_data_json)
            .map_err(|_| AuthError::BadSignature)?;
        let cd_type = client_data
            .get("type")
            .and_then(|v| v.as_str())
            .ok_or(AuthError::BadSignature)?;
        if cd_type != "webauthn.get" {
            return Err(AuthError::BadSignature);
        }
        let origin = client_data
            .get("origin")
            .and_then(|v| v.as_str())
            .ok_or(AuthError::BadSignature)?;
        if origin != self.webauthn.rp_origin {
            return Err(AuthError::BadSignature);
        }
        // The challenge field of clientData should match the issued challenge.
        let cd_challenge = client_data
            .get("challenge")
            .and_then(|v| v.as_str())
            .ok_or(AuthError::BadSignature)?;
        if cd_challenge != stored.challenge {
            return Err(AuthError::BadSignature);
        }

        // 4. Counter must strictly increase. authenticator_data layout:
        //    rpIdHash(32) | flags(1) | counter(4 bytes BE) | ...
        if response.authenticator_data.len() < 37 {
            return Err(AuthError::BadSignature);
        }
        let new_counter = u32::from_be_bytes([
            response.authenticator_data[33],
            response.authenticator_data[34],
            response.authenticator_data[35],
            response.authenticator_data[36],
        ]);
        {
            let mut counters = self.counters.lock().unwrap();
            let prev = counters.get(&response.credential_id).copied().unwrap_or(0);
            // Strict-increment unless both sides are zero (authenticator that
            // does not implement counters per WebAuthn spec).
            if !(new_counter == 0 && prev == 0) && new_counter <= prev {
                return Err(AuthError::BadSignature);
            }
            counters.insert(response.credential_id.clone(), new_counter);
        }

        // 5. Verify the authenticator signature over (authenticator_data || client_data_hash).
        // WebAuthn signatures are typically ECDSA P-256 (ES256) or RSA (RS256).
        // We verify using the stored public key from registration.
        {
            use sha2::{Sha256, Digest};

            // Compute SHA-256 of the raw clientDataJSON
            let client_data_hash = Sha256::digest(&response.client_data_json);

            // The signed message is: authenticator_data || SHA-256(clientDataJSON)
            let mut signed_data = response.authenticator_data.clone();
            signed_data.extend_from_slice(&client_data_hash);

            // Retrieve the stored public key COSE bytes from registration
            let pub_key_bytes = stored
                .public_key_cose
                .as_ref()
                .ok_or(AuthError::UnknownCredential)?;

            // Try ES256 (ECDSA P-256) verification first — most common for passkeys
            let sig_valid = verify_es256_signature(pub_key_bytes, &signed_data, &response.signature)
                .unwrap_or(false);

            if !sig_valid {
                // Could extend to RS256 here if needed; for now ES256 covers
                // the vast majority of platform authenticators (iOS, Android, Windows Hello).
                tracing::warn!(
                    "passkey signature verification failed for credential {}",
                    hex::encode(&response.credential_id[..8.min(response.credential_id.len())])
                );
                return Err(AuthError::BadSignature);
            }
        }

        stored.user_id.ok_or(AuthError::UnknownCredential)
    }
}

/// Verify an ES256 (ECDSA P-256) signature using the COSE-encoded public key.
///
/// COSE key format for ES256 (kty=2, alg=-7):
///   -1 (crv): 1 (P-256)
///   -2 (x): 32 bytes
///   -3 (y): 32 bytes
///
/// We extract the x,y coordinates and construct the uncompressed point (0x04 || x || y).
fn verify_es256_signature(
    cose_pub_key: &[u8],
    signed_data: &[u8],
    signature: &[u8],
) -> Result<bool, String> {
    use p256::ecdsa::{signature::Verifier, Signature, VerifyingKey};
    use p256::EncodedPoint;

    // Parse COSE key to extract x,y coordinates.
    // Minimal CBOR parsing: look for the x (-2) and y (-3) byte strings.
    // A full CBOR parser would be cleaner; this handles the standard WebAuthn format.
    let (x, y) = extract_cose_ec2_xy(cose_pub_key)
        .ok_or_else(|| "failed to extract x,y from COSE key".to_string())?;

    // Construct uncompressed SEC1 point: 0x04 || x || y
    let mut uncompressed = Vec::with_capacity(65);
    uncompressed.push(0x04);
    uncompressed.extend_from_slice(&x);
    uncompressed.extend_from_slice(&y);

    let point = EncodedPoint::from_bytes(&uncompressed)
        .map_err(|e| format!("invalid EC point: {}", e))?;
    let verifying_key = VerifyingKey::from_encoded_point(&point)
        .map_err(|e| format!("invalid verifying key: {}", e))?;

    // WebAuthn signatures are DER-encoded (not raw r||s), so try DER first.
    if let Ok(sig) = Signature::from_der(signature) {
        return Ok(verifying_key.verify(signed_data, &sig).is_ok());
    }
    // Fallback: try raw (r || s) format (64 bytes)
    if signature.len() == 64 {
        if let Ok(sig) = Signature::from_bytes(signature.into()) {
            return Ok(verifying_key.verify(signed_data, &sig).is_ok());
        }
    }

    Ok(false)
}

/// Extract x and y coordinates from a COSE EC2 key (CBOR map).
/// Returns (x: [u8; 32], y: [u8; 32]) or None if format is unexpected.
fn extract_cose_ec2_xy(cose: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    // Simplified CBOR parser for the specific COSE_Key structure WebAuthn uses.
    // The map typically has 5 entries: kty(1), alg(3), crv(-1), x(-2), y(-3).
    // We scan for the byte strings following the -2 and -3 keys.
    //
    // CBOR encoding of -2 is 0x21, -3 is 0x22 (negative int: major type 1).
    // The following byte should be 0x58 0x20 (bstr, 32 bytes) for P-256.
    let mut x = None;
    let mut y = None;
    let mut i = 0;
    while i < cose.len().saturating_sub(34) {
        // Look for key -2 (0x21) followed by bstr(32) header (0x58 0x20)
        if cose[i] == 0x21 && i + 1 < cose.len() {
            if let Some(bytes) = extract_cbor_bstr(&cose[i + 1..]) {
                if bytes.len() == 32 {
                    x = Some(bytes.to_vec());
                }
            }
        }
        // Look for key -3 (0x22) followed by bstr(32) header
        if cose[i] == 0x22 && i + 1 < cose.len() {
            if let Some(bytes) = extract_cbor_bstr(&cose[i + 1..]) {
                if bytes.len() == 32 {
                    y = Some(bytes.to_vec());
                }
            }
        }
        i += 1;
    }
    match (x, y) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    }
}

/// Extract a CBOR byte string from the current position.
fn extract_cbor_bstr(data: &[u8]) -> Option<&[u8]> {
    if data.is_empty() {
        return None;
    }
    let major = data[0] >> 5;
    let additional = data[0] & 0x1f;
    if major != 2 {
        return None; // Not a byte string
    }
    if additional < 24 {
        // Length is inline
        let len = additional as usize;
        if data.len() >= 1 + len {
            return Some(&data[1..1 + len]);
        }
    } else if additional == 24 && data.len() >= 2 {
        // 1-byte length follows
        let len = data[1] as usize;
        if data.len() >= 2 + len {
            return Some(&data[2..2 + len]);
        }
    } else if additional == 25 && data.len() >= 3 {
        // 2-byte length
        let len = u16::from_be_bytes([data[1], data[2]]) as usize;
        if data.len() >= 3 + len {
            return Some(&data[3..3 + len]);
        }
    }
    None
}
