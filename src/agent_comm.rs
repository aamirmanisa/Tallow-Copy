//! Agent Communication — encrypted channel messaging for inter-agent communication.
//!
//! Provides:
//! - `ChannelInner` — buffered, encrypted message store for typed channels
//! - `encrypt_channel_message` / `decrypt_channel_message` — SHA-256 CTR-mode + MAC
//! - `generate_channel_secret` — 32-byte random shared secret for in-process channels
//! - `same_trust_group` — determines if two agents share a trust group
//! - `value_to_channel_bytes` / `channel_bytes_to_value` — Value serialization for transport
//!
//! Wire format: nonce (12 bytes) || ciphertext || MAC tag (32 bytes)

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use sha2::{Digest, Sha256};

/// Minimum encrypted message size: 12 (nonce) + 0 (ciphertext) + 32 (MAC) = 44 bytes.
const MIN_ENCRYPTED_LEN: usize = 44;

// ── ChannelInner ────────────────────────────────────────────────────────────

/// Buffered encrypted channel for inter-agent message passing.
///
/// Messages are serialized to JSON bytes, encrypted with the channel's shared secret,
/// then stored in the buffer. On receive, they are decrypted and deserialized back.
pub struct ChannelInner {
    /// Encrypted message bytes (FIFO queue).
    pub buffer: VecDeque<Vec<u8>>,
    /// Maximum buffered messages (default 256).
    pub capacity: usize,
    /// Whether the channel has been closed.
    pub closed: bool,
    /// 32-byte shared secret derived from ML-KEM key exchange (or random for in-process).
    pub shared_secret: Vec<u8>,
    /// Trust group: None = default group, Some(name) = explicit group.
    pub trust_group: Option<String>,
    /// Total messages sent through this channel (for audit).
    pub message_count: u64,
}

/// Reference-counted channel handle for sharing between sender and receiver.
pub type ChannelRef = Rc<RefCell<ChannelInner>>;

impl ChannelInner {
    /// Create a new channel with the given capacity, shared secret, and trust group.
    pub fn new(capacity: usize, shared_secret: Vec<u8>, trust_group: Option<String>) -> Self {
        Self {
            buffer: VecDeque::new(),
            capacity,
            closed: false,
            shared_secret,
            trust_group,
            message_count: 0,
        }
    }

    /// Returns true if the buffer is at capacity.
    pub fn is_full(&self) -> bool {
        self.buffer.len() >= self.capacity
    }

    /// Returns true if the buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Close the channel. Future sends will fail; buffered messages can still be received.
    pub fn close(&mut self) {
        self.closed = true;
    }
}

// ── Channel Secret Generation ───────────────────────────────────────────────

/// Generate a 32-byte random shared secret for in-process channel encryption.
///
/// For the interpreter (single-process, sequential), both sender and receiver share
/// the same `ChannelInner` via `Rc<RefCell>`, so a simple random secret suffices.
/// The ML-KEM key exchange path is available for future cross-process/network channels.
pub fn generate_channel_secret() -> Vec<u8> {
    use rand::Rng;
    let mut secret = vec![0u8; 32];
    rand::rng().fill(&mut secret[..]);
    secret
}

// ── Trust Group Logic ───────────────────────────────────────────────────────

/// Determine if two agents share the same trust group.
///
/// - Both `None` (default group) → same group
/// - Both `Some` with matching names → same group
/// - Mixed or mismatched → different groups
pub fn same_trust_group(group_a: &Option<String>, group_b: &Option<String>) -> bool {
    match (group_a, group_b) {
        (Some(a), Some(b)) => a == b,
        (None, None) => true,
        _ => false,
    }
}

// ── Value Serialization for Channels ────────────────────────────────────────

/// Serialize an interpreter Value to JSON bytes for channel transport.
///
/// Supports: Int, Float, String, Bool, Nil, Array, Struct.
/// Other variants return an error.
pub fn value_to_channel_bytes(val: &crate::interp::Value) -> Result<Vec<u8>, String> {
    let json_val = value_to_json(val)?;
    serde_json::to_vec(&json_val).map_err(|e| format!("JSON serialization failed: {e}"))
}

/// Deserialize JSON bytes back into an interpreter Value.
pub fn channel_bytes_to_value(bytes: &[u8]) -> Result<crate::interp::Value, String> {
    let json_val: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|e| format!("JSON deserialization failed: {e}"))?;
    json_to_value(&json_val)
}

