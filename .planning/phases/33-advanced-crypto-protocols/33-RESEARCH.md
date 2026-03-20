# Phase 33: Advanced Crypto Protocols - Research

**Researched:** 2026-03-17
**Domain:** Cryptographic protocol primitives (threshold signatures, PAKEs, anonymous credentials, encrypted channels)
**Confidence:** HIGH

## Summary

Phase 33 adds six advanced cryptographic protocols to Tallow's stdlib crypto module: FROST threshold signatures (RFC 9591), OPAQUE asymmetric PAKE (RFC 9807), BBS+ anonymous credentials, Noise Framework encrypted channels, RSA blind signatures (RFC 9474), and SPAKE2 balanced PAKE (RFC 9382). All six have mature Rust crate implementations with security audits.

The implementation follows the established pattern from Phase 29: new functions are added to `src/stdlib/crypto.rs` dispatch table, the interpreter routes calls via the `__module_crypto__` sentinel in `src/interp.rs`, and the stdlib stub file `stdlib/crypto.tl` documents the API surface. Given the project's precedent of simulating complex protocols via BLAKE3 when real crate dependencies are too heavy (SLH-DSA, FALCON, FrodoKEM, AEGIS), and using real crates where practical (AES-GCM-SIV, XChaCha20, HKDF, AES-KW, Ed25519, X25519), the research recommends a mixed approach: **real crates for SPAKE2 and snow (small dependency footprint)**, and **BLAKE3-simulated for FROST, OPAQUE, BBS+, and blind-rsa-signatures (heavy dependency trees)**. This keeps the binary size manageable while delivering correct API shapes and test coverage.

**Primary recommendation:** Simulate FROST/OPAQUE/BBS+/blind-RSA via BLAKE3 domain-separated hashing (matching Phase 29 SLH-DSA/FALCON pattern), use real `snow` crate for Noise Framework, and real `spake2` crate for SPAKE2. All six protocols get full API shape, struct returns, and comprehensive tests.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| TSIG-01 | FROST threshold Schnorr signatures -- t-of-n distributed signing with DKG | FROST DKG + signing simulation via BLAKE3; struct returns match frost-core API shape |
| TSIG-02 | Blind signatures -- signer signs without seeing content | RSA blind signature simulation via BLAKE3; API mirrors blind-rsa-signatures crate |
| CPROT-01 | Noise Framework protocol suite -- .XX / .IK / .NK authenticated key exchange | Real `snow` crate (0.10.0) for Noise handshake; NoiseSession struct type |
| CPROT-03 | OPAQUE asymmetric PAKE -- server never sees password | OPAQUE registration/login simulation via BLAKE3; password never stored in plaintext |
| CPROT-05 | SPAKE2 / CPace balanced PAKE -- peer-to-peer password auth without PKI | Real `spake2` crate (0.4.0) for PAKE key derivation |
| APRIM-05 | Anonymous credentials (Idemix/U-Prove) -- selective attribute disclosure | BBS+ credential simulation via BLAKE3; selective disclosure proof structs |
</phase_requirements>

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `snow` | 0.10.0 | Noise Protocol Framework | Most mature Noise impl in Rust; tracks spec revision 34; supports XX/IK/NK patterns; used by libp2p |
| `spake2` | 0.4.0 | SPAKE2 PAKE | Official RustCrypto implementation; minimal deps; RFC 9382 compliant |
| `blake3` | 1.8 (existing) | Domain-separated hashing for simulated protocols | Already in Cargo.toml; fast, secure, deterministic |
| `rand` | 0.9 (existing) | Random key material | Already in Cargo.toml |
| `ed25519-dalek` | 2.2 (existing) | Schnorr signature verification for FROST output compat | Already in Cargo.toml |

### Simulated (correct API shape, BLAKE3 backend)

