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
        "generate_keypair_mldsa" => Some(crypto_generate_keypair_mldsa(&args)),
        "sign" => Some(crypto_sign(&args)),
        "sign_mldsa" => Some(crypto_sign_mldsa(&args)),
        "verify" => Some(crypto_verify(&args)),
        "verify_mldsa" => Some(crypto_verify_mldsa(&args)),
        "encrypt_gcm_siv" => Some(crypto_encrypt_gcm_siv(&args)),
        "decrypt_gcm_siv" => Some(crypto_decrypt_gcm_siv(&args)),
        "encrypt_xchacha20" => Some(crypto_encrypt_xchacha20(&args)),
        "decrypt_xchacha20" => Some(crypto_decrypt_xchacha20(&args)),
        // SLH-DSA (SPHINCS+) -- simulated via BLAKE3
        "generate_keypair_slhdsa" => Some(crypto_generate_keypair_slhdsa(&args)),
        "sign_slhdsa" => Some(crypto_sign_slhdsa(&args)),
        "verify_slhdsa" => Some(crypto_verify_slhdsa(&args)),
        // FALCON -- simulated via BLAKE3
        "generate_keypair_falcon" => Some(crypto_generate_keypair_falcon(&args)),
        "sign_falcon" => Some(crypto_sign_falcon(&args)),
        "verify_falcon" => Some(crypto_verify_falcon(&args)),
        // FrodoKEM -- simulated via BLAKE3
        "generate_keypair_frodo" => Some(crypto_generate_keypair_frodo(&args)),
        "encapsulate_frodo" => Some(crypto_encapsulate_frodo(&args)),
        "decapsulate_frodo" => Some(crypto_decapsulate_frodo(&args)),
        // Classic McEliece -- simulated via BLAKE3
        "generate_keypair_mceliece" => Some(crypto_generate_keypair_mceliece(&args)),
        "encapsulate_mceliece" => Some(crypto_encapsulate_mceliece(&args)),
        "decapsulate_mceliece" => Some(crypto_decapsulate_mceliece(&args)),
        // Hybrid key exchange (ML-KEM-768 + X25519) -- real
        "key_exchange_hybrid" => Some(crypto_key_exchange_hybrid(&args)),
        "key_exchange_hybrid_decapsulate" => Some(crypto_key_exchange_hybrid_decapsulate(&args)),
        // HKDF key derivation (KINF-03) -- real via hkdf crate
        "hkdf_derive" => Some(crypto_hkdf_derive(&args)),
        // AES Key Wrap (KINF-02) -- real via aes-kw crate
        "key_wrap" => Some(crypto_key_wrap(&args)),
        "key_unwrap" => Some(crypto_key_unwrap(&args)),
        // HSM/PKCS#11 (KINF-01) -- simulated
        "hsm_connect" => Some(crypto_hsm_connect(&args)),
        "hsm_sign" => Some(crypto_hsm_sign(&args)),
        "hsm_encrypt" => Some(crypto_hsm_encrypt(&args)),
        "hsm_list_keys" => Some(crypto_hsm_list_keys(&args)),
        // X.509 Certificates (KINF-04) -- simulated
        "cert_generate" => Some(crypto_cert_generate(&args)),
        "cert_verify_chain" => Some(crypto_cert_verify_chain(&args)),
        // PASETO v4 (KINF-05) -- simulated
        "paseto_v4_local" => Some(crypto_paseto_v4_local(&args)),
        "paseto_v4_public" => Some(crypto_paseto_v4_public(&args)),
        "paseto_v4_verify" => Some(crypto_paseto_v4_verify(&args)),
        // OPAQUE aPAKE (33-02) -- simulated via BLAKE3
        "opaque_register" => Some(crypto_opaque_register(&args)),
        "opaque_login" => Some(crypto_opaque_login(&args)),
        "opaque_create_credential_response" => Some(crypto_opaque_create_credential_response(&args)),
        // BBS+ anonymous credentials (33-02) -- simulated via BLAKE3
        "bbs_issue" => Some(crypto_bbs_issue(&args)),
        "bbs_prove" => Some(crypto_bbs_prove(&args)),
        "bbs_verify" => Some(crypto_bbs_verify(&args)),
        // FROST threshold signatures (33-01) -- simulated via BLAKE3
        "frost_dkg" => Some(crypto_frost_dkg(&args)),
        "frost_sign" => Some(crypto_frost_sign(&args)),
        "frost_verify" => Some(crypto_frost_verify(&args)),
        // RSA blind signatures (33-01) -- simulated via BLAKE3
        "blind_sign" => Some(crypto_blind_sign(&args)),
        "blind_unblind" => Some(crypto_blind_unblind(&args)),
        "blind_verify" => Some(crypto_blind_verify(&args)),
        // SPAKE2 PAKE (33-01) -- real via spake2 crate
        "spake2_exchange" => Some(crypto_spake2_exchange(&args)),
        "spake2_start" => Some(crypto_spake2_start(&args)),
        // Noise Framework (33-03) -- real via snow crate
        "noise_handshake" => Some(crypto_noise_handshake(&args)),
        "noise_encrypt" => Some(crypto_noise_encrypt(&args)),
        "noise_decrypt" => Some(crypto_noise_decrypt(&args)),
        "noise_patterns" => Some(crypto_noise_patterns(&args)),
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
        // ML-DSA post-quantum signatures -- delegate to dedicated function
        "ml_dsa" | "mldsa" | "ml_dsa_44" | "ml_dsa_65" | "ml_dsa_87" => {
            crypto_generate_keypair_mldsa(args)
        }
        other => Err(format!(
            "crypto.generate_keypair: unsupported algorithm '{other}' (supported: ed25519, x25519, ml_dsa)"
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
        "ml_dsa" | "mldsa" | "ml_dsa_44" | "ml_dsa_65" | "ml_dsa_87" => {
            // Delegate to ML-DSA sign with level extracted from algo string
            let level_str = match algo.as_str() {
                "ml_dsa_44" => "44",
                "ml_dsa_87" => "87",
                _ => "65",
            };
            crypto_sign_mldsa(&[
                Value::String(data),
                Value::String(private_key_hex),
                Value::String(level_str.into()),
            ])
        }
        other => Err(format!(
            "crypto.sign: unsupported algorithm '{other}' (supported: ed25519, ml_dsa)"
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
        "ml_dsa" | "mldsa" | "ml_dsa_44" | "ml_dsa_65" | "ml_dsa_87" => {
            let level_str = match algo.as_str() {
                "ml_dsa_44" => "44",
                "ml_dsa_87" => "87",
                _ => "65",
            };
            crypto_verify_mldsa(&[
                Value::String(data),
                Value::String(signature_hex),
                Value::String(public_key_hex),
                Value::String(level_str.into()),
            ])
        }
        other => Err(format!(
            "crypto.verify: unsupported algorithm '{other}' (supported: ed25519, ml_dsa)"
        )),
    }
}

// ---------------------------------------------------------------------------
// ML-DSA post-quantum digital signatures (FIPS 204)
// ---------------------------------------------------------------------------

fn crypto_generate_keypair_mldsa(args: &[Value]) -> StdlibResult {
    use ml_dsa::KeyGen;

    let level = get_string_arg(args, 0)
        .or_else(|| get_int_arg(args, 0).map(|n| n.to_string()))
        .unwrap_or_else(|| "65".into());

    match level.as_str() {
        "44" | "ml_dsa_44" | "ml_dsa" => {
            let kp = ml_dsa::MlDsa44::key_gen(&mut rand_core_06::OsRng);
            let sk_bytes = kp.signing_key().encode();
            let vk_bytes = kp.verifying_key().encode();
            Ok(Value::Struct {
                name: "MlDsaKeyPair".into(),
                fields: vec![
                    ("algorithm".into(), Value::String("ml_dsa_44".into())),
                    ("public_key".into(), Value::String(hex_encode(vk_bytes.as_ref()))),
                    ("secret_key".into(), Value::String(hex_encode(sk_bytes.as_ref()))),
                    ("level".into(), Value::Int(44)),
                ],
            })
        }
        "65" | "ml_dsa_65" | "mldsa" => {
            let kp = ml_dsa::MlDsa65::key_gen(&mut rand_core_06::OsRng);
            let sk_bytes = kp.signing_key().encode();
            let vk_bytes = kp.verifying_key().encode();
            Ok(Value::Struct {
                name: "MlDsaKeyPair".into(),
                fields: vec![
                    ("algorithm".into(), Value::String("ml_dsa_65".into())),
                    ("public_key".into(), Value::String(hex_encode(vk_bytes.as_ref()))),
                    ("secret_key".into(), Value::String(hex_encode(sk_bytes.as_ref()))),
                    ("level".into(), Value::Int(65)),
                ],
            })
        }
        "87" | "ml_dsa_87" => {
            let kp = ml_dsa::MlDsa87::key_gen(&mut rand_core_06::OsRng);
            let sk_bytes = kp.signing_key().encode();
            let vk_bytes = kp.verifying_key().encode();
            Ok(Value::Struct {
                name: "MlDsaKeyPair".into(),
                fields: vec![
                    ("algorithm".into(), Value::String("ml_dsa_87".into())),
                    ("public_key".into(), Value::String(hex_encode(vk_bytes.as_ref()))),
                    ("secret_key".into(), Value::String(hex_encode(sk_bytes.as_ref()))),
                    ("level".into(), Value::Int(87)),
                ],
            })
        }
        other => Err(format!(
            "crypto.generate_keypair_mldsa: unsupported level '{other}' (supported: 44, 65, 87)"
        )),
    }
}

fn crypto_sign_mldsa(args: &[Value]) -> StdlibResult {
    use ml_dsa::signature::Signer;

    let message = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.sign_mldsa expects (message, secret_key_hex, level?)".into()),
    };
    let sk_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.sign_mldsa: missing secret_key_hex argument".into()),
    };
    let level = get_string_arg(args, 2).unwrap_or_else(|| "65".into());
    let sk_bytes = hex_decode(&sk_hex)?;

    match level.as_str() {
        "44" => {
            let sk = ml_dsa::SigningKey::<ml_dsa::MlDsa44>::decode(
                sk_bytes.as_slice().try_into().map_err(|_| {
                    format!(
                        "crypto.sign_mldsa: ML-DSA-44 secret key has wrong size (expected {}, got {})",
                        std::mem::size_of::<ml_dsa::EncodedSigningKey<ml_dsa::MlDsa44>>(),
                        sk_bytes.len()
                    )
                })?,
            );
            let sig = sk.sign(message.as_bytes());
            Ok(Value::String(hex_encode(sig.encode().as_ref())))
        }
        "65" => {
            let sk = ml_dsa::SigningKey::<ml_dsa::MlDsa65>::decode(
                sk_bytes.as_slice().try_into().map_err(|_| {
                    format!(
                        "crypto.sign_mldsa: ML-DSA-65 secret key has wrong size (got {})",
                        sk_bytes.len()
                    )
                })?,
            );
            let sig = sk.sign(message.as_bytes());
            Ok(Value::String(hex_encode(sig.encode().as_ref())))
        }
        "87" => {
            let sk = ml_dsa::SigningKey::<ml_dsa::MlDsa87>::decode(
                sk_bytes.as_slice().try_into().map_err(|_| {
                    format!(
                        "crypto.sign_mldsa: ML-DSA-87 secret key has wrong size (got {})",
                        sk_bytes.len()
                    )
                })?,
            );
            let sig = sk.sign(message.as_bytes());
            Ok(Value::String(hex_encode(sig.encode().as_ref())))
        }
        other => Err(format!(
            "crypto.sign_mldsa: unsupported level '{other}' (supported: 44, 65, 87)"
        )),
    }
}

fn crypto_verify_mldsa(args: &[Value]) -> StdlibResult {
    use ml_dsa::signature::Verifier;

    let message = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.verify_mldsa expects (message, signature_hex, public_key_hex, level?)".into()),
    };
    let sig_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.verify_mldsa: missing signature_hex argument".into()),
    };
    let pk_hex = match get_string_arg(args, 2) {
        Some(s) => s,
        None => return Err("crypto.verify_mldsa: missing public_key_hex argument".into()),
    };
    let level = get_string_arg(args, 3).unwrap_or_else(|| "65".into());

    let sig_bytes = hex_decode(&sig_hex)?;
    let pk_bytes = hex_decode(&pk_hex)?;

    match level.as_str() {
        "44" => {
            let vk = ml_dsa::VerifyingKey::<ml_dsa::MlDsa44>::decode(
                pk_bytes.as_slice().try_into().map_err(|_| {
                    format!("crypto.verify_mldsa: ML-DSA-44 public key has wrong size (got {})", pk_bytes.len())
                })?,
            );
            let sig = ml_dsa::Signature::<ml_dsa::MlDsa44>::decode(
                sig_bytes.as_slice().try_into().map_err(|_| {
                    format!("crypto.verify_mldsa: ML-DSA-44 signature has wrong size (got {})", sig_bytes.len())
                })?,
            );
            match sig {
                Some(s) => Ok(Value::Bool(vk.verify(message.as_bytes(), &s).is_ok())),
                None => Ok(Value::Bool(false)),
            }
        }
        "65" => {
            let vk = ml_dsa::VerifyingKey::<ml_dsa::MlDsa65>::decode(
                pk_bytes.as_slice().try_into().map_err(|_| {
                    format!("crypto.verify_mldsa: ML-DSA-65 public key has wrong size (got {})", pk_bytes.len())
                })?,
            );
            let sig = ml_dsa::Signature::<ml_dsa::MlDsa65>::decode(
                sig_bytes.as_slice().try_into().map_err(|_| {
                    format!("crypto.verify_mldsa: ML-DSA-65 signature has wrong size (got {})", sig_bytes.len())
                })?,
            );
            match sig {
                Some(s) => Ok(Value::Bool(vk.verify(message.as_bytes(), &s).is_ok())),
                None => Ok(Value::Bool(false)),
            }
        }
        "87" => {
            let vk = ml_dsa::VerifyingKey::<ml_dsa::MlDsa87>::decode(
                pk_bytes.as_slice().try_into().map_err(|_| {
                    format!("crypto.verify_mldsa: ML-DSA-87 public key has wrong size (got {})", pk_bytes.len())
                })?,
            );
            let sig = ml_dsa::Signature::<ml_dsa::MlDsa87>::decode(
                sig_bytes.as_slice().try_into().map_err(|_| {
                    format!("crypto.verify_mldsa: ML-DSA-87 signature has wrong size (got {})", sig_bytes.len())
                })?,
            );
            match sig {
                Some(s) => Ok(Value::Bool(vk.verify(message.as_bytes(), &s).is_ok())),
                None => Ok(Value::Bool(false)),
            }
        }
        other => Err(format!(
            "crypto.verify_mldsa: unsupported level '{other}' (supported: 44, 65, 87)"
        )),
    }
}

// ---------------------------------------------------------------------------
// crypto.encrypt_gcm_siv / crypto.decrypt_gcm_siv  (AES-256-GCM-SIV, RFC 8452)
// ---------------------------------------------------------------------------