/// Convert interpreter Value → serde_json::Value.
fn value_to_json(val: &crate::interp::Value) -> Result<serde_json::Value, String> {
    use crate::interp::Value;

    match val {
        Value::Int(n) => Ok(serde_json::Value::Number(
            serde_json::Number::from(*n as i64),
        )),
        Value::Float(f) => serde_json::Number::from_f64(*f)
            .map(serde_json::Value::Number)
            .ok_or_else(|| "cannot serialize NaN/Infinity float".to_string()),
        Value::String(s) => Ok(serde_json::Value::String(s.clone())),
        Value::Bool(b) => Ok(serde_json::Value::Bool(*b)),
        Value::Nil => Ok(serde_json::Value::Null),
        Value::Array(items) => {
            let arr: Result<Vec<serde_json::Value>, String> =
                items.iter().map(value_to_json).collect();
            Ok(serde_json::Value::Array(arr?))
        }
        Value::Struct { name, fields } => {
            let mut map = serde_json::Map::new();
            map.insert(
                "__type".to_string(),
                serde_json::Value::String(name.clone()),
            );
            for (k, v) in fields {
                map.insert(k.clone(), value_to_json(v)?);
            }
            Ok(serde_json::Value::Object(map))
        }
        _ => Err(format!(
            "unsupported type for channel: {}",
            std::mem::discriminant(val).hash_code()
        )),
    }
}

/// Helper trait for discriminant display.
trait HashCode {
    fn hash_code(&self) -> &'static str;
}

impl HashCode for std::mem::Discriminant<crate::interp::Value> {
    fn hash_code(&self) -> &'static str {
        // We just need a label for error messages
        "non-serializable variant"
    }
}

/// Convert serde_json::Value → interpreter Value.
fn json_to_value(json: &serde_json::Value) -> Result<crate::interp::Value, String> {
    use crate::interp::Value;

    match json {
        serde_json::Value::Null => Ok(Value::Nil),
        serde_json::Value::Bool(b) => Ok(Value::Bool(*b)),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(Value::Int(i as i128))
            } else if let Some(f) = n.as_f64() {
                Ok(Value::Float(f))
            } else {
                Err("unsupported JSON number".to_string())
            }
        }
        serde_json::Value::String(s) => Ok(Value::String(s.clone())),
        serde_json::Value::Array(arr) => {
            let items: Result<Vec<Value>, String> = arr.iter().map(json_to_value).collect();
            Ok(Value::Array(items?))
        }
        serde_json::Value::Object(map) => {
            if let Some(serde_json::Value::String(type_name)) = map.get("__type") {
                // Reconstruct a struct
                let fields: Result<Vec<(String, Value)>, String> = map
                    .iter()
                    .filter(|(k, _)| k.as_str() != "__type")
                    .map(|(k, v)| Ok((k.clone(), json_to_value(v)?)))
                    .collect();
                Ok(Value::Struct {
                    name: type_name.clone(),
                    fields: fields?,
                })
            } else {
                // Generic object → struct with name "Object"
                let fields: Result<Vec<(String, Value)>, String> = map
                    .iter()
                    .map(|(k, v)| Ok((k.clone(), json_to_value(v)?)))
                    .collect();
                Ok(Value::Struct {
                    name: "Object".to_string(),
                    fields: fields?,
                })
            }
        }
    }
}

// ── Encryption Helpers ──────────────────────────────────────────────────────

/// Derive a 256-bit key from a shared secret using SHA-256.
fn derive_key(shared_secret: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(shared_secret);
    let result = hasher.finalize();
    let mut key = [0u8; 32];
    key.copy_from_slice(&result);
    key
}

/// Generate a keystream block: SHA256(key || nonce || counter).
fn keystream_block(key: &[u8; 32], nonce: &[u8; 12], counter: u64) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(key);
    hasher.update(nonce);
    hasher.update(counter.to_le_bytes());
    let result = hasher.finalize();
    let mut block = [0u8; 32];
    block.copy_from_slice(&result);
    block
}

/// XOR plaintext/ciphertext with CTR-mode keystream.
fn ctr_xor(data: &[u8], key: &[u8; 32], nonce: &[u8; 12]) -> Vec<u8> {
    let mut output = Vec::with_capacity(data.len());
    let mut counter = 0u64;
    let mut offset = 0;
    while offset < data.len() {
        let block = keystream_block(key, nonce, counter);
        let chunk_len = (data.len() - offset).min(32);
        for i in 0..chunk_len {
            output.push(data[offset + i] ^ block[i]);
        }
        offset += chunk_len;
        counter += 1;
    }
    output
}

