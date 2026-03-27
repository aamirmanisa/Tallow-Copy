//! Post-Quantum Hybrid Encryption -- ML-KEM-768 + AES-256-GCM double encryption.
//! Even if AES is broken by quantum computers, ML-KEM protects the data.
//! Even if ML-KEM has an unknown flaw, AES still protects.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

/// The double-encrypted blob produced by PQC hybrid encryption.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PQCEncryptedBlob {
    /// Hex-encoded 12-byte AES-256-GCM nonce.
    pub classical_nonce: String,
    /// Hex-encoded ML-KEM-768 ciphertext (encapsulated key).
    pub pqc_ciphertext: String,
    /// Hex-encoded ML-KEM-768 encapsulation (public) key.
    pub pqc_encapsulation_key: String,
    /// Hex-encoded double-encrypted payload.
    pub encrypted_data: String,
    /// Format version.
    pub version: u8,
}

/// ML-KEM-768 key pair in hex-encoded form.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PQCKeyPair {
    /// Hex-encoded encapsulation (public) key.
    pub encapsulation_key: String,
    /// Hex-encoded decapsulation (private) key.
    pub decapsulation_key: String,
}

/// Algorithm strength information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PQCInfo {
    pub classical_algo: String,
    pub classical_bits: u32,
    pub pqc_algo: String,
    pub pqc_level: u32,
    pub combined_security: String,
    pub nist_compliant: bool,
}

// ---------------------------------------------------------------------------
// Hex helpers (no external hex crate -- matches codebase convention)
// ---------------------------------------------------------------------------

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    if s.len() % 2 != 0 {
        return Err("pqc: hex string must have even length".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&s[i..i + 2], 16)
                .map_err(|e| format!("pqc: invalid hex at offset {i}: {e}"))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Key derivation (mirrors db.rs)
// ---------------------------------------------------------------------------

/// Derive a 32-byte key from `password` + `salt` using Argon2id.
fn derive_key(password: &str, salt: &[u8]) -> Result<[u8; 32], String> {
    use argon2::{Algorithm, Argon2, Params, Version};

    let params = Params::new(65536, 3, 4, Some(32))
        .map_err(|e| format!("pqc: invalid argon2 params: {e}"))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    let mut key = [0u8; 32];
    argon2
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| format!("pqc: key derivation failed: {e}"))?;
    Ok(key)
}

// ---------------------------------------------------------------------------
// AES-256-GCM helpers
// ---------------------------------------------------------------------------

fn aes_encrypt(key: &[u8; 32], nonce: &[u8; 12], plaintext: &[u8]) -> Result<Vec<u8>, String> {
    use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit, Nonce};

    let cipher = Aes256Gcm::new(aes_gcm::Key::<Aes256Gcm>::from_slice(key));
    let nonce = Nonce::from_slice(nonce);
    cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| format!("pqc: AES encryption failed: {e}"))
}

fn aes_decrypt(key: &[u8; 32], nonce: &[u8; 12], ciphertext: &[u8]) -> Result<Vec<u8>, String> {
    use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit, Nonce};

    let cipher = Aes256Gcm::new(aes_gcm::Key::<Aes256Gcm>::from_slice(key));
    let nonce = Nonce::from_slice(nonce);
    cipher
        .decrypt(nonce, ciphertext)
        .map_err(|e| format!("pqc: AES decryption failed (wrong password?): {e}"))
}

// ---------------------------------------------------------------------------
// XOR with BLAKE3-expanded key stream
// ---------------------------------------------------------------------------

