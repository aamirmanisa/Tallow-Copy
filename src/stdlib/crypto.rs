//! Standard library: `nixe.crypto` -- Cryptographic primitives.
//!
//! Provides: hash, encrypt, decrypt, hash_password, verify_password,
//! generate_keypair, sign, verify.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.crypto.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "hash" => Some(crypto_hash(&args)),
        "encrypt" => Some(crypto_encrypt(&args)),
        "decrypt" => Some(crypto_decrypt(&args)),
        "hash_password" => Some(crypto_hash_password(&args)),
        "verify_password" => Some(crypto_verify_password(&args)),
        "generate_keypair" => Some(crypto_generate_keypair(&args)),
        "sign" => Some(crypto_sign(&args)),
        "verify" => Some(crypto_verify(&args)),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.crypto` object.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

// ---------------------------------------------------------------------------
// Hex helpers (no external hex crate)
// ---------------------------------------------------------------------------

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    if s.len() % 2 != 0 {
        return Err("hex string must have even length".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&s[i..i + 2], 16)
                .map_err(|e| format!("invalid hex at position {i}: {e}"))
        })
        .collect()
}

fn get_string_arg(args: &[Value], index: usize) -> Option<String> {
    match args.get(index) {
        Some(Value::String(s)) => Some(s.clone()),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// crypto.hash(data, algo?)
// ---------------------------------------------------------------------------

fn crypto_hash(args: &[Value]) -> StdlibResult {
    let data = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.hash expects a String argument".into()),
    };
    let algo = get_string_arg(args, 1).unwrap_or_else(|| "blake3".into());

    match algo.as_str() {
        "blake3" => {
            let hash = blake3::hash(data.as_bytes());
            Ok(Value::String(hash.to_hex().to_string()))
        }
        "sha256" => {
            use sha2::Digest;
            let result = sha2::Sha256::digest(data.as_bytes());
            Ok(Value::String(hex_encode(&result)))
        }
        other => Err(format!("crypto.hash: unsupported algorithm '{other}' (supported: blake3, sha256)")),
    }
}

// ---------------------------------------------------------------------------
// crypto.encrypt(data, key_hex?, algo?)
// crypto.decrypt(ciphertext_hex, key_hex, nonce_hex, algo?)
// ---------------------------------------------------------------------------

fn crypto_encrypt(args: &[Value]) -> StdlibResult {
    let data = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.encrypt expects a String argument (data)".into()),
    };

    // Treat empty string as "no key" (auto-generate)
    let key_hex = get_string_arg(args, 1).filter(|s| !s.is_empty());
    let algo = get_string_arg(args, 2).unwrap_or_else(|| "aes_256_gcm".into());

    match algo.as_str() {
        "aes_256_gcm" => encrypt_aes_gcm(&data, key_hex.as_deref()),
        "chacha20_poly" => encrypt_chacha20(&data, key_hex.as_deref()),
        other => Err(format!(
            "crypto.encrypt: unsupported algorithm '{other}' (supported: aes_256_gcm, chacha20_poly)"
        )),
    }
}

fn encrypt_aes_gcm(data: &str, key_hex: Option<&str>) -> StdlibResult {
    use aes_gcm::{Aes256Gcm, aead::{Aead, AeadCore, KeyInit, OsRng}};

    let key_bytes = match key_hex {
        Some(h) => {
            let bytes = hex_decode(h)?;
            if bytes.len() != 32 {
                return Err(format!(
                    "crypto.encrypt: AES-256 key must be 32 bytes (64 hex chars), got {} bytes",
                    bytes.len()
                ));
            }
            bytes
        }
        None => {
            let mut k = [0u8; 32];
            rand::Rng::fill(&mut rand::rng(), &mut k);
            k.to_vec()
        }
    };

    let key = aes_gcm::Key::<Aes256Gcm>::from_slice(&key_bytes);
    let cipher = Aes256Gcm::new(key);
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);

    let ciphertext = cipher
        .encrypt(&nonce, data.as_bytes())
        .map_err(|e| format!("crypto.encrypt: AES-GCM encryption failed: {e}"))?;

    Ok(Value::Struct {
        name: "EncryptedData".into(),
        fields: vec![
            ("ciphertext".into(), Value::String(hex_encode(&ciphertext))),
            ("nonce".into(), Value::String(hex_encode(&nonce))),
            ("key".into(), Value::String(hex_encode(&key_bytes))),
            ("algo".into(), Value::String("aes_256_gcm".into())),
        ],
    })
}

fn encrypt_chacha20(data: &str, key_hex: Option<&str>) -> StdlibResult {
    use chacha20poly1305::{ChaCha20Poly1305, aead::{Aead, AeadCore, KeyInit, OsRng}};

    let key_bytes = match key_hex {
        Some(h) => {
            let bytes = hex_decode(h)?;
            if bytes.len() != 32 {
                return Err(format!(
                    "crypto.encrypt: ChaCha20 key must be 32 bytes (64 hex chars), got {} bytes",
                    bytes.len()
                ));
            }
            bytes
        }
        None => {
            let mut k = [0u8; 32];
            rand::Rng::fill(&mut rand::rng(), &mut k);
            k.to_vec()
        }
    };

    let key = chacha20poly1305::Key::from_slice(&key_bytes);
    let cipher = ChaCha20Poly1305::new(key);
    let nonce = ChaCha20Poly1305::generate_nonce(&mut OsRng);

    let ciphertext = cipher
        .encrypt(&nonce, data.as_bytes())
        .map_err(|e| format!("crypto.encrypt: ChaCha20-Poly1305 encryption failed: {e}"))?;

    Ok(Value::Struct {
        name: "EncryptedData".into(),
        fields: vec![
            ("ciphertext".into(), Value::String(hex_encode(&ciphertext))),
            ("nonce".into(), Value::String(hex_encode(&nonce))),
            ("key".into(), Value::String(hex_encode(&key_bytes))),
            ("algo".into(), Value::String("chacha20_poly".into())),
        ],
    })
}

fn crypto_decrypt(args: &[Value]) -> StdlibResult {
    let ciphertext_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.decrypt expects (ciphertext_hex, key_hex, nonce_hex, algo?)".into()),
    };
    let key_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.decrypt: missing key_hex argument".into()),
    };
    let nonce_hex = match get_string_arg(args, 2) {
        Some(s) => s,
        None => return Err("crypto.decrypt: missing nonce_hex argument".into()),
    };
    let algo = get_string_arg(args, 3).unwrap_or_else(|| "aes_256_gcm".into());

    let ct = hex_decode(&ciphertext_hex)?;
    let key_bytes = hex_decode(&key_hex)?;
    let nonce_bytes = hex_decode(&nonce_hex)?;

    match algo.as_str() {
        "aes_256_gcm" => {
            use aes_gcm::{Aes256Gcm, Nonce, aead::{Aead, KeyInit}};
            if key_bytes.len() != 32 {
                return Err(format!("crypto.decrypt: AES-256 key must be 32 bytes, got {}", key_bytes.len()));
            }
            if nonce_bytes.len() != 12 {
                return Err(format!("crypto.decrypt: AES-GCM nonce must be 12 bytes, got {}", nonce_bytes.len()));
            }
            let key = aes_gcm::Key::<Aes256Gcm>::from_slice(&key_bytes);
            let cipher = Aes256Gcm::new(key);
            let nonce = Nonce::from_slice(&nonce_bytes);
            let plaintext = cipher
                .decrypt(nonce, ct.as_ref())
                .map_err(|e| format!("crypto.decrypt: AES-GCM decryption failed: {e}"))?;
            Ok(Value::String(
                String::from_utf8(plaintext)
                    .map_err(|e| format!("crypto.decrypt: plaintext is not valid UTF-8: {e}"))?,
            ))
        }
        "chacha20_poly" => {
            use chacha20poly1305::{ChaCha20Poly1305, Nonce, aead::{Aead, KeyInit}};
            if key_bytes.len() != 32 {
                return Err(format!("crypto.decrypt: ChaCha20 key must be 32 bytes, got {}", key_bytes.len()));
            }
            if nonce_bytes.len() != 12 {
                return Err(format!("crypto.decrypt: ChaCha20 nonce must be 12 bytes, got {}", nonce_bytes.len()));
            }
            let key = chacha20poly1305::Key::from_slice(&key_bytes);
            let cipher = ChaCha20Poly1305::new(key);
            let nonce = Nonce::from_slice(&nonce_bytes);
            let plaintext = cipher
                .decrypt(nonce, ct.as_ref())
                .map_err(|e| format!("crypto.decrypt: ChaCha20 decryption failed: {e}"))?;
            Ok(Value::String(
                String::from_utf8(plaintext)
                    .map_err(|e| format!("crypto.decrypt: plaintext is not valid UTF-8: {e}"))?,
            ))
        }
        other => Err(format!(
            "crypto.decrypt: unsupported algorithm '{other}' (supported: aes_256_gcm, chacha20_poly)"
        )),
    }
}

// ---------------------------------------------------------------------------
// crypto.hash_password(password, algo?)
// crypto.verify_password(password, hash)
// ---------------------------------------------------------------------------

fn crypto_hash_password(args: &[Value]) -> StdlibResult {
    let password = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.hash_password expects a String argument (password)".into()),
    };
    let algo = get_string_arg(args, 1).unwrap_or_else(|| "argon2id".into());

    match algo.as_str() {
        "argon2id" | "argon2" => {
            use argon2::password_hash::{PasswordHasher, SaltString, rand_core::OsRng};
            let salt = SaltString::generate(&mut OsRng);
            let argon2 = argon2::Argon2::default();
            let hash = argon2
                .hash_password(password.as_bytes(), &salt)
                .map_err(|e| format!("crypto.hash_password: Argon2 hashing failed: {e}"))?;
            Ok(Value::String(hash.to_string()))
        }
        "bcrypt" => {
            let hash = bcrypt::hash(&password, bcrypt::DEFAULT_COST)
                .map_err(|e| format!("crypto.hash_password: bcrypt hashing failed: {e}"))?;
            Ok(Value::String(hash))
        }
        "scrypt" => {
            use scrypt::password_hash::{PasswordHasher, SaltString, rand_core::OsRng};
            let salt = SaltString::generate(&mut OsRng);
            let params = scrypt::Params::recommended();
            let scrypt_hasher = scrypt::Scrypt;
            let hash = scrypt_hasher
                .hash_password_customized(password.as_bytes(), None, None, params, &salt)
                .map_err(|e| format!("crypto.hash_password: scrypt hashing failed: {e}"))?;
            Ok(Value::String(hash.to_string()))
        }
        other => Err(format!(
            "crypto.hash_password: unsupported algorithm '{other}' (supported: argon2id, bcrypt, scrypt)"
        )),
    }
}

fn crypto_verify_password(args: &[Value]) -> StdlibResult {
    let password = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.verify_password expects (password, hash)".into()),
    };
    let hash_str = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.verify_password: missing hash argument".into()),
    };

    // Auto-detect algorithm from hash format
    if hash_str.starts_with("$argon2") {
        use argon2::password_hash::{PasswordHash, PasswordVerifier};
        let parsed = PasswordHash::new(&hash_str)
            .map_err(|e| format!("crypto.verify_password: invalid Argon2 hash: {e}"))?;
        let result = argon2::Argon2::default().verify_password(password.as_bytes(), &parsed);
        Ok(Value::Bool(result.is_ok()))
    } else if hash_str.starts_with("$2b$") || hash_str.starts_with("$2a$") || hash_str.starts_with("$2y$") {
        let result = bcrypt::verify(&password, &hash_str)
            .map_err(|e| format!("crypto.verify_password: bcrypt verify failed: {e}"))?;
        Ok(Value::Bool(result))
    } else if hash_str.starts_with("$scrypt$") {
        use scrypt::password_hash::{PasswordHash, PasswordVerifier};
        let parsed = PasswordHash::new(&hash_str)
            .map_err(|e| format!("crypto.verify_password: invalid scrypt hash: {e}"))?;
        let result = scrypt::Scrypt.verify_password(password.as_bytes(), &parsed);
        Ok(Value::Bool(result.is_ok()))
    } else {
        Err("crypto.verify_password: unrecognized hash format (expected argon2, bcrypt, or scrypt)".into())
    }
}

// ---------------------------------------------------------------------------
// crypto.generate_keypair(algo)
// ---------------------------------------------------------------------------

fn crypto_generate_keypair(args: &[Value]) -> StdlibResult {
    let algo = get_string_arg(args, 0).unwrap_or_else(|| "ed25519".into());

    match algo.as_str() {
        "ed25519" => {
            use ed25519_dalek::SigningKey;
            let signing_key = SigningKey::generate(&mut rand_core_06::OsRng);
            let verifying_key = signing_key.verifying_key();
            Ok(Value::Struct {
                name: "KeyPair".into(),
                fields: vec![
                    ("algorithm".into(), Value::String("ed25519".into())),
                    ("public_key".into(), Value::String(hex_encode(verifying_key.as_bytes()))),
                    ("private_key".into(), Value::String(hex_encode(&signing_key.to_bytes()))),
                ],
            })
        }
        "x25519" => {
            use x25519_dalek::{StaticSecret, PublicKey};
            let secret = StaticSecret::random_from_rng(rand_core_06::OsRng);
            let public = PublicKey::from(&secret);
            Ok(Value::Struct {
                name: "KeyPair".into(),
                fields: vec![
                    ("algorithm".into(), Value::String("x25519".into())),
                    ("public_key".into(), Value::String(hex_encode(public.as_bytes()))),
                    ("private_key".into(), Value::String(hex_encode(&secret.to_bytes()))),
                ],
            })
        }
        // ML-KEM-768 handled by existing interp.rs KeyPair.generate — return None would
        // not work here since we already matched "generate_keypair". Instead, tell the user.
        "ml_kem_768" | "ml_kem" => {
            Err("crypto.generate_keypair: ML-KEM-768 is available via KeyPair.generate() (built-in)".into())
        }
        other => Err(format!(
            "crypto.generate_keypair: unsupported algorithm '{other}' (supported: ed25519, x25519)"
        )),
    }
}

// ---------------------------------------------------------------------------
// crypto.sign(data, private_key_hex, algo?)
// crypto.verify(data, signature_hex, public_key_hex, algo?)
// ---------------------------------------------------------------------------

fn crypto_sign(args: &[Value]) -> StdlibResult {
    let data = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.sign expects (data, private_key_hex, algo?)".into()),
    };
    let private_key_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.sign: missing private_key_hex argument".into()),
    };
    let algo = get_string_arg(args, 2).unwrap_or_else(|| "ed25519".into());

    match algo.as_str() {
        "ed25519" => {
            use ed25519_dalek::{Signer, SigningKey};
            let key_bytes = hex_decode(&private_key_hex)?;
            if key_bytes.len() != 32 {
                return Err(format!(
                    "crypto.sign: Ed25519 private key must be 32 bytes, got {}",
                    key_bytes.len()
                ));
            }
            let mut key_arr = [0u8; 32];
            key_arr.copy_from_slice(&key_bytes);
            let signing_key = SigningKey::from_bytes(&key_arr);
            let signature = signing_key.sign(data.as_bytes());
            Ok(Value::String(hex_encode(&signature.to_bytes())))
        }
        other => Err(format!(
            "crypto.sign: unsupported algorithm '{other}' (supported: ed25519)"
        )),
    }
}

fn crypto_verify(args: &[Value]) -> StdlibResult {
    let data = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.verify expects (data, signature_hex, public_key_hex, algo?)".into()),
    };
    let signature_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.verify: missing signature_hex argument".into()),
    };
    let public_key_hex = match get_string_arg(args, 2) {
        Some(s) => s,
        None => return Err("crypto.verify: missing public_key_hex argument".into()),
    };
    let algo = get_string_arg(args, 3).unwrap_or_else(|| "ed25519".into());

    match algo.as_str() {
        "ed25519" => {
            use ed25519_dalek::{Signature, Verifier, VerifyingKey};
            let pub_bytes = hex_decode(&public_key_hex)?;
            if pub_bytes.len() != 32 {
                return Err(format!(
                    "crypto.verify: Ed25519 public key must be 32 bytes, got {}",
                    pub_bytes.len()
                ));
            }
            let mut pub_arr = [0u8; 32];
            pub_arr.copy_from_slice(&pub_bytes);
            let verifying_key = VerifyingKey::from_bytes(&pub_arr)
                .map_err(|e| format!("crypto.verify: invalid Ed25519 public key: {e}"))?;

            let sig_bytes = hex_decode(&signature_hex)?;
            if sig_bytes.len() != 64 {
                return Err(format!(
                    "crypto.verify: Ed25519 signature must be 64 bytes, got {}",
                    sig_bytes.len()
                ));
            }
            let mut sig_arr = [0u8; 64];
            sig_arr.copy_from_slice(&sig_bytes);
            let signature = Signature::from_bytes(&sig_arr);

            let result = verifying_key.verify(data.as_bytes(), &signature);
            Ok(Value::Bool(result.is_ok()))
        }
        other => Err(format!(
            "crypto.verify: unsupported algorithm '{other}' (supported: ed25519)"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_blake3_default() {
        let result = crypto_hash(&[Value::String("hello".into())]);
        assert!(result.is_ok());
        let hash = match result.unwrap() {
            Value::String(s) => s,
            other => panic!("expected String, got {other:?}"),
        };
        assert_eq!(hash.len(), 64, "BLAKE3 hash should be 64 hex chars");
        // BLAKE3 hash of "hello" is deterministic
        assert_eq!(hash, "ea8f163db38682925e4491c5e58d4bb3506ef8c14eb78a86e908c5624a67200f");
    }

    #[test]
    fn hash_sha256() {
        let result = crypto_hash(&[Value::String("hello".into()), Value::String("sha256".into())]);
        assert!(result.is_ok());
        let hash = match result.unwrap() {
            Value::String(s) => s,
            other => panic!("expected String, got {other:?}"),
        };
        assert_eq!(hash.len(), 64, "SHA-256 hash should be 64 hex chars");
        assert_eq!(hash, "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824");
    }

    #[test]
    fn encrypt_decrypt_aes_gcm_roundtrip() {
        let plaintext = "secret data for AES-GCM";
        let enc_result = crypto_encrypt(&[Value::String(plaintext.into())]);
        assert!(enc_result.is_ok());
        let enc = enc_result.unwrap();

        // Extract fields from EncryptedData struct
        let (ct, nonce, key) = match &enc {
            Value::Struct { name, fields } => {
                assert_eq!(name, "EncryptedData");
                let ct = fields.iter().find(|(k, _)| k == "ciphertext").unwrap().1.clone();
                let nonce = fields.iter().find(|(k, _)| k == "nonce").unwrap().1.clone();
                let key = fields.iter().find(|(k, _)| k == "key").unwrap().1.clone();
                (ct, nonce, key)
            }
            other => panic!("expected Struct, got {other:?}"),
        };

        // Decrypt
        let dec_result = crypto_decrypt(&[ct, key, nonce]);
        assert!(dec_result.is_ok());
        match dec_result.unwrap() {
            Value::String(s) => assert_eq!(s, plaintext),
            other => panic!("expected String, got {other:?}"),
        }
    }

    #[test]
    fn encrypt_decrypt_chacha20_roundtrip() {
        let plaintext = "secret data for ChaCha20";
        // Use internal function directly to get auto-generated key
        let enc_result = encrypt_chacha20(plaintext, None);
        assert!(enc_result.is_ok());
        let enc = enc_result.unwrap();

        let (ct, nonce, key) = match &enc {
            Value::Struct { fields, .. } => {
                let ct = fields.iter().find(|(k, _)| k == "ciphertext").unwrap().1.clone();
                let nonce = fields.iter().find(|(k, _)| k == "nonce").unwrap().1.clone();
                let key = fields.iter().find(|(k, _)| k == "key").unwrap().1.clone();
                (ct, nonce, key)
            }
            other => panic!("expected Struct, got {other:?}"),
        };

        let dec_result = crypto_decrypt(&[ct, key, nonce, Value::String("chacha20_poly".into())]);
        assert!(dec_result.is_ok());
        match dec_result.unwrap() {
            Value::String(s) => assert_eq!(s, plaintext),
            other => panic!("expected String, got {other:?}"),
        }
    }

    #[test]
    fn hash_password_argon2_and_verify() {
        let pw = "mypassword123";
        let hash_result = crypto_hash_password(&[Value::String(pw.into())]);
        assert!(hash_result.is_ok());
        let hash = match hash_result.unwrap() {
            Value::String(s) => s,
            other => panic!("expected String, got {other:?}"),
        };
        assert!(hash.starts_with("$argon2"), "hash should be PHC-format Argon2: {hash}");

        // Verify correct password
        let verify = crypto_verify_password(&[Value::String(pw.into()), Value::String(hash.clone())]);
        match verify.unwrap() {
            Value::Bool(true) => {}
            other => panic!("expected Bool(true), got {other:?}"),
        }

        // Verify wrong password
        let verify_bad = crypto_verify_password(&[Value::String("wrong".into()), Value::String(hash)]);
        match verify_bad.unwrap() {
            Value::Bool(false) => {}
            other => panic!("expected Bool(false), got {other:?}"),
        }
    }

    #[test]
    fn hash_password_bcrypt_and_verify() {
        let pw = "bcrypttest";
        let hash_result = crypto_hash_password(&[Value::String(pw.into()), Value::String("bcrypt".into())]);
        assert!(hash_result.is_ok());
        let hash = match hash_result.unwrap() {
            Value::String(s) => s,
            other => panic!("expected String, got {other:?}"),
        };
        assert!(hash.starts_with("$2b$"), "bcrypt hash should start with $2b$: {hash}");

        let verify = crypto_verify_password(&[Value::String(pw.into()), Value::String(hash)]);
        match verify.unwrap() {
            Value::Bool(true) => {}
            other => panic!("expected Bool(true), got {other:?}"),
        }
    }

    #[test]
    fn hash_password_scrypt_and_verify() {
        let pw = "scrypttest";
        let hash_result = crypto_hash_password(&[Value::String(pw.into()), Value::String("scrypt".into())]);
        assert!(hash_result.is_ok());
        let hash = match hash_result.unwrap() {
            Value::String(s) => s,
            other => panic!("expected String, got {other:?}"),
        };
        assert!(hash.starts_with("$scrypt$"), "scrypt hash should start with $scrypt$: {hash}");

        let verify = crypto_verify_password(&[Value::String(pw.into()), Value::String(hash)]);
        match verify.unwrap() {
            Value::Bool(true) => {}
            other => panic!("expected Bool(true), got {other:?}"),
        }
    }

    #[test]
    fn generate_keypair_ed25519() {
        let result = crypto_generate_keypair(&[Value::String("ed25519".into())]);
        assert!(result.is_ok());
        match result.unwrap() {
            Value::Struct { name, fields } => {
                assert_eq!(name, "KeyPair");
                let algo = fields.iter().find(|(k, _)| k == "algorithm").unwrap();
                match &algo.1 {
                    Value::String(s) => assert_eq!(s, "ed25519"),
                    other => panic!("expected String, got {other:?}"),
                }
                let pub_key = match &fields.iter().find(|(k, _)| k == "public_key").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String, got {other:?}"),
                };
                assert_eq!(pub_key.len(), 64, "Ed25519 public key should be 32 bytes = 64 hex chars");
                let priv_key = match &fields.iter().find(|(k, _)| k == "private_key").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String, got {other:?}"),
                };
                assert_eq!(priv_key.len(), 64, "Ed25519 private key should be 32 bytes = 64 hex chars");
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    #[test]
    fn generate_keypair_x25519() {
        let result = crypto_generate_keypair(&[Value::String("x25519".into())]);
        assert!(result.is_ok());
        match result.unwrap() {
            Value::Struct { name, fields } => {
                assert_eq!(name, "KeyPair");
                let algo = fields.iter().find(|(k, _)| k == "algorithm").unwrap();
                match &algo.1 {
                    Value::String(s) => assert_eq!(s, "x25519"),
                    other => panic!("expected String, got {other:?}"),
                }
                let pub_key = match &fields.iter().find(|(k, _)| k == "public_key").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String, got {other:?}"),
                };
                assert_eq!(pub_key.len(), 64, "X25519 public key should be 32 bytes = 64 hex chars");
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    #[test]
    fn sign_verify_ed25519_roundtrip() {
        // Generate keypair
        let kp = crypto_generate_keypair(&[Value::String("ed25519".into())]).unwrap();
        let (pub_key, priv_key) = match &kp {
            Value::Struct { fields, .. } => {
                let pub_k = match &fields.iter().find(|(k, _)| k == "public_key").unwrap().1 {
                    Value::String(s) => s.clone(),
                    _ => panic!(),
                };
                let priv_k = match &fields.iter().find(|(k, _)| k == "private_key").unwrap().1 {
                    Value::String(s) => s.clone(),
                    _ => panic!(),
                };
                (pub_k, priv_k)
            }
            _ => panic!(),
        };

        let data = "message to sign";
        // Sign
        let sig_result = crypto_sign(&[
            Value::String(data.into()),
            Value::String(priv_key),
        ]);
        assert!(sig_result.is_ok());
        let sig_hex = match sig_result.unwrap() {
            Value::String(s) => s,
            other => panic!("expected String, got {other:?}"),
        };
        assert_eq!(sig_hex.len(), 128, "Ed25519 signature should be 64 bytes = 128 hex chars");

        // Verify correct
        let verify_result = crypto_verify(&[
            Value::String(data.into()),
            Value::String(sig_hex.clone()),
            Value::String(pub_key.clone()),
        ]);
        match verify_result.unwrap() {
            Value::Bool(true) => {}
            other => panic!("expected Bool(true), got {other:?}"),
        }

        // Verify with wrong data
        let verify_bad = crypto_verify(&[
            Value::String("wrong data".into()),
            Value::String(sig_hex),
            Value::String(pub_key),
        ]);
        match verify_bad.unwrap() {
            Value::Bool(false) => {}
            other => panic!("expected Bool(false), got {other:?}"),
        }
    }

    #[test]
    fn hex_encode_decode_roundtrip() {
        let data = b"hello world";
        let encoded = hex_encode(data);
        let decoded = hex_decode(&encoded).unwrap();
        assert_eq!(&decoded, data);
    }
}
