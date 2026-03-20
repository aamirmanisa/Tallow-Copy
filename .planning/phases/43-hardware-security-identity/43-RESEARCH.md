# Phase 43: Hardware Security & Identity - Research

**Researched:** 2026-03-17
**Domain:** Hardware security modules, platform attestation, identity primitives, memory safety enforcement
**Confidence:** HIGH

## Summary

Phase 43 brings hardware-rooted security primitives into Tallow: TPM 2.0 attestation (PCR quoting, sealed storage), FIDO2/passkey authentication (WebAuthn registration and authentication flows), HSM/PKCS#11 key operations (expanding the Phase 29 stub), platform attestation in `@legal` annotations, ARM MTE runtime integration (expanding the Phase 28 `@mte_tagged` pass), and secure boot chain verification.

The existing codebase already has substantial scaffolding: `hw_safety_pass.rs` handles `@mte_tagged` and CHERI capability checks (E17xx), `enclave_pass.rs` handles `@enclave` TEE validation (E16xx), and `stdlib/crypto.rs` has simulated HSM/PKCS#11 stubs (`hsm_connect`, `hsm_sign`, `hsm_encrypt`, `hsm_list_keys`). Phase 43 extends these into proper domain-specific modules.

**Primary recommendation:** Implement TPM and FIDO2 as interpreter-level module sentinels with simulated backends (BLAKE3-based), extend `@legal` annotation parsing to accept `platform_attestation:` field, expand ARM MTE from annotation-only to runtime tag allocation/check methods, and add secure boot chain verification as a side-channel-aware utility module. All implementations follow the established sentinel-dispatch pattern.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| HWSEC-01 | `Tpm.quote(pcr_selection)` / `.seal(data, policy)` / `.unseal(sealed)` -- TPM 2.0 attestation and sealed storage | TPM module sentinel with simulated PCR state, BLAKE3-based quote signatures, policy-bound seal/unseal |
| HWSEC-02 | `Fido2.register(origin, user)` / `.authenticate(origin, challenge)` -- FIDO2/WebAuthn passwordless auth | FIDO2 module sentinel implementing WebAuthn RP flows with simulated CBOR/COSE attestation |
| HWSEC-03 | `Hsm.generate_key(algo, attrs)` / `.sign(key_handle, data)` -- HSM via PKCS#11, keys never leave hardware | Expand existing Phase 29 HSM stubs with slot enumeration, key lifecycle (generate/import/destroy), attrs |
| HWSEC-04 | `Tee.enclave(code_block)` -- SGX/TDX/SEV-SNP trusted execution with attestation | Existing `@enclave` pass (E16xx) covers this; extend with attestation quote generation method |
| HWSEC-05 | `SecureBoot.verify(chain)` -- firmware-to-OS boot chain verification | SecureBoot module sentinel with certificate chain validation using BLAKE3-simulated hash chain |
| HWSEC-06 | `SideChannel.mitigate(function, level)` -- cache timing, power analysis, EM emanation mitigation | SideChannel module sentinel with mitigation level enum and integration with constant-time pass (E12xx) |
</phase_requirements>

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| blake3 | 1.8 | Hash-based simulation for TPM quotes, FIDO2 attestation, secure boot hashes | Already in project, zero new deps |
| ed25519-dalek | 2.2 | Signing for simulated TPM quotes and FIDO2 assertions | Already in project |
| sha2 | 0.10 | SHA-256 for TPM PCR extending (TPM spec mandates SHA-256) | Already in project |
| rand | 0.9 | Nonce/challenge generation for FIDO2 and TPM | Already in project |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| x25519-dalek | 2.0 | Key agreement for simulated FIDO2 key exchange | Already in project, for ECDH simulation |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Simulated TPM | tss-esapi 7.6 | Real TPM access requires hardware + tpm2-tss C library; simulation is correct for language semantics |
| Simulated FIDO2 | webauthn-rs 0.5 | Real WebAuthn server requires browser interaction; simulation validates API shape |
| Simulated PKCS#11 | cryptoki 0.10 | Real PKCS#11 requires HSM hardware or SoftHSM; simulation validates key lifecycle API |