/// Compute MAC: SHA256(key || nonce || ciphertext).
fn compute_mac(key: &[u8; 32], nonce: &[u8; 12], ciphertext: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(key);
    hasher.update(nonce);
    hasher.update(ciphertext);
    hasher.finalize().into()
}

/// Encrypt a channel message with a shared secret.
///
/// Output format: `nonce (12) || ciphertext || mac (32)`
///
/// Uses:
/// - SHA256(shared_secret) for key derivation
/// - Random 12-byte nonce
/// - CTR-mode XOR with SHA256(key || nonce || counter) keystream
/// - SHA256(key || nonce || ciphertext) as authentication tag
pub fn encrypt_channel_message(plaintext: &[u8], shared_secret: &[u8]) -> Result<Vec<u8>, String> {
    use rand::Rng;

    let key = derive_key(shared_secret);

    // Generate random 12-byte nonce
    let mut nonce = [0u8; 12];
    rand::rng().fill(&mut nonce);

    // Encrypt with CTR mode
    let ciphertext = ctr_xor(plaintext, &key, &nonce);

    // Compute MAC
    let mac = compute_mac(&key, &nonce, &ciphertext);

    // Assemble: nonce || ciphertext || mac
    let mut output = Vec::with_capacity(12 + ciphertext.len() + 32);
    output.extend_from_slice(&nonce);
    output.extend_from_slice(&ciphertext);
    output.extend_from_slice(&mac);

    Ok(output)
}

