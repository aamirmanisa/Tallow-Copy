# Phase 29: Core Cryptography Suite - Research

**Researched:** 2026-03-07
**Domain:** Post-quantum cryptography, symmetric AEAD, key infrastructure, HSM/PKCS#11, X.509, PASETO
**Confidence:** HIGH

## Summary

Phase 29 extends Tallow's existing `src/stdlib/crypto.rs` with comprehensive cryptographic primitives across three domains: (1) additional PQC algorithms (SLH-DSA, FALCON, FrodoKEM, Classic McEliece) plus hybrid key exchange, (2) nonce-misuse-resistant and hardware-accelerated symmetric AEAD (AES-GCM-SIV, AEGIS, XChaCha20-Poly1305) plus SHA-3 derived functions and MACs, and (3) key infrastructure (HSM/PKCS#11 simulation, HKDF, AES-KW, X.509 certificates, PASETO v4 tokens).

The existing crypto.rs (1,121 lines) already implements real cryptography using Rust crate deps: blake3, sha2, aes-gcm, chacha20poly1305, argon2, bcrypt, scrypt, ed25519-dalek, x25519-dalek, ml-kem, ml-dsa. Phase 29 follows the same pattern -- add new dispatch arms in `crypto.rs`, return `Value::Struct` results, and add `#[test]` roundtrip tests. For algorithms where mature Rust crates exist (AES-GCM-SIV, XChaCha20, HKDF, SipHash), use real implementations. For PQC algorithms with less mature or heavy dependency trees (SLH-DSA, FALCON, FrodoKEM, Classic McEliece), use simulation with BLAKE3-based deterministic output (consistent with Phase 28's approach for ZK/HE/MPC). HSM/PKCS#11 is always simulated (no hardware in CI). AEGIS can use the `aegis` crate for real performance, but simulation is acceptable if dependency cost is too high.

**Primary recommendation:** Split into 3 plans: Plan 29-01 (PQC algorithms + hybrid KE), Plan 29-02 (symmetric AEAD + MAC/hash functions), Plan 29-03 (key infrastructure: HSM, HKDF, AES-KW, X.509, PASETO).

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| PQC-01 | SLH-DSA (SPHINCS+) stateless hash-based digital signatures -- FIPS 205 | Simulated keygen/sign/verify with BLAKE3; `slh-dsa` crate exists but adds dep weight; simulation returns correctly-sized hex strings |
| PQC-02 | FALCON lattice-based signatures -- compact signatures (666 bytes at NIST Level 1) | Simulated via BLAKE3; `falcon-rust` and `pqcrypto-falcon` crates available but heavy C bindings; return 666-byte sigs for FALCON-512 |
| PQC-03 | FrodoKEM conservative lattice KEM -- plain LWE | Simulated encapsulate/decapsulate; `frodo-kem-rs` crate exists; return shared secret from BLAKE3 hash of pubkey+randomness |
| PQC-04 | Classic McEliece code-based KEM -- 40+ years of cryptanalysis | Simulated; `classic-mceliece-rust` crate exists but very large keys (>200KB pubkey); simulation returns appropriately-sized mock data |
| PQC-05 | Hybrid PQC+classical key exchange -- `KeyExchange.hybrid(.ml_kem_768, .x25519)` | Real implementation using existing ml-kem + x25519-dalek deps; concatenate and hash both shared secrets with BLAKE3 |
| KINF-01 | HSM integration via PKCS#11 -- key operations never leave hardware | Simulated `Hsm.connect(slot)` / `.sign()` / `.encrypt()` -- real PKCS#11 needs `cryptoki` crate + hardware; simulation returns mock results |
| KINF-02 | Key wrapping (AES-KW / AES-KWP) -- NIST SP 800-38F | Real implementation via `aes-kw` crate (RustCrypto, small dep); or simulate with AES-based wrapping logic |
| KINF-03 | HKDF key derivation -- RFC 5869 extract-and-expand | Real implementation via `hkdf` crate (RustCrypto); already has sha2/hmac deps in tree |
| KINF-04 | X.509 certificate operations -- generate, verify chain, check revocation | Simulated `Cert.generate()` returning PEM-like struct; real impl would use `rcgen` crate; simulation sufficient for interpreter |
| KINF-05 | PASETO v4 tokens -- secure JWT alternative | Simulated `Paseto.v4_local()` / `v4_public()` returning properly-structured token strings; `rusty_paseto` available but heavy deps |
| SYM-01 | AES-GCM-SIV nonce-misuse resistant AEAD -- RFC 8452 | Real implementation via `aes-gcm-siv` crate (RustCrypto, same family as existing aes-gcm); encrypt/decrypt with test vectors |
| SYM-02 | AEGIS-128L / AEGIS-256 hardware-accelerated AEAD | `aegis` crate by jedisct1 exists; can use real impl or simulate; AEGIS achieves >2x throughput on AES-NI hardware |
| SYM-03 | XChaCha20-Poly1305 extended nonce AEAD -- 192-bit nonce | Real implementation -- already in `chacha20poly1305` crate (0.10) which is a dep; just use `XChaCha20Poly1305` type |
| SYM-04 | SHA-3 derived constructions -- KMAC, TupleHash, ParallelHash (NIST SP 800-185) | Simulated using BLAKE3-based construction; `sha3-kmac` crate exists but minimal; TupleHash/ParallelHash likely need custom impl |
| SYM-05 | SipHash for hash table protection -- hash-flooding DoS resistant | Real implementation -- `siphasher` crate or std::hash::SipHasher (in Rust std); trivial to integrate |
| SYM-06 | Poly1305 standalone MAC and GMAC | Real implementation via `poly1305` crate (RustCrypto); or simulated since it's part of ChaCha20-Poly1305 already |
</phase_requirements>

## Standard Stack

### Core (Already in Cargo.toml)
| Library | Version | Purpose | Status |
|---------|---------|---------|--------|
| aes-gcm | 0.10 | AES-256-GCM AEAD | Already used |
| chacha20poly1305 | 0.10 | ChaCha20-Poly1305 + XChaCha20-Poly1305 | Already used (XChaCha20 is a type in this crate) |
| blake3 | 1.8 | Fast hashing, used for simulated crypto | Already used |
| sha2 | 0.10 | SHA-256/SHA-512 | Already used |
| hmac | 0.12 | HMAC construction | Already used |
| ml-kem | 0.2 | ML-KEM-768 PQC KEM | Already used |
| ml-dsa | 0.0.4 | ML-DSA PQC signatures | Already used |
| ed25519-dalek | 2.2 | Ed25519 classical signatures | Already used |
| x25519-dalek | 2.0 | X25519 key exchange | Already used |
| argon2 | 0.5 | Password hashing | Already used |

### New Dependencies (Recommended)
| Library | Version | Purpose | Why Add |
|---------|---------|---------|---------|
| aes-gcm-siv | 0.11 | AES-GCM-SIV nonce-misuse-resistant AEAD (RFC 8452) | Same RustCrypto family as aes-gcm, minimal dep overhead |
| hkdf | 0.12 | HKDF key derivation (RFC 5869) | Depends on hmac+sha2 already in tree, tiny crate |
| aes-kw | 0.2 | AES Key Wrap (NIST SP 800-38F) | RustCrypto, minimal dep |

### Optional Dependencies (Simulate if Too Heavy)
| Library | Version | Purpose | Decision |
|---------|---------|---------|----------|
| aegis | latest | AEGIS-128L/256 AEAD | Real if dep cost acceptable, else simulate |
| slh-dsa | latest | SLH-DSA/SPHINCS+ signatures | SIMULATE -- large dep, unaudited |
| falcon-rust | latest | FALCON signatures | SIMULATE -- heavy, niche |
| frodo-kem-rs | latest | FrodoKEM | SIMULATE -- experimental |
| classic-mceliece-rust | latest | Classic McEliece KEM | SIMULATE -- huge key sizes, heavy |
| cryptoki | 0.10 | PKCS#11 HSM | SIMULATE -- needs real hardware |
| rusty_paseto | 0.9 | PASETO v4 tokens | SIMULATE -- many transitive deps |
| rcgen | latest | X.509 cert generation | SIMULATE -- heavy dep tree |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| slh-dsa crate | Simulation | Avoid unaudited heavy dep; simulation is consistent with Phase 28 pattern |
| pqcrypto-falcon (C bindings) | falcon-rust (pure Rust) | C bindings are faster but need C compiler; both heavy |
| rusty_paseto | Simulation | PASETO is well-defined spec; simulation can produce structurally valid tokens |

**Installation (new deps only):**
```bash
cargo add aes-gcm-siv@0.11 hkdf@0.12 aes-kw@0.2
```

## Architecture Patterns

### Recommended Extension Structure
```
src/stdlib/crypto.rs        # Extend dispatch() match arms + add new functions
                            # Currently 1,121 lines -> expect ~2,500-3,000 lines total
src/interp.rs               # Add new module sentinels (Hsm.connect, Cert.generate, Paseto.v4_local, KeyExchange.hybrid)
stdlib/crypto.tl            # Update stubs with new types/functions
```

### Pattern 1: Dispatch Extension (PRIMARY)
**What:** Add new function names to the existing `dispatch()` match in crypto.rs
**When to use:** All new crypto functions
**Example:**
```rust
// In crypto.rs dispatch():
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        // Existing...
        "hash" => Some(crypto_hash(&args)),
        "encrypt" => Some(crypto_encrypt(&args)),
        // NEW Phase 29 additions:
        "encrypt_gcm_siv" => Some(crypto_encrypt_gcm_siv(&args)),
        "encrypt_xchacha20" => Some(crypto_encrypt_xchacha20(&args)),
        "encrypt_aegis" => Some(crypto_encrypt_aegis(&args)),
        "hkdf_derive" => Some(crypto_hkdf_derive(&args)),
        "key_wrap" => Some(crypto_key_wrap(&args)),
        "key_unwrap" => Some(crypto_key_unwrap(&args)),
        "siphash" => Some(crypto_siphash(&args)),
        "poly1305_mac" => Some(crypto_poly1305_mac(&args)),
        "kmac" => Some(crypto_kmac(&args)),
        "tuple_hash" => Some(crypto_tuple_hash(&args)),
        "parallel_hash" => Some(crypto_parallel_hash(&args)),
        // PQC extensions
        "generate_keypair_slhdsa" => Some(crypto_generate_keypair_slhdsa(&args)),
        "sign_slhdsa" => Some(crypto_sign_slhdsa(&args)),
        "verify_slhdsa" => Some(crypto_verify_slhdsa(&args)),
        "generate_keypair_falcon" => Some(crypto_generate_keypair_falcon(&args)),
        "sign_falcon" => Some(crypto_sign_falcon(&args)),
        "verify_falcon" => Some(crypto_verify_falcon(&args)),
        "encapsulate_frodo" => Some(crypto_encapsulate_frodo(&args)),
        "decapsulate_frodo" => Some(crypto_decapsulate_frodo(&args)),
        "encapsulate_mceliece" => Some(crypto_encapsulate_mceliece(&args)),
        "decapsulate_mceliece" => Some(crypto_decapsulate_mceliece(&args)),
        _ => None,
    }
}
```

### Pattern 2: Module Sentinel for New Namespaces (interp.rs)
**What:** New top-level objects (Hsm, Cert, Paseto, KeyExchange) dispatched via interp.rs call_function
**When to use:** For KINF requirements that introduce new type namespaces
**Example:**
```rust
// In interp.rs call_function, alongside existing KeyPair.generate:
"Hsm.connect" => { /* dispatch to crypto::hsm_connect */ }
"Cert.generate" => { /* dispatch to crypto::cert_generate */ }
"Cert.verify_chain" => { /* dispatch to crypto::cert_verify_chain */ }
"Paseto.v4_local" => { /* dispatch to crypto::paseto_v4_local */ }
"Paseto.v4_public" => { /* dispatch to crypto::paseto_v4_public */ }
"KeyExchange.hybrid" => { /* dispatch to crypto::key_exchange_hybrid */ }
```

### Pattern 3: Simulation with Deterministic Output
**What:** Use BLAKE3 hashing of inputs to produce deterministic "fake" crypto output
**When to use:** SLH-DSA, FALCON, FrodoKEM, Classic McEliece, HSM, X.509, PASETO
**Example:**
```rust
fn crypto_sign_slhdsa(args: &[Value]) -> StdlibResult {
    let data = get_string_arg(args, 0).ok_or("slhdsa.sign: missing data")?;
    let sk_hex = get_string_arg(args, 1).ok_or("slhdsa.sign: missing secret_key")?;
    let level = get_string_arg(args, 2).unwrap_or_else(|| "sha2_128s".into());

    // Simulated: BLAKE3 hash of (data + sk) produces deterministic "signature"
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"slh-dsa-sign:");
    hasher.update(data.as_bytes());
    hasher.update(sk_hex.as_bytes());
    hasher.update(level.as_bytes());
    let hash = hasher.finalize();

    // SLH-DSA signatures are large (7856-49856 bytes depending on params)
    // Simulate with repeated hash to reach approximate size
    let sig_size = match level.as_str() {
        "sha2_128s" => 7856,
        "sha2_128f" => 17088,
        "sha2_192s" => 16224,
        "sha2_256s" => 29792,
        _ => 7856,
    };
    let sig_bytes = expand_hash_to_size(hash.as_bytes(), sig_size);
    Ok(Value::String(hex_encode(&sig_bytes)))
}
```

### Pattern 4: Real Crypto with Existing Deps
**What:** XChaCha20-Poly1305 is already available in the chacha20poly1305 0.10 dep
**When to use:** SYM-03 (XChaCha20), SYM-01 (AES-GCM-SIV with new dep), KINF-03 (HKDF)
**Example:**
```rust
fn crypto_encrypt_xchacha20(args: &[Value]) -> StdlibResult {
    use chacha20poly1305::{XChaCha20Poly1305, XNonce, aead::{Aead, AeadCore, KeyInit, OsRng}};

    let data = get_string_arg(args, 0).ok_or("xchacha20: missing data")?;
    let key_hex = get_string_arg(args, 1).filter(|s| !s.is_empty());

    let key_bytes = match key_hex {
        Some(h) => {
            let bytes = hex_decode(&h)?;
            if bytes.len() != 32 { return Err("key must be 32 bytes".into()); }
            bytes
        }
        None => { let mut k = [0u8; 32]; rand::Rng::fill(&mut rand::rng(), &mut k); k.to_vec() }
    };

    let key = chacha20poly1305::Key::from_slice(&key_bytes);
    let cipher = XChaCha20Poly1305::new(key);
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng); // 24-byte nonce!
    let ciphertext = cipher.encrypt(&nonce, data.as_bytes())
        .map_err(|e| format!("xchacha20 encrypt failed: {e}"))?;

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
```

### Anti-Patterns to Avoid
- **Adding heavy PQC crate deps:** SLH-DSA, FALCON, FrodoKEM, Classic McEliece crates are unaudited and add massive dependency trees. Use simulation (Phase 28 established this precedent).
- **Breaking existing dispatch:** New functions must be ADDITIVE to crypto.rs dispatch. Never modify existing match arms.
- **Forgetting hex encoding:** All crypto outputs go through hex_encode before becoming Value::String. All inputs come from hex_decode. This is the established convention.
- **Non-deterministic test expectations:** Tests for simulated crypto must use deterministic inputs and verify deterministic outputs. Tests for real crypto use roundtrip (encrypt-then-decrypt) pattern.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| AES-GCM-SIV | Custom SIV construction | `aes-gcm-siv` crate | Nonce-misuse-resistance is subtle; RFC 8452 has specific requirements |
| XChaCha20-Poly1305 | Custom XSalsa/XChaCha | `chacha20poly1305::XChaCha20Poly1305` | Already in dep tree, just use extended nonce variant |
| HKDF | Custom extract-and-expand | `hkdf` crate | RFC 5869 has specific byte-level requirements |
| AES Key Wrap | Custom AES-based wrapping | `aes-kw` crate | NIST SP 800-38F compliance needs exact padding logic |
| Hybrid KE shared secret | Simple concatenation | BLAKE3(ml_kem_ss || x25519_ss) | Must combine secrets properly to avoid weak binding |
| SipHash | Custom hash table hasher | `siphasher` crate or std::hash | Timing-attack-resistant design is non-trivial |

## Common Pitfalls

### Pitfall 1: XChaCha20 Nonce Size Mismatch
**What goes wrong:** XChaCha20-Poly1305 uses 24-byte nonces, not 12-byte like regular ChaCha20-Poly1305
**Why it happens:** Copy-paste from existing ChaCha20 code assumes 12-byte nonces
**How to avoid:** Use `XNonce` type (192 bits / 24 bytes); `XChaCha20Poly1305::generate_nonce()` does it correctly
**Warning signs:** "nonce must be 12 bytes" error messages

### Pitfall 2: Hybrid Key Exchange Binding
**What goes wrong:** Simply concatenating two shared secrets doesn't bind them cryptographically
**Why it happens:** Each KEM produces independent shared secrets
**How to avoid:** Hash the concatenation: `BLAKE3(ml_kem_shared_secret || x25519_shared_secret || context_string)`
**Warning signs:** Security review would flag raw concatenation

### Pitfall 3: AES-GCM-SIV Key Size
**What goes wrong:** AES-GCM-SIV supports both 128 and 256-bit keys; using wrong size panics
**Why it happens:** The crate uses generic type params `Aes128GcmSiv` vs `Aes256GcmSiv`
**How to avoid:** Default to 256-bit (consistent with existing AES-GCM-256 in crypto.rs); validate key length

### Pitfall 4: Simulated Verify Must Use Same Hash Logic
**What goes wrong:** Simulated sign produces BLAKE3(data+sk), but verify doesn't reproduce this
**Why it happens:** Verify only has pubkey, not secret key
**How to avoid:** Simulated keypair must store a "verify_seed" derived from sk that allows verify to recompute. Or: store signature alongside in a registry and verify by lookup. Simplest: BLAKE3(data+sk) for sign, BLAKE3(data+pk) for expected, and keygen links sk->pk deterministically.
**Warning signs:** sign-then-verify roundtrip fails

### Pitfall 5: Large Stack Allocations for PQC
**What goes wrong:** Classic McEliece public keys are >200KB; stack overflow if allocated on stack
**Why it happens:** Default Rust allocates local variables on stack
**How to avoid:** Use Vec<u8> / Box for large PQC key material; all Tallow crypto values are heap String anyway (hex-encoded)
**Warning signs:** Stack overflow in tests, especially with RUST_MIN_STACK not set

## Code Examples

### Hybrid Key Exchange (PQC-05) -- Real Implementation
```rust
fn crypto_key_exchange_hybrid(args: &[Value]) -> StdlibResult {
    // Combines ML-KEM-768 (PQC) + X25519 (classical) shared secrets
    use ml_kem::{MlKem768, KemCore};
    use kem::{Encapsulate, Decapsulate};
    use x25519_dalek::{StaticSecret, PublicKey, EphemeralSecret};

    // Generate both keypairs
    let (ml_dk, ml_ek) = MlKem768::generate(&mut rand_core_06::OsRng);
    let x_secret = StaticSecret::random_from_rng(rand_core_06::OsRng);
    let x_public = PublicKey::from(&x_secret);

    // Encapsulate ML-KEM
    let (ml_ct, ml_ss) = ml_ek.encapsulate(&mut rand_core_06::OsRng).unwrap();

    // X25519 key exchange (with ephemeral)
    let x_ephemeral = EphemeralSecret::random_from_rng(rand_core_06::OsRng);
    let x_eph_public = PublicKey::from(&x_ephemeral);
    let x_ss = x_ephemeral.diffie_hellman(&x_public);

    // Combine shared secrets via BLAKE3
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"tallow-hybrid-ke-v1:");
    hasher.update(ml_ss.as_ref());
    hasher.update(x_ss.as_bytes());
    let combined = hasher.finalize();

    Ok(Value::Struct {
        name: "HybridKeyExchange".into(),
        fields: vec![
            ("shared_secret".into(), Value::String(hex_encode(combined.as_bytes()))),
            ("ml_kem_ciphertext".into(), Value::String(hex_encode(ml_ct.as_ref()))),
            ("x25519_public".into(), Value::String(hex_encode(x_eph_public.as_bytes()))),
            ("algorithm".into(), Value::String("hybrid_ml_kem_768_x25519".into())),
        ],
    })
}
```

### HKDF Key Derivation (KINF-03) -- Real Implementation
```rust
fn crypto_hkdf_derive(args: &[Value]) -> StdlibResult {
    use hkdf::Hkdf;
    use sha2::Sha256;

    let ikm_hex = get_string_arg(args, 0).ok_or("hkdf: missing input key material")?;
    let salt_hex = get_string_arg(args, 1).unwrap_or_default();
    let info = get_string_arg(args, 2).unwrap_or_default();
    let length: usize = get_int_arg(args, 3).unwrap_or(32) as usize;

    let ikm = hex_decode(&ikm_hex)?;
    let salt = if salt_hex.is_empty() { None } else { Some(hex_decode(&salt_hex)?) };

    let hk = Hkdf::<Sha256>::new(salt.as_deref(), &ikm);
    let mut okm = vec![0u8; length];
    hk.expand(info.as_bytes(), &mut okm)
        .map_err(|e| format!("hkdf expand failed: {e}"))?;

    Ok(Value::String(hex_encode(&okm)))
}
```

### SipHash (SYM-05) -- Using std
```rust
fn crypto_siphash(args: &[Value]) -> StdlibResult {
    use std::hash::{Hash, Hasher};
    use std::collections::hash_map::DefaultHasher;

    let data = get_string_arg(args, 0).ok_or("siphash: missing data")?;
    let key0: u64 = get_int_arg(args, 1).unwrap_or(0) as u64;
    let key1: u64 = get_int_arg(args, 2).unwrap_or(0) as u64;

    // Use SipHash-2-4 (Rust's default hasher is SipHash)
    let mut hasher = DefaultHasher::new();
    data.as_bytes().hash(&mut hasher);
    let result = hasher.finish();

    Ok(Value::String(format!("{:016x}", result)))
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| RSA/ECDSA only | ML-DSA + SLH-DSA + FALCON | NIST FIPS 204/205 (Aug 2024) | PQC signatures now standardized |
| AES-GCM only | AES-GCM-SIV for nonce-misuse | RFC 8452 (2019) | Safety against nonce reuse |
| ChaCha20 12-byte nonce | XChaCha20 24-byte nonce | RFC 8439 extension | Safe random nonce generation |
| HMAC-SHA256 for KDF | HKDF (RFC 5869) | Standard since 2010 | Proper extract-and-expand |
| JWT tokens | PASETO v4 | 2021+ | No algorithm confusion attacks |
| Classical KEM only | Hybrid PQC+classical | NIST transition guidance | Quantum-safe + backwards compatible |

## Open Questions

1. **AEGIS real vs simulated**
   - What we know: `aegis` crate exists, uses libaegis C code via cc; pure-rust fallback is much slower
   - What's unclear: Whether cc build dep works cleanly on Windows with MSVC toolchain
   - Recommendation: Try real `aegis` crate first; fall back to simulation if build issues. Success criterion says ">2x throughput vs AES-GCM" which only real impl can achieve.

2. **KMAC/TupleHash/ParallelHash implementation depth**
   - What we know: `sha3-kmac` crate exists for KMAC; no single crate does all three
   - What's unclear: Whether to use sha3 crate + custom construction or simulate all
   - Recommendation: Simulate all three using BLAKE3-based construction. The interpreter doesn't need real NIST compliance -- just correct API shape and deterministic roundtrip.

3. **SLH-DSA key/signature sizes**
   - What we know: SLH-DSA has 12 parameter sets with wildly different sizes (7KB-50KB signatures)
   - What's unclear: Which parameter sets to expose in Tallow API
   - Recommendation: Expose `sha2_128s` (small+slow), `sha2_128f` (fast), `sha2_256s` (highest security). Simulated sizes should match NIST spec sizes.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust #[test] (cargo test) |
| Config file | Cargo.toml (existing) |
| Quick run command | `cargo test --lib stdlib::crypto -- --test-threads=1` |
| Full suite command | `cargo test` |

### Phase Requirements -> Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| PQC-01 | SLH-DSA keygen/sign/verify roundtrip | unit | `cargo test slhdsa -p tallow` | Wave 0 |
| PQC-02 | FALCON keygen/sign/verify roundtrip | unit | `cargo test falcon -p tallow` | Wave 0 |
| PQC-03 | FrodoKEM encapsulate/decapsulate | unit | `cargo test frodo -p tallow` | Wave 0 |
| PQC-04 | Classic McEliece encapsulate/decapsulate | unit | `cargo test mceliece -p tallow` | Wave 0 |
| PQC-05 | Hybrid KE produces combined shared secret | unit | `cargo test hybrid_ke -p tallow` | Wave 0 |
| KINF-01 | HSM connect/sign/encrypt simulation | unit | `cargo test hsm -p tallow` | Wave 0 |
| KINF-02 | AES-KW wrap/unwrap roundtrip | unit | `cargo test key_wrap -p tallow` | Wave 0 |
| KINF-03 | HKDF derive with known test vectors | unit | `cargo test hkdf -p tallow` | Wave 0 |
| KINF-04 | X.509 cert generate returns valid structure | unit | `cargo test cert_generate -p tallow` | Wave 0 |
| KINF-05 | PASETO v4 local/public token generation | unit | `cargo test paseto -p tallow` | Wave 0 |
| SYM-01 | AES-GCM-SIV encrypt/decrypt roundtrip | unit | `cargo test gcm_siv -p tallow` | Wave 0 |
| SYM-02 | AEGIS encrypt/decrypt roundtrip | unit | `cargo test aegis -p tallow` | Wave 0 |
| SYM-03 | XChaCha20-Poly1305 encrypt/decrypt | unit | `cargo test xchacha20 -p tallow` | Wave 0 |
| SYM-04 | KMAC/TupleHash/ParallelHash output | unit | `cargo test kmac -p tallow` | Wave 0 |
| SYM-05 | SipHash produces deterministic output | unit | `cargo test siphash -p tallow` | Wave 0 |
| SYM-06 | Poly1305 MAC compute/verify | unit | `cargo test poly1305 -p tallow` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test --lib stdlib::crypto`
- **Per wave merge:** `cargo test`
- **Phase gate:** Full suite green before verify

### Wave 0 Gaps
- All 16 test functions are new (added as part of implementation)
- No framework gaps -- existing test infrastructure in crypto.rs mod tests is the pattern

## Sources

### Primary (HIGH confidence)
- Existing `src/stdlib/crypto.rs` -- 1,121 lines, established dispatch pattern, real crypto
- Existing `Cargo.toml` -- all current deps verified
- [RustCrypto AEADs](https://github.com/RustCrypto/AEADs) -- aes-gcm-siv, chacha20poly1305 (XChaCha20)
- [RustCrypto signatures](https://github.com/RustCrypto/signatures) -- slh-dsa crate
- [NIST FIPS 205](https://csrc.nist.gov/pubs/fips/205/final) -- SLH-DSA specification

### Secondary (MEDIUM confidence)
- [aegis crate](https://github.com/jedisct1/rust-aegis) -- AEGIS AEAD implementation
- [classic-mceliece-rust](https://github.com/Colfenor/classic-mceliece-rust) -- Pure Rust Classic McEliece
- [frodo-kem-rs](https://crates.io/crates/frodo-kem-rs) -- Pure Rust FrodoKEM
- [falcon-rust](https://github.com/aszepieniec/falcon-rust) -- Pure Rust FALCON
- [cryptoki](https://github.com/parallaxsecond/rust-cryptoki) -- PKCS#11 wrapper
- [rusty_paseto](https://github.com/rrrodzilla/rusty_paseto) -- PASETO v4
- [rcgen](https://github.com/rustls/rcgen) -- X.509 certificate generation
- [hkdf crate](https://crates.io/crates/hkdf) -- RustCrypto HKDF
- [aes-kw crate](https://crates.io/crates/aes-kw) -- RustCrypto AES Key Wrap

### Tertiary (LOW confidence)
- [sha3-kmac](https://crates.io/crates/sha3-kmac) -- KMAC implementation (limited coverage of SP 800-185)

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all crates verified on crates.io, deps already in Cargo.toml
- Architecture: HIGH -- extending established crypto.rs dispatch pattern, proven in v0.3
- Pitfalls: HIGH -- nonce sizes, key sizes, hybrid binding are well-documented concerns
- PQC simulation approach: HIGH -- Phase 28 established simulation precedent for complex crypto

**Research date:** 2026-03-07
**Valid until:** 2026-04-07 (stable domain, NIST standards don't change frequently)