**Installation:**
```bash
# No new dependencies needed -- all simulation uses existing crates
```

## Architecture Patterns

### Recommended Project Structure
```
src/
  interp.rs          # Add Tpm, Fido2, SecureBoot, SideChannel sentinels
  hw_safety_pass.rs  # Expand ARM MTE from annotation-only to runtime methods
  legal_pass.rs      # Add platform_attestation: field to @legal parsing
  stdlib/
    crypto.rs        # Expand HSM stubs, add Tpm/Fido2/SecureBoot dispatch
```

### Pattern 1: Module Sentinel Dispatch (established pattern)
**What:** Type names resolve to `__module_TypeName__` sentinel strings; `FieldAccess` on sentinel dispatches to interpreter methods; those call `stdlib::crypto::dispatch()`
**When to use:** All new module types (Tpm, Fido2, SecureBoot, SideChannel)
**Example:**
```rust
// In interp.rs eval_expr FieldAccess handler:
"Tpm" => Ok(Value::String("__module_Tpm__".to_string())),
"Fido2" => Ok(Value::String("__module_Fido2__".to_string())),
"SecureBoot" => Ok(Value::String("__module_SecureBoot__".to_string())),
"SideChannel" => Ok(Value::String("__module_SideChannel__".to_string())),
```

### Pattern 2: Immutable-Update Struct Construction (DoraCitIncident pattern)
**What:** Module methods return new `Value::Struct` instances rather than mutating state
**When to use:** TPM state (PCR bank), FIDO2 credential, HSM session
**Example:**
```rust
// Tpm.quote returns a new struct:
Value::Struct {
    name: "TpmQuote".into(),
    fields: vec![
        ("pcrs".into(), pcr_values),
        ("signature".into(), Value::String(sig_hex)),
        ("timestamp".into(), Value::String(ts)),
    ],
}
```

### Pattern 3: Annotation Extension (legal_pass.rs pattern)
**What:** Add new named args to existing `@legal` annotation parsing
**When to use:** `platform_attestation:` field in @legal
**Example:**
```rust
// In LegalInfo::from_annotation, add:
"platform_attestation" => {
    if let ExprKind::DotIdent(ref val) = arg.value.kind {
        info.platform_attestation = Some(val.clone());
    }
}
// Valid values: .tpm, .fido2, .sgx, .sev, .none
```

### Anti-Patterns to Avoid
- **Real hardware deps in simulation:** NEVER add tss-esapi, cryptoki, or webauthn-rs as dependencies. The language defines API shape; real backends come later via FFI or feature flags.
- **Mutable global state for TPM:** Use immutable-update pattern. TPM PCR state is returned as new structs, not stored in global mutable state.
- **Mixing compile-time and runtime concerns:** `@legal(platform_attestation: .tpm)` is a compile-time annotation validated by legal_pass.rs. Runtime TPM operations are separate stdlib dispatch calls.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| PCR hash extension | Custom hash chain | SHA-256 extend (PCRnew = SHA256(PCRold \|\| measurement)) | TPM 2.0 spec mandates this exact algorithm |
| FIDO2 challenge | Custom random | `rand::rng().gen::<[u8; 32]>()` | Cryptographic randomness required |
| CBOR-like attestation | Full CBOR codec | Simplified hex-encoded struct (simulated) | Real CBOR adds dep complexity for simulation |
| Side-channel timing | Custom timing checks | Link to existing consttime_pass.rs E12xx codes | Already implemented, avoid duplication |

**Key insight:** All HWSEC implementations are simulations that validate API shape and semantics. The actual hardware interaction would come via feature-gated dependencies in a future phase, following the Phase 23 Tor/WireGuard pattern of simulation-first.

## Common Pitfalls

### Pitfall 1: TPM PCR State Management
**What goes wrong:** PCR banks are append-only (extend), never reset at runtime. Developers try to "set" a PCR value directly.
**Why it happens:** Misunderstanding TPM 2.0 extend semantics.
**How to avoid:** `Tpm.extend(pcr_index, measurement)` always hashes: `new_value = SHA256(old_value || measurement)`. No `set_pcr()` API.
**Warning signs:** Tests that assume PCR values can be set to arbitrary bytes.

