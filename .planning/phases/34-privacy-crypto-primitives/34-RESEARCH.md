# Phase 34: Privacy Crypto & Primitives - Research

**Researched:** 2026-03-17
**Domain:** VRF, secret sharing, format-preserving encryption, BLS aggregation, OPRF, SLH-DSA conservative, Double Ratchet
**Confidence:** HIGH

## Summary

Phase 34 adds seven privacy-enhancing cryptographic primitives to Tallow: Verifiable Random Functions (VRF per RFC 9381), Shamir/Feldman secret sharing with verifiable commitments, Format-Preserving Encryption (FF1/FF3-1 for data tokenization), BLS signature aggregation (N signatures into 1), SLH-DSA conservative mode signing, Oblivious Pseudorandom Functions (OPRF per RFC 9497), and the Double Ratchet algorithm for forward-secret agent communications.

The implementation extends `src/stdlib/crypto.rs` (currently 3,362 lines, 63 dispatch arms) with new function entries and follows the established sentinel-dispatch pattern from Phase 29. New primitives are registered via `__module_crypto__` sentinel in `src/interp.rs`, dispatched through `crypto::dispatch()`, and exposed via `stdlib/crypto.tl` type stubs. Each primitive can be implemented with a mixture of real crate bindings (where mature Rust crates exist) and BLAKE3-based simulations (for primitives without stable, lightweight crate options), following the project's established pattern for simulated crypto (SLH-DSA, FALCON, FrodoKEM, McEliece, AEGIS, KMAC, etc.).

**Primary recommendation:** Implement in three plans matching the ROADMAP: (1) VRF + Shamir/Feldman secret sharing, (2) FF1/FF3-1 FPE + BLS signature aggregation, (3) SLH-DSA conservative + OPRF + Double Ratchet for agent comms.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| APRIM-01 | VRF (Verifiable Random Function) -- verifiable pseudorandom output | ECVRF on Curve25519: prove(sk, alpha) -> (beta, pi), verify(pk, alpha, beta, pi) -> bool. Simulated via BLAKE3 keyed hash with ed25519 verification tag. |
| PCRYP-03 | Shamir secret sharing -- t-of-n threshold reconstruction | GF(256) polynomial evaluation for split, Lagrange interpolation for reconstruct. Feldman commitments via BLAKE3 hash of coefficients. |
| APRIM-04 | Format-preserving encryption (FPE FF1/FF3-1) -- ciphertext preserves format | FF1 Feistel network with AES round function; .tokenize() method on strings preserving character class. Use `fpe` crate (real) or simulate with AES-based Feistel. |
| TSIG-05 | BLS signatures with pairing-based cryptography -- aggregatable (N -> 1) | BLS12-381 sign/verify/aggregate. Simulated via BLAKE3 XOR-aggregation with ed25519-style tags. Real via `blst` crate optional. |
| PCRYP-02 | OPRF -- server learns nothing about input, client learns nothing about key | RFC 9497 base mode OPRF. Simulated via BLAKE3 keyed hash blind/unblind protocol. Real via `voprf` crate optional. |
| CPROT-02 (partial) | Double Ratchet -- forward secrecy across agent message chains | Symmetric ratchet with HKDF chain key derivation + DH ratchet step. Uses existing HKDF + X25519 crates. |
| PQC-01 (ext) | SLH-DSA conservative signing -- SPHINCS+ with larger parameters | Extend existing SLH-DSA simulation with conservative parameter set selection (SLH-DSA-SHAKE-256f vs 128f). |
</phase_requirements>

## Standard Stack

### Core (No New Dependencies Required)

| Component | Implementation | Purpose |
|-----------|---------------|---------|
| `src/stdlib/crypto.rs` | Extended (~400 lines) | New dispatch arms for VRF, secret sharing, FPE, BLS, OPRF, Double Ratchet |
| `src/interp.rs` | Extended (~200 lines) | Sentinel dispatch for new type constructors (Vrf, SecretSharing, BlsSig, DoubleRatchet) |
| `stdlib/crypto.tl` | Extended | Type stubs for all new primitives |