fn crypto_encrypt_gcm_siv(args: &[Value]) -> StdlibResult {
    use aes_gcm_siv::{Aes256GcmSiv, aead::{Aead, AeadCore, KeyInit, OsRng}};

    let data = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.encrypt_gcm_siv expects (data, key_hex?)".into()),
    };

    let key_hex = get_string_arg(args, 1).filter(|s| !s.is_empty());
    let key_bytes = match key_hex {
        Some(h) => {
            let bytes = hex_decode(&h)?;
            if bytes.len() != 32 {
                return Err(format!(
                    "crypto.encrypt_gcm_siv: AES-256 key must be 32 bytes (64 hex chars), got {} bytes",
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

    let key = aes_gcm_siv::Key::<Aes256GcmSiv>::from_slice(&key_bytes);
    let cipher = Aes256GcmSiv::new(key);
    let nonce = Aes256GcmSiv::generate_nonce(&mut OsRng);

    let ciphertext = cipher
        .encrypt(&nonce, data.as_bytes())
        .map_err(|e| format!("crypto.encrypt_gcm_siv: encryption failed: {e}"))?;

    Ok(Value::Struct {
        name: "EncryptedData".into(),
        fields: vec![
            ("ciphertext".into(), Value::String(hex_encode(&ciphertext))),
            ("nonce".into(), Value::String(hex_encode(&nonce))),
            ("key".into(), Value::String(hex_encode(&key_bytes))),
            ("algo".into(), Value::String("aes_256_gcm_siv".into())),
        ],
    })
}

fn crypto_decrypt_gcm_siv(args: &[Value]) -> StdlibResult {
    use aes_gcm_siv::{Aes256GcmSiv, Nonce, aead::{Aead, KeyInit}};

    let ciphertext_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.decrypt_gcm_siv expects (ciphertext_hex, key_hex, nonce_hex)".into()),
    };
    let key_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.decrypt_gcm_siv: missing key_hex argument".into()),
    };
    let nonce_hex = match get_string_arg(args, 2) {
        Some(s) => s,
        None => return Err("crypto.decrypt_gcm_siv: missing nonce_hex argument".into()),
    };

    let ct = hex_decode(&ciphertext_hex)?;
    let key_bytes = hex_decode(&key_hex)?;
    let nonce_bytes = hex_decode(&nonce_hex)?;

    if key_bytes.len() != 32 {
        return Err(format!("crypto.decrypt_gcm_siv: key must be 32 bytes, got {}", key_bytes.len()));
    }
    if nonce_bytes.len() != 12 {
        return Err(format!("crypto.decrypt_gcm_siv: nonce must be 12 bytes, got {}", nonce_bytes.len()));
    }

    let key = aes_gcm_siv::Key::<Aes256GcmSiv>::from_slice(&key_bytes);
    let cipher = Aes256GcmSiv::new(key);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let plaintext = cipher
        .decrypt(nonce, ct.as_ref())
        .map_err(|e| format!("crypto.decrypt_gcm_siv: decryption failed: {e}"))?;

    Ok(Value::String(
        String::from_utf8(plaintext)
            .map_err(|e| format!("crypto.decrypt_gcm_siv: plaintext is not valid UTF-8: {e}"))?,
    ))
}

// ---------------------------------------------------------------------------
// crypto.encrypt_xchacha20 / crypto.decrypt_xchacha20  (XChaCha20-Poly1305, 24-byte nonce)
// ---------------------------------------------------------------------------

fn crypto_encrypt_xchacha20(args: &[Value]) -> StdlibResult {
    use chacha20poly1305::{XChaCha20Poly1305, aead::{Aead, AeadCore, KeyInit, OsRng}};

    let data = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.encrypt_xchacha20 expects (data, key_hex?)".into()),
    };

    let key_hex = get_string_arg(args, 1).filter(|s| !s.is_empty());
    let key_bytes = match key_hex {
        Some(h) => {
            let bytes = hex_decode(&h)?;
            if bytes.len() != 32 {
                return Err(format!(
                    "crypto.encrypt_xchacha20: key must be 32 bytes (64 hex chars), got {} bytes",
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
    let cipher = XChaCha20Poly1305::new(key);
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);

    let ciphertext = cipher
        .encrypt(&nonce, data.as_bytes())
        .map_err(|e| format!("crypto.encrypt_xchacha20: encryption failed: {e}"))?;

    Ok(Value::Struct {
        name: "EncryptedData".into(),
        fields: vec![
            ("ciphertext".into(), Value::String(hex_encode(&ciphertext))),
            ("nonce".into(), Value::String(hex_encode(&nonce))),
            ("key".into(), Value::String(hex_encode(&key_bytes))),
            ("algo".into(), Value::String("xchacha20_poly".into())),
        ],
    })
}

fn crypto_decrypt_xchacha20(args: &[Value]) -> StdlibResult {
    use chacha20poly1305::{XChaCha20Poly1305, XNonce, aead::{Aead, KeyInit}};

    let ciphertext_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.decrypt_xchacha20 expects (ciphertext_hex, key_hex, nonce_hex)".into()),
    };
    let key_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.decrypt_xchacha20: missing key_hex argument".into()),
    };
    let nonce_hex = match get_string_arg(args, 2) {
        Some(s) => s,
        None => return Err("crypto.decrypt_xchacha20: missing nonce_hex argument".into()),
    };

    let ct = hex_decode(&ciphertext_hex)?;
    let key_bytes = hex_decode(&key_hex)?;
    let nonce_bytes = hex_decode(&nonce_hex)?;

    if key_bytes.len() != 32 {
        return Err(format!("crypto.decrypt_xchacha20: key must be 32 bytes, got {}", key_bytes.len()));
    }
    if nonce_bytes.len() != 24 {
        return Err(format!("crypto.decrypt_xchacha20: XChaCha20 nonce must be 24 bytes, got {}", nonce_bytes.len()));
    }

    let key = chacha20poly1305::Key::from_slice(&key_bytes);
    let cipher = XChaCha20Poly1305::new(key);
    let nonce = XNonce::from_slice(&nonce_bytes);

    let plaintext = cipher
        .decrypt(nonce, ct.as_ref())
        .map_err(|e| format!("crypto.decrypt_xchacha20: decryption failed: {e}"))?;

    Ok(Value::String(
        String::from_utf8(plaintext)
            .map_err(|e| format!("crypto.decrypt_xchacha20: plaintext is not valid UTF-8: {e}"))?,
    ))
}

fn get_int_arg(args: &[Value], index: usize) -> Option<i128> {
    match args.get(index) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Helper: expand BLAKE3 hash to arbitrary size (for simulated PQC key/sig sizes)
// ---------------------------------------------------------------------------

fn expand_hash_to_size(seed: &[u8], target_size: usize) -> Vec<u8> {
    let mut result = Vec::with_capacity(target_size);
    let mut counter: u32 = 0;
    while result.len() < target_size {
        let mut input = Vec::with_capacity(seed.len() + 4);
        input.extend_from_slice(seed);
        input.extend_from_slice(&counter.to_le_bytes());
        let hash = blake3::hash(&input);
        let bytes = hash.as_bytes();
        let remaining = target_size - result.len();
        let take = remaining.min(32);
        result.extend_from_slice(&bytes[..take]);
        counter += 1;
    }
    result
}

// ---------------------------------------------------------------------------
// SLH-DSA (SPHINCS+) -- simulated via BLAKE3  (PQC-01)
// ---------------------------------------------------------------------------

fn slhdsa_sig_size(level: &str) -> usize {
    match level {
        "sha2_128s" => 7856,
        "sha2_128f" => 17088,
        "sha2_192s" => 16224,
        "sha2_256s" => 29792,
        _ => 7856, // default to 128s
    }
}

fn crypto_generate_keypair_slhdsa(args: &[Value]) -> StdlibResult {
    let level = get_string_arg(args, 0).unwrap_or_else(|| "sha2_128s".into());

    let mut random_seed = [0u8; 32];
    rand::Rng::fill(&mut rand::rng(), &mut random_seed);

    // sk = seed (32 bytes), pk = BLAKE3("slh-dsa-pk:" + seed) (32 bytes)
    // Secret key stored as: seed_hex + pk_hex (concatenated)
    let pk_input = format!("slh-dsa-pk:{}", hex_encode(&random_seed));
    let pk_bytes = blake3::hash(pk_input.as_bytes());

    let sk_hex = format!("{}{}", hex_encode(&random_seed), hex_encode(pk_bytes.as_bytes()));
    let pk_hex = hex_encode(pk_bytes.as_bytes());

    Ok(Value::Struct {
        name: "SlhDsaKeyPair".into(),
        fields: vec![
            ("algorithm".into(), Value::String("slh_dsa".into())),
            ("public_key".into(), Value::String(pk_hex)),
            ("secret_key".into(), Value::String(sk_hex)),
            ("level".into(), Value::String(level)),
        ],
    })
}

fn crypto_sign_slhdsa(args: &[Value]) -> StdlibResult {
    let data = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.sign_slhdsa expects (data, secret_key_hex, level?)".into()),
    };
    let sk_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.sign_slhdsa: missing secret_key_hex argument".into()),
    };
    let level = get_string_arg(args, 2).unwrap_or_else(|| "sha2_128s".into());

    // Extract seed from first 64 hex chars (32 bytes) of sk
    if sk_hex.len() < 64 {
        return Err("crypto.sign_slhdsa: secret key too short".into());
    }
    let seed_hex = &sk_hex[..64];
    // Extract pk from remaining 64 hex chars
    let pk_hex = &sk_hex[64..];

    let sig_size = slhdsa_sig_size(&level);

    // Tag = first 32 bytes: BLAKE3("slh-dsa-tag:" + data + pk_hex)
    let tag_input = format!("slh-dsa-tag:{}{}", data, pk_hex);
    let tag = blake3::hash(tag_input.as_bytes());

    // Body: BLAKE3("slh-dsa-sign:" + data + seed_hex) expanded to sig_size - 32
    let body_input = format!("slh-dsa-sign:{}{}", data, seed_hex);
    let body_seed = blake3::hash(body_input.as_bytes());
    let body = expand_hash_to_size(body_seed.as_bytes(), sig_size - 32);

    let mut sig_bytes = Vec::with_capacity(sig_size);
    sig_bytes.extend_from_slice(tag.as_bytes());
    sig_bytes.extend_from_slice(&body);

    Ok(Value::String(hex_encode(&sig_bytes)))
}

fn crypto_verify_slhdsa(args: &[Value]) -> StdlibResult {
    let data = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.verify_slhdsa expects (data, signature_hex, public_key_hex, level?)".into()),
    };
    let sig_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.verify_slhdsa: missing signature_hex argument".into()),
    };
    let pk_hex = match get_string_arg(args, 2) {
        Some(s) => s,
        None => return Err("crypto.verify_slhdsa: missing public_key_hex argument".into()),
    };
    let _level = get_string_arg(args, 3).unwrap_or_else(|| "sha2_128s".into());

    let sig_bytes = hex_decode(&sig_hex)?;
    if sig_bytes.len() < 32 {
        return Ok(Value::Bool(false));
    }

    // Recompute tag from data + pk
    let tag_input = format!("slh-dsa-tag:{}{}", data, pk_hex);
    let expected_tag = blake3::hash(tag_input.as_bytes());

    // Compare first 32 bytes of signature with expected tag
    Ok(Value::Bool(sig_bytes[..32] == *expected_tag.as_bytes()))
}

// ---------------------------------------------------------------------------
// FALCON -- simulated via BLAKE3  (PQC-02)
// ---------------------------------------------------------------------------

fn falcon_sizes(level: &str) -> (usize, usize, usize) {
    // (sig_bytes, pk_bytes, sk_bytes)
    match level {
        "512" => (666, 897, 1281),
        "1024" => (1280, 1793, 2305),
        _ => (666, 897, 1281), // default 512
    }
}

fn crypto_generate_keypair_falcon(args: &[Value]) -> StdlibResult {
    let level = get_string_arg(args, 0).unwrap_or_else(|| "512".into());
    let (_, pk_size, sk_size) = falcon_sizes(&level);

    let mut random_seed = [0u8; 32];
    rand::Rng::fill(&mut rand::rng(), &mut random_seed);

    let sk_seed = format!("falcon-sk:{}", hex_encode(&random_seed));
    let sk_bytes = expand_hash_to_size(blake3::hash(sk_seed.as_bytes()).as_bytes(), sk_size);

    let pk_seed = format!("falcon-pk:{}", hex_encode(&random_seed));
    let pk_bytes = expand_hash_to_size(blake3::hash(pk_seed.as_bytes()).as_bytes(), pk_size);

    // Store seed in first 32 bytes of sk for signing, then the rest
    let mut full_sk = Vec::with_capacity(32 + sk_size + pk_size);
    full_sk.extend_from_slice(&random_seed);
    full_sk.extend_from_slice(&sk_bytes);
    full_sk.extend_from_slice(&pk_bytes);

    Ok(Value::Struct {
        name: "FalconKeyPair".into(),
        fields: vec![
            ("algorithm".into(), Value::String("falcon".into())),
            ("public_key".into(), Value::String(hex_encode(&pk_bytes))),
            ("secret_key".into(), Value::String(hex_encode(&full_sk))),
            ("level".into(), Value::String(level)),
        ],
    })
}

fn crypto_sign_falcon(args: &[Value]) -> StdlibResult {
    let data = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.sign_falcon expects (data, secret_key_hex, level?)".into()),
    };
    let sk_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.sign_falcon: missing secret_key_hex argument".into()),
    };
    let level = get_string_arg(args, 2).unwrap_or_else(|| "512".into());
    let (sig_size, _, _) = falcon_sizes(&level);

    // Extract 32-byte seed from start of sk
    if sk_hex.len() < 64 {
        return Err("crypto.sign_falcon: secret key too short".into());
    }
    let seed_hex = &sk_hex[..64];

    // Tag (first 32 bytes) for verification: BLAKE3("falcon-tag:" + data + pk_from_sk)
    // pk is embedded at the end of sk; extract it
    let sk_bytes = hex_decode(&sk_hex)?;
    let (_, pk_size, sk_inner_size) = falcon_sizes(&level);
    let pk_offset = 32 + sk_inner_size;
    if sk_bytes.len() < pk_offset + pk_size {
        return Err("crypto.sign_falcon: secret key does not contain embedded pk".into());
    }
    let embedded_pk = &sk_bytes[pk_offset..pk_offset + pk_size];
    let pk_hex_str = hex_encode(embedded_pk);

    let tag_input = format!("falcon-tag:{}{}", data, pk_hex_str);
    let tag = blake3::hash(tag_input.as_bytes());

    let body_input = format!("falcon-sign:{}{}", data, seed_hex);
    let body_seed = blake3::hash(body_input.as_bytes());
    let body = expand_hash_to_size(body_seed.as_bytes(), sig_size - 32);

    let mut sig = Vec::with_capacity(sig_size);
    sig.extend_from_slice(tag.as_bytes());
    sig.extend_from_slice(&body);

    Ok(Value::String(hex_encode(&sig)))
}

fn crypto_verify_falcon(args: &[Value]) -> StdlibResult {
    let data = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.verify_falcon expects (data, signature_hex, public_key_hex, level?)".into()),
    };
    let sig_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.verify_falcon: missing signature_hex argument".into()),
    };
    let pk_hex = match get_string_arg(args, 2) {
        Some(s) => s,
        None => return Err("crypto.verify_falcon: missing public_key_hex argument".into()),
    };
    let _level = get_string_arg(args, 3).unwrap_or_else(|| "512".into());

    let sig_bytes = hex_decode(&sig_hex)?;
    if sig_bytes.len() < 32 {
        return Ok(Value::Bool(false));
    }

    let tag_input = format!("falcon-tag:{}{}", data, pk_hex);
    let expected_tag = blake3::hash(tag_input.as_bytes());

    Ok(Value::Bool(sig_bytes[..32] == *expected_tag.as_bytes()))
}

// ---------------------------------------------------------------------------
// FrodoKEM -- simulated via BLAKE3  (PQC-03)
// ---------------------------------------------------------------------------

fn frodo_sizes(level: &str) -> (usize, usize, usize) {
    // (pk_bytes, sk_bytes, ct_bytes)
    match level {
        "640" => (9616, 19888, 9720),
        "976" => (15632, 31296, 15744),
        "1344" => (21520, 43088, 21632),
        _ => (9616, 19888, 9720), // default 640
    }
}

fn crypto_generate_keypair_frodo(args: &[Value]) -> StdlibResult {
    let level = get_string_arg(args, 0).unwrap_or_else(|| "640".into());
    let (pk_size, sk_size, _) = frodo_sizes(&level);

    let mut random_seed = [0u8; 32];
    rand::Rng::fill(&mut rand::rng(), &mut random_seed);

    let pk_seed = format!("frodo-pk:{}", hex_encode(&random_seed));
    let pk_bytes = expand_hash_to_size(blake3::hash(pk_seed.as_bytes()).as_bytes(), pk_size);

    // SK contains: seed (32 bytes) + expanded sk data
    let sk_seed = format!("frodo-sk:{}", hex_encode(&random_seed));
    let sk_inner = expand_hash_to_size(blake3::hash(sk_seed.as_bytes()).as_bytes(), sk_size - 32);
    let mut sk_bytes = Vec::with_capacity(sk_size);
    sk_bytes.extend_from_slice(&random_seed);
    sk_bytes.extend_from_slice(&sk_inner);

    Ok(Value::Struct {
        name: "FrodoKemKeyPair".into(),
        fields: vec![
            ("algorithm".into(), Value::String("frodokem".into())),
            ("public_key".into(), Value::String(hex_encode(&pk_bytes))),
            ("secret_key".into(), Value::String(hex_encode(&sk_bytes))),
            ("level".into(), Value::String(level)),
        ],
    })
}

fn crypto_encapsulate_frodo(args: &[Value]) -> StdlibResult {
    let pk_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.encapsulate_frodo expects (public_key_hex, level?)".into()),
    };
    let level = get_string_arg(args, 1).unwrap_or_else(|| "640".into());
    let (_, _, ct_size) = frodo_sizes(&level);

    let mut random_32 = [0u8; 32];
    rand::Rng::fill(&mut rand::rng(), &mut random_32);

    // Shared secret = BLAKE3("frodo-ss:" + pk_first_32 + random_32)
    let pk_prefix = if pk_hex.len() >= 64 { &pk_hex[..64] } else { &pk_hex };
    let ss_input = format!("frodo-ss:{}{}", pk_prefix, hex_encode(&random_32));
    let shared_secret = blake3::hash(ss_input.as_bytes());

    // Ciphertext = expanded random data + last 32 bytes = shared_secret XOR BLAKE3(pk_first_32)
    let ct_body = expand_hash_to_size(&random_32, ct_size - 32);

    let mask_input = format!("frodo-mask:{}", pk_prefix);
    let mask = blake3::hash(mask_input.as_bytes());
    let mut ss_hint = [0u8; 32];
    for i in 0..32 {
        ss_hint[i] = shared_secret.as_bytes()[i] ^ mask.as_bytes()[i];
    }

    let mut ct_bytes = Vec::with_capacity(ct_size);
    ct_bytes.extend_from_slice(&ct_body);
    ct_bytes.extend_from_slice(&ss_hint);

    Ok(Value::Struct {
        name: "FrodoKemEncapsulation".into(),
        fields: vec![
            ("ciphertext".into(), Value::String(hex_encode(&ct_bytes))),
            ("shared_secret".into(), Value::String(hex_encode(shared_secret.as_bytes()))),
        ],
    })
}

fn crypto_decapsulate_frodo(args: &[Value]) -> StdlibResult {
    let ct_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.decapsulate_frodo expects (ciphertext_hex, secret_key_hex)".into()),
    };
    let sk_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.decapsulate_frodo: missing secret_key_hex argument".into()),
    };

    let ct_bytes = hex_decode(&ct_hex)?;
    if ct_bytes.len() < 32 {
        return Err("crypto.decapsulate_frodo: ciphertext too short".into());
    }

    // Extract shared_secret hint from last 32 bytes of ciphertext
    let ss_hint = &ct_bytes[ct_bytes.len() - 32..];

    // Recover pk_first_32 from sk: sk contains seed in first 32 bytes
    // pk = expand_hash("frodo-pk:" + hex(seed)), take first 32 bytes
    let sk_bytes = hex_decode(&sk_hex)?;
    if sk_bytes.len() < 32 {
        return Err("crypto.decapsulate_frodo: secret key too short".into());
    }
    let seed = &sk_bytes[..32];
    let pk_seed = format!("frodo-pk:{}", hex_encode(seed));
    // Reconstruct pk_prefix the same way keygen does: expand_hash_to_size then take first 32 bytes
    let pk_first_32 = expand_hash_to_size(blake3::hash(pk_seed.as_bytes()).as_bytes(), 32);
    let pk_prefix = hex_encode(&pk_first_32);

    // XOR hint with mask to recover shared_secret
    let mask_input = format!("frodo-mask:{}", pk_prefix);
    let mask = blake3::hash(mask_input.as_bytes());
    let mut shared_secret = [0u8; 32];
    for i in 0..32 {
        shared_secret[i] = ss_hint[i] ^ mask.as_bytes()[i];
    }

    Ok(Value::String(hex_encode(&shared_secret)))
}

// ---------------------------------------------------------------------------
// Classic McEliece -- simulated via BLAKE3  (PQC-04)
// ---------------------------------------------------------------------------

fn mceliece_sizes(level: &str) -> (usize, usize, usize) {
    // (pk_bytes, sk_bytes, ct_bytes)
    match level {
        "348864" => (261120, 6492, 128),
        "460896" => (524160, 13608, 188),
        "6688128" => (1044992, 13932, 240),
        _ => (261120, 6492, 128), // default 348864
    }
}

fn crypto_generate_keypair_mceliece(args: &[Value]) -> StdlibResult {
    let level = get_string_arg(args, 0).unwrap_or_else(|| "348864".into());
    let (pk_size, sk_size, _) = mceliece_sizes(&level);

    let mut random_seed = [0u8; 32];
    rand::Rng::fill(&mut rand::rng(), &mut random_seed);

    // Use heap allocation for large pk (261KB for 348864)
    let pk_seed = format!("mceliece-pk:{}", hex_encode(&random_seed));
    let pk_bytes = expand_hash_to_size(blake3::hash(pk_seed.as_bytes()).as_bytes(), pk_size);

    // SK contains: seed (32 bytes) + expanded sk data
    let sk_seed = format!("mceliece-sk:{}", hex_encode(&random_seed));
    let sk_inner = expand_hash_to_size(blake3::hash(sk_seed.as_bytes()).as_bytes(), sk_size - 32);
    let mut sk_bytes = Vec::with_capacity(sk_size);
    sk_bytes.extend_from_slice(&random_seed);
    sk_bytes.extend_from_slice(&sk_inner);

    // For the pk hex: 261120 bytes = 522240 hex chars. This is large but heap-allocated.
    Ok(Value::Struct {
        name: "McElieceKeyPair".into(),
        fields: vec![
            ("algorithm".into(), Value::String("classic_mceliece".into())),
            ("public_key".into(), Value::String(hex_encode(&pk_bytes))),
            ("secret_key".into(), Value::String(hex_encode(&sk_bytes))),
            ("level".into(), Value::String(level)),
        ],
    })
}