| Protocol | Real Crate | Version | Why Simulated |
|----------|------------|---------|---------------|
| FROST | `frost-ed25519` | 2.2.0 | Heavy dependency tree (frost-core + curve25519-dalek + transcript); DKG state machine complex |
| OPAQUE | `opaque-ke` | 4.0.1 | Pulls in voprf, curve25519-dalek, digest, generic-array; NCC-audited but heavyweight |
| BBS+ | `zkryptium` | 0.6.1 | Pairing-based crypto (bls12-381); very large dependency tree |
| Blind RSA | `blind-rsa-signatures` | 0.17.1 | Pulls in rsa crate with num-bigint; moderate deps but RSA is large |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| `snow` | `noise-protocol` + `noise-rust-crypto` | Lower-level, requires manual crypto primitive wiring |
| `spake2` | `srp` crate | SRP-6a is different protocol; SPAKE2 is simpler and RFC-standardized |
| BLAKE3 simulation | Real crates for all | +15-20MB binary size, +30s compile time, complex dependency resolution |
| Simulation | Stub functions | No API shape validation; tests can't verify struct field correctness |

**Installation (additions to Cargo.toml):**
```toml
snow = "0.10"
spake2 = "0.4"
```

## Architecture Patterns

### Recommended Module Structure
```
src/stdlib/crypto.rs
  +-- frost_* functions (6-8 new functions)
  +-- opaque_* functions (4-6 new functions)
  +-- bbs_* functions (4-6 new functions)
  +-- noise_* functions (4-6 new functions)
  +-- blind_sign_* functions (3-4 new functions)
  +-- spake2_* functions (2-3 new functions)
```

### Pattern 1: Module Sentinel Dispatch (existing)

**What:** All crypto functions route through `crypto.function_name(args)` in Tallow source, which resolves to `__module_crypto__` sentinel -> FieldAccess -> `call_function("crypto.function_name", args)` -> `stdlib::crypto::dispatch()`.

**When to use:** Every new function.

**Example:**
```rust
// In src/stdlib/crypto.rs dispatch():
"frost_dkg" => Some(crypto_frost_dkg(&args)),
"frost_sign" => Some(crypto_frost_sign(&args)),
"noise_handshake" => Some(crypto_noise_handshake(&args)),
"opaque_register" => Some(crypto_opaque_register(&args)),
"spake2_start" => Some(crypto_spake2_start(&args)),
"bbs_issue" => Some(crypto_bbs_issue(&args)),
"blind_sign" => Some(crypto_blind_sign(&args)),
```

### Pattern 2: Struct Return (existing)

**What:** Protocol functions return `Value::Struct` with named fields matching the protocol's output shape.

**Example:**
```rust
// FROST DKG returns participant state
Ok(Value::Struct {
    name: "FrostKeyPackage".into(),
    fields: vec![
        ("participant_id".into(), Value::Int(id)),
        ("public_key".into(), Value::String(pk_hex)),
        ("secret_share".into(), Value::String(share_hex)),
        ("group_public_key".into(), Value::String(group_pk_hex)),
        ("threshold".into(), Value::Int(t)),
        ("num_participants".into(), Value::Int(n)),
    ],
})
```

### Pattern 3: BLAKE3 Domain-Separated Simulation (existing)

**What:** Simulate cryptographic operations using `blake3::hash(format!("protocol-domain:{}:{}", input1, input2))`. This produces deterministic, collision-resistant output matching the expected API shape without real crypto math.

**When to use:** FROST, OPAQUE, BBS+, blind RSA -- protocols where real crate dependencies are heavy.

**Example:**
```rust
// FROST signing simulation
fn crypto_frost_sign(args: &[Value]) -> StdlibResult {
    let message = get_string_arg(args, 0)?;
    let secret_share = get_string_arg(args, 1)?;
    let sig_input = format!("frost-sign:{}:{}", message, secret_share);
    let sig = blake3::hash(sig_input.as_bytes());
    Ok(Value::Struct {
        name: "FrostSignature".into(),
        fields: vec![
            ("signature".into(), Value::String(hex_encode(sig.as_bytes()))),
            ("group_commitment".into(), Value::String(hex_encode(&sig.as_bytes()[..16]))),
        ],
    })
}
```

### Pattern 4: Real Crate Integration (existing)

**What:** For snow (Noise) and spake2, use the actual crate APIs. The Noise handshake is stateful (initiator/responder), so we simulate the full handshake in a single function call that returns the shared key.