### Supporting (Already in Cargo.toml)

| Library | Version | Purpose | Already Available |
|---------|---------|---------|-------------------|
| `blake3` | 1.8 | Simulation backbone for VRF proofs, Feldman commitments, BLS simulation, OPRF blind | Yes |
| `ed25519-dalek` | 2.2 | VRF proof tag generation (ed25519 sign as proof), BLS simulation tags | Yes |
| `x25519-dalek` | 2.0 | Double Ratchet DH ratchet steps, OPRF DH blind | Yes |
| `hkdf` | 0.12 | Double Ratchet chain key derivation (KDF_CK), root key derivation (KDF_RK) | Yes |
| `aes-gcm` | 0.10 | FF1 AES round function, Double Ratchet message encryption | Yes |
| `sha2` | 0.10 | HKDF-SHA256 for Double Ratchet | Yes |
| `rand` | 0.9 | Random polynomial coefficients (secret sharing), nonces | Yes |

### Optional Real Crate Candidates (Not Adding in Phase 34)

| Library | Version | Purpose | Why Not Adding |
|---------|---------|---------|----------------|
| `fpe` | 0.6 | Real FF1 implementation | Small dependency, but simulation with AES Feistel is sufficient and consistent with project pattern |
| `blst` | 0.3 | Real BLS12-381 pairing crypto | Heavy C dependency (250KB+), cross-compilation complexity; simulate first |
| `voprf` | 0.5 | Real RFC 9497 OPRF | Requires curve25519-dalek ecosystem alignment; simulate with existing X25519 |
| `vrf-r255` | latest | Real ECVRF-RISTRETTO255-SHA512 | Pulls in ristretto255 stack; simulate with ed25519-dalek |
| `vsss-rust` | 4.x | Real Feldman VSS | Pulls in elliptic-curve traits ecosystem; GF(256) is simple enough to hand-roll |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| BLAKE3-simulated VRF | `vrf-r255` crate (real ECVRF) | Real is correct but adds ristretto255 dep tree; simulation matches API shape |
| GF(256) hand-rolled sharing | `vsss-rust` crate | Crate supports elliptic curve groups; GF(256) byte-level sharing is simpler and sufficient |
| Simulated BLS aggregation | `blst` crate (real pairing) | blst is 250KB+ C code; simulation demonstrates API; real impl is Phase 46 PEC work |
| Simulated OPRF | `voprf` crate (RFC 9497) | OPRF protocol shape matters more than real crypto for interpreter; real impl future |

**Installation:** No new `cargo add` commands needed. All primitives implemented using existing dependencies.

## Architecture Patterns

### Recommended Structure (Extensions Only)

```
src/
  stdlib/
    crypto.rs         # +400 lines: 14 new dispatch arms
  interp.rs           # +200 lines: type sentinels + constructor dispatch
stdlib/
  crypto.tl           # +80 lines: new type stubs
```

### Pattern 1: Sentinel-Dispatch for New Crypto Types

**What:** Each new crypto primitive registers a sentinel string in the interpreter's variable lookup, then dispatches constructor/method calls through `crypto::dispatch()`.

**When to use:** Every new crypto type (Vrf, SecretSharing, BlsSig, DoubleRatchet).

**Example (from existing Phase 29 pattern):**
```rust
// In interp.rs variable lookup:
"Vrf" => Ok(Value::String("__module_Vrf__".to_string())),
"SecretSharing" => Ok(Value::String("__module_SecretSharing__".to_string())),

// In interp.rs call_function:
"Vrf.prove" => {
    let result = crate::stdlib::crypto::dispatch("vrf_prove", positional.clone());
    match result {
        Some(Ok(v)) => return Ok(v),
        Some(Err(e)) => return Err(RuntimeError::Error(e)),
        None => return Err(RuntimeError::Error("Vrf.prove dispatch failed".into())),
    }
}
```