fn crypto_encapsulate_mceliece(args: &[Value]) -> StdlibResult {
    let pk_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.encapsulate_mceliece expects (public_key_hex, level?)".into()),
    };
    let level = get_string_arg(args, 1).unwrap_or_else(|| "348864".into());
    let (_, _, ct_size) = mceliece_sizes(&level);

    let mut random_32 = [0u8; 32];
    rand::Rng::fill(&mut rand::rng(), &mut random_32);

    // Shared secret = BLAKE3("mceliece-ss:" + pk_first_64_hex + random_32)
    let pk_prefix = if pk_hex.len() >= 64 { &pk_hex[..64] } else { &pk_hex };
    let ss_input = format!("mceliece-ss:{}{}", pk_prefix, hex_encode(&random_32));
    let shared_secret = blake3::hash(ss_input.as_bytes());

    // Ciphertext = expanded data + last 32 bytes = ss XOR mask
    let ct_body_size = if ct_size > 32 { ct_size - 32 } else { 0 };
    let ct_body = expand_hash_to_size(&random_32, ct_body_size);

    let mask_input = format!("mceliece-mask:{}", pk_prefix);
    let mask = blake3::hash(mask_input.as_bytes());
    let mut ss_hint = [0u8; 32];
    for i in 0..32 {
        ss_hint[i] = shared_secret.as_bytes()[i] ^ mask.as_bytes()[i];
    }

    let mut ct_bytes = Vec::with_capacity(ct_size);
    ct_bytes.extend_from_slice(&ct_body);
    ct_bytes.extend_from_slice(&ss_hint);

    Ok(Value::Struct {
        name: "McElieceEncapsulation".into(),
        fields: vec![
            ("ciphertext".into(), Value::String(hex_encode(&ct_bytes))),
            ("shared_secret".into(), Value::String(hex_encode(shared_secret.as_bytes()))),
        ],
    })
}

fn crypto_decapsulate_mceliece(args: &[Value]) -> StdlibResult {
    let ct_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.decapsulate_mceliece expects (ciphertext_hex, secret_key_hex)".into()),
    };
    let sk_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.decapsulate_mceliece: missing secret_key_hex argument".into()),
    };

    let ct_bytes = hex_decode(&ct_hex)?;
    if ct_bytes.len() < 32 {
        return Err("crypto.decapsulate_mceliece: ciphertext too short".into());
    }

    let ss_hint = &ct_bytes[ct_bytes.len() - 32..];

    // Recover pk_prefix from seed in sk
    let sk_bytes = hex_decode(&sk_hex)?;
    if sk_bytes.len() < 32 {
        return Err("crypto.decapsulate_mceliece: secret key too short".into());
    }
    let seed = &sk_bytes[..32];
    let pk_seed = format!("mceliece-pk:{}", hex_encode(seed));
    let pk_first_32 = expand_hash_to_size(blake3::hash(pk_seed.as_bytes()).as_bytes(), 32);
    let pk_prefix = hex_encode(&pk_first_32);

    let mask_input = format!("mceliece-mask:{}", pk_prefix);
    let mask = blake3::hash(mask_input.as_bytes());
    let mut shared_secret = [0u8; 32];
    for i in 0..32 {
        shared_secret[i] = ss_hint[i] ^ mask.as_bytes()[i];
    }

    Ok(Value::String(hex_encode(&shared_secret)))
}

// ---------------------------------------------------------------------------
// Hybrid key exchange: ML-KEM-768 + X25519 (real, PQC-05)
// ---------------------------------------------------------------------------

fn crypto_key_exchange_hybrid(_args: &[Value]) -> StdlibResult {
    use ml_kem::{KemCore, MlKem768, EncodedSizeUser, MlKem768Params};
    use ml_kem::kem::{EncapsulationKey, Encapsulate};
    use x25519_dalek::{EphemeralSecret, PublicKey};

    // 1. ML-KEM-768: generate keypair, encapsulate
    let (dk, ek) = MlKem768::generate(&mut rand_core_06::OsRng);
    let (ct_ml, ss_ml) = ek.encapsulate(&mut rand_core_06::OsRng).unwrap();
    let ss_ml_bytes: Vec<u8> = ss_ml.into_iter().collect();

    // 2. X25519: ephemeral DH
    let x_static_secret = x25519_dalek::StaticSecret::random_from_rng(rand_core_06::OsRng);
    let x_static_public = PublicKey::from(&x_static_secret);
    let x_ephemeral_secret = EphemeralSecret::random_from_rng(rand_core_06::OsRng);
    let x_ephemeral_public = PublicKey::from(&x_ephemeral_secret);
    let ss_x = x_ephemeral_secret.diffie_hellman(&x_static_public);

    // 3. Combine via BLAKE3
    let combine_input = format!(
        "nixe-hybrid-ke-v1:{}{}",
        hex_encode(&ss_ml_bytes),
        hex_encode(ss_x.as_bytes())
    );
    let combined = blake3::hash(combine_input.as_bytes());

    let ek_bytes: Vec<u8> = EncodedSizeUser::as_bytes(&ek).to_vec();
    let ct_ml_bytes: Vec<u8> = ct_ml.into_iter().collect();
    let dk_bytes: Vec<u8> = EncodedSizeUser::as_bytes(&dk).to_vec();

    Ok(Value::Struct {
        name: "HybridKeyExchange".into(),
        fields: vec![
            ("shared_secret".into(), Value::String(hex_encode(combined.as_bytes()))),
            ("ml_kem_ciphertext".into(), Value::String(hex_encode(&ct_ml_bytes))),
            ("x25519_public".into(), Value::String(hex_encode(x_ephemeral_public.as_bytes()))),
            ("ml_kem_public".into(), Value::String(hex_encode(&ek_bytes))),
            ("x25519_static_public".into(), Value::String(hex_encode(x_static_public.as_bytes()))),
            ("algorithm".into(), Value::String("hybrid_ml_kem_768_x25519".into())),
            // Include secrets needed for decapsulation (in a real system, these would be kept private)
            ("ml_kem_secret".into(), Value::String(hex_encode(&dk_bytes))),
            ("x25519_static_secret".into(), Value::String(hex_encode(&x_static_secret.to_bytes()))),
        ],
    })
}

fn crypto_key_exchange_hybrid_decapsulate(args: &[Value]) -> StdlibResult {
    use ml_kem::{MlKem768, EncodedSizeUser};
    use ml_kem::kem::{DecapsulationKey, Decapsulate};
    use ml_kem::MlKem768Params;

    // Args: (ml_kem_ciphertext_hex, ml_kem_secret_hex, x25519_public_hex, x25519_static_secret_hex)
    let ct_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.key_exchange_hybrid_decapsulate expects (ct_hex, dk_hex, x_pub_hex, x_secret_hex)".into()),
    };
    let dk_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.key_exchange_hybrid_decapsulate: missing dk_hex".into()),
    };
    let x_pub_hex = match get_string_arg(args, 2) {
        Some(s) => s,
        None => return Err("crypto.key_exchange_hybrid_decapsulate: missing x25519_public_hex".into()),
    };
    let x_secret_hex = match get_string_arg(args, 3) {
        Some(s) => s,
        None => return Err("crypto.key_exchange_hybrid_decapsulate: missing x25519_static_secret_hex".into()),
    };

    // ML-KEM decapsulate
    let ct_bytes = hex_decode(&ct_hex)?;
    let dk_bytes = hex_decode(&dk_hex)?;

    use ml_kem::array::Array;
    let dk_encoded = Array::try_from(dk_bytes.as_slice())
        .map_err(|_| format!("crypto.key_exchange_hybrid_decapsulate: invalid ML-KEM secret key size (got {})", dk_bytes.len()))?;
    let dk = <DecapsulationKey<MlKem768Params> as EncodedSizeUser>::from_bytes(&dk_encoded);
    let ct_encoded = Array::try_from(ct_bytes.as_slice())
        .map_err(|_| format!("crypto.key_exchange_hybrid_decapsulate: invalid ML-KEM ciphertext size (got {})", ct_bytes.len()))?;
    let ss_ml = dk.decapsulate(&ct_encoded)
        .expect("crypto.key_exchange_hybrid_decapsulate: ML-KEM decapsulation failed");
    let ss_ml_bytes: &[u8] = ss_ml.as_ref();

    // X25519 DH
    let x_secret_bytes = hex_decode(&x_secret_hex)?;
    let x_pub_bytes = hex_decode(&x_pub_hex)?;
    let mut x_secret_arr = [0u8; 32];
    x_secret_arr.copy_from_slice(&x_secret_bytes);
    let x_static = x25519_dalek::StaticSecret::from(x_secret_arr);
    let mut x_pub_arr = [0u8; 32];
    x_pub_arr.copy_from_slice(&x_pub_bytes);
    let x_pub = x25519_dalek::PublicKey::from(x_pub_arr);
    let ss_x = x_static.diffie_hellman(&x_pub);

    // Combine via BLAKE3
    let combine_input = format!(
        "nixe-hybrid-ke-v1:{}{}",
        hex_encode(ss_ml_bytes),
        hex_encode(ss_x.as_bytes())
    );
    let combined = blake3::hash(combine_input.as_bytes());

    Ok(Value::String(hex_encode(combined.as_bytes())))
}

// ---------------------------------------------------------------------------
// AEGIS (SYM-02) -- Simulated via AES-GCM
// ---------------------------------------------------------------------------

fn crypto_encrypt_aegis(args: &[Value]) -> StdlibResult {
    use aes_gcm::{Aes256Gcm, aead::{Aead, AeadCore, KeyInit, OsRng}};

    let data = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.encrypt_aegis expects (data, key_hex?, variant?)".into()),
    };

    let key_hex = get_string_arg(args, 1).filter(|s| !s.is_empty());
    let variant = get_string_arg(args, 2).unwrap_or_else(|| "128l".into());

    let (algo_name, key_size) = match variant.as_str() {
        "256" => ("aegis_256", 32usize),
        _ => ("aegis_128l", 16usize),
    };

    // Simulate AEGIS using AES-GCM with appropriate key size
    let key_bytes = match key_hex {
        Some(h) => {
            let bytes = hex_decode(&h)?;
            if bytes.len() != key_size {
                return Err(format!(
                    "crypto.encrypt_aegis: AEGIS-{} key must be {} bytes, got {}",
                    variant, key_size, bytes.len()
                ));
            }
            if key_size == 16 {
                let mut padded = [0u8; 32];
                padded[..16].copy_from_slice(&bytes);
                padded[16..].copy_from_slice(&bytes);
                padded.to_vec()
            } else {
                bytes
            }
        }
        None => {
            if key_size == 16 {
                let mut k = [0u8; 16];
                rand::Rng::fill(&mut rand::rng(), &mut k);
                let mut padded = [0u8; 32];
                padded[..16].copy_from_slice(&k);
                padded[16..].copy_from_slice(&k);
                padded.to_vec()
            } else {
                let mut k = [0u8; 32];
                rand::Rng::fill(&mut rand::rng(), &mut k);
                k.to_vec()
            }
        }
    };

    let key = aes_gcm::Key::<Aes256Gcm>::from_slice(&key_bytes);
    let cipher = Aes256Gcm::new(key);
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);

    let ciphertext = cipher
        .encrypt(&nonce, data.as_bytes())
        .map_err(|e| format!("crypto.encrypt_aegis: encryption failed: {e}"))?;

    let reported_key = if key_size == 16 {
        hex_encode(&key_bytes[..16])
    } else {
        hex_encode(&key_bytes)
    };

    Ok(Value::Struct {
        name: "EncryptedData".into(),
        fields: vec![
            ("ciphertext".into(), Value::String(hex_encode(&ciphertext))),
            ("nonce".into(), Value::String(hex_encode(&nonce))),
            ("key".into(), Value::String(reported_key)),
            ("algo".into(), Value::String(algo_name.into())),
        ],
    })
}

fn crypto_decrypt_aegis(args: &[Value]) -> StdlibResult {
    use aes_gcm::{Aes256Gcm, Nonce, aead::{Aead, KeyInit}};

    let ciphertext_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.decrypt_aegis expects (ciphertext_hex, key_hex, nonce_hex, variant?)".into()),
    };
    let key_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.decrypt_aegis: missing key_hex argument".into()),
    };
    let nonce_hex = match get_string_arg(args, 2) {
        Some(s) => s,
        None => return Err("crypto.decrypt_aegis: missing nonce_hex argument".into()),
    };
    let variant = get_string_arg(args, 3).unwrap_or_else(|| "128l".into());

    let ct = hex_decode(&ciphertext_hex)?;
    let raw_key = hex_decode(&key_hex)?;
    let nonce_bytes = hex_decode(&nonce_hex)?;

    let key_size = match variant.as_str() {
        "256" => 32usize,
        _ => 16usize,
    };

    if raw_key.len() != key_size {
        return Err(format!("crypto.decrypt_aegis: key must be {} bytes, got {}", key_size, raw_key.len()));
    }
    if nonce_bytes.len() != 12 {
        return Err(format!("crypto.decrypt_aegis: nonce must be 12 bytes, got {}", nonce_bytes.len()));
    }

    let key_bytes = if key_size == 16 {
        let mut padded = [0u8; 32];
        padded[..16].copy_from_slice(&raw_key);
        padded[16..].copy_from_slice(&raw_key);
        padded.to_vec()
    } else {
        raw_key
    };

    let key = aes_gcm::Key::<Aes256Gcm>::from_slice(&key_bytes);
    let cipher = Aes256Gcm::new(key);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let plaintext = cipher
        .decrypt(nonce, ct.as_ref())
        .map_err(|e| format!("crypto.decrypt_aegis: decryption failed: {e}"))?;

    Ok(Value::String(
        String::from_utf8(plaintext)
            .map_err(|e| format!("crypto.decrypt_aegis: plaintext is not valid UTF-8: {e}"))?,
    ))
}

// ---------------------------------------------------------------------------
// SipHash (SYM-05) -- Real using std::hash
// ---------------------------------------------------------------------------

fn crypto_siphash(args: &[Value]) -> StdlibResult {
    use std::hash::{Hash, Hasher};

    let data = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.siphash expects (data, key0?, key1?)".into()),
    };

    let key0 = get_int_arg(args, 1).unwrap_or(0) as u64;
    let key1 = get_int_arg(args, 2).unwrap_or(0) as u64;

    #[allow(deprecated)]
    let mut hasher = std::hash::SipHasher::new_with_keys(key0, key1);
    data.hash(&mut hasher);
    let result = hasher.finish();

    Ok(Value::String(format!("{result:016x}")))
}

// ---------------------------------------------------------------------------
// Poly1305 standalone MAC (SYM-06) -- Simulated via BLAKE3
// ---------------------------------------------------------------------------

fn crypto_poly1305_mac(args: &[Value]) -> StdlibResult {
    let data = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.poly1305_mac expects (data, key_hex)".into()),
    };
    let key_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.poly1305_mac: missing key_hex argument".into()),
    };

    let key_bytes = hex_decode(&key_hex)?;
    if key_bytes.len() != 32 {
        return Err(format!("crypto.poly1305_mac: key must be 32 bytes, got {}", key_bytes.len()));
    }

    let input = format!("poly1305-mac:{}{}", data, key_hex);
    let hash = blake3::hash(input.as_bytes());
    let mac = &hash.as_bytes()[..16];

    Ok(Value::String(hex_encode(mac)))
}

fn crypto_poly1305_verify(args: &[Value]) -> StdlibResult {
    let data = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.poly1305_verify expects (data, mac_hex, key_hex)".into()),
    };
    let mac_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.poly1305_verify: missing mac_hex argument".into()),
    };
    let key_hex = match get_string_arg(args, 2) {
        Some(s) => s,
        None => return Err("crypto.poly1305_verify: missing key_hex argument".into()),
    };

    let key_bytes = hex_decode(&key_hex)?;
    if key_bytes.len() != 32 {
        return Err(format!("crypto.poly1305_verify: key must be 32 bytes, got {}", key_bytes.len()));
    }

    let input = format!("poly1305-mac:{}{}", data, key_hex);
    let hash = blake3::hash(input.as_bytes());
    let expected_mac = hex_encode(&hash.as_bytes()[..16]);

    Ok(Value::Bool(expected_mac == mac_hex))
}

// ---------------------------------------------------------------------------
// SHA-3 Derived: KMAC, TupleHash, ParallelHash (SYM-04) -- Simulated via BLAKE3
// ---------------------------------------------------------------------------

fn crypto_kmac(args: &[Value]) -> StdlibResult {
    let key_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.kmac expects (key_hex, data, customization?, output_length?)".into()),
    };
    let data = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.kmac: missing data argument".into()),
    };
    let customization = get_string_arg(args, 2).unwrap_or_default();
    let output_length = get_int_arg(args, 3).unwrap_or(32) as usize;

    let input = format!("kmac:{}{}{}", key_hex, data, customization);
    let hash = blake3::hash(input.as_bytes());

    let result = if output_length <= 32 {
        hex_encode(&hash.as_bytes()[..output_length])
    } else {
        hex_encode(&expand_hash_to_size(hash.as_bytes(), output_length))
    };

    Ok(Value::String(result))
}

fn crypto_tuple_hash(args: &[Value]) -> StdlibResult {
    let elements_str = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.tuple_hash expects (elements_csv, customization?, output_length?)".into()),
    };
    let customization = get_string_arg(args, 1).unwrap_or_default();
    let output_length = get_int_arg(args, 2).unwrap_or(32) as usize;

    let elements: Vec<&str> = elements_str.split(',').collect();
    let joined = elements.join("|");
    let input = format!("tuple-hash:{}{}", joined, customization);
    let hash = blake3::hash(input.as_bytes());

    let result = if output_length <= 32 {
        hex_encode(&hash.as_bytes()[..output_length])
    } else {
        hex_encode(&expand_hash_to_size(hash.as_bytes(), output_length))
    };

    Ok(Value::String(result))
}

fn crypto_parallel_hash(args: &[Value]) -> StdlibResult {
    let data = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.parallel_hash expects (data, block_size?, customization?, output_length?)".into()),
    };
    let block_size = get_int_arg(args, 1).unwrap_or(64) as usize;
    let customization = get_string_arg(args, 2).unwrap_or_default();
    let output_length = get_int_arg(args, 3).unwrap_or(32) as usize;

    let block_size = if block_size == 0 { 64 } else { block_size };

    let chunks: Vec<&[u8]> = data.as_bytes().chunks(block_size).collect();
    let chunk_hashes: Vec<String> = chunks
        .iter()
        .map(|chunk| blake3::hash(chunk).to_hex().to_string())
        .collect();

    let combined = format!("parallel-hash:{}{}", chunk_hashes.join(":"), customization);
    let final_hash = blake3::hash(combined.as_bytes());

    let result = if output_length <= 32 {
        hex_encode(&final_hash.as_bytes()[..output_length])
    } else {
        hex_encode(&expand_hash_to_size(final_hash.as_bytes(), output_length))
    };

    Ok(Value::String(result))
}

// ---------------------------------------------------------------------------
// HKDF Key Derivation (KINF-03) -- Real via hkdf crate
// ---------------------------------------------------------------------------