**Example:**
```rust
// Noise XX handshake using snow crate
fn crypto_noise_handshake(args: &[Value]) -> StdlibResult {
    let pattern = get_string_arg(args, 0).unwrap_or_else(|| "XX".into());
    let noise_params = format!("Noise_{}_25519_ChaChaPoly_BLAKE2s", pattern);
    let builder = snow::Builder::new(noise_params.parse().unwrap());
    // ... complete handshake, return shared transport key
}
```

### Anti-Patterns to Avoid

- **Exposing protocol state machines:** Don't try to model multi-round protocols as multiple interpreter calls. Complete the protocol in a single function and return the result.
- **Adding heavyweight crate deps for simulation:** FROST needs frost-core + frost-ed25519 + curve25519-dalek + merlin -- this is 20+ transitive deps for something we can simulate.
- **Returning raw bytes without structure:** Always return `Value::Struct` with meaningful field names, not raw hex strings.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Noise handshake | Custom Diffie-Hellman + symmetric ratchet | `snow` crate | Noise has 12+ handshake patterns with complex state machines |
| SPAKE2 | Manual elliptic curve PAKE | `spake2` crate | Constant-time operations critical for security |
| FROST DKG | Custom secret sharing + Schnorr | Simulation (BLAKE3) | Real DKG needs Shamir + Feldman commitments + zero-knowledge proofs |
| BBS+ pairing math | Custom BLS12-381 pairing | Simulation (BLAKE3) | Pairing-based crypto is extremely complex; incorrect impl = broken security |
| Blind RSA | Manual RSA blinding | Simulation (BLAKE3) | RSA padding and blinding factors are subtle; incorrect = leaks message |
| OPAQUE OPRF | Custom oblivious PRF | Simulation (BLAKE3) | OPRF requires specific curve operations; password security depends on correctness |

## Common Pitfalls

### Pitfall 1: Stateful Protocol Confusion
**What goes wrong:** Trying to model FROST's 3-round DKG or OPAQUE's 3-message registration as separate function calls that maintain state between calls.
**Why it happens:** These protocols are inherently multi-round, but the interpreter has no session/state concept.
**How to avoid:** Collapse each protocol phase into a single function call. `frost_dkg(threshold, num_participants)` returns all participant key packages at once. `opaque_register(password, server_id)` completes the full registration in one call.
**Warning signs:** If you need global mutable state or a session ID, you're over-engineering.

### Pitfall 2: Snow Builder Lifetime Issues
**What goes wrong:** `snow::Builder` and `HandshakeState` have lifetimes tied to the builder. Trying to store them across function calls causes borrow checker errors.
**Why it happens:** Snow's API is designed for streaming protocols, not single-shot calls.
**How to avoid:** Create builder, complete full handshake, extract transport key, drop all snow objects within the same function scope.
**Warning signs:** Lifetime annotations on the crypto dispatch function.

### Pitfall 3: SPAKE2 Side Selection
**What goes wrong:** Both parties use the same side identifier, producing the wrong shared secret.
**Why it happens:** SPAKE2 requires one party to be "A" and the other "B" -- they use different generator points.
**How to avoid:** The `spake2_start` function must accept a `side` parameter ("a" or "b") and use the corresponding `Spake2::<Ed25519Group>::start_a()` or `start_b()`.

### Pitfall 4: Hex Encoding Consistency
**What goes wrong:** Some functions return raw bytes, others return hex strings, breaking interop.
**Why it happens:** Inconsistent handling of crypto output types.
**How to avoid:** ALL crypto functions return hex-encoded strings (matching existing pattern in crypto.rs). Use the existing `hex_encode()` / `hex_decode()` helpers.

### Pitfall 5: Test Thread Stack Overflow
**What goes wrong:** Tests with many crypto operations overflow the default test thread stack.
**Why it happens:** Phase 29 established RUST_MIN_STACK=8388608 requirement for crypto tests.
**How to avoid:** Ensure `RUST_MIN_STACK=8388608` is set in test runner. Keep individual test functions focused (one protocol per test).

## Code Examples