### Pattern 2: Simulated Crypto with Correct API Shape

**What:** Use BLAKE3 domain-separated hashes to simulate cryptographic operations that would require heavy external dependencies, while preserving the correct input/output types and API surface.

**When to use:** VRF proofs, BLS aggregation, OPRF blind/evaluate/finalize.

**Example (from existing SLH-DSA simulation in crypto.rs):**
```rust
fn crypto_vrf_prove(args: &[Value]) -> StdlibResult {
    let secret_key = get_string_arg(args, 0).ok_or("vrf_prove: secret_key required")?;
    let alpha = get_string_arg(args, 1).ok_or("vrf_prove: alpha (input) required")?;

    // Domain-separated BLAKE3 for simulation
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"tallow-vrf-prove-v1");
    hasher.update(secret_key.as_bytes());
    hasher.update(alpha.as_bytes());
    let beta = hex_encode(&hasher.finalize().as_bytes()[..32]);

    // Proof is a tag binding (sk, alpha, beta)
    let mut proof_hasher = blake3::Hasher::new();
    proof_hasher.update(b"tallow-vrf-proof-v1");
    proof_hasher.update(secret_key.as_bytes());
    proof_hasher.update(alpha.as_bytes());
    proof_hasher.update(beta.as_bytes());
    let pi = hex_encode(&proof_hasher.finalize().as_bytes()[..64]);

    Ok(Value::Struct {
        name: "VrfOutput".to_string(),
        fields: vec![
            ("beta".to_string(), Value::String(beta)),
            ("proof".to_string(), Value::String(pi)),
        ],
    })
}
```

### Pattern 3: Immutable-Update Method Dispatch (MpcSession Pattern)

**What:** Struct methods return new structs with updated fields rather than mutating in place.

**When to use:** DoubleRatchet.send() / .receive(), SecretSharing.split() / .reconstruct().

**Example (from existing MpcSession.contribute pattern):**
```rust
// DoubleRatchet.send(message) returns new DoubleRatchet with advanced chain state
"send" => {
    if sname == "DoubleRatchet" {
        // Extract current chain key, message key counter
        // Derive next chain key via HKDF
        // Encrypt message with message key
        // Return (new_ratchet, encrypted_message) tuple
    }
}
```

### Anti-Patterns to Avoid

- **Adding heavy C dependencies (blst, libsodium):** The project has established a simulation-first pattern; real crate bindings are added later when the API surface is validated.
- **Mutable state in crypto objects:** All crypto struct methods should follow the immutable-update pattern (MpcSession, DoraCitIncident).
- **Missing domain separation in simulations:** Every BLAKE3 simulation MUST use a unique domain prefix (e.g., `tallow-vrf-prove-v1`) to prevent cross-primitive collisions.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Secret sharing polynomial math | Custom bignum GF(p) | GF(256) byte-level arithmetic | GF(256) uses simple XOR/multiply table, no bignum needed; sufficient for byte-level secret sharing |
| HKDF key derivation | Custom HMAC chains | `hkdf` crate (already present) | HKDF is security-critical; the real crate is already a dependency |
| DH key exchange for ratchet | Custom ECDH | `x25519-dalek` (already present) | X25519 DH is used for the ratchet DH step |
| AES encryption for messages | Custom block cipher | `aes-gcm` (already present) | Message encryption in Double Ratchet uses AEAD |
| Feistel network for FPE | Custom from scratch | AES-based Feistel (using `aes-gcm` internals or `aes` crate via aes-gcm) | FF1 uses AES as the round function |

## Common Pitfalls