/// XOR `data` with a BLAKE3-keyed stream derived from `shared_secret`.
/// Expands the 32-byte shared secret into an arbitrary-length key stream
/// by hashing successive counter blocks.
fn xor_with_blake3_stream(data: &[u8], shared_secret: &[u8]) -> Vec<u8> {
    let base_key = blake3::hash(shared_secret);
    let mut result = Vec::with_capacity(data.len());
    let mut offset = 0usize;

    while offset < data.len() {
        let counter = (offset / 32) as u64;
        let mut hasher = blake3::Hasher::new();
        hasher.update(base_key.as_bytes());
        hasher.update(&counter.to_le_bytes());
        let block = hasher.finalize();
        let block_bytes = block.as_bytes();

        let chunk_end = std::cmp::min(offset + 32, data.len());
        for i in offset..chunk_end {
            result.push(data[i] ^ block_bytes[i - offset]);
        }
        offset = chunk_end;
    }

    result
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Generate a new ML-KEM-768 key pair.
pub fn generate_pqc_keypair() -> Result<PQCKeyPair, String> {
    use ml_kem::{EncodedSizeUser, KemCore, MlKem768};

    let (dk, ek) = MlKem768::generate(&mut rand_core_06::OsRng);
    let ek_bytes: Vec<u8> = EncodedSizeUser::as_bytes(&ek).to_vec();
    let dk_bytes: Vec<u8> = EncodedSizeUser::as_bytes(&dk).to_vec();

    Ok(PQCKeyPair {
        encapsulation_key: hex_encode(&ek_bytes),
        decapsulation_key: hex_encode(&dk_bytes),
    })
}

/// Encrypt plaintext with PQC hybrid encryption (AES-256-GCM + ML-KEM-768).
///
/// Returns `(blob, decapsulation_key_hex)`. The caller must store the
/// decapsulation key securely -- it is required for decryption alongside
/// the password.
///
/// Process:
/// 1. Generate ephemeral ML-KEM-768 keypair
/// 2. Derive AES key from password via Argon2id (salt = BLAKE3(EK))
/// 3. AES-256-GCM encrypt the plaintext -> classical_ciphertext
/// 4. Encapsulate with EK -> (shared_secret, ciphertext)
/// 5. XOR classical_ciphertext with BLAKE3-expand(shared_secret) -> double_encrypted
pub fn pqc_hybrid_encrypt(
    plaintext: &[u8],
    password: &str,
) -> Result<(PQCEncryptedBlob, String), String> {
    use ml_kem::kem::Encapsulate;
    use ml_kem::{EncodedSizeUser, KemCore, MlKem768};
    use rand::RngCore;

    // 1. Generate ephemeral ML-KEM-768 keypair
    let (dk, ek) = MlKem768::generate(&mut rand_core_06::OsRng);
    let ek_bytes: Vec<u8> = EncodedSizeUser::as_bytes(&ek).to_vec();
    let dk_bytes: Vec<u8> = EncodedSizeUser::as_bytes(&dk).to_vec();

    // 2. Derive AES key -- salt is deterministically derived from EK (unique per blob)
    let salt_hash = blake3::hash(&ek_bytes);
    let salt = salt_hash.as_bytes();
    let aes_key = derive_key(password, salt)?;

    // 3. AES-256-GCM encrypt
    let mut nonce_bytes = [0u8; 12];
    rand::rng().fill_bytes(&mut nonce_bytes);
    let classical_ciphertext = aes_encrypt(&aes_key, &nonce_bytes, plaintext)?;

    // 4. Encapsulate
    let (ct, ss) = ek
        .encapsulate(&mut rand_core_06::OsRng)
        .map_err(|_| "pqc: ML-KEM-768 encapsulation failed".to_string())?;
    let ss_bytes: Vec<u8> = ss.into_iter().collect();
    let ct_bytes: Vec<u8> = ct.into_iter().collect();

    // 5. XOR with BLAKE3-expanded shared secret -> double encrypted
    let double_encrypted = xor_with_blake3_stream(&classical_ciphertext, &ss_bytes);

    let blob = PQCEncryptedBlob {
        classical_nonce: hex_encode(&nonce_bytes),
        pqc_ciphertext: hex_encode(&ct_bytes),
        pqc_encapsulation_key: hex_encode(&ek_bytes),
        encrypted_data: hex_encode(&double_encrypted),
        version: 1,
    };

    Ok((blob, hex_encode(&dk_bytes)))
}

/// Decrypt a PQC hybrid encrypted blob.
///
/// 1. Decapsulate ML-KEM ciphertext with decapsulation key -> shared_secret
/// 2. XOR double_encrypted with BLAKE3-expand(shared_secret) -> classical_ciphertext
/// 3. Derive AES key from password via Argon2id (salt = BLAKE3(EK))
/// 4. AES-256-GCM decrypt -> plaintext
pub fn pqc_hybrid_decrypt(
    blob: &PQCEncryptedBlob,
    password: &str,
    decapsulation_key: &str,
) -> Result<Vec<u8>, String> {
    use ml_kem::kem::{DecapsulationKey, Decapsulate};
    use ml_kem::{EncodedSizeUser, MlKem768Params};

    if blob.version != 1 {
        return Err(format!("pqc: unsupported blob version {}", blob.version));
    }

    // 1. Decapsulate ML-KEM
    let dk_bytes = hex_decode(decapsulation_key)?;
    let ct_bytes = hex_decode(&blob.pqc_ciphertext)?;

    let dk_encoded = ml_kem::array::Array::try_from(dk_bytes.as_slice()).map_err(|_| {
        format!(
            "pqc: invalid ML-KEM-768 decapsulation key size (got {})",
            dk_bytes.len()
        )
    })?;
    let dk = <DecapsulationKey<MlKem768Params> as EncodedSizeUser>::from_bytes(&dk_encoded);

    let ct_encoded = ml_kem::array::Array::try_from(ct_bytes.as_slice()).map_err(|_| {
        format!(
            "pqc: invalid ML-KEM-768 ciphertext size (got {})",
            ct_bytes.len()
        )
    })?;
    let ss = dk
        .decapsulate(&ct_encoded)
        .map_err(|_| "pqc: ML-KEM-768 decapsulation failed".to_string())?;
    let ss_bytes: Vec<u8> = ss.into_iter().collect();

    // 2. Reverse the XOR
    let double_encrypted = hex_decode(&blob.encrypted_data)?;
    let classical_ciphertext = xor_with_blake3_stream(&double_encrypted, &ss_bytes);

    // 3. Derive AES key -- salt from EK (same as encrypt)
    let ek_bytes = hex_decode(&blob.pqc_encapsulation_key)?;
    let salt_hash = blake3::hash(&ek_bytes);
    let salt = salt_hash.as_bytes();
    let aes_key = derive_key(password, salt)?;

    // 4. AES-256-GCM decrypt
    let nonce_bytes: [u8; 12] = {
        let nb = hex_decode(&blob.classical_nonce)?;
        nb.try_into()
            .map_err(|_| "pqc: invalid nonce length".to_string())?
    };

    aes_decrypt(&aes_key, &nonce_bytes, &classical_ciphertext)
}

/// Serialize a `VaultEntry` to JSON and PQC-hybrid-encrypt it.
///
/// Returns `(blob, decapsulation_key_hex)`.
pub fn encrypt_entry_pqc(
    entry: &super::entry::VaultEntry,
    password: &str,
) -> Result<(PQCEncryptedBlob, String), String> {
    let json = serde_json::to_vec(entry)
        .map_err(|e| format!("pqc: entry serialization failed: {e}"))?;
    pqc_hybrid_encrypt(&json, password)
}

/// PQC-hybrid-decrypt a blob and deserialize the resulting JSON into a `VaultEntry`.
pub fn decrypt_entry_pqc(
    blob: &PQCEncryptedBlob,
    password: &str,
    dk: &str,
) -> Result<super::entry::VaultEntry, String> {
    let plaintext = pqc_hybrid_decrypt(blob, password, dk)?;
    serde_json::from_slice(&plaintext)
        .map_err(|e| format!("pqc: entry deserialization failed: {e}"))
}

/// Return information about the PQC hybrid algorithms used.
pub fn pqc_strength_info() -> PQCInfo {
    PQCInfo {
        classical_algo: "AES-256-GCM".to_string(),
        classical_bits: 256,
        pqc_algo: "ML-KEM-768".to_string(),
        pqc_level: 3,
        combined_security: "Hybrid: AES-256 classical + NIST Level 3 post-quantum".to_string(),
        nist_compliant: true,
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::entry::VaultEntry;

    #[test]
    fn keygen_produces_valid_keypair() {
        let kp = generate_pqc_keypair().expect("keygen failed");
        // ML-KEM-768 encapsulation key = 1184 bytes = 2368 hex chars
        assert_eq!(kp.encapsulation_key.len(), 1184 * 2);
        // ML-KEM-768 decapsulation key = 2400 bytes = 4800 hex chars
        assert_eq!(kp.decapsulation_key.len(), 2400 * 2);
    }

    #[test]
    fn encrypt_decrypt_roundtrip() {
        let plaintext = b"The quick brown fox jumps over the lazy dog.";
        let password = "correct-horse-battery-staple";

        let (blob, dk) = pqc_hybrid_encrypt(plaintext, password).expect("encrypt failed");

        assert_eq!(blob.version, 1);
        assert!(!blob.encrypted_data.is_empty());
        assert!(!blob.pqc_ciphertext.is_empty());
        assert!(!blob.pqc_encapsulation_key.is_empty());

        let recovered = pqc_hybrid_decrypt(&blob, password, &dk).expect("decrypt failed");
        assert_eq!(recovered, plaintext);
    }

    #[test]
    fn entry_encrypt_decrypt_roundtrip() {
        let entry = VaultEntry::new_login(
            "GitHub",
            "octocat",
            "supersecret123!",
            vec!["https://github.com".into()],
        );
        let password = "vault-master-pw";

        let (blob, dk) = encrypt_entry_pqc(&entry, password).expect("encrypt entry failed");
        let recovered = decrypt_entry_pqc(&blob, password, &dk).expect("decrypt entry failed");

        assert_eq!(recovered.name, "GitHub");
        assert_eq!(recovered.id, entry.id);
        if let crate::vault::entry::EntryData::Login(ref d) = recovered.data {
            assert_eq!(d.username, "octocat");
            assert_eq!(d.password, "supersecret123!");
            assert_eq!(d.urls, vec!["https://github.com".to_string()]);
        } else {
            panic!("expected Login entry data");
        }
    }

    #[test]
    fn wrong_password_fails() {
        let plaintext = b"secret data";
        let (blob, dk) = pqc_hybrid_encrypt(plaintext, "right-password").expect("encrypt failed");

        let result = pqc_hybrid_decrypt(&blob, "wrong-password", &dk);
        assert!(result.is_err(), "decryption with wrong password should fail");
    }

    #[test]
    fn wrong_dk_fails() {
        let plaintext = b"secret data";
        let (blob, _dk) = pqc_hybrid_encrypt(plaintext, "password").expect("encrypt failed");

        // Generate a different keypair and use its DK
        let other_kp = generate_pqc_keypair().expect("keygen failed");
        let result = pqc_hybrid_decrypt(&blob, "password", &other_kp.decapsulation_key);
        // With wrong DK the XOR produces garbage -> AES decrypt fails
        assert!(result.is_err(), "decryption with wrong DK should fail");
    }

    #[test]
    fn strength_info_correct() {
        let info = pqc_strength_info();
        assert_eq!(info.classical_algo, "AES-256-GCM");
        assert_eq!(info.classical_bits, 256);
        assert_eq!(info.pqc_algo, "ML-KEM-768");
        assert_eq!(info.pqc_level, 3);
        assert!(info.nist_compliant);
        assert!(info.combined_security.contains("Hybrid"));
    }

    #[test]
    fn large_payload_roundtrip() {
        // 64 KB of data to exercise multi-block BLAKE3 XOR stream
        let plaintext: Vec<u8> = (0..65536).map(|i| (i % 256) as u8).collect();
        let password = "large-payload-test";

        let (blob, dk) = pqc_hybrid_encrypt(&plaintext, password).expect("encrypt failed");
        let recovered = pqc_hybrid_decrypt(&blob, password, &dk).expect("decrypt failed");

        assert_eq!(recovered, plaintext);
    }
}