### Pitfall 2: FIDO2 Origin Binding
**What goes wrong:** WebAuthn credentials are bound to a specific origin (domain). Using a credential with a different origin silently fails.
**Why it happens:** Origin is embedded in the client data hash during registration.
**How to avoid:** `Fido2.register()` and `.authenticate()` both take `origin: String` as required param. Simulate origin-binding in credential verification.
**Warning signs:** Tests that register with one origin and authenticate with another without error.

### Pitfall 3: HSM Key Handle Lifetime
**What goes wrong:** Key handles from `Hsm.generate_key()` become invalid after session close.
**Why it happens:** PKCS#11 sessions are stateful; session objects are destroyed when session ends.
**How to avoid:** Return `key_handle` as an opaque string ID (simulated). Document that persistent keys require `attrs: { persistent: true }`.
**Warning signs:** Tests that generate keys and use them across multiple `Hsm.connect()`/`Hsm.close()` cycles.

### Pitfall 4: ARM MTE 16-Byte Granularity
**What goes wrong:** MTE tags operate on 16-byte granules. Allocations smaller than 16 bytes still consume a full granule.
**Why it happens:** Hardware limitation of ARM MTE.
**How to avoid:** `mte.tag_alloc(size)` rounds up to 16-byte boundaries. Document this in the method.
**Warning signs:** Tests allocating odd sizes and expecting exact byte counts.

### Pitfall 5: @legal platform_attestation as Trust Anchor
**What goes wrong:** Developers use `platform_attestation: .tpm` thinking it automatically verifies hardware at runtime.
**Why it happens:** Conflation of compile-time annotation and runtime behavior.
**How to avoid:** The annotation is a declaration of trust anchoring requirements. The audit log records it. Runtime verification requires calling `Tpm.quote()` in the function body.
**Warning signs:** Code with `platform_attestation: .tpm` but no `Tpm.quote()` call in the function body -- should emit W2100 warning.

## Code Examples

### TPM 2.0 Attestation (simulated)
```rust
// In stdlib/crypto.rs dispatch:
"tpm_quote" => Some(tpm_quote(&args)),
"tpm_seal" => Some(tpm_seal(&args)),
"tpm_unseal" => Some(tpm_unseal(&args)),
"tpm_extend" => Some(tpm_extend(&args)),

// Implementation pattern:
fn tpm_quote(args: &[Value]) -> StdlibResult {
    // arg0: pcr_selection (comma-separated indices, e.g., "0,1,2,7")
    let pcr_sel = get_string_arg(args, 0)
        .ok_or("Tpm.quote expects pcr_selection string")?;
    let pcr_indices: Vec<u32> = pcr_sel.split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    // Simulate PCR values as SHA-256 of index
    let mut pcr_digest = Vec::new();
    for idx in &pcr_indices {
        let hash = sha2::Sha256::digest(format!("pcr-{idx}").as_bytes());
        pcr_digest.extend_from_slice(&hash);
    }
    // Quote = sign the PCR digest
    let quote_hash = blake3::hash(&pcr_digest);
    Ok(Value::Struct {
        name: "TpmQuote".into(),
        fields: vec![
            ("pcr_selection".into(), Value::String(pcr_sel)),
            ("digest".into(), Value::String(quote_hash.to_hex().to_string())),
            ("signature".into(), Value::String(hex_encode(&quote_hash.as_bytes()[..32]))),
            ("timestamp".into(), Value::String(chrono_or_now())),
        ],
    })
}
```

### FIDO2 Registration (simulated)
```rust
fn fido2_register(args: &[Value]) -> StdlibResult {
    let origin = get_string_arg(args, 0)
        .ok_or("Fido2.register expects origin string")?;
    let user = get_string_arg(args, 1)
        .ok_or("Fido2.register expects user string")?;
    // Generate credential ID and key pair
    let cred_id = hex_encode(&blake3::hash(
        format!("fido2-cred-{origin}-{user}").as_bytes()
    ).as_bytes()[..16]);
    let public_key = hex_encode(&blake3::hash(
        format!("fido2-pk-{origin}-{user}").as_bytes()
    ).as_bytes()[..32]);
    Ok(Value::Struct {
        name: "Fido2Credential".into(),
        fields: vec![
            ("credential_id".into(), Value::String(cred_id)),
            ("public_key".into(), Value::String(public_key)),
            ("origin".into(), Value::String(origin)),
            ("user".into(), Value::String(user)),
            ("attestation".into(), Value::String("simulated-packed".into())),
        ],
    })
}
```