### Pitfall 1: GF(256) Multiplication Overflow
**What goes wrong:** Naive multiply in GF(256) using regular integer multiplication produces values > 255.
**Why it happens:** GF(256) uses polynomial multiplication modulo an irreducible polynomial (0x11B), not integer multiplication.
**How to avoid:** Use a precomputed log/antilog table or the Russian peasant multiplication algorithm for GF(256).
**Warning signs:** Secret sharing produces values > 255 or reconstruction gives wrong results.

### Pitfall 2: Double Ratchet State Serialization
**What goes wrong:** Ratchet state includes secret keys that must not leak through debug/display/serialization.
**Why it happens:** The chain key and root key are `secret` types that should be zero-wiped.
**How to avoid:** Store ratchet state in a Struct with explicit field names; never expose chain_key/root_key in debug output. Use hex-encoded values internally but mark as secret in the type system.
**Warning signs:** Chain keys appear in error messages or log output.

### Pitfall 3: FF1 Radix Validation
**What goes wrong:** FF1 requires `radix >= 2` and `radix^minlen >= 1000000` for security.
**Why it happens:** Credit card tokenization uses radix=10, length=16 which satisfies this. But arbitrary inputs may not.
**How to avoid:** Validate minlen against radix at encryption time; reject inputs that don't meet NIST SP 800-38G requirements.
**Warning signs:** Short inputs (< 6 digits) produce insecure tokenizations.

### Pitfall 4: BLS Signature Rogue Key Attack
**What goes wrong:** Without proof-of-possession, an attacker can forge aggregate signatures.
**Why it happens:** BLS aggregation is linear; an adversary can construct a key that cancels other keys.
**How to avoid:** Require proof-of-possession (PoP) for each public key before aggregation. In the simulation, include a PoP field in the BLS key struct.
**Warning signs:** Aggregate verification passes for forged signatures.

### Pitfall 5: OPRF Blind Factor Reuse
**What goes wrong:** Reusing the same blind factor across OPRF evaluations leaks information.
**Why it happens:** Performance optimization or implementation shortcut.
**How to avoid:** Generate a fresh random blind for each OPRF evaluation.
**Warning signs:** Same blinded value for different inputs.

## Code Examples

### VRF Prove and Verify
```rust
// crypto.rs dispatch:
"vrf_prove" => Some(crypto_vrf_prove(&args)),
"vrf_verify" => Some(crypto_vrf_verify(&args)),
"vrf_generate_keypair" => Some(crypto_vrf_generate_keypair(&args)),

// VRF keypair uses ed25519 key generation (already available)
fn crypto_vrf_generate_keypair(args: &[Value]) -> StdlibResult {
    use ed25519_dalek::SigningKey;
    let sk = SigningKey::generate(&mut rand_core_06::OsRng);
    let pk = sk.verifying_key();
    Ok(Value::Struct {
        name: "VrfKeyPair".to_string(),
        fields: vec![
            ("secret_key".into(), Value::String(hex_encode(sk.as_bytes()))),
            ("public_key".into(), Value::String(hex_encode(pk.as_bytes()))),
        ],
    })
}
```

### Shamir Secret Sharing Split
```rust
// GF(256) polynomial evaluation
fn gf256_eval(coeffs: &[u8], x: u8) -> u8 {
    let mut result = 0u8;
    for &coeff in coeffs.iter().rev() {
        result = gf256_mul(result, x) ^ coeff;
    }
    result
}

fn crypto_shamir_split(args: &[Value]) -> StdlibResult {
    let secret = get_string_arg(args, 0).ok_or("shamir_split: secret required")?;
    let threshold = get_int_arg(args, 1).ok_or("shamir_split: threshold required")? as usize;
    let num_shares = get_int_arg(args, 2).ok_or("shamir_split: num_shares required")? as usize;
    // For each byte of secret, generate random polynomial of degree threshold-1
    // Evaluate at x=1..num_shares
    // Return array of share structs
}
```