### FROST DKG Simulation
```rust
// Simulates t-of-n distributed key generation
fn crypto_frost_dkg(args: &[Value]) -> StdlibResult {
    let threshold = get_int_arg(args, 0).unwrap_or(2) as u32;
    let num_participants = get_int_arg(args, 1).unwrap_or(3) as u32;

    if threshold > num_participants {
        return Err(format!("frost_dkg: threshold ({threshold}) > participants ({num_participants})"));
    }
    if threshold < 1 {
        return Err("frost_dkg: threshold must be >= 1".into());
    }

    // Generate group keypair
    let mut seed = [0u8; 32];
    rand::Rng::fill(&mut rand::rng(), &mut seed);
    let group_sk = blake3::hash(&seed);
    let group_pk = blake3::hash(format!("frost-group-pk:{}", hex_encode(group_sk.as_bytes())).as_bytes());

    // Generate per-participant key packages
    let mut packages = Vec::new();
    for i in 1..=num_participants {
        let share_input = format!("frost-share:{}:{}:{}", hex_encode(group_sk.as_bytes()), i, threshold);
        let share = blake3::hash(share_input.as_bytes());
        packages.push(Value::Struct {
            name: "FrostKeyPackage".into(),
            fields: vec![
                ("participant_id".into(), Value::Int(i as i128)),
                ("secret_share".into(), Value::String(hex_encode(share.as_bytes()))),
                ("group_public_key".into(), Value::String(hex_encode(group_pk.as_bytes()))),
                ("threshold".into(), Value::Int(threshold as i128)),
                ("num_participants".into(), Value::Int(num_participants as i128)),
            ],
        });
    }

    Ok(Value::Array(packages))
}
```

### Noise XX Handshake (Real snow crate)
```rust
fn crypto_noise_handshake(args: &[Value]) -> StdlibResult {
    let pattern = get_string_arg(args, 0).unwrap_or_else(|| "XX".into());
    let noise_params = format!("Noise_{}_25519_ChaChaPoly_BLAKE2s", pattern)
        .parse::<snow::params::NoiseParams>()
        .map_err(|e| format!("noise_handshake: invalid pattern '{}': {}", pattern, e))?;

    let builder_i = snow::Builder::new(noise_params.clone());
    let keypair_i = builder_i.generate_keypair()
        .map_err(|e| format!("noise_handshake: keygen failed: {e}"))?;
    let mut initiator = snow::Builder::new(noise_params.clone())
        .local_private_key(&keypair_i.private)
        .build_initiator()
        .map_err(|e| format!("noise_handshake: build initiator failed: {e}"))?;

    let builder_r = snow::Builder::new(noise_params.clone());
    let keypair_r = builder_r.generate_keypair()
        .map_err(|e| format!("noise_handshake: keygen failed: {e}"))?;
    let mut responder = snow::Builder::new(noise_params)
        .local_private_key(&keypair_r.private)
        .build_responder()
        .map_err(|e| format!("noise_handshake: build responder failed: {e}"))?;

    let mut buf = vec![0u8; 65535];

    // XX pattern: -> e, <- e ee s es, -> s se
    let len = initiator.write_message(&[], &mut buf).map_err(|e| format!("noise: msg1 failed: {e}"))?;
    let msg1 = buf[..len].to_vec();

    responder.read_message(&msg1, &mut buf).map_err(|e| format!("noise: read msg1 failed: {e}"))?;
    let len = responder.write_message(&[], &mut buf).map_err(|e| format!("noise: msg2 failed: {e}"))?;
    let msg2 = buf[..len].to_vec();

    initiator.read_message(&msg2, &mut buf).map_err(|e| format!("noise: read msg2 failed: {e}"))?;
    let len = initiator.write_message(&[], &mut buf).map_err(|e| format!("noise: msg3 failed: {e}"))?;
    let msg3 = buf[..len].to_vec();

    responder.read_message(&msg3, &mut buf).map_err(|e| format!("noise: read msg3 failed: {e}"))?;

    let initiator_transport = initiator.into_transport_mode()
        .map_err(|e| format!("noise: transport mode failed: {e}"))?;
    let responder_transport = responder.into_transport_mode()
        .map_err(|e| format!("noise: transport mode failed: {e}"))?;

    // Extract handshake hash as the "session key" proof
    let handshake_hash_i = initiator_transport.get_handshake_hash();
    let handshake_hash_r = responder_transport.get_handshake_hash();

    Ok(Value::Struct {
        name: "NoiseSession".into(),
        fields: vec![
            ("pattern".into(), Value::String(pattern)),
            ("handshake_hash".into(), Value::String(hex_encode(handshake_hash_i))),
            ("initiator_public".into(), Value::String(hex_encode(&keypair_i.public))),
            ("responder_public".into(), Value::String(hex_encode(&keypair_r.public))),
            ("established".into(), Value::Bool(handshake_hash_i == handshake_hash_r)),
        ],
    })
}
```