### @legal with platform_attestation
```tallow
@legal(
    basis: .contract,
    purpose: "authenticated key exchange",
    personal_data: false,
    platform_attestation: .tpm    // NEW: trust anchoring
)
fn secure_handshake(peer: String) -> Result<Session> {
    let quote = Tpm.quote("0,1,2,7")
    // ... use quote for remote attestation
}
```

### ARM MTE Runtime Methods
```tallow
// Existing Phase 28: @mte_tagged annotation (compile-time)
@mte_tagged
fn safe_buffer() {
    let buf = mte.tag_alloc(1024)    // NEW: runtime tagged allocation
    let tag = mte.get_tag(buf)       // NEW: read tag
    mte.check_tag(buf, tag)          // NEW: verify tag matches
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| RSA TPM keys | ECC P-256 TPM keys (TCG spec) | 2019+ | Smaller, faster TPM operations |
| U2F (FIDO 1.0) | FIDO2/WebAuthn with passkeys | 2022+ | Passwordless, cross-device sync |
| PKCS#11 v2.40 | PKCS#11 v3.0 (2020) | 2020 | Message-based API, TLS 1.3 key types |
| ARM MTE SYNC only | MTE ASYNC + ASYMM modes | ARMv8.5-A+ | Perf vs detection tradeoff |
| Manual side-channel audit | Compiler-enforced constant-time | 2023+ | Tallow already has E12xx consttime pass |

**Deprecated/outdated:**
- FIDO U2F: Superseded by FIDO2/WebAuthn, though backward-compatible
- TPM 1.2: Superseded by TPM 2.0 with algorithm agility
- PKCS#11 v2.x: Still widely deployed but v3.0 is the current spec

## Open Questions

1. **Real hardware testing**
   - What we know: All implementations are simulations using BLAKE3/ed25519
   - What's unclear: When to add feature-gated real hardware deps (tss-esapi, cryptoki, webauthn-rs)
   - Recommendation: Follow Phase 23 pattern -- feature flags now, real deps in a future phase

2. **Error code range for Phase 43**
   - What we know: E17xx is taken by hw_safety_pass (MTE/CHERI), E18xx by MPC, E19xx by CRA, E20xx by NIS2
   - What's unclear: Whether to extend E17xx or use a new range
   - Recommendation: Use **E21xx** for Phase 43 hardware security identity pass (free range)

3. **HWSEC-04 (TEE) overlap with Phase 28 @enclave**
   - What we know: `@enclave` pass (E16xx) already validates SGX/TDX/SEV annotation constraints
   - What's unclear: What's new for HWSEC-04 beyond existing Phase 28
   - Recommendation: Add `attestation_quote()` method to Enclave sentinel for remote attestation; don't duplicate the compiler pass

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in `#[test]` + `#[cfg(test)]` |
| Config file | Cargo.toml `[dev-dependencies]` |
| Quick run command | `RUST_MIN_STACK=8388608 cargo test hw_security --no-default-features -- --test-threads=1` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test -- --test-threads=4` |

### Phase Requirements -> Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| HWSEC-01 | TPM quote/seal/unseal return correct struct shapes | unit | `cargo test tpm_ --lib` | No -- Wave 0 |
| HWSEC-02 | FIDO2 register/authenticate return credentials with origin binding | unit | `cargo test fido2_ --lib` | No -- Wave 0 |
| HWSEC-03 | HSM generate_key/sign/list_keys with slot enumeration | unit | `cargo test hsm_ --lib` | Partial (Phase 29 has 4 HSM tests in interp.rs) |
| HWSEC-04 | Enclave attestation quote generation | unit | `cargo test enclave_attest --lib` | No -- Wave 0 |
| HWSEC-05 | SecureBoot.verify validates certificate chain | unit | `cargo test secure_boot_ --lib` | No -- Wave 0 |
| HWSEC-06 | SideChannel.mitigate accepts function + level | unit | `cargo test side_channel_ --lib` | No -- Wave 0 |
| -- | @legal platform_attestation: parsing and validation | unit | `cargo test legal_pass --lib` | Partial (legal_pass.rs has 67 tests, needs attestation) |
| -- | W2100 warning for attestation annotation without Tpm.quote call | unit | `cargo test hw_attest_warn --lib` | No -- Wave 0 |

### Sampling Rate
- **Per task commit:** `RUST_MIN_STACK=8388608 cargo test hw_security --lib -- --test-threads=1`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test -- --test-threads=4`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] TPM tests in `src/stdlib/crypto.rs` -- covers HWSEC-01
- [ ] FIDO2 tests in `src/stdlib/crypto.rs` -- covers HWSEC-02
- [ ] HSM expansion tests in `src/stdlib/crypto.rs` -- covers HWSEC-03
- [ ] SecureBoot tests in `src/stdlib/crypto.rs` -- covers HWSEC-05
- [ ] SideChannel tests in `src/stdlib/crypto.rs` -- covers HWSEC-06
- [ ] `@legal` platform_attestation tests in `src/legal_pass.rs`
- [ ] E21xx error codes and W2100 warning in new pass or expanded hw_safety_pass.rs