### Double Ratchet Initialize
```rust
fn crypto_double_ratchet_init(args: &[Value]) -> StdlibResult {
    // Initialize with shared secret (from X3DH or pre-shared key)
    let shared_secret = get_string_arg(args, 0).ok_or("init: shared_secret required")?;
    // Derive root key and chain key via HKDF
    let root_key = hkdf_derive(&shared_secret, "tallow-dr-root-v1");
    let chain_key = hkdf_derive(&shared_secret, "tallow-dr-chain-v1");
    // Generate initial DH keypair
    Ok(Value::Struct {
        name: "DoubleRatchet".to_string(),
        fields: vec![
            ("root_key".into(), Value::String(root_key)),
            ("chain_key".into(), Value::String(chain_key)),
            ("send_counter".into(), Value::Int(0)),
            ("recv_counter".into(), Value::Int(0)),
            // DH keypair for ratchet step
        ],
    })
}
```

### Format-Preserving Encryption (.tokenize)
```rust
fn crypto_fpe_tokenize(args: &[Value]) -> StdlibResult {
    let plaintext = get_string_arg(args, 0).ok_or("tokenize: plaintext required")?;
    let key = get_string_arg(args, 1).ok_or("tokenize: key required")?;
    // FF1 simulation: 10-round Feistel on digit string
    // Split plaintext into left/right halves
    // Each round: right' = left XOR AES(key, round || right)
    // Output preserves digit format
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| FF3 FPE | FF1 only (FF3/FF3-1 withdrawn by NIST Feb 2025) | Feb 2025 | Must use FF1; do NOT implement FF3-1 |
| BLS signatures (custom curves) | BLS12-381 standardized | IETF draft-irtf-cfrg-bls-signature-05 | BLS12-381 is the only production curve |
| ECVRF draft | RFC 9381 (Aug 2023) | Aug 2023 | VRF is now a stable RFC, not draft |
| OPRF draft | RFC 9497 (Jan 2024) | Jan 2024 | OPRF/VOPRF standardized |
| Signal Protocol v1 | Double Ratchet (2016) + X3DH | 2016 | Standard E2E protocol, no changes since |
| SLH-DSA FIPS 205 initial | FIPS 205 finalized (Aug 2024) | Aug 2024 | Conservative = SLH-DSA-SHAKE-256f (larger params) |

**Critical:** FF3 and FF3-1 were withdrawn by NIST in February 2025 draft SP 800-38G Rev 2 due to Beyne (2021) attack. Phase 34 MUST use FF1 only. The `.tokenize()` method should use FF1 exclusively. If we mention FF3-1 in documentation, it should be noted as withdrawn/deprecated.

## Open Questions

1. **Real crate vs simulation for BLS aggregation?**
   - What we know: `blst` crate is production-ready (1.3M monthly downloads) but adds ~250KB C dependency
   - What's unclear: Whether compile-time increase is acceptable
   - Recommendation: Simulate in Phase 34; real `blst` integration can be a Phase 46 PEC enhancement

2. **Should VRF use real ed25519 signing as proof?**
   - What we know: ECVRF uses Schnorr-like proof structure on the VRF evaluation
   - What's unclear: Whether using ed25519-dalek's sign() as VRF proof is cryptographically meaningful
   - Recommendation: Use BLAKE3 domain-separated simulation (consistent with other simulated primitives); the API shape is what matters for language design

3. **PSI (Private Set Intersection) and DKG scope**
   - What we know: PCRYP-01 (PSI) and PCRYP-04 (DKG) appear in REQUIREMENTS.md but are NOT in the ROADMAP's Phase 34 success criteria
   - What's unclear: Whether these should be included
   - Recommendation: Exclude PSI and DKG from Phase 34 per ROADMAP success criteria; they can be addressed in Phase 46 (Privacy-Enhancing Computation)

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust `#[test]` + `#[cfg(test)]` in `src/stdlib/crypto.rs` |
| Config file | Cargo.toml (existing) |
| Quick run command | `cargo test --lib -- stdlib::crypto -x` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test` |

### Phase Requirements -> Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| APRIM-01 | VRF prove/verify roundtrip | unit | `cargo test --lib -- stdlib::crypto::tests::test_vrf -x` | Wave 0 |
| PCRYP-03 | Shamir split/reconstruct | unit | `cargo test --lib -- stdlib::crypto::tests::test_shamir -x` | Wave 0 |
| PCRYP-03 | Feldman commitment verify | unit | `cargo test --lib -- stdlib::crypto::tests::test_feldman -x` | Wave 0 |
| APRIM-04 | FF1 tokenize/detokenize | unit | `cargo test --lib -- stdlib::crypto::tests::test_fpe -x` | Wave 0 |
| TSIG-05 | BLS sign/verify/aggregate | unit | `cargo test --lib -- stdlib::crypto::tests::test_bls -x` | Wave 0 |
| PCRYP-02 | OPRF blind/evaluate/finalize | unit | `cargo test --lib -- stdlib::crypto::tests::test_oprf -x` | Wave 0 |
| CPROT-02 | Double Ratchet init/send/receive | unit | `cargo test --lib -- stdlib::crypto::tests::test_double_ratchet -x` | Wave 0 |
| PQC-01 ext | SLH-DSA conservative sign/verify | unit | `cargo test --lib -- stdlib::crypto::tests::test_slhdsa_conservative -x` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test --lib -- stdlib::crypto -x`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test`
- **Phase gate:** Full suite green before verification

### Wave 0 Gaps
- All tests are new (no existing test files for Phase 34 primitives)
- No new test infrastructure needed -- existing `#[cfg(test)] mod tests` in `crypto.rs` is the target