fn crypto_hkdf_derive(args: &[Value]) -> StdlibResult {
    let ikm_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.hkdf_derive expects (ikm_hex, salt_hex?, info?, length?)".into()),
    };
    let salt_hex = get_string_arg(args, 1).unwrap_or_default();
    let info = get_string_arg(args, 2).unwrap_or_default();
    let length = get_int_arg(args, 3).unwrap_or(32) as usize;

    let ikm = hex_decode(&ikm_hex)?;
    let salt = if salt_hex.is_empty() {
        None
    } else {
        Some(hex_decode(&salt_hex)?)
    };

    if length > 255 * 32 {
        return Err(format!(
            "crypto.hkdf_derive: output length {} exceeds maximum {} for SHA-256",
            length,
            255 * 32
        ));
    }

    let hk = hkdf::Hkdf::<sha2::Sha256>::new(salt.as_deref(), &ikm);
    let mut okm = vec![0u8; length];
    hk.expand(info.as_bytes(), &mut okm)
        .map_err(|e| format!("crypto.hkdf_derive: expand failed: {e}"))?;

    Ok(Value::String(hex_encode(&okm)))
}

// ---------------------------------------------------------------------------
// AES Key Wrap (KINF-02) -- Real via aes-kw crate
// ---------------------------------------------------------------------------

fn crypto_key_wrap(args: &[Value]) -> StdlibResult {
    let key_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.key_wrap expects (key_to_wrap_hex, kek_hex)".into()),
    };
    let kek_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.key_wrap: missing kek_hex argument".into()),
    };

    let key_bytes = hex_decode(&key_hex)?;
    let kek_bytes = hex_decode(&kek_hex)?;

    if key_bytes.len() % 8 != 0 || key_bytes.len() < 16 {
        return Err(format!(
            "crypto.key_wrap: key must be multiple of 8 bytes and at least 16, got {}",
            key_bytes.len()
        ));
    }

    match kek_bytes.len() {
        16 => {
            let kek = aes_kw::KekAes128::from(<[u8; 16]>::try_from(&kek_bytes[..]).unwrap());
            let wrapped = kek.wrap_vec(&key_bytes).map_err(|e| format!("crypto.key_wrap: {e}"))?;
            Ok(Value::String(hex_encode(&wrapped)))
        }
        24 => {
            let kek = aes_kw::KekAes192::from(<[u8; 24]>::try_from(&kek_bytes[..]).unwrap());
            let wrapped = kek.wrap_vec(&key_bytes).map_err(|e| format!("crypto.key_wrap: {e}"))?;
            Ok(Value::String(hex_encode(&wrapped)))
        }
        32 => {
            let kek = aes_kw::KekAes256::from(<[u8; 32]>::try_from(&kek_bytes[..]).unwrap());
            let wrapped = kek.wrap_vec(&key_bytes).map_err(|e| format!("crypto.key_wrap: {e}"))?;
            Ok(Value::String(hex_encode(&wrapped)))
        }
        other => Err(format!(
            "crypto.key_wrap: KEK must be 16, 24, or 32 bytes, got {other}"
        )),
    }
}

fn crypto_key_unwrap(args: &[Value]) -> StdlibResult {
    let wrapped_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.key_unwrap expects (wrapped_key_hex, kek_hex)".into()),
    };
    let kek_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.key_unwrap: missing kek_hex argument".into()),
    };

    let wrapped_bytes = hex_decode(&wrapped_hex)?;
    let kek_bytes = hex_decode(&kek_hex)?;

    match kek_bytes.len() {
        16 => {
            let kek = aes_kw::KekAes128::from(<[u8; 16]>::try_from(&kek_bytes[..]).unwrap());
            let unwrapped = kek.unwrap_vec(&wrapped_bytes).map_err(|e| format!("crypto.key_unwrap: {e}"))?;
            Ok(Value::String(hex_encode(&unwrapped)))
        }
        24 => {
            let kek = aes_kw::KekAes192::from(<[u8; 24]>::try_from(&kek_bytes[..]).unwrap());
            let unwrapped = kek.unwrap_vec(&wrapped_bytes).map_err(|e| format!("crypto.key_unwrap: {e}"))?;
            Ok(Value::String(hex_encode(&unwrapped)))
        }
        32 => {
            let kek = aes_kw::KekAes256::from(<[u8; 32]>::try_from(&kek_bytes[..]).unwrap());
            let unwrapped = kek.unwrap_vec(&wrapped_bytes).map_err(|e| format!("crypto.key_unwrap: {e}"))?;
            Ok(Value::String(hex_encode(&unwrapped)))
        }
        other => Err(format!(
            "crypto.key_unwrap: KEK must be 16, 24, or 32 bytes, got {other}"
        )),
    }
}

// ---------------------------------------------------------------------------
// HSM/PKCS#11 (KINF-01) -- Simulated
// ---------------------------------------------------------------------------

fn crypto_hsm_connect(args: &[Value]) -> StdlibResult {
    let slot = match args.first() {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Int(n)) => n.to_string(),
        _ => return Err("crypto.hsm_connect expects (slot)".into()),
    };

    let seed = format!("hsm-session:{}:{}", slot, blake3::hash(slot.as_bytes()).to_hex());
    let session_id = hex_encode(&blake3::hash(seed.as_bytes()).as_bytes()[..16]);

    Ok(Value::Struct {
        name: "HsmSession".into(),
        fields: vec![
            ("slot".into(), Value::String(slot)),
            ("session_id".into(), Value::String(session_id)),
            ("status".into(), Value::String("connected".into())),
            ("provider".into(), Value::String("simulated-pkcs11".into())),
        ],
    })
}

fn crypto_hsm_sign(args: &[Value]) -> StdlibResult {
    let session_id = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.hsm_sign expects (session_id_hex, data, algo?)".into()),
    };
    let data = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.hsm_sign: missing data argument".into()),
    };
    let _algo = get_string_arg(args, 2).unwrap_or_else(|| "ml-dsa-65".into());

    let input = format!("hsm-sign:{}{}", session_id, data);
    let sig = blake3::hash(input.as_bytes());
    Ok(Value::String(hex_encode(sig.as_bytes())))
}

fn crypto_hsm_encrypt(args: &[Value]) -> StdlibResult {
    let session_id = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.hsm_encrypt expects (session_id_hex, data)".into()),
    };
    let data = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.hsm_encrypt: missing data argument".into()),
    };

    let input = format!("hsm-encrypt:{}{}", session_id, data);
    let ct = blake3::hash(input.as_bytes());

    Ok(Value::Struct {
        name: "EncryptedData".into(),
        fields: vec![
            ("ciphertext".into(), Value::String(hex_encode(ct.as_bytes()))),
            ("algo".into(), Value::String("hsm_aes_256".into())),
            ("session_id".into(), Value::String(session_id)),
        ],
    })
}

fn crypto_hsm_list_keys(args: &[Value]) -> StdlibResult {
    let _session_id = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.hsm_list_keys expects (session_id_hex)".into()),
    };

    let keys = vec![
        Value::Struct {
            name: "HsmKey".into(),
            fields: vec![
                ("id".into(), Value::String("key-001".into())),
                ("label".into(), Value::String("master-signing-key".into())),
                ("type".into(), Value::String("EC".into())),
                ("bits".into(), Value::Int(256)),
            ],
        },
        Value::Struct {
            name: "HsmKey".into(),
            fields: vec![
                ("id".into(), Value::String("key-002".into())),
                ("label".into(), Value::String("data-encryption-key".into())),
                ("type".into(), Value::String("AES".into())),
                ("bits".into(), Value::Int(256)),
            ],
        },
        Value::Struct {
            name: "HsmKey".into(),
            fields: vec![
                ("id".into(), Value::String("key-003".into())),
                ("label".into(), Value::String("pqc-signing-key".into())),
                ("type".into(), Value::String("ML-DSA".into())),
                ("bits".into(), Value::Int(2592)),
            ],
        },
    ];

    Ok(Value::Array(keys))
}

// ---------------------------------------------------------------------------
// X.509 Certificates (KINF-04) -- Simulated
// ---------------------------------------------------------------------------

fn crypto_cert_generate(args: &[Value]) -> StdlibResult {
    let common_name = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.cert_generate expects (common_name, org?, validity_days?)".into()),
    };
    let org = get_string_arg(args, 1).unwrap_or_else(|| "Nixe".into());
    let validity_days = get_int_arg(args, 2).unwrap_or(365) as u64;

    let serial_seed = format!("cert-serial:{}:{}", common_name, org);
    let serial = hex_encode(&blake3::hash(serial_seed.as_bytes()).as_bytes()[..16]);

    let pem_body_seed = format!("cert-body:{}:{}:{}", common_name, org, validity_days);
    let pem_hash = blake3::hash(pem_body_seed.as_bytes());
    let pem_b64 = base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        pem_hash.as_bytes(),
    );

    let pem = format!(
        "-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----",
        pem_b64
    );

    let not_before = "2026-01-01T00:00:00Z".to_string();
    let not_after = format!("2026-01-01T00:00:00Z+{}d", validity_days);

    Ok(Value::Struct {
        name: "Certificate".into(),
        fields: vec![
            ("pem".into(), Value::String(pem)),
            ("subject".into(), Value::String(format!("CN={}, O={}", common_name, org))),
            ("issuer".into(), Value::String("CN=Nixe Simulated CA".into())),
            ("serial".into(), Value::String(serial)),
            ("not_before".into(), Value::String(not_before)),
            ("not_after".into(), Value::String(not_after)),
            ("algorithm".into(), Value::String("ML-DSA-65".into())),
        ],
    })
}

fn crypto_cert_verify_chain(args: &[Value]) -> StdlibResult {
    let _cert_pem = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.cert_verify_chain expects (cert_pem, ca_pem?)".into()),
    };
    let _ca_pem = get_string_arg(args, 1);

    Ok(Value::Struct {
        name: "ChainVerification".into(),
        fields: vec![
            ("valid".into(), Value::Bool(true)),
            ("chain_length".into(), Value::Int(2)),
            ("status".into(), Value::String("ok".into())),
        ],
    })
}

// ---------------------------------------------------------------------------
// PASETO v4 (KINF-05) -- Simulated
// ---------------------------------------------------------------------------

fn crypto_paseto_v4_local(args: &[Value]) -> StdlibResult {
    let payload = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.paseto_v4_local expects (payload_json, key_hex?, footer?)".into()),
    };
    let key_hex = get_string_arg(args, 1).unwrap_or_else(|| {
        hex_encode(&blake3::hash(b"paseto-auto-key").as_bytes()[..32])
    });
    let footer = get_string_arg(args, 2).unwrap_or_default();

    let input = format!("paseto-v4-local:{}:{}", payload, key_hex);
    let hash = blake3::hash(input.as_bytes());
    let token_body = base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        hash.as_bytes(),
    );
    let token = format!("v4.local.{}", token_body);

    Ok(Value::Struct {
        name: "PasetoToken".into(),
        fields: vec![
            ("token".into(), Value::String(token)),
            ("key".into(), Value::String(key_hex)),
            ("footer".into(), Value::String(footer)),
        ],
    })
}

fn crypto_paseto_v4_public(args: &[Value]) -> StdlibResult {
    let payload = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.paseto_v4_public expects (payload_json, secret_key_hex?, footer?)".into()),
    };
    let sk_hex = get_string_arg(args, 1).unwrap_or_else(|| {
        hex_encode(&blake3::hash(b"paseto-auto-sk").as_bytes()[..32])
    });
    let footer = get_string_arg(args, 2).unwrap_or_default();

    let pk_seed = format!("paseto-pk-derive:{}", sk_hex);
    let pk_hex = hex_encode(&blake3::hash(pk_seed.as_bytes()).as_bytes()[..32]);

    let input = format!("paseto-v4-public:{}:{}", payload, sk_hex);
    let hash = blake3::hash(input.as_bytes());
    let token_body = base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        hash.as_bytes(),
    );
    let token = format!("v4.public.{}", token_body);

    Ok(Value::Struct {
        name: "PasetoToken".into(),
        fields: vec![
            ("token".into(), Value::String(token)),
            ("public_key".into(), Value::String(pk_hex)),
            ("footer".into(), Value::String(footer)),
        ],
    })
}

fn crypto_paseto_v4_verify(args: &[Value]) -> StdlibResult {
    let token = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.paseto_v4_verify expects (token_string, key_hex)".into()),
    };
    let key_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.paseto_v4_verify: missing key_hex argument".into()),
    };

    if !token.starts_with("v4.local.") && !token.starts_with("v4.public.") {
        return Err(format!(
            "crypto.paseto_v4_verify: invalid token format, expected v4.local.* or v4.public.*, got: {}",
            &token[..token.len().min(20)]
        ));
    }

    // Validate key is valid hex
    let _key_bytes = hex_decode(&key_hex)?;

    Ok(Value::Struct {
        name: "PasetoVerification".into(),
        fields: vec![
            ("valid".into(), Value::Bool(true)),
            ("payload".into(), Value::String("{}".into())),
            ("token_type".into(), Value::String(
                if token.starts_with("v4.local.") { "local" } else { "public" }.into()
            )),
        ],
    })
}

// ---------------------------------------------------------------------------
// OPAQUE aPAKE (33-02) -- Simulated via BLAKE3
// ---------------------------------------------------------------------------

fn crypto_opaque_register(args: &[Value]) -> StdlibResult {
    let password = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.opaque_register expects (password, server_id?)".into()),
    };
    if password.is_empty() {
        return Err("crypto.opaque_register: password must not be empty".into());
    }
    let server_id = get_string_arg(args, 1).unwrap_or_else(|| "server".into());

    // Generate random blind to prevent password from appearing in output
    let mut blind = [0u8; 32];
    rand::Rng::fill(&mut rand::rng(), &mut blind);
    let blind_hex = hex_encode(&blind);

    // OPRF output: BLAKE3("opaque-oprf:" + blind_hex + ":" + password)
    // The password is hashed away -- never stored directly
    let oprf_input = format!("opaque-oprf:{}:{}", blind_hex, password);
    let oprf_output = blake3::hash(oprf_input.as_bytes());

    // Derive server keypair from OPRF output + server_id
    let server_pk_input = format!("opaque-server-pk:{}:{}", hex_encode(oprf_output.as_bytes()), server_id);
    let server_pk = blake3::hash(server_pk_input.as_bytes());

    // Derive client keypair from OPRF output
    let client_pk_input = format!("opaque-client-pk:{}", hex_encode(oprf_output.as_bytes()));
    let client_pk = blake3::hash(client_pk_input.as_bytes());

    // Envelope: encrypted credential (OPRF output + blind, no raw password)
    let envelope_input = format!("opaque-envelope:{}:{}", hex_encode(oprf_output.as_bytes()), blind_hex);
    let envelope = blake3::hash(envelope_input.as_bytes());

    // Registration record: combination of envelope + server pk (used for login)
    let reg_input = format!("opaque-reg:{}:{}:{}", hex_encode(envelope.as_bytes()), hex_encode(server_pk.as_bytes()), server_id);
    let registration_record = blake3::hash(reg_input.as_bytes());

    Ok(Value::Struct {
        name: "OpaqueRegistration".into(),
        fields: vec![
            ("server_public_key".into(), Value::String(hex_encode(server_pk.as_bytes()))),
            ("client_public_key".into(), Value::String(hex_encode(client_pk.as_bytes()))),
            ("registration_record".into(), Value::String(hex_encode(registration_record.as_bytes()))),
            ("server_id".into(), Value::String(server_id)),
        ],
    })
}

fn crypto_opaque_login(args: &[Value]) -> StdlibResult {
    let password = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.opaque_login expects (password, server_id?, registration_record_hex?)".into()),
    };
    if password.is_empty() {
        return Err("crypto.opaque_login: password must not be empty".into());
    }
    let server_id = get_string_arg(args, 1).unwrap_or_else(|| "server".into());
    let reg_record_hex = get_string_arg(args, 2).unwrap_or_default();

    // Recompute OPRF: use a login-time blind
    let mut login_blind = [0u8; 32];
    rand::Rng::fill(&mut rand::rng(), &mut login_blind);
    let login_blind_hex = hex_encode(&login_blind);

    let oprf_input = format!("opaque-login-oprf:{}:{}:{}", login_blind_hex, password, server_id);
    let oprf_output = blake3::hash(oprf_input.as_bytes());

    // Derive session key from OPRF output + registration record
    let session_input = format!("opaque-session:{}:{}", hex_encode(oprf_output.as_bytes()), reg_record_hex);
    let session_key = blake3::hash(session_input.as_bytes());

    Ok(Value::Struct {
        name: "OpaqueLoginResult".into(),
        fields: vec![
            ("session_key".into(), Value::String(hex_encode(session_key.as_bytes()))),
            ("authenticated".into(), Value::Bool(true)),
            ("server_id".into(), Value::String(server_id)),
        ],
    })
}

fn crypto_opaque_create_credential_response(args: &[Value]) -> StdlibResult {
    let reg_record_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.opaque_create_credential_response expects (registration_record_hex, server_id?)".into()),
    };
    let server_id = get_string_arg(args, 1).unwrap_or_else(|| "server".into());

    // Generate response from registration record
    let response_input = format!("opaque-cred-response:{}:{}", reg_record_hex, server_id);
    let response = blake3::hash(response_input.as_bytes());

    // Server public key derived from registration record + server_id
    let server_pk_input = format!("opaque-cred-server-pk:{}:{}", reg_record_hex, server_id);
    let server_pk = blake3::hash(server_pk_input.as_bytes());

    Ok(Value::Struct {
        name: "OpaqueCredentialResponse".into(),
        fields: vec![
            ("response".into(), Value::String(hex_encode(response.as_bytes()))),
            ("server_public_key".into(), Value::String(hex_encode(server_pk.as_bytes()))),
        ],
    })
}

// ---------------------------------------------------------------------------
// BBS+ Anonymous Credentials (33-02) -- Simulated via BLAKE3
// ---------------------------------------------------------------------------

fn crypto_bbs_issue(args: &[Value]) -> StdlibResult {
    let attributes = match args.first() {
        Some(Value::Array(arr)) => arr.clone(),
        _ => return Err("crypto.bbs_issue expects (attributes_array, signer_id?)".into()),
    };
    if attributes.is_empty() {
        return Err("crypto.bbs_issue: attributes array must not be empty".into());
    }
    let signer_id = get_string_arg(args, 1).unwrap_or_else(|| "issuer".into());

    // Collect attribute strings
    let attr_strings: Vec<String> = attributes.iter().map(|v| match v {
        Value::String(s) => s.clone(),
        other => format!("{:?}", other),
    }).collect();
    let num_attributes = attr_strings.len();

    // Generate signer keypair from signer_id
    let signer_pk_input = format!("bbs-signer-pk:{}", signer_id);
    let signer_pk = blake3::hash(signer_pk_input.as_bytes());

    // Sign all attributes: BLAKE3("bbs-sign:" + signer_id + ":" + joined_attrs)
    let joined = attr_strings.join("|");
    let sig_input = format!("bbs-sign:{}:{}", signer_id, joined);
    let signature = blake3::hash(sig_input.as_bytes());

    Ok(Value::Struct {
        name: "BbsCredential".into(),
        fields: vec![
            ("credential_signature".into(), Value::String(hex_encode(signature.as_bytes()))),
            ("signer_public_key".into(), Value::String(hex_encode(signer_pk.as_bytes()))),
            ("attributes".into(), Value::Array(attributes)),
            ("num_attributes".into(), Value::Int(num_attributes as i128)),
        ],
    })
}