## Sources

### Primary (HIGH confidence)
- Existing codebase: `src/hw_safety_pass.rs` -- E17xx MTE/CHERI pass (Phase 28)
- Existing codebase: `src/enclave_pass.rs` -- E16xx SGX/TDX/SEV pass (Phase 28)
- Existing codebase: `src/stdlib/crypto.rs` -- HSM simulated stubs (Phase 29)
- Existing codebase: `src/legal_pass.rs` -- @legal annotation parsing (Phase 1)
- [tss-esapi Rust docs](https://docs.rs/tss-esapi/7.6.0/tss_esapi/) -- TPM 2.0 Rust API shape
- [cryptoki Rust docs](https://docs.rs/cryptoki/latest/cryptoki/) -- PKCS#11 Rust wrapper API
- [webauthn-rs GitHub](https://github.com/kanidm/webauthn-rs) -- WebAuthn RP implementation reference
- [ARM MTE Linux docs](https://docs.kernel.org/arch/arm64/memory-tagging-extension.html) -- MTE kernel integration

### Secondary (MEDIUM confidence)
- [RFC 9683](https://datatracker.ietf.org/doc/rfc9683/) -- Remote Integrity Verification with TPM
- [ARM MTE in 2025](https://medium.com/@e.blumbergs/memory-tagging-extension-in-2025-what-actually-works-what-kinda-works-and-whats-still-meh-b79a37c4be94) -- Current MTE hardware status
- [UEFI-RS crate](https://docs.rs/uefi/latest/uefi/) -- Rust UEFI interface reference
- [Intel side-channel guidelines](https://www.intel.com/content/www/us/en/developer/articles/technical/software-security-guidance/secure-coding/mitigate-timing-side-channel-crypto-implementation.html) -- Constant-time implementation guidance

### Tertiary (LOW confidence)
- [soft-fido2](https://github.com/pando85/soft-fido2) -- Pure Rust FIDO2 CTAP 2.0-2.2 implementation
- [libwebauthn](https://crates.io/crates/libwebauthn) -- Linux FIDO2 platform library

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all libraries already in project, zero new deps needed
- Architecture: HIGH -- follows established sentinel-dispatch and annotation-extension patterns
- Pitfalls: HIGH -- TPM/FIDO2/PKCS#11 semantics are well-documented standards
- ARM MTE runtime: MEDIUM -- expanding existing Phase 28 pass to runtime methods is straightforward but needs careful 16-byte granularity handling

**Research date:** 2026-03-17
**Valid until:** 2026-04-17 (30 days -- stable domain, hardware specs change slowly)