## Sources

### Primary (HIGH confidence)
- RFC 9381 (Verifiable Random Functions) -- https://datatracker.ietf.org/doc/rfc9381/
- RFC 9497 (Oblivious Pseudorandom Functions) -- https://datatracker.ietf.org/doc/rfc9497/
- NIST SP 800-38G Rev 2 draft (FF3 withdrawal, Feb 2025) -- https://csrc.nist.gov/pubs/sp/800/38g/r2/ipd
- NIST FIPS 205 (SLH-DSA / SPHINCS+) -- https://csrc.nist.gov/pubs/fips/205/final
- Signal Protocol Double Ratchet specification -- https://signal.org/docs/specifications/doubleratchet/
- IETF BLS Signatures draft -- https://datatracker.ietf.org/doc/draft-irtf-cfrg-bls-signature/

### Secondary (MEDIUM confidence)
- `fpe` Rust crate (FF1 implementation) -- https://crates.io/crates/fpe
- `blst` Rust crate (BLS12-381) -- https://crates.io/crates/blst
- `voprf` Rust crate (RFC 9497 OPRF) -- https://crates.io/crates/voprf
- `vrf-r255` Rust crate (ECVRF) -- https://crates.io/crates/vrf-r255
- `vsss-rust` crate (Feldman VSS) -- https://crates.io/crates/vsss-rust
- `double-ratchet-signal` crate -- https://crates.io/crates/double-ratchet-signal
- `slh-dsa` Rust crate (FIPS 205) -- https://crates.io/crates/slh-dsa

### Tertiary (LOW confidence)
- None -- all findings verified against RFCs or official specs

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - All implementations use existing Cargo.toml dependencies; no new deps needed
- Architecture: HIGH - Follows established sentinel-dispatch pattern from Phases 28-29
- Pitfalls: HIGH - GF(256) math, FF1 radix constraints, BLS rogue key attacks are well-documented
- Code examples: MEDIUM - Simulation patterns are consistent with project conventions but untested

**Research date:** 2026-03-17
**Valid until:** 2026-04-17 (30 days -- standards are stable, crate ecosystem changes slowly)