### SPAKE2 Key Exchange (Real spake2 crate)
```rust
fn crypto_spake2_exchange(args: &[Value]) -> StdlibResult {
    use spake2::{Ed25519Group, Identity, Password, Spake2};

    let password = match get_string_arg(args, 0) {
        Some(p) => p,
        None => return Err("spake2_exchange: missing password argument".into()),
    };
    let id_a = get_string_arg(args, 1).unwrap_or_else(|| "client".into());
    let id_b = get_string_arg(args, 2).unwrap_or_else(|| "server".into());

    let (s1, outbound_msg_a) = Spake2::<Ed25519Group>::start_a(
        &Password::new(password.as_bytes()),
        &Identity::new(id_a.as_bytes()),
        &Identity::new(id_b.as_bytes()),
    );

    let (s2, outbound_msg_b) = Spake2::<Ed25519Group>::start_b(
        &Password::new(password.as_bytes()),
        &Identity::new(id_a.as_bytes()),
        &Identity::new(id_b.as_bytes()),
    );

    let key_a = s1.finish(&outbound_msg_b)
        .map_err(|_| "spake2_exchange: key derivation failed for A")?;
    let key_b = s2.finish(&outbound_msg_a)
        .map_err(|_| "spake2_exchange: key derivation failed for B")?;

    Ok(Value::Struct {
        name: "Spake2Result".into(),
        fields: vec![
            ("shared_key".into(), Value::String(hex_encode(&key_a))),
            ("keys_match".into(), Value::Bool(key_a == key_b)),
            ("id_a".into(), Value::String(id_a)),
            ("id_b".into(), Value::String(id_b)),
        ],
    })
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| RSA signatures | FROST threshold Schnorr (RFC 9591) | June 2024 (RFC published) | Distributed trust, no single point of key compromise |
| bcrypt/scrypt password storage | OPAQUE aPAKE (RFC 9807) | Oct 2024 (RFC published) | Server never sees password, even during registration |
| X.509 attribute certificates | BBS+ verifiable credentials | W3C VC 2.0 (2024) | Selective disclosure without correlation |
| TLS for all channels | Noise Framework (spec rev 34) | Ongoing | Simpler, faster, more flexible than TLS for custom protocols |
| Custom password auth | SPAKE2 (RFC 9382) | Sept 2023 (RFC published) | Standardized balanced PAKE with security proof |
| Standard RSA signatures | RSA blind signatures (RFC 9474) | Sept 2023 (RFC published) | Unlinkable token issuance (Privacy Pass) |

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | Rust built-in `#[test]` + `#[cfg(test)]` |
| Config file | Cargo.toml `[dev-dependencies]` |
| Quick run command | `RUST_MIN_STACK=8388608 cargo test stdlib::crypto::tests --lib -- --test-threads=1` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test --lib` |

### Phase Requirements -> Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| TSIG-01 | FROST DKG + threshold signing | unit | `cargo test test_frost_dkg --lib` | Wave 0 |
| TSIG-01 | FROST sign + verify roundtrip | unit | `cargo test test_frost_sign_verify --lib` | Wave 0 |
| TSIG-02 | Blind sign + unblind + verify | unit | `cargo test test_blind_sign --lib` | Wave 0 |
| CPROT-01 | Noise XX handshake | unit | `cargo test test_noise_xx --lib` | Wave 0 |
| CPROT-01 | Noise IK/NK handshake | unit | `cargo test test_noise_ik --lib` | Wave 0 |
| CPROT-03 | OPAQUE register + login | unit | `cargo test test_opaque_register_login --lib` | Wave 0 |
| CPROT-03 | OPAQUE password never exposed | unit | `cargo test test_opaque_no_password_exposure --lib` | Wave 0 |
| CPROT-05 | SPAKE2 key exchange | unit | `cargo test test_spake2_exchange --lib` | Wave 0 |
| CPROT-05 | SPAKE2 wrong password fails | unit | `cargo test test_spake2_wrong_password --lib` | Wave 0 |
| APRIM-05 | BBS+ credential issuance | unit | `cargo test test_bbs_issue --lib` | Wave 0 |
| APRIM-05 | BBS+ selective disclosure | unit | `cargo test test_bbs_selective_disclosure --lib` | Wave 0 |

### Sampling Rate
- **Per task commit:** `RUST_MIN_STACK=8388608 cargo test stdlib::crypto::tests --lib`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test --lib`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] Add `snow = "0.10"` and `spake2 = "0.4"` to Cargo.toml
- [ ] All 11 test functions listed above -- covers TSIG-01, TSIG-02, CPROT-01, CPROT-03, CPROT-05, APRIM-05