/// Decrypt a channel message with a shared secret.
///
/// Expects format: `nonce (12) || ciphertext || mac (32)`
///
/// Verifies MAC with constant-time comparison before decrypting.
pub fn decrypt_channel_message(data: &[u8], shared_secret: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < MIN_ENCRYPTED_LEN {
        return Err("encrypted data too short".to_string());
    }

    let key = derive_key(shared_secret);

    let nonce: [u8; 12] = data[..12]
        .try_into()
        .map_err(|_| "invalid nonce".to_string())?;
    let mac_start = data.len() - 32;
    let stored_mac = &data[mac_start..];
    let ciphertext = &data[12..mac_start];

    // Verify MAC
    let computed_mac = compute_mac(&key, &nonce, ciphertext);

    // Constant-time comparison
    let mut diff = 0u8;
    for (a, b) in stored_mac.iter().zip(computed_mac.iter()) {
        diff |= a ^ b;
    }
    if diff != 0 {
        return Err("MAC verification failed: wrong key or corrupted data".to_string());
    }

    // Decrypt with CTR mode
    Ok(ctr_xor(ciphertext, &key, &nonce))
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ── Encryption Tests (existing) ─────────────────────────────────────

    #[test]
    fn encrypt_decrypt_round_trip() {
        let secret = b"my_shared_secret_key_1234567890";
        let plaintext = b"hello from agent A to agent B";
        let encrypted = encrypt_channel_message(plaintext, secret).unwrap();
        let decrypted = decrypt_channel_message(&encrypted, secret).unwrap();
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn wrong_key_fails_decryption() {
        let secret1 = b"correct_secret_key_aaaaaaaaaaa";
        let secret2 = b"wrong_secret_key_bbbbbbbbbbbbb";
        let plaintext = b"sensitive data";
        let encrypted = encrypt_channel_message(plaintext, secret1).unwrap();
        let result = decrypt_channel_message(&encrypted, secret2);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("MAC verification failed"));
    }

    #[test]
    fn tampered_ciphertext_fails_mac() {
        let secret = b"my_shared_secret_key_1234567890";
        let plaintext = b"important message";
        let mut encrypted = encrypt_channel_message(plaintext, secret).unwrap();
        // Tamper with a ciphertext byte (between nonce and MAC)
        if encrypted.len() > 20 {
            encrypted[15] ^= 0xFF;
        }
        let result = decrypt_channel_message(&encrypted, secret);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("MAC verification failed"));
    }

    #[test]
    fn empty_plaintext_round_trip() {
        let secret = b"empty_test_secret_key_abcdefgh";
        let plaintext = b"";
        let encrypted = encrypt_channel_message(plaintext, secret).unwrap();
        // Should be exactly 12 (nonce) + 0 (ciphertext) + 32 (mac) = 44 bytes
        assert_eq!(encrypted.len(), 44);
        let decrypted = decrypt_channel_message(&encrypted, secret).unwrap();
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn large_payload_round_trip() {
        let secret = b"large_payload_secret_key_123456";
        // 2KB payload
        let plaintext: Vec<u8> = (0..2048).map(|i| (i % 256) as u8).collect();
        let encrypted = encrypt_channel_message(&plaintext, secret).unwrap();
        let decrypted = decrypt_channel_message(&encrypted, secret).unwrap();
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn too_short_data_returns_error() {
        let secret = b"some_secret";
        let short_data = vec![0u8; 20]; // Less than 44 bytes
        let result = decrypt_channel_message(&short_data, secret);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("too short"));
    }

    #[test]
    fn different_encryptions_produce_different_ciphertext() {
        let secret = b"nonce_uniqueness_test_secret_key";
        let plaintext = b"same message twice";
        let enc1 = encrypt_channel_message(plaintext, secret).unwrap();
        let enc2 = encrypt_channel_message(plaintext, secret).unwrap();
        // Different nonces should produce different ciphertext
        assert_ne!(enc1, enc2);
        // But both decrypt to same plaintext
        assert_eq!(
            decrypt_channel_message(&enc1, secret).unwrap(),
            decrypt_channel_message(&enc2, secret).unwrap()
        );
    }

    // ── ChannelInner Tests ──────────────────────────────────────────────

    #[test]
    fn channel_inner_new_creates_empty() {
        let ch = ChannelInner::new(256, vec![0u8; 32], None);
        assert_eq!(ch.capacity, 256);
        assert!(ch.is_empty());
        assert!(!ch.is_full());
        assert!(!ch.closed);
        assert_eq!(ch.message_count, 0);
        assert_eq!(ch.trust_group, None);
    }

    #[test]
    fn channel_inner_is_full_at_capacity() {
        let mut ch = ChannelInner::new(3, vec![0u8; 32], None);
        assert!(!ch.is_full());
        ch.buffer.push_back(vec![1]);
        ch.buffer.push_back(vec![2]);
        assert!(!ch.is_full());
        ch.buffer.push_back(vec![3]);
        assert!(ch.is_full());
    }

    #[test]
    fn channel_inner_is_empty_after_drain() {
        let mut ch = ChannelInner::new(256, vec![0u8; 32], None);
        assert!(ch.is_empty());
        ch.buffer.push_back(vec![1]);
        assert!(!ch.is_empty());
        ch.buffer.pop_front();
        assert!(ch.is_empty());
    }

    #[test]
    fn channel_inner_close_sets_flag() {
        let mut ch = ChannelInner::new(256, vec![0u8; 32], None);
        assert!(!ch.closed);
        ch.close();
        assert!(ch.closed);
    }

    #[test]
    fn channel_inner_with_trust_group() {
        let ch = ChannelInner::new(
            128,
            vec![0u8; 32],
            Some("research-team".to_string()),
        );
        assert_eq!(ch.trust_group, Some("research-team".to_string()));
    }

    // ── Trust Group Tests ───────────────────────────────────────────────

    #[test]
    fn same_trust_group_both_none() {
        assert!(same_trust_group(&None, &None));
    }

    #[test]
    fn same_trust_group_matching_names() {
        let a = Some("team-alpha".to_string());
        let b = Some("team-alpha".to_string());
        assert!(same_trust_group(&a, &b));
    }

    #[test]
    fn same_trust_group_different_names() {
        let a = Some("team-alpha".to_string());
        let b = Some("team-beta".to_string());
        assert!(!same_trust_group(&a, &b));
    }

    #[test]
    fn same_trust_group_mixed_none_some() {
        let a = None;
        let b = Some("team-alpha".to_string());
        assert!(!same_trust_group(&a, &b));
        assert!(!same_trust_group(&b, &a));
    }

    // ── Channel Secret Tests ────────────────────────────────────────────

    #[test]
    fn generate_channel_secret_returns_32_bytes() {
        let secret = generate_channel_secret();
        assert_eq!(secret.len(), 32);
    }

    #[test]
    fn generate_channel_secret_unique() {
        let s1 = generate_channel_secret();
        let s2 = generate_channel_secret();
        assert_ne!(s1, s2, "two generated secrets should differ");
    }

    // ── Value Serialization Tests ───────────────────────────────────────

    #[test]
    fn value_round_trip_int() {
        use crate::interp::Value;
        let val = Value::Int(42);
        let bytes = value_to_channel_bytes(&val).unwrap();
        let restored = channel_bytes_to_value(&bytes).unwrap();
        match restored {
            Value::Int(n) => assert_eq!(n, 42),
            other => panic!("expected Int, got: {other:?}"),
        }
    }

    #[test]
    fn value_round_trip_string() {
        use crate::interp::Value;
        let val = Value::String("hello channel".to_string());
        let bytes = value_to_channel_bytes(&val).unwrap();
        let restored = channel_bytes_to_value(&bytes).unwrap();
        match restored {
            Value::String(s) => assert_eq!(s, "hello channel"),
            other => panic!("expected String, got: {other:?}"),
        }
    }

    #[test]
    fn value_round_trip_bool() {
        use crate::interp::Value;
        let val = Value::Bool(true);
        let bytes = value_to_channel_bytes(&val).unwrap();
        let restored = channel_bytes_to_value(&bytes).unwrap();
        match restored {
            Value::Bool(b) => assert!(b),
            other => panic!("expected Bool, got: {other:?}"),
        }
    }

    #[test]
    fn value_round_trip_nil() {
        use crate::interp::Value;
        let val = Value::Nil;
        let bytes = value_to_channel_bytes(&val).unwrap();
        let restored = channel_bytes_to_value(&bytes).unwrap();
        assert!(matches!(restored, Value::Nil));
    }

    #[test]
    fn value_round_trip_float() {
        use crate::interp::Value;
        let val = Value::Float(3.14);
        let bytes = value_to_channel_bytes(&val).unwrap();
        let restored = channel_bytes_to_value(&bytes).unwrap();
        match restored {
            Value::Float(f) => assert!((f - 3.14).abs() < 1e-10),
            other => panic!("expected Float, got: {other:?}"),
        }
    }

    #[test]
    fn value_round_trip_array() {
        use crate::interp::Value;
        let val = Value::Array(vec![
            Value::Int(1),
            Value::String("two".to_string()),
            Value::Bool(false),
        ]);
        let bytes = value_to_channel_bytes(&val).unwrap();
        let restored = channel_bytes_to_value(&bytes).unwrap();
        match restored {
            Value::Array(items) => {
                assert_eq!(items.len(), 3);
                assert!(matches!(items[0], Value::Int(1)));
                assert!(matches!(&items[1], Value::String(s) if s == "two"));
                assert!(matches!(items[2], Value::Bool(false)));
            }
            other => panic!("expected Array, got: {other:?}"),
        }
    }

    #[test]
    fn value_round_trip_struct() {
        use crate::interp::Value;
        let val = Value::Struct {
            name: "Price".to_string(),
            fields: vec![
                ("value".to_string(), Value::Float(29.99)),
                ("currency".to_string(), Value::String("USD".to_string())),
            ],
        };
        let bytes = value_to_channel_bytes(&val).unwrap();
        let restored = channel_bytes_to_value(&bytes).unwrap();
        match restored {
            Value::Struct { name, fields } => {
                assert_eq!(name, "Price");
                assert!(fields.iter().any(|(k, _)| k == "value"));
                assert!(fields.iter().any(|(k, _)| k == "currency"));
            }
            other => panic!("expected Struct, got: {other:?}"),
        }
    }

    // ── Encrypt+Decrypt through channel (end-to-end) ────────────────────

    #[test]
    fn channel_encrypt_decrypt_round_trip_value() {
        use crate::interp::Value;
        let secret = generate_channel_secret();
        let val = Value::String("secret message through channel".to_string());

        // Serialize
        let json_bytes = value_to_channel_bytes(&val).unwrap();
        // Encrypt
        let encrypted = encrypt_channel_message(&json_bytes, &secret).unwrap();
        // Verify encrypted bytes differ from plaintext
        assert_ne!(encrypted, json_bytes, "encrypted should differ from raw JSON");
        // Decrypt
        let decrypted = decrypt_channel_message(&encrypted, &secret).unwrap();
        // Deserialize
        let restored = channel_bytes_to_value(&decrypted).unwrap();

        match restored {
            Value::String(s) => assert_eq!(s, "secret message through channel"),
            other => panic!("expected String, got: {other:?}"),
        }
    }
}
