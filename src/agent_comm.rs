//! Agent Communication — encrypted channel messaging for inter-agent communication.
//!
//! Provides encrypt/decrypt helpers for channel messages between agents.
//! Uses the same SHA-256 CTR-mode + MAC pattern as browser session encryption
//! (see `src/browser/session.rs`).
//!
//! Wire format: nonce (12 bytes) || ciphertext || MAC tag (32 bytes)

use sha2::{Digest, Sha256};

/// Minimum encrypted message size: 12 (nonce) + 0 (ciphertext) + 32 (MAC) = 44 bytes.
const MIN_ENCRYPTED_LEN: usize = 44;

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
}