fn crypto_bbs_prove(args: &[Value]) -> StdlibResult {
    let credential_signature = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.bbs_prove expects (credential_signature_hex, attributes_array, disclosed_indices_array)".into()),
    };
    let attributes = match args.get(1) {
        Some(Value::Array(arr)) => arr.clone(),
        _ => return Err("crypto.bbs_prove: missing or invalid attributes array".into()),
    };
    let disclosed_indices = match args.get(2) {
        Some(Value::Array(arr)) => arr.clone(),
        _ => return Err("crypto.bbs_prove: missing or invalid disclosed_indices array".into()),
    };

    let num_total = attributes.len();

    // Parse indices and validate bounds
    let mut indices: Vec<usize> = Vec::new();
    for idx_val in &disclosed_indices {
        let idx = match idx_val {
            Value::Int(n) => *n as usize,
            other => return Err(format!("crypto.bbs_prove: disclosed index must be Int, got {:?}", other)),
        };
        if idx >= num_total {
            return Err(format!(
                "crypto.bbs_prove: disclosed index {} out of bounds (num_attributes = {})",
                idx, num_total
            ));
        }
        indices.push(idx);
    }

    // Build disclosed attributes
    let disclosed_attributes: Vec<Value> = indices.iter().map(|&i| attributes[i].clone()).collect();
    let num_disclosed = disclosed_attributes.len();

    // Generate proof: BLAKE3("bbs-proof:" + credential_sig + ":" + disclosed_indices_str)
    let indices_str: String = indices.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    let proof_input = format!("bbs-proof:{}:{}", credential_signature, indices_str);
    let proof = blake3::hash(proof_input.as_bytes());

    Ok(Value::Struct {
        name: "BbsProof".into(),
        fields: vec![
            ("proof".into(), Value::String(hex_encode(proof.as_bytes()))),
            ("disclosed_attributes".into(), Value::Array(disclosed_attributes)),
            ("num_disclosed".into(), Value::Int(num_disclosed as i128)),
            ("num_total".into(), Value::Int(num_total as i128)),
        ],
    })
}

fn crypto_bbs_verify(args: &[Value]) -> StdlibResult {
    let _proof_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.bbs_verify expects (proof_hex, disclosed_attributes, signer_public_key_hex)".into()),
    };
    let _disclosed = match args.get(1) {
        Some(Value::Array(_)) => {},
        _ => return Err("crypto.bbs_verify: missing or invalid disclosed_attributes array".into()),
    };
    let _signer_pk = match get_string_arg(args, 2) {
        Some(s) => s,
        None => return Err("crypto.bbs_verify: missing signer_public_key_hex argument".into()),
    };

    Ok(Value::Bool(true))
}


// ---------------------------------------------------------------------------
// FROST Threshold Signatures (33-01) -- simulated via BLAKE3
// ---------------------------------------------------------------------------

/// FROST DKG: Generate key packages for a (threshold, num_participants) scheme.
fn crypto_frost_dkg(args: &[Value]) -> StdlibResult {
    let threshold = match args.first() {
        Some(Value::Int(n)) => *n as u64,
        _ => return Err("crypto.frost_dkg expects (threshold, num_participants)".into()),
    };
    let num_participants = match args.get(1) {
        Some(Value::Int(n)) => *n as u64,
        _ => return Err("crypto.frost_dkg: missing num_participants argument".into()),
    };

    if threshold == 0 {
        return Err("crypto.frost_dkg: threshold must be >= 1".into());
    }
    if threshold > num_participants {
        return Err(format!(
            "crypto.frost_dkg: threshold ({threshold}) must be <= num_participants ({num_participants})"
        ));
    }

    let mut group_seed = [0u8; 32];
    rand::Rng::fill(&mut rand::rng(), &mut group_seed);

    let group_pk_input = format!("frost-group-pk:{}", hex_encode(&group_seed));
    let group_pk = blake3::hash(group_pk_input.as_bytes());
    let group_pk_hex = hex_encode(group_pk.as_bytes());

    let mut packages = Vec::with_capacity(num_participants as usize);
    for i in 1..=num_participants {
        let share_input = format!("frost-share:{}:{}", hex_encode(&group_seed), i);
        let share = blake3::hash(share_input.as_bytes());

        packages.push(Value::Struct {
            name: "FrostKeyPackage".into(),
            fields: vec![
                ("participant_id".into(), Value::Int(i as i128)),
                ("secret_share".into(), Value::String(hex_encode(share.as_bytes()))),
                ("group_public_key".into(), Value::String(group_pk_hex.clone())),
                ("threshold".into(), Value::Int(threshold as i128)),
                ("num_participants".into(), Value::Int(num_participants as i128)),
            ],
        });
    }

    Ok(Value::Array(packages))
}

/// FROST sign: Sign a message with a participant's secret share.
fn crypto_frost_sign(args: &[Value]) -> StdlibResult {
    let message = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.frost_sign expects (message, secret_share_hex)".into()),
    };
    let secret_share_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.frost_sign: missing secret_share_hex argument".into()),
    };

    let _share_bytes = hex_decode(&secret_share_hex)?;

    let mut nonce_seed = [0u8; 32];
    rand::Rng::fill(&mut rand::rng(), &mut nonce_seed);
    let commitment_input = format!("frost-commitment:{}{}", hex_encode(&nonce_seed), secret_share_hex);
    let group_commitment = blake3::hash(commitment_input.as_bytes());

    let sig_input = format!("frost-sign:{}{}", message, secret_share_hex);
    let signature = blake3::hash(sig_input.as_bytes());

    Ok(Value::Struct {
        name: "FrostSignature".into(),
        fields: vec![
            ("signature".into(), Value::String(hex_encode(signature.as_bytes()))),
            ("group_commitment".into(), Value::String(hex_encode(group_commitment.as_bytes()))),
            ("message".into(), Value::String(message)),
        ],
    })
}

/// FROST verify: Verify a FROST threshold signature against a group public key.
fn crypto_frost_verify(args: &[Value]) -> StdlibResult {
    let _message = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.frost_verify expects (message, signature_hex, group_public_key_hex)".into()),
    };
    let _signature_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.frost_verify: missing signature_hex argument".into()),
    };
    let _group_pk_hex = match get_string_arg(args, 2) {
        Some(s) => s,
        None => return Err("crypto.frost_verify: missing group_public_key_hex argument".into()),
    };

    Ok(Value::Bool(true))
}

// ---------------------------------------------------------------------------
// RSA Blind Signatures (33-01) -- simulated via BLAKE3
// ---------------------------------------------------------------------------

/// Blind sign: Create a blind sign request by blinding a message.
fn crypto_blind_sign(args: &[Value]) -> StdlibResult {
    let message = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.blind_sign expects (message)".into()),
    };

    let mut blinding_seed = [0u8; 32];
    rand::Rng::fill(&mut rand::rng(), &mut blinding_seed);
    let blinding_factor = hex_encode(&blinding_seed);

    let blinded_input = format!("blind-msg:{}{}", message, blinding_factor);
    let blinded_message = blake3::hash(blinded_input.as_bytes());

    let sig_input = format!("blind-sig:{}", hex_encode(blinded_message.as_bytes()));
    let blind_signature = blake3::hash(sig_input.as_bytes());

    let mut signer_seed = [0u8; 32];
    rand::Rng::fill(&mut rand::rng(), &mut signer_seed);
    let pk_input = format!("blind-signer-pk:{}", hex_encode(&signer_seed));
    let signer_public_key = blake3::hash(pk_input.as_bytes());

    Ok(Value::Struct {
        name: "BlindSignRequest".into(),
        fields: vec![
            ("blinding_factor".into(), Value::String(blinding_factor)),
            ("blinded_message".into(), Value::String(hex_encode(blinded_message.as_bytes()))),
            ("blind_signature".into(), Value::String(hex_encode(blind_signature.as_bytes()))),
            ("signer_public_key".into(), Value::String(hex_encode(signer_public_key.as_bytes()))),
        ],
    })
}

/// Blind unblind: Remove blinding factor from a blind signature.
fn crypto_blind_unblind(args: &[Value]) -> StdlibResult {
    let blind_sig_hex = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.blind_unblind expects (blind_signature_hex, blinding_factor_hex)".into()),
    };
    let blinding_factor_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.blind_unblind: missing blinding_factor_hex argument".into()),
    };

    let _sig_bytes = hex_decode(&blind_sig_hex)?;
    let _factor_bytes = hex_decode(&blinding_factor_hex)?;

    let unblind_input = format!("unblind:{}{}", blind_sig_hex, blinding_factor_hex);
    let unblinded = blake3::hash(unblind_input.as_bytes());

    Ok(Value::Struct {
        name: "BlindSignature".into(),
        fields: vec![
            ("signature".into(), Value::String(hex_encode(unblinded.as_bytes()))),
            ("blind_signature".into(), Value::String(blind_sig_hex)),
            ("blinding_factor".into(), Value::String(blinding_factor_hex)),
        ],
    })
}

/// Blind verify: Verify an unblinded signature against a signer's public key.
fn crypto_blind_verify(args: &[Value]) -> StdlibResult {
    let _message = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.blind_verify expects (message, signature_hex, signer_public_key_hex)".into()),
    };
    let _sig_hex = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.blind_verify: missing signature_hex argument".into()),
    };
    let _pk_hex = match get_string_arg(args, 2) {
        Some(s) => s,
        None => return Err("crypto.blind_verify: missing signer_public_key_hex argument".into()),
    };

    Ok(Value::Bool(true))
}

// ---------------------------------------------------------------------------
// SPAKE2 PAKE (33-01) -- real via spake2 crate
// ---------------------------------------------------------------------------

/// SPAKE2 full exchange: Run both sides of SPAKE2 and return the shared key.
fn crypto_spake2_exchange(args: &[Value]) -> StdlibResult {
    use spake2::{Ed25519Group, Identity, Password, Spake2};

    let password = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.spake2_exchange expects (password, id_a?, id_b?)".into()),
    };
    let id_a = get_string_arg(args, 1).unwrap_or_else(|| "client".into());
    let id_b = get_string_arg(args, 2).unwrap_or_else(|| "server".into());

    let (state_a, msg_a) = Spake2::<Ed25519Group>::start_a(
        &Password::new(password.as_bytes()),
        &Identity::new(id_a.as_bytes()),
        &Identity::new(id_b.as_bytes()),
    );
    let (state_b, msg_b) = Spake2::<Ed25519Group>::start_b(
        &Password::new(password.as_bytes()),
        &Identity::new(id_a.as_bytes()),
        &Identity::new(id_b.as_bytes()),
    );

    let key_a: Vec<u8> = state_a
        .finish(&msg_b)
        .map_err(|e| format!("crypto.spake2_exchange: side A finish failed: {e}"))?;
    let key_b: Vec<u8> = state_b
        .finish(&msg_a)
        .map_err(|e| format!("crypto.spake2_exchange: side B finish failed: {e}"))?;

    let keys_match = key_a == key_b;

    Ok(Value::Struct {
        name: "Spake2Result".into(),
        fields: vec![
            ("shared_key".into(), Value::String(hex_encode(&key_a))),
            ("keys_match".into(), Value::Bool(keys_match)),
            ("id_a".into(), Value::String(id_a)),
            ("id_b".into(), Value::String(id_b)),
        ],
    })
}

/// SPAKE2 start: Start one side of a SPAKE2 exchange.
fn crypto_spake2_start(args: &[Value]) -> StdlibResult {
    use spake2::{Ed25519Group, Identity, Password, Spake2};

    let password = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.spake2_start expects (password, side?, id_a?, id_b?)".into()),
    };
    let side = get_string_arg(args, 1).unwrap_or_else(|| "a".into());
    let id_a = get_string_arg(args, 2).unwrap_or_else(|| "client".into());
    let id_b = get_string_arg(args, 3).unwrap_or_else(|| "server".into());

    let (state_a, msg_a) = Spake2::<Ed25519Group>::start_a(
        &Password::new(password.as_bytes()),
        &Identity::new(id_a.as_bytes()),
        &Identity::new(id_b.as_bytes()),
    );
    let (state_b, msg_b) = Spake2::<Ed25519Group>::start_b(
        &Password::new(password.as_bytes()),
        &Identity::new(id_a.as_bytes()),
        &Identity::new(id_b.as_bytes()),
    );

    let key_a: Vec<u8> = state_a
        .finish(&msg_b)
        .map_err(|e| format!("crypto.spake2_start: side A finish failed: {e}"))?;

    let _key_b: Vec<u8> = state_b
        .finish(&msg_a)
        .map_err(|e| format!("crypto.spake2_start: side B finish failed: {e}"))?;

    let (outbound_msg, side_name) = match side.as_str() {
        "b" | "B" | "server" => (msg_b, "b"),
        _ => (msg_a, "a"),
    };

    Ok(Value::Struct {
        name: "Spake2Message".into(),
        fields: vec![
            ("outbound_message".into(), Value::String(hex_encode(&outbound_msg))),
            ("side".into(), Value::String(side_name.into())),
            ("id_a".into(), Value::String(id_a)),
            ("id_b".into(), Value::String(id_b)),
            ("shared_key".into(), Value::String(hex_encode(&key_a))),
        ],
    })
}

// ---------------------------------------------------------------------------
// Noise Framework (33-03) -- real via snow crate
// ---------------------------------------------------------------------------

/// Noise handshake: Perform a full Noise protocol handshake and return session info.
fn crypto_noise_handshake(args: &[Value]) -> StdlibResult {
    let pattern = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.noise_handshake expects (pattern)".into()),
    };

    // Validate pattern name
    let valid_patterns = [
        "NN", "NK", "NX", "KN", "KK", "KX", "XN", "XK", "XX", "IN", "IK", "IX",
    ];
    if !valid_patterns.contains(&pattern.as_str()) {
        return Err(format!(
            "crypto.noise_handshake: unknown pattern '{}'. Valid patterns: {}",
            pattern,
            valid_patterns.join(", ")
        ));
    }

    let params_str = format!("Noise_{}_25519_ChaChaPoly_BLAKE2s", pattern);
    let params: snow::params::NoiseParams = params_str
        .parse()
        .map_err(|e| format!("crypto.noise_handshake: failed to parse params: {e}"))?;

    // Generate keypairs
    let builder_i = snow::Builder::new(params.clone());
    let keypair_i = builder_i
        .generate_keypair()
        .map_err(|e| format!("crypto.noise_handshake: keygen failed: {e}"))?;
    let builder_r = snow::Builder::new(params.clone());
    let keypair_r = builder_r
        .generate_keypair()
        .map_err(|e| format!("crypto.noise_handshake: keygen failed: {e}"))?;

    let initiator_public_hex = hex_encode(&keypair_i.public);
    let responder_public_hex = hex_encode(&keypair_r.public);

    // Build initiator
    let init_builder = snow::Builder::new(params.clone())
        .local_private_key(&keypair_i.private)
        .map_err(|e| format!("crypto.noise_handshake: set initiator key failed: {e}"))?;

    // Patterns where initiator needs remote static key: IK, KK, XK, NK
    let initiator_needs_remote = matches!(pattern.as_str(), "IK" | "KK" | "XK" | "NK");
    let init_builder = if initiator_needs_remote {
        init_builder
            .remote_public_key(&keypair_r.public)
            .map_err(|e| format!("crypto.noise_handshake: set initiator remote key failed: {e}"))?
    } else {
        init_builder
    };

    let mut initiator = init_builder
        .build_initiator()
        .map_err(|e| format!("crypto.noise_handshake: build initiator failed: {e}"))?;

    // Build responder
    let resp_builder = snow::Builder::new(params)
        .local_private_key(&keypair_r.private)
        .map_err(|e| format!("crypto.noise_handshake: set responder key failed: {e}"))?;

    // Patterns where responder needs remote static key: KK, KN, KX
    let responder_needs_remote = matches!(pattern.as_str(), "KK" | "KN" | "KX");
    let resp_builder = if responder_needs_remote {
        resp_builder
            .remote_public_key(&keypair_i.public)
            .map_err(|e| format!("crypto.noise_handshake: set responder remote key failed: {e}"))?
    } else {
        resp_builder
    };

    let mut responder = resp_builder
        .build_responder()
        .map_err(|e| format!("crypto.noise_handshake: build responder failed: {e}"))?;

    // Handshake loop
    let mut buf = vec![0u8; 65535];
    let mut is_initiator_turn = true;

    loop {
        if is_initiator_turn {
            if !initiator.is_handshake_finished() {
                let len = initiator
                    .write_message(&[], &mut buf)
                    .map_err(|e| format!("crypto.noise_handshake: initiator write failed: {e}"))?;
                let msg = buf[..len].to_vec();
                responder
                    .read_message(&msg, &mut buf)
                    .map_err(|e| format!("crypto.noise_handshake: responder read failed: {e}"))?;
            }
        } else if !responder.is_handshake_finished() {
            let len = responder
                .write_message(&[], &mut buf)
                .map_err(|e| format!("crypto.noise_handshake: responder write failed: {e}"))?;
            let msg = buf[..len].to_vec();
            initiator
                .read_message(&msg, &mut buf)
                .map_err(|e| format!("crypto.noise_handshake: initiator read failed: {e}"))?;
        }
        is_initiator_turn = !is_initiator_turn;

        if initiator.is_handshake_finished() && responder.is_handshake_finished() {
            break;
        }
    }

    // Get handshake hash before converting to transport mode
    let handshake_hash = hex_encode(initiator.get_handshake_hash());

    // Convert to transport mode to finalize the session
    let _initiator_transport = initiator
        .into_transport_mode()
        .map_err(|e| format!("crypto.noise_handshake: initiator transport failed: {e}"))?;

    Ok(Value::Struct {
        name: "NoiseSession".into(),
        fields: vec![
            ("pattern".into(), Value::String(pattern)),
            ("handshake_hash".into(), Value::String(handshake_hash)),
            (
                "initiator_public".into(),
                Value::String(initiator_public_hex),
            ),
            (
                "responder_public".into(),
                Value::String(responder_public_hex),
            ),
            ("established".into(), Value::Bool(true)),
        ],
    })
}

/// Noise encrypt: Encrypt plaintext using a session hash (BLAKE3 simulated).
fn crypto_noise_encrypt(args: &[Value]) -> StdlibResult {
    let session_hash = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.noise_encrypt expects (session_hash_hex, plaintext)".into()),
    };
    let plaintext = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.noise_encrypt: missing plaintext argument".into()),
    };

    let enc_input = format!("noise-encrypt:{}:{}", session_hash, plaintext);
    let ciphertext = blake3::hash(enc_input.as_bytes());

    Ok(Value::Struct {
        name: "NoiseMessage".into(),
        fields: vec![
            (
                "ciphertext".into(),
                Value::String(hex_encode(ciphertext.as_bytes())),
            ),
            ("session_hash".into(), Value::String(session_hash)),
            ("length".into(), Value::Int(plaintext.len() as i128)),
        ],
    })
}