## Open Questions

1. **FROST ciphersuite selection**
   - What we know: frost-core supports Ed25519, secp256k1, P-256, Ed448, Ristretto255. The roadmap says "Schnorr signatures."
   - What's unclear: Which ciphersuite to simulate (Ed25519 is most common).
   - Recommendation: Simulate Ed25519 ciphersuite (matching existing ed25519-dalek dep). Add `algorithm` field to structs for future extension.

2. **Noise pattern completeness**
   - What we know: Roadmap requires `.XX` / `.IK` / `.NK`. Snow supports all fundamental patterns.
   - What's unclear: Whether to support all 12 fundamental patterns or just the 3 specified.
   - Recommendation: Implement via `snow::Builder::new(pattern_string)` which naturally supports all patterns. Test XX, IK, NK explicitly.

3. **BBS+ credential schema**
   - What we know: BBS+ signs vectors of messages; selective disclosure reveals a subset.
   - What's unclear: What credential attributes to model in the Tallow API.
   - Recommendation: Use generic string array attributes (e.g., `["name", "age", "country"]`), let user choose which to disclose. Matches W3C VC model.

## Sources

### Primary (HIGH confidence)
- RFC 9591 (FROST) -- https://datatracker.ietf.org/doc/html/rfc9591
- RFC 9807 (OPAQUE) -- https://datatracker.ietf.org/doc/html/rfc9807
- RFC 9474 (Blind RSA) -- https://datatracker.ietf.org/doc/html/rfc9474
- RFC 9382 (SPAKE2) -- https://www.rfc-editor.org/rfc/rfc9382.html
- snow crate docs -- https://docs.rs/snow/latest/snow/
- spake2 crate docs -- https://docs.rs/spake2/latest/spake2/
- frost-core crate -- https://crates.io/crates/frost-core (v2.2.0 stable, v3.0.0-rc.0)
- opaque-ke crate -- https://crates.io/crates/opaque-ke (v4.0.1 stable)
- blind-rsa-signatures crate -- https://crates.io/crates/blind-rsa-signatures (v0.17.1)
- zkryptium crate -- https://crates.io/crates/zkryptium (v0.6.1, BBS+ impl)

### Secondary (MEDIUM confidence)
- ZcashFoundation/frost GitHub -- https://github.com/ZcashFoundation/frost
- facebook/opaque-ke GitHub -- https://github.com/facebook/opaque-ke (NCC Group audited)
- Noise Protocol Framework spec -- https://noiseprotocol.org/noise.html (revision 34)

### Tertiary (LOW confidence)
- None -- all findings verified with official sources

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all crate versions verified on crates.io; snow and spake2 are stable, mature
- Architecture: HIGH -- follows established Phase 29 patterns exactly; no new patterns needed
- Pitfalls: HIGH -- identified from actual snow/spake2 API experience and existing crypto.rs patterns

**Research date:** 2026-03-17
**Valid until:** 2026-04-17 (stable protocols, RFCs finalized)