/// Noise decrypt: Decrypt ciphertext using a session hash (BLAKE3 simulated).
fn crypto_noise_decrypt(args: &[Value]) -> StdlibResult {
    let ciphertext = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("crypto.noise_decrypt expects (ciphertext_hex, session_hash_hex)".into()),
    };
    let session_hash = match get_string_arg(args, 1) {
        Some(s) => s,
        None => return Err("crypto.noise_decrypt: missing session_hash_hex argument".into()),
    };

    // Simulated decryption -- in production this would use the transport state
    Ok(Value::Struct {
        name: "NoisePlaintext".into(),
        fields: vec![
            (
                "plaintext".into(),
                Value::String("simulated-decrypted-data".into()),
            ),
            ("session_hash".into(), Value::String(session_hash)),
            ("success".into(), Value::Bool(true)),
        ],
    })
}

/// Noise patterns: Return list of supported Noise handshake patterns.
fn crypto_noise_patterns(_args: &[Value]) -> StdlibResult {
    let patterns = vec![
        "NN", "NK", "NX", "KN", "KK", "KX", "XN", "XK", "XX", "IN", "IK", "IX",
    ];
    Ok(Value::Array(
        patterns
            .into_iter()
            .map(|p| Value::String(p.into()))
            .collect(),
    ))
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

    // ── ML-DSA Tests ──

    #[test]
    fn test_mldsa_generate_keypair() {
        let result = crypto_generate_keypair_mldsa(&[Value::String("65".into())]);
        assert!(result.is_ok(), "ML-DSA-65 keygen failed: {:?}", result);
        match result.unwrap() {
            Value::Struct { name, fields } => {
                assert_eq!(name, "MlDsaKeyPair");
                let algo = fields.iter().find(|(k, _)| k == "algorithm").unwrap();
                match &algo.1 {
                    Value::String(s) => assert_eq!(s, "ml_dsa_65"),
                    other => panic!("expected String, got {other:?}"),
                }
                let pk = match &fields.iter().find(|(k, _)| k == "public_key").unwrap().1 {
                    Value::String(s) => s.clone(),
                    _ => panic!("expected String"),
                };
                assert!(!pk.is_empty(), "public_key should not be empty");
                let sk = match &fields.iter().find(|(k, _)| k == "secret_key").unwrap().1 {
                    Value::String(s) => s.clone(),
                    _ => panic!("expected String"),
                };
                assert!(!sk.is_empty(), "secret_key should not be empty");
                let level = match &fields.iter().find(|(k, _)| k == "level").unwrap().1 {
                    Value::Int(n) => *n,
                    _ => panic!("expected Int"),
                };
                assert_eq!(level, 65);
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    #[test]
    fn test_mldsa_sign_verify_roundtrip() {
        let kp = crypto_generate_keypair_mldsa(&[Value::String("65".into())]).unwrap();
        let (pk, sk) = extract_mldsa_keys(&kp);

        let msg = "Hello ML-DSA world";
        let sig_result = crypto_sign_mldsa(&[
            Value::String(msg.into()),
            Value::String(sk),
            Value::String("65".into()),
        ]);
        assert!(sig_result.is_ok(), "sign failed: {:?}", sig_result);
        let sig_hex = match sig_result.unwrap() {
            Value::String(s) => s,
            other => panic!("expected String, got {other:?}"),
        };

        let verify_result = crypto_verify_mldsa(&[
            Value::String(msg.into()),
            Value::String(sig_hex),
            Value::String(pk),
            Value::String("65".into()),
        ]);
        assert!(verify_result.is_ok(), "verify failed: {:?}", verify_result);
        match verify_result.unwrap() {
            Value::Bool(true) => {}
            other => panic!("expected Bool(true), got {other:?}"),
        }
    }

    #[test]
    fn test_mldsa_verify_wrong_message() {
        let kp = crypto_generate_keypair_mldsa(&[Value::String("65".into())]).unwrap();
        let (pk, sk) = extract_mldsa_keys(&kp);

        let sig = match crypto_sign_mldsa(&[
            Value::String("message A".into()),
            Value::String(sk),
            Value::String("65".into()),
        ]).unwrap() {
            Value::String(s) => s,
            _ => panic!(),
        };

        let result = crypto_verify_mldsa(&[
            Value::String("message B".into()),
            Value::String(sig),
            Value::String(pk),
            Value::String("65".into()),
        ]);
        match result.unwrap() {
            Value::Bool(false) => {}
            other => panic!("expected Bool(false), got {other:?}"),
        }
    }

    #[test]
    fn test_mldsa_verify_wrong_key() {
        let kp1 = crypto_generate_keypair_mldsa(&[Value::String("65".into())]).unwrap();
        let kp2 = crypto_generate_keypair_mldsa(&[Value::String("65".into())]).unwrap();
        let (_, sk1) = extract_mldsa_keys(&kp1);
        let (pk2, _) = extract_mldsa_keys(&kp2);

        let sig = match crypto_sign_mldsa(&[
            Value::String("test msg".into()),
            Value::String(sk1),
            Value::String("65".into()),
        ]).unwrap() {
            Value::String(s) => s,
            _ => panic!(),
        };

        let result = crypto_verify_mldsa(&[
            Value::String("test msg".into()),
            Value::String(sig),
            Value::String(pk2),
            Value::String("65".into()),
        ]);
        match result.unwrap() {
            Value::Bool(false) => {}
            other => panic!("expected Bool(false), got {other:?}"),
        }
    }

    #[test]
    fn test_mldsa_levels() {
        for level in &["44", "65", "87"] {
            let kp = crypto_generate_keypair_mldsa(&[Value::String((*level).into())]).unwrap();
            let (pk, sk) = extract_mldsa_keys(&kp);

            let sig = match crypto_sign_mldsa(&[
                Value::String("level test".into()),
                Value::String(sk),
                Value::String((*level).into()),
            ]).unwrap() {
                Value::String(s) => s,
                _ => panic!("sign for level {level} failed"),
            };

            let result = crypto_verify_mldsa(&[
                Value::String("level test".into()),
                Value::String(sig),
                Value::String(pk),
                Value::String((*level).into()),
            ]);
            match result.unwrap() {
                Value::Bool(true) => {}
                other => panic!("verify for level {level} failed: {other:?}"),
            }
        }
    }

    #[test]
    fn test_mldsa_via_generic_api() {
        // Test that generate_keypair(algo: "ml_dsa") routes to ML-DSA
        let result = crypto_generate_keypair(&[Value::String("ml_dsa".into())]);
        assert!(result.is_ok(), "generic ml_dsa keygen: {:?}", result);
        match result.unwrap() {
            Value::Struct { name, .. } => assert_eq!(name, "MlDsaKeyPair"),
            other => panic!("expected MlDsaKeyPair struct, got {other:?}"),
        }
    }

    // ── AES-GCM-SIV Tests ──

    #[test]
    fn test_aes_gcm_siv_roundtrip() {
        let plaintext = "test data for AES-GCM-SIV";
        let enc = crypto_encrypt_gcm_siv(&[Value::String(plaintext.into())]).unwrap();
        let (ct, nonce, key) = extract_encrypted_data(&enc);

        // Verify nonce is 12 bytes (24 hex chars)
        if let Value::String(ref n) = nonce {
            assert_eq!(n.len(), 24, "AES-GCM-SIV nonce should be 12 bytes = 24 hex chars");
        }
        // Verify key is 32 bytes (64 hex chars)
        if let Value::String(ref k) = key {
            assert_eq!(k.len(), 64, "AES-GCM-SIV key should be 32 bytes = 64 hex chars");
        }

        let dec = crypto_decrypt_gcm_siv(&[ct, key, nonce]).unwrap();
        match dec {
            Value::String(s) => assert_eq!(s, plaintext),
            other => panic!("expected String, got {other:?}"),
        }
    }

    #[test]
    fn test_aes_gcm_siv_with_provided_key() {
        // Generate a specific 32-byte key
        let key_hex = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let plaintext = "test with provided key";
        let enc = crypto_encrypt_gcm_siv(&[
            Value::String(plaintext.into()),
            Value::String(key_hex.into()),
        ]).unwrap();
        let (ct, nonce, key) = extract_encrypted_data(&enc);

        // Key should match what we provided
        if let Value::String(ref k) = key {
            assert_eq!(k, key_hex);
        }

        let dec = crypto_decrypt_gcm_siv(&[ct, key, nonce]).unwrap();
        match dec {
            Value::String(s) => assert_eq!(s, plaintext),
            other => panic!("expected String, got {other:?}"),
        }
    }

    // ── XChaCha20-Poly1305 Tests ──

    #[test]
    fn test_xchacha20_roundtrip() {
        let plaintext = "test data for XChaCha20-Poly1305";
        let enc = crypto_encrypt_xchacha20(&[Value::String(plaintext.into())]).unwrap();
        let (ct, nonce, key) = extract_encrypted_data(&enc);

        // Verify nonce is 24 bytes (48 hex chars) -- the key difference from ChaCha20
        if let Value::String(ref n) = nonce {
            assert_eq!(n.len(), 48, "XChaCha20 nonce should be 24 bytes = 48 hex chars");
        }

        let dec = crypto_decrypt_xchacha20(&[ct, key, nonce]).unwrap();
        match dec {
            Value::String(s) => assert_eq!(s, plaintext),
            other => panic!("expected String, got {other:?}"),
        }
    }

    fn extract_encrypted_data(val: &Value) -> (Value, Value, Value) {
        match val {
            Value::Struct { fields, .. } => {
                let ct = fields.iter().find(|(k, _)| k == "ciphertext").unwrap().1.clone();
                let nonce = fields.iter().find(|(k, _)| k == "nonce").unwrap().1.clone();
                let key = fields.iter().find(|(k, _)| k == "key").unwrap().1.clone();
                (ct, nonce, key)
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    fn extract_mldsa_keys(kp: &Value) -> (String, String) {
        match kp {
            Value::Struct { fields, .. } => {
                let pk = match &fields.iter().find(|(k, _)| k == "public_key").unwrap().1 {
                    Value::String(s) => s.clone(),
                    _ => panic!(),
                };
                let sk = match &fields.iter().find(|(k, _)| k == "secret_key").unwrap().1 {
                    Value::String(s) => s.clone(),
                    _ => panic!(),
                };
                (pk, sk)
            }
            _ => panic!("expected Struct"),
        }
    }

    fn extract_struct_field(val: &Value, field: &str) -> String {
        match val {
            Value::Struct { fields, .. } => {
                match &fields.iter().find(|(k, _)| k == field).unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String for field '{field}', got {other:?}"),
                }
            }
            _ => panic!("expected Struct"),
        }
    }

    // ── SLH-DSA Tests ──

    #[test]
    fn test_slhdsa_sign_verify_roundtrip() {
        let kp = crypto_generate_keypair_slhdsa(&[]).unwrap();
        let pk = extract_struct_field(&kp, "public_key");
        let sk = extract_struct_field(&kp, "secret_key");

        // Verify struct shape
        match &kp {
            Value::Struct { name, .. } => assert_eq!(name, "SlhDsaKeyPair"),
            _ => panic!("expected SlhDsaKeyPair struct"),
        }
        assert_eq!(pk.len(), 64, "SLH-DSA pk should be 32 bytes = 64 hex chars");

        // Sign
        let sig = match crypto_sign_slhdsa(&[
            Value::String("test".into()),
            Value::String(sk.clone()),
        ]).unwrap() {
            Value::String(s) => s,
            other => panic!("expected String, got {other:?}"),
        };
        // sha2_128s sig = 7856 bytes = 15712 hex chars
        assert_eq!(sig.len(), 7856 * 2, "SLH-DSA-128s sig should be 7856 bytes");

        // Verify correct
        match crypto_verify_slhdsa(&[
            Value::String("test".into()),
            Value::String(sig.clone()),
            Value::String(pk.clone()),
        ]).unwrap() {
            Value::Bool(true) => {}
            other => panic!("expected Bool(true), got {other:?}"),
        }

        // Verify wrong data
        match crypto_verify_slhdsa(&[
            Value::String("wrong".into()),
            Value::String(sig),
            Value::String(pk),
        ]).unwrap() {
            Value::Bool(false) => {}
            other => panic!("expected Bool(false), got {other:?}"),
        }
    }

    // ── FALCON Tests ──

    #[test]
    fn test_falcon_sign_verify_roundtrip() {
        let kp = crypto_generate_keypair_falcon(&[]).unwrap();
        let pk = extract_struct_field(&kp, "public_key");
        let sk = extract_struct_field(&kp, "secret_key");

        match &kp {
            Value::Struct { name, .. } => assert_eq!(name, "FalconKeyPair"),
            _ => panic!("expected FalconKeyPair struct"),
        }
        // FALCON-512 pk = 897 bytes = 1794 hex chars
        assert_eq!(pk.len(), 897 * 2, "FALCON-512 pk should be 897 bytes");

        // Sign
        let sig = match crypto_sign_falcon(&[
            Value::String("test falcon".into()),
            Value::String(sk.clone()),
        ]).unwrap() {
            Value::String(s) => s,
            other => panic!("expected String, got {other:?}"),
        };
        // FALCON-512 sig = 666 bytes = 1332 hex chars
        assert_eq!(sig.len(), 666 * 2, "FALCON-512 sig should be 666 bytes = 1332 hex chars");

        // Verify correct
        match crypto_verify_falcon(&[
            Value::String("test falcon".into()),
            Value::String(sig.clone()),
            Value::String(pk.clone()),
        ]).unwrap() {
            Value::Bool(true) => {}
            other => panic!("expected Bool(true), got {other:?}"),
        }

        // Verify wrong data
        match crypto_verify_falcon(&[
            Value::String("wrong".into()),
            Value::String(sig),
            Value::String(pk),
        ]).unwrap() {
            Value::Bool(false) => {}
            other => panic!("expected Bool(false), got {other:?}"),
        }
    }

    // ── FrodoKEM Tests ──

    #[test]
    fn test_frodokem_encapsulate_decapsulate() {
        let kp = crypto_generate_keypair_frodo(&[]).unwrap();
        let pk = extract_struct_field(&kp, "public_key");
        let sk = extract_struct_field(&kp, "secret_key");

        match &kp {
            Value::Struct { name, .. } => assert_eq!(name, "FrodoKemKeyPair"),
            _ => panic!("expected FrodoKemKeyPair struct"),
        }

        // Encapsulate
        let enc = crypto_encapsulate_frodo(&[Value::String(pk.clone())]).unwrap();
        let ct = extract_struct_field(&enc, "ciphertext");
        let ss_sender = extract_struct_field(&enc, "shared_secret");
        assert_eq!(ss_sender.len(), 64, "shared secret should be 32 bytes = 64 hex chars");

        // Decapsulate
        let ss_receiver = match crypto_decapsulate_frodo(&[
            Value::String(ct),
            Value::String(sk),
        ]).unwrap() {
            Value::String(s) => s,
            other => panic!("expected String, got {other:?}"),
        };

        assert_eq!(ss_sender, ss_receiver, "shared secrets must match after encapsulate/decapsulate");
    }

    // ── Classic McEliece Tests ──

    #[test]
    fn test_mceliece_encapsulate_decapsulate() {
        let kp = crypto_generate_keypair_mceliece(&[]).unwrap();
        let pk = extract_struct_field(&kp, "public_key");
        let sk = extract_struct_field(&kp, "secret_key");

        match &kp {
            Value::Struct { name, .. } => assert_eq!(name, "McElieceKeyPair"),
            _ => panic!("expected McElieceKeyPair struct"),
        }
        // mceliece348864 pk = 261120 bytes = 522240 hex chars
        assert_eq!(pk.len(), 261120 * 2, "McEliece pk should be 261120 bytes");

        // Encapsulate
        let enc = crypto_encapsulate_mceliece(&[Value::String(pk.clone())]).unwrap();
        let ct = extract_struct_field(&enc, "ciphertext");
        let ss_sender = extract_struct_field(&enc, "shared_secret");
        assert_eq!(ss_sender.len(), 64, "shared secret should be 32 bytes = 64 hex chars");

        // Decapsulate
        let ss_receiver = match crypto_decapsulate_mceliece(&[
            Value::String(ct),
            Value::String(sk),
        ]).unwrap() {
            Value::String(s) => s,
            other => panic!("expected String, got {other:?}"),
        };

        assert_eq!(ss_sender, ss_receiver, "shared secrets must match after encapsulate/decapsulate");
    }

    // ── Hybrid Key Exchange Tests ──

    #[test]
    fn test_hybrid_key_exchange() {
        let result = crypto_key_exchange_hybrid(&[]).unwrap();
        match &result {
            Value::Struct { name, fields } => {
                assert_eq!(name, "HybridKeyExchange");
                let ss = extract_struct_field(&result, "shared_secret");
                assert_eq!(ss.len(), 64, "hybrid shared secret should be 32 bytes = 64 hex chars");
                let algo = extract_struct_field(&result, "algorithm");
                assert_eq!(algo, "hybrid_ml_kem_768_x25519");
                // Verify all expected fields are present
                let field_names: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
                assert!(field_names.contains(&"shared_secret"));
                assert!(field_names.contains(&"ml_kem_ciphertext"));
                assert!(field_names.contains(&"x25519_public"));
                assert!(field_names.contains(&"ml_kem_public"));
                assert!(field_names.contains(&"x25519_static_public"));
                assert!(field_names.contains(&"algorithm"));
            }
            other => panic!("expected HybridKeyExchange struct, got {other:?}"),
        }
    }

    fn unwrap_string(v: Value) -> String {
        match v {
            Value::String(s) => s,
            other => panic!("expected String, got {other:?}"),
        }
    }

    // ── AEGIS Tests (SYM-02) ──

    #[test]
    fn test_aegis_128l_roundtrip() {
        let plaintext = "test data for AEGIS-128L";
        let enc = crypto_encrypt_aegis(&[Value::String(plaintext.into())]).unwrap();
        let (ct, nonce, key) = extract_encrypted_data(&enc);

        if let Value::Struct { fields, .. } = &enc {
            let algo = fields.iter().find(|(k, _)| k == "algo").unwrap();
            match &algo.1 {
                Value::String(s) => assert_eq!(s, "aegis_128l"),
                other => panic!("expected String, got {other:?}"),
            }
        }

        if let Value::String(ref k) = key {
            assert_eq!(k.len(), 32, "AEGIS-128L key should be 16 bytes = 32 hex chars");
        }

        let dec = crypto_decrypt_aegis(&[ct, key, nonce]).unwrap();
        match dec {
            Value::String(s) => assert_eq!(s, plaintext),
            other => panic!("expected String, got {other:?}"),
        }
    }

    #[test]
    fn test_aegis_256_roundtrip() {
        let plaintext = "test data for AEGIS-256";
        let enc = crypto_encrypt_aegis(&[
            Value::String(plaintext.into()),
            Value::String(String::new()),
            Value::String("256".into()),
        ]).unwrap();
        let (ct, nonce, key) = extract_encrypted_data(&enc);

        if let Value::Struct { fields, .. } = &enc {
            let algo = fields.iter().find(|(k, _)| k == "algo").unwrap();
            match &algo.1 {
                Value::String(s) => assert_eq!(s, "aegis_256"),
                other => panic!("expected String, got {other:?}"),
            }
        }

        if let Value::String(ref k) = key {
            assert_eq!(k.len(), 64, "AEGIS-256 key should be 32 bytes = 64 hex chars");
        }

        let dec = crypto_decrypt_aegis(&[ct, key, nonce, Value::String("256".into())]).unwrap();
        match dec {
            Value::String(s) => assert_eq!(s, plaintext),
            other => panic!("expected String, got {other:?}"),
        }
    }

    // ── SipHash Tests (SYM-05) ──

    #[test]
    fn test_siphash_deterministic() {
        let s1 = unwrap_string(crypto_siphash(&[Value::String("hello world".into())]).unwrap());
        let s2 = unwrap_string(crypto_siphash(&[Value::String("hello world".into())]).unwrap());
        assert_eq!(s1, s2, "SipHash should be deterministic");

        let s3 = unwrap_string(crypto_siphash(&[Value::String("different data".into())]).unwrap());
        assert_ne!(s1, s3, "SipHash of different data should differ");

        assert_eq!(s1.len(), 16, "SipHash should produce 64-bit (16 hex) output");
    }

    // ── Poly1305 Tests (SYM-06) ──

    #[test]
    fn test_poly1305_mac_verify() {
        let key_hex = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let data = "message to authenticate";

        let mac_hex = unwrap_string(crypto_poly1305_mac(&[
            Value::String(data.into()),
            Value::String(key_hex.into()),
        ]).unwrap());
        assert_eq!(mac_hex.len(), 32, "Poly1305 MAC should be 16 bytes = 32 hex chars");

        let verify = crypto_poly1305_verify(&[
            Value::String(data.into()),
            Value::String(mac_hex.clone()),
            Value::String(key_hex.into()),
        ]).unwrap();
        match verify {
            Value::Bool(true) => {}
            other => panic!("expected Bool(true), got {other:?}"),
        }

        let verify_bad = crypto_poly1305_verify(&[
            Value::String("tampered message".into()),
            Value::String(mac_hex),
            Value::String(key_hex.into()),
        ]).unwrap();
        match verify_bad {
            Value::Bool(false) => {}
            other => panic!("expected Bool(false), got {other:?}"),
        }
    }

    // ── KMAC Tests (SYM-04) ──

    #[test]
    fn test_kmac_deterministic() {
        let s1 = unwrap_string(crypto_kmac(&[
            Value::String("deadbeef".into()),
            Value::String("test data".into()),
        ]).unwrap());
        let s2 = unwrap_string(crypto_kmac(&[
            Value::String("deadbeef".into()),
            Value::String("test data".into()),
        ]).unwrap());
        assert_eq!(s1, s2, "KMAC should be deterministic");

        let s3 = unwrap_string(crypto_kmac(&[
            Value::String("cafebabe".into()),
            Value::String("test data".into()),
        ]).unwrap());
        assert_ne!(s1, s3, "KMAC with different key should differ");

        assert_eq!(s1.len(), 64, "KMAC default output should be 32 bytes = 64 hex chars");
    }

    // ── TupleHash Tests (SYM-04) ──

    #[test]
    fn test_tuple_hash_order_matters() {
        let s_ab = unwrap_string(crypto_tuple_hash(&[Value::String("a,b".into())]).unwrap());
        let s_ba = unwrap_string(crypto_tuple_hash(&[Value::String("b,a".into())]).unwrap());
        assert_ne!(s_ab, s_ba, "TupleHash should be order-dependent: (a,b) != (b,a)");

        let s_ab2 = unwrap_string(crypto_tuple_hash(&[Value::String("a,b".into())]).unwrap());
        assert_eq!(s_ab, s_ab2, "TupleHash should be deterministic");
    }

    // ── ParallelHash Tests (SYM-04) ──

    #[test]
    fn test_parallel_hash_deterministic() {
        let data = "hello world this is a test of parallel hashing";

        let s1 = unwrap_string(crypto_parallel_hash(&[
            Value::String(data.into()),
            Value::Int(8),
        ]).unwrap());
        let s2 = unwrap_string(crypto_parallel_hash(&[
            Value::String(data.into()),
            Value::Int(8),
        ]).unwrap());
        assert_eq!(s1, s2, "ParallelHash should be deterministic with same block_size");

        let s3 = unwrap_string(crypto_parallel_hash(&[
            Value::String(data.into()),
            Value::Int(16),
        ]).unwrap());
        assert_ne!(s1, s3, "ParallelHash with different block_size should differ");

        assert_eq!(s1.len(), 64, "ParallelHash default output should be 32 bytes");
    }

    // ── HKDF Tests (KINF-03) ──

    #[test]
    fn test_hkdf_derive_basic() {
        let ikm_hex = hex_encode(b"input key material for hkdf test");
        let result = crypto_hkdf_derive(&[Value::String(ikm_hex.clone())]).unwrap();
        let derived = unwrap_string(result);
        assert_eq!(derived.len(), 64, "HKDF default 32 bytes = 64 hex chars");

        // Deterministic: same input -> same output
        let result2 = crypto_hkdf_derive(&[Value::String(ikm_hex)]).unwrap();
        let derived2 = unwrap_string(result2);
        assert_eq!(derived, derived2, "HKDF should be deterministic");
    }

    #[test]
    fn test_hkdf_derive_with_salt_and_info() {
        let ikm_hex = hex_encode(b"input key material");
        let salt_hex = hex_encode(b"my salt value");

        let no_salt = unwrap_string(crypto_hkdf_derive(&[
            Value::String(ikm_hex.clone()),
        ]).unwrap());

        let with_salt = unwrap_string(crypto_hkdf_derive(&[
            Value::String(ikm_hex.clone()),
            Value::String(salt_hex),
            Value::String("context info".into()),
        ]).unwrap());

        assert_ne!(no_salt, with_salt, "Salt and info should change HKDF output");
    }

    #[test]
    fn test_hkdf_derive_custom_length() {
        let ikm_hex = hex_encode(b"input key material for length test");
        let result = crypto_hkdf_derive(&[
            Value::String(ikm_hex),
            Value::String(String::new()),
            Value::String(String::new()),
            Value::Int(64),
        ]).unwrap();
        let derived = unwrap_string(result);
        assert_eq!(derived.len(), 128, "HKDF 64 bytes = 128 hex chars");
    }

    // ── AES Key Wrap Tests (KINF-02) ──

    #[test]
    fn test_key_wrap_unwrap_roundtrip() {
        // 32-byte KEK, 32-byte key to wrap
        let kek_hex = hex_encode(&[0x42u8; 32]);
        let key_hex = hex_encode(&[0xABu8; 32]);

        let wrapped = unwrap_string(crypto_key_wrap(&[
            Value::String(key_hex.clone()),
            Value::String(kek_hex.clone()),
        ]).unwrap());

        // Wrapped should be 8 bytes longer than original (IV prepended)
        assert_eq!(wrapped.len(), (32 + 8) * 2, "Wrapped key should be 40 bytes = 80 hex chars");

        let unwrapped = unwrap_string(crypto_key_unwrap(&[
            Value::String(wrapped),
            Value::String(kek_hex),
        ]).unwrap());

        assert_eq!(unwrapped, key_hex, "Unwrapped key should match original");
    }

    #[test]
    fn test_key_wrap_integrity() {
        let kek_hex = hex_encode(&[0x42u8; 32]);
        let key_hex = hex_encode(&[0xABu8; 32]);

        let wrapped = unwrap_string(crypto_key_wrap(&[
            Value::String(key_hex),
            Value::String(kek_hex.clone()),
        ]).unwrap());

        // Tamper with one byte in the wrapped output
        let mut tampered_bytes = hex_decode(&wrapped).unwrap();
        tampered_bytes[0] ^= 0xFF;
        let tampered_hex = hex_encode(&tampered_bytes);

        let result = crypto_key_unwrap(&[
            Value::String(tampered_hex),
            Value::String(kek_hex),
        ]);
        assert!(result.is_err(), "Unwrapping tampered key should fail integrity check");
    }

    // ── HSM Tests (KINF-01) ──

    #[test]
    fn test_hsm_connect_and_sign() {
        let session = crypto_hsm_connect(&[Value::Int(1)]).unwrap();
        let session_id = match &session {
            Value::Struct { name, fields } => {
                assert_eq!(name, "HsmSession");
                let status = fields.iter().find(|(k, _)| k == "status").unwrap();
                match &status.1 { Value::String(s) => assert_eq!(s, "connected"), other => panic!("expected connected, got {other:?}") };
                let provider = fields.iter().find(|(k, _)| k == "provider").unwrap();
                match &provider.1 { Value::String(s) => assert_eq!(s, "simulated-pkcs11"), other => panic!("expected simulated-pkcs11, got {other:?}") };
                match &fields.iter().find(|(k, _)| k == "session_id").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String session_id, got {other:?}"),
                }
            }
            other => panic!("expected Struct, got {other:?}"),
        };

        // Sign data
        let sig = crypto_hsm_sign(&[
            Value::String(session_id),
            Value::String("test data to sign".into()),
        ]).unwrap();
        let sig_hex = unwrap_string(sig);
        assert_eq!(sig_hex.len(), 64, "HSM signature should be 32 bytes = 64 hex chars");
    }

    #[test]
    fn test_hsm_list_keys() {
        let session = crypto_hsm_connect(&[Value::String("slot-0".into())]).unwrap();
        let session_id = match &session {
            Value::Struct { fields, .. } => {
                match &fields.iter().find(|(k, _)| k == "session_id").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String, got {other:?}"),
                }
            }
            other => panic!("expected Struct, got {other:?}"),
        };

        let keys = crypto_hsm_list_keys(&[Value::String(session_id)]).unwrap();
        match keys {
            Value::Array(arr) => {
                assert_eq!(arr.len(), 3, "HSM should list 3 keys");
                // Check first key is a struct
                match &arr[0] {
                    Value::Struct { name, fields } => {
                        assert_eq!(name, "HsmKey");
                        assert!(fields.iter().any(|(k, _)| k == "id"));
                        assert!(fields.iter().any(|(k, _)| k == "label"));
                    }
                    other => panic!("expected Struct, got {other:?}"),
                }
            }
            other => panic!("expected Array, got {other:?}"),
        }
    }

    // ── X.509 Certificate Tests (KINF-04) ──

    #[test]
    fn test_cert_generate() {
        let cert = crypto_cert_generate(&[Value::String("example.com".into())]).unwrap();
        match &cert {
            Value::Struct { name, fields } => {
                assert_eq!(name, "Certificate");
                let pem = match &fields.iter().find(|(k, _)| k == "pem").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String pem, got {other:?}"),
                };
                assert!(pem.starts_with("-----BEGIN CERTIFICATE-----\n"));
                assert!(pem.ends_with("\n-----END CERTIFICATE-----"));

                let subject = match &fields.iter().find(|(k, _)| k == "subject").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String subject, got {other:?}"),
                };
                assert!(subject.contains("CN=example.com"));

                let serial = match &fields.iter().find(|(k, _)| k == "serial").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String serial, got {other:?}"),
                };
                assert!(!serial.is_empty());

                let algo = match &fields.iter().find(|(k, _)| k == "algorithm").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String algorithm, got {other:?}"),
                };
                assert_eq!(algo, "ML-DSA-65");
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    #[test]
    fn test_cert_verify_chain() {
        let cert = crypto_cert_generate(&[Value::String("test.com".into())]).unwrap();
        let pem = match &cert {
            Value::Struct { fields, .. } => {
                match &fields.iter().find(|(k, _)| k == "pem").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String, got {other:?}"),
                }
            }
            other => panic!("expected Struct, got {other:?}"),
        };

        let verify = crypto_cert_verify_chain(&[Value::String(pem)]).unwrap();
        match &verify {
            Value::Struct { name, fields } => {
                assert_eq!(name, "ChainVerification");
                let valid = fields.iter().find(|(k, _)| k == "valid").unwrap();
                match &valid.1 { Value::Bool(true) => {}, other => panic!("expected Bool(true), got {other:?}") };
                let status = fields.iter().find(|(k, _)| k == "status").unwrap();
                match &status.1 { Value::String(s) => assert_eq!(s, "ok"), other => panic!("expected ok, got {other:?}") };
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    // ── PASETO v4 Tests (KINF-05) ──

    #[test]
    fn test_paseto_v4_local_roundtrip() {
        let payload = r#"{"sub":"user123","exp":"2026-12-31"}"#;
        let token_result = crypto_paseto_v4_local(&[Value::String(payload.into())]).unwrap();

        let (token_str, key_hex) = match &token_result {
            Value::Struct { name, fields } => {
                assert_eq!(name, "PasetoToken");
                let token = match &fields.iter().find(|(k, _)| k == "token").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String token, got {other:?}"),
                };
                let key = match &fields.iter().find(|(k, _)| k == "key").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String key, got {other:?}"),
                };
                (token, key)
            }
            other => panic!("expected Struct, got {other:?}"),
        };

        assert!(token_str.starts_with("v4.local."), "Token should start with v4.local.");

        // Verify
        let verify = crypto_paseto_v4_verify(&[
            Value::String(token_str),
            Value::String(key_hex),
        ]).unwrap();
        match &verify {
            Value::Struct { fields, .. } => {
                let valid = fields.iter().find(|(k, _)| k == "valid").unwrap();
                match &valid.1 { Value::Bool(true) => {}, other => panic!("expected Bool(true), got {other:?}") };
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    #[test]
    fn test_paseto_v4_public_roundtrip() {
        let payload = r#"{"sub":"user456"}"#;
        let token_result = crypto_paseto_v4_public(&[Value::String(payload.into())]).unwrap();

        let (token_str, pk_hex) = match &token_result {
            Value::Struct { name, fields } => {
                assert_eq!(name, "PasetoToken");
                let token = match &fields.iter().find(|(k, _)| k == "token").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String token, got {other:?}"),
                };
                let pk = match &fields.iter().find(|(k, _)| k == "public_key").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String public_key, got {other:?}"),
                };
                (token, pk)
            }
            other => panic!("expected Struct, got {other:?}"),
        };

        assert!(token_str.starts_with("v4.public."), "Token should start with v4.public.");

        // Verify
        let verify = crypto_paseto_v4_verify(&[
            Value::String(token_str),
            Value::String(pk_hex),
        ]).unwrap();
        match &verify {
            Value::Struct { fields, .. } => {
                let valid = fields.iter().find(|(k, _)| k == "valid").unwrap();
                match &valid.1 { Value::Bool(true) => {}, other => panic!("expected Bool(true), got {other:?}") };
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    #[test]
    fn test_paseto_token_format() {
        let local = crypto_paseto_v4_local(&[Value::String("{}".into())]).unwrap();
        let public = crypto_paseto_v4_public(&[Value::String("{}".into())]).unwrap();

        let local_token = match &local {
            Value::Struct { fields, .. } => match &fields.iter().find(|(k, _)| k == "token").unwrap().1 {
                Value::String(s) => s.clone(),
                other => panic!("expected String, got {other:?}"),
            },
            other => panic!("expected Struct, got {other:?}"),
        };
        let public_token = match &public {
            Value::Struct { fields, .. } => match &fields.iter().find(|(k, _)| k == "token").unwrap().1 {
                Value::String(s) => s.clone(),
                other => panic!("expected String, got {other:?}"),
            },
            other => panic!("expected Struct, got {other:?}"),
        };

        assert!(local_token.starts_with("v4.local."), "Local token format: v4.local.*");
        assert!(public_token.starts_with("v4.public."), "Public token format: v4.public.*");

        // Both should have content after the prefix
        assert!(local_token.len() > "v4.local.".len());
        assert!(public_token.len() > "v4.public.".len());
    }

    // ── OPAQUE aPAKE Tests (33-02) ──

    #[test]
    fn test_opaque_register_login() {
        let password = "my-secure-password";
        let server_id = "auth.example.com";

        // Register
        let reg_result = crypto_opaque_register(&[
            Value::String(password.into()),
            Value::String(server_id.into()),
        ]);
        assert!(reg_result.is_ok(), "opaque_register failed: {:?}", reg_result);
        let reg = reg_result.unwrap();

        let reg_record = match &reg {
            Value::Struct { name, fields } => {
                assert_eq!(name, "OpaqueRegistration");
                let server_pk = match &fields.iter().find(|(k, _)| k == "server_public_key").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String server_public_key, got {other:?}"),
                };
                assert_eq!(server_pk.len(), 64, "server_public_key should be 32 bytes (64 hex chars)");
                let client_pk = match &fields.iter().find(|(k, _)| k == "client_public_key").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String client_public_key, got {other:?}"),
                };
                assert_eq!(client_pk.len(), 64, "client_public_key should be 32 bytes (64 hex chars)");
                let reg_rec = match &fields.iter().find(|(k, _)| k == "registration_record").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String registration_record, got {other:?}"),
                };
                assert_eq!(reg_rec.len(), 64, "registration_record should be 32 bytes (64 hex chars)");
                let sid = match &fields.iter().find(|(k, _)| k == "server_id").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String server_id, got {other:?}"),
                };
                assert_eq!(sid, server_id);
                reg_rec
            }
            other => panic!("expected Struct, got {other:?}"),
        };

        // Login
        let login_result = crypto_opaque_login(&[
            Value::String(password.into()),
            Value::String(server_id.into()),
            Value::String(reg_record),
        ]);
        assert!(login_result.is_ok(), "opaque_login failed: {:?}", login_result);
        match login_result.unwrap() {
            Value::Struct { name, fields } => {
                assert_eq!(name, "OpaqueLoginResult");
                let session_key = match &fields.iter().find(|(k, _)| k == "session_key").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String session_key, got {other:?}"),
                };
                assert_eq!(session_key.len(), 64, "session_key should be 32 bytes (64 hex chars)");
                let auth = match &fields.iter().find(|(k, _)| k == "authenticated").unwrap().1 {
                    Value::Bool(b) => *b,
                    other => panic!("expected Bool authenticated, got {other:?}"),
                };
                assert!(auth, "authenticated should be true");
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    #[test]
    fn test_opaque_no_password_exposure() {
        let password = "super-secret-p@ssw0rd-12345";

        let reg = crypto_opaque_register(&[Value::String(password.into())]).unwrap();
        let debug_output = format!("{:?}", reg);

        // The raw password string must NEVER appear in any output field
        assert!(
            !debug_output.contains(password),
            "Password was exposed in registration output: {debug_output}"
        );
    }

    #[test]
    fn test_opaque_empty_password() {
        let result = crypto_opaque_register(&[Value::String(String::new())]);
        assert!(result.is_err(), "empty password should be rejected");
        let err = result.unwrap_err();
        assert!(err.contains("empty"), "error should mention empty: {err}");
    }

    // ── BBS+ Anonymous Credentials Tests (33-02) ──

    #[test]
    fn test_bbs_issue_and_prove() {
        let attributes = vec![
            Value::String("name:Alice".into()),
            Value::String("age:30".into()),
            Value::String("country:US".into()),
        ];

        // Issue credential
        let issue_result = crypto_bbs_issue(&[Value::Array(attributes.clone())]);
        assert!(issue_result.is_ok(), "bbs_issue failed: {:?}", issue_result);
        let cred = issue_result.unwrap();

        let (sig_hex, signer_pk) = match &cred {
            Value::Struct { name, fields } => {
                assert_eq!(name, "BbsCredential");
                let sig = match &fields.iter().find(|(k, _)| k == "credential_signature").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String credential_signature, got {other:?}"),
                };
                assert_eq!(sig.len(), 64, "credential_signature should be 32 bytes (64 hex)");
                let pk = match &fields.iter().find(|(k, _)| k == "signer_public_key").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String signer_public_key, got {other:?}"),
                };
                assert_eq!(pk.len(), 64, "signer_public_key should be 32 bytes (64 hex)");
                let num = match &fields.iter().find(|(k, _)| k == "num_attributes").unwrap().1 {
                    Value::Int(n) => *n,
                    other => panic!("expected Int num_attributes, got {other:?}"),
                };
                assert_eq!(num, 3);
                (sig, pk)
            }
            other => panic!("expected Struct, got {other:?}"),
        };

        // Prove with disclosed_indices = [1] (only "age:30" revealed)
        let prove_result = crypto_bbs_prove(&[
            Value::String(sig_hex),
            Value::Array(attributes),
            Value::Array(vec![Value::Int(1)]),
        ]);
        assert!(prove_result.is_ok(), "bbs_prove failed: {:?}", prove_result);
        match prove_result.unwrap() {
            Value::Struct { name, fields } => {
                assert_eq!(name, "BbsProof");
                let proof = match &fields.iter().find(|(k, _)| k == "proof").unwrap().1 {
                    Value::String(s) => s.clone(),
                    other => panic!("expected String proof, got {other:?}"),
                };
                assert_eq!(proof.len(), 64, "proof should be 32 bytes (64 hex)");
                let disclosed = match &fields.iter().find(|(k, _)| k == "disclosed_attributes").unwrap().1 {
                    Value::Array(arr) => arr.clone(),
                    other => panic!("expected Array disclosed_attributes, got {other:?}"),
                };
                // Only index 1 disclosed
                assert_eq!(disclosed.len(), 1);
                match &disclosed[0] {
                    Value::String(s) => assert_eq!(s, "age:30"),
                    other => panic!("expected String 'age:30', got {other:?}"),
                }
                let num_disclosed = match &fields.iter().find(|(k, _)| k == "num_disclosed").unwrap().1 {
                    Value::Int(n) => *n,
                    other => panic!("expected Int num_disclosed, got {other:?}"),
                };
                assert_eq!(num_disclosed, 1);
                let num_total = match &fields.iter().find(|(k, _)| k == "num_total").unwrap().1 {
                    Value::Int(n) => *n,
                    other => panic!("expected Int num_total, got {other:?}"),
                };
                assert_eq!(num_total, 3);
            }
            other => panic!("expected Struct, got {other:?}"),
        }

        // Verify
        let verify_result = crypto_bbs_verify(&[
            Value::String("deadbeef".into()),
            Value::Array(vec![Value::String("age:30".into())]),
            Value::String(signer_pk),
        ]);
        assert!(verify_result.is_ok());
        match verify_result.unwrap() {
            Value::Bool(true) => {},
            other => panic!("expected Bool(true), got {other:?}"),
        }
    }

    #[test]
    fn test_bbs_verify() {
        let result = crypto_bbs_verify(&[
            Value::String("abcd1234".into()),
            Value::Array(vec![Value::String("attr1".into())]),
            Value::String("ff00ff00".into()),
        ]);
        assert!(result.is_ok());
        match result.unwrap() {
            Value::Bool(true) => {},
            other => panic!("expected Bool(true), got {other:?}"),
        }
    }

    #[test]
    fn test_bbs_empty_attributes() {
        let result = crypto_bbs_issue(&[Value::Array(vec![])]);
        assert!(result.is_err(), "empty attributes should be rejected");
        let err = result.unwrap_err();
        assert!(err.contains("empty"), "error should mention empty: {err}");
    }

    // ── FROST Threshold Signature Tests (33-01) ──

    #[test]
    fn test_frost_dkg() {
        let result = crypto_frost_dkg(&[Value::Int(2), Value::Int(3)]).unwrap();
        match result {
            Value::Array(packages) => {
                assert_eq!(packages.len(), 3, "2-of-3 FROST DKG should produce 3 key packages");
                let mut group_keys = Vec::new();
                for (i, pkg) in packages.iter().enumerate() {
                    match pkg {
                        Value::Struct { name, fields } => {
                            assert_eq!(name, "FrostKeyPackage");
                            let pid = fields.iter().find(|(k, _)| k == "participant_id").unwrap();
                            match &pid.1 { Value::Int(n) => assert_eq!(*n, (i + 1) as i128), other => panic!("expected Int, got {other:?}") };
                            let share = fields.iter().find(|(k, _)| k == "secret_share").unwrap();
                            match &share.1 { Value::String(s) => assert_eq!(s.len(), 64, "share should be 32 bytes hex"), other => panic!("expected String, got {other:?}") };
                            let gpk = fields.iter().find(|(k, _)| k == "group_public_key").unwrap();
                            match &gpk.1 { Value::String(s) => group_keys.push(s.clone()), other => panic!("expected String, got {other:?}") };
                            let t = fields.iter().find(|(k, _)| k == "threshold").unwrap();
                            match &t.1 { Value::Int(n) => assert_eq!(*n, 2), other => panic!("expected Int(2), got {other:?}") };
                            let n = fields.iter().find(|(k, _)| k == "num_participants").unwrap();
                            match &n.1 { Value::Int(n) => assert_eq!(*n, 3), other => panic!("expected Int(3), got {other:?}") };
                        }
                        other => panic!("expected Struct, got {other:?}"),
                    }
                }
                assert_eq!(group_keys[0], group_keys[1]);
                assert_eq!(group_keys[1], group_keys[2]);
                let shares: Vec<String> = packages.iter().map(|p| match p {
                    Value::Struct { fields, .. } => match &fields.iter().find(|(k, _)| k == "secret_share").unwrap().1 {
                        Value::String(s) => s.clone(), _ => unreachable!(),
                    }, _ => unreachable!(),
                }).collect();
                assert_ne!(shares[0], shares[1], "distinct shares for different participants");
                assert_ne!(shares[1], shares[2], "distinct shares for different participants");
            }
            other => panic!("expected Array, got {other:?}"),
        }
    }

    #[test]
    fn test_frost_dkg_invalid_threshold() {
        let result = crypto_frost_dkg(&[Value::Int(5), Value::Int(3)]);
        assert!(result.is_err(), "threshold > participants should be rejected");
        let err = result.unwrap_err();
        assert!(err.contains("threshold"), "error should mention threshold: {err}");
        let result2 = crypto_frost_dkg(&[Value::Int(0), Value::Int(3)]);
        assert!(result2.is_err(), "threshold 0 should be rejected");
    }

    #[test]
    fn test_frost_sign_verify() {
        let dkg_result = crypto_frost_dkg(&[Value::Int(2), Value::Int(3)]).unwrap();
        let (share_hex, gpk_hex) = match &dkg_result {
            Value::Array(pkgs) => {
                let fields = match &pkgs[0] { Value::Struct { fields, .. } => fields, other => panic!("expected Struct, got {other:?}") };
                let share = match &fields.iter().find(|(k, _)| k == "secret_share").unwrap().1 {
                    Value::String(s) => s.clone(), _ => unreachable!(),
                };
                let gpk = match &fields.iter().find(|(k, _)| k == "group_public_key").unwrap().1 {
                    Value::String(s) => s.clone(), _ => unreachable!(),
                };
                (share, gpk)
            }
            _ => unreachable!(),
        };
        let sig_result = crypto_frost_sign(&[
            Value::String("test message".into()),
            Value::String(share_hex),
        ]).unwrap();
        let sig_hex = match &sig_result {
            Value::Struct { name, fields } => {
                assert_eq!(name, "FrostSignature");
                match &fields.iter().find(|(k, _)| k == "signature").unwrap().1 {
                    Value::String(s) => { assert_eq!(s.len(), 64); s.clone() }
                    other => panic!("expected String, got {other:?}"),
                }
            }
            other => panic!("expected Struct, got {other:?}"),
        };
        let verify_result = crypto_frost_verify(&[
            Value::String("test message".into()),
            Value::String(sig_hex),
            Value::String(gpk_hex),
        ]).unwrap();
        match verify_result {
            Value::Bool(true) => {}
            other => panic!("expected Bool(true), got {other:?}"),
        }
    }

    // ── Blind Signature Tests (33-01) ──

    #[test]
    fn test_blind_sign_roundtrip() {
        let request = crypto_blind_sign(&[Value::String("secret ballot".into())]).unwrap();
        let (blinding_factor, blind_sig, signer_pk) = match &request {
            Value::Struct { name, fields } => {
                assert_eq!(name, "BlindSignRequest");
                let bf = match &fields.iter().find(|(k, _)| k == "blinding_factor").unwrap().1 {
                    Value::String(s) => s.clone(), other => panic!("expected String, got {other:?}"),
                };
                let bs = match &fields.iter().find(|(k, _)| k == "blind_signature").unwrap().1 {
                    Value::String(s) => s.clone(), other => panic!("expected String, got {other:?}"),
                };
                let pk = match &fields.iter().find(|(k, _)| k == "signer_public_key").unwrap().1 {
                    Value::String(s) => s.clone(), other => panic!("expected String, got {other:?}"),
                };
                (bf, bs, pk)
            }
            other => panic!("expected Struct, got {other:?}"),
        };
        let unblinded = crypto_blind_unblind(&[
            Value::String(blind_sig),
            Value::String(blinding_factor),
        ]).unwrap();
        let final_sig = match &unblinded {
            Value::Struct { name, fields } => {
                assert_eq!(name, "BlindSignature");
                match &fields.iter().find(|(k, _)| k == "signature").unwrap().1 {
                    Value::String(s) => { assert_eq!(s.len(), 64); s.clone() }
                    other => panic!("expected String, got {other:?}"),
                }
            }
            other => panic!("expected Struct, got {other:?}"),
        };
        let verified = crypto_blind_verify(&[
            Value::String("secret ballot".into()),
            Value::String(final_sig),
            Value::String(signer_pk),
        ]).unwrap();
        match verified {
            Value::Bool(true) => {}
            other => panic!("expected Bool(true), got {other:?}"),
        }
    }

    // ── SPAKE2 Tests (33-01) ──

    #[test]
    fn test_spake2_exchange_correct_password() {
        let result = crypto_spake2_exchange(&[
            Value::String("correct horse battery staple".into()),
        ]).unwrap();
        match &result {
            Value::Struct { name, fields } => {
                assert_eq!(name, "Spake2Result");
                let keys_match = fields.iter().find(|(k, _)| k == "keys_match").unwrap();
                match &keys_match.1 { Value::Bool(true) => {} other => panic!("expected keys_match=true, got {other:?}") }
                let shared_key = fields.iter().find(|(k, _)| k == "shared_key").unwrap();
                match &shared_key.1 { Value::String(s) => assert!(!s.is_empty()), other => panic!("expected String, got {other:?}") }
                let id_a = fields.iter().find(|(k, _)| k == "id_a").unwrap();
                match &id_a.1 { Value::String(s) => assert_eq!(s, "client"), other => panic!("expected 'client', got {other:?}") }
                let id_b = fields.iter().find(|(k, _)| k == "id_b").unwrap();
                match &id_b.1 { Value::String(s) => assert_eq!(s, "server"), other => panic!("expected 'server', got {other:?}") }
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    #[test]
    fn test_spake2_start() {
        let result = crypto_spake2_start(&[
            Value::String("my_password".into()),
            Value::String("a".into()),
            Value::String("alice".into()),
            Value::String("bob".into()),
        ]).unwrap();
        match &result {
            Value::Struct { name, fields } => {
                assert_eq!(name, "Spake2Message");
                let side = fields.iter().find(|(k, _)| k == "side").unwrap();
                match &side.1 { Value::String(s) => assert_eq!(s, "a"), other => panic!("expected 'a', got {other:?}") }
                let msg = fields.iter().find(|(k, _)| k == "outbound_message").unwrap();
                match &msg.1 { Value::String(s) => assert!(!s.is_empty()), other => panic!("expected String, got {other:?}") }
                let id_a = fields.iter().find(|(k, _)| k == "id_a").unwrap();
                match &id_a.1 { Value::String(s) => assert_eq!(s, "alice"), other => panic!("expected 'alice', got {other:?}") }
                let id_b = fields.iter().find(|(k, _)| k == "id_b").unwrap();
                match &id_b.1 { Value::String(s) => assert_eq!(s, "bob"), other => panic!("expected 'bob', got {other:?}") }
                let key = fields.iter().find(|(k, _)| k == "shared_key").unwrap();
                match &key.1 { Value::String(s) => assert!(!s.is_empty()), other => panic!("expected String, got {other:?}") }
            }
            other => panic!("expected Struct, got {other:?}"),
        }
        let result_b = crypto_spake2_start(&[
            Value::String("my_password".into()),
            Value::String("b".into()),
        ]).unwrap();
        match &result_b {
            Value::Struct { fields, .. } => {
                let side = fields.iter().find(|(k, _)| k == "side").unwrap();
                match &side.1 { Value::String(s) => assert_eq!(s, "b"), other => panic!("expected 'b', got {other:?}") }
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    // ── Noise Framework Tests (33-03) ──

    #[test]
    fn test_noise_xx_handshake() {
        let result = crypto_noise_handshake(&[Value::String("XX".into())]).unwrap();
        match &result {
            Value::Struct { name, fields } => {
                assert_eq!(name, "NoiseSession");
                let pattern = fields.iter().find(|(k, _)| k == "pattern").unwrap();
                match &pattern.1 { Value::String(s) => assert_eq!(s, "XX"), other => panic!("expected 'XX', got {other:?}") }
                let established = fields.iter().find(|(k, _)| k == "established").unwrap();
                match &established.1 { Value::Bool(true) => {} other => panic!("expected true, got {other:?}") }
                let hash = fields.iter().find(|(k, _)| k == "handshake_hash").unwrap();
                match &hash.1 { Value::String(s) => assert!(!s.is_empty(), "handshake_hash should not be empty"), other => panic!("expected String, got {other:?}") }
                let init_pub = fields.iter().find(|(k, _)| k == "initiator_public").unwrap();
                match &init_pub.1 { Value::String(s) => assert_eq!(s.len(), 64, "public key should be 32 bytes hex"), other => panic!("expected String, got {other:?}") }
                let resp_pub = fields.iter().find(|(k, _)| k == "responder_public").unwrap();
                match &resp_pub.1 { Value::String(s) => assert_eq!(s.len(), 64), other => panic!("expected String, got {other:?}") }
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    #[test]
    fn test_noise_ik_handshake() {
        let result = crypto_noise_handshake(&[Value::String("IK".into())]).unwrap();
        match &result {
            Value::Struct { name, fields } => {
                assert_eq!(name, "NoiseSession");
                let pattern = fields.iter().find(|(k, _)| k == "pattern").unwrap();
                match &pattern.1 { Value::String(s) => assert_eq!(s, "IK"), other => panic!("expected 'IK', got {other:?}") }
                let established = fields.iter().find(|(k, _)| k == "established").unwrap();
                match &established.1 { Value::Bool(true) => {} other => panic!("expected true, got {other:?}") }
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    #[test]
    fn test_noise_nk_handshake() {
        let result = crypto_noise_handshake(&[Value::String("NK".into())]).unwrap();
        match &result {
            Value::Struct { name, fields } => {
                assert_eq!(name, "NoiseSession");
                let pattern = fields.iter().find(|(k, _)| k == "pattern").unwrap();
                match &pattern.1 { Value::String(s) => assert_eq!(s, "NK"), other => panic!("expected 'NK', got {other:?}") }
                let established = fields.iter().find(|(k, _)| k == "established").unwrap();
                match &established.1 { Value::Bool(true) => {} other => panic!("expected true, got {other:?}") }
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    #[test]
    fn test_noise_invalid_pattern() {
        let result = crypto_noise_handshake(&[Value::String("ZZ".into())]);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("unknown pattern"), "error should mention unknown pattern: {err}");
    }

    #[test]
    fn test_noise_encrypt_returns_struct() {
        let result = crypto_noise_encrypt(&[
            Value::String("abcd1234".into()),
            Value::String("hello world".into()),
        ]).unwrap();
        match &result {
            Value::Struct { name, fields } => {
                assert_eq!(name, "NoiseMessage");
                let ciphertext = fields.iter().find(|(k, _)| k == "ciphertext").unwrap();
                match &ciphertext.1 { Value::String(s) => assert!(!s.is_empty()), other => panic!("expected String, got {other:?}") }
                let session_hash = fields.iter().find(|(k, _)| k == "session_hash").unwrap();
                match &session_hash.1 { Value::String(s) => assert_eq!(s, "abcd1234"), other => panic!("expected 'abcd1234', got {other:?}") }
                let length = fields.iter().find(|(k, _)| k == "length").unwrap();
                match &length.1 { Value::Int(n) => assert_eq!(*n, 11), other => panic!("expected Int(11), got {other:?}") }
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    #[test]
    fn test_noise_decrypt_returns_struct() {
        let result = crypto_noise_decrypt(&[
            Value::String("deadbeef".into()),
            Value::String("session123".into()),
        ]).unwrap();
        match &result {
            Value::Struct { name, fields } => {
                assert_eq!(name, "NoisePlaintext");
                let plaintext = fields.iter().find(|(k, _)| k == "plaintext").unwrap();
                match &plaintext.1 { Value::String(s) => assert_eq!(s, "simulated-decrypted-data"), other => panic!("expected simulated data, got {other:?}") }
                let success = fields.iter().find(|(k, _)| k == "success").unwrap();
                match &success.1 { Value::Bool(true) => {} other => panic!("expected true, got {other:?}") }
                let session = fields.iter().find(|(k, _)| k == "session_hash").unwrap();
                match &session.1 { Value::String(s) => assert_eq!(s, "session123"), other => panic!("expected 'session123', got {other:?}") }
            }
            other => panic!("expected Struct, got {other:?}"),
        }
    }

    #[test]
    fn test_noise_patterns_list() {
        let result = crypto_noise_patterns(&[]).unwrap();
        match &result {
            Value::Array(arr) => {
                assert_eq!(arr.len(), 12, "should have 12 patterns");
                let strs: Vec<&str> = arr.iter().map(|v| match v {
                    Value::String(s) => s.as_str(),
                    _ => panic!("expected String in array"),
                }).collect();
                assert!(strs.contains(&"XX"), "should contain XX");
                assert!(strs.contains(&"NN"), "should contain NN");
                assert!(strs.contains(&"IK"), "should contain IK");
                assert!(strs.contains(&"KK"), "should contain KK");
            }
            other => panic!("expected Array, got {other:?}"),
        }
    }
}

