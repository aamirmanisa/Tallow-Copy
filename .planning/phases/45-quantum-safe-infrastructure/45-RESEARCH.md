# Phase 45: Quantum-Safe Infrastructure - Research

**Researched:** 2026-03-17
**Domain:** Crypto policy enforcement, algorithm inventory, algorithm-versioned types, hybrid key exchange, key rotation
**Confidence:** HIGH

## Summary

Phase 45 builds quantum-safe infrastructure on top of Tallow's existing cryptographic foundation (Phase 29: real ML-KEM-768, X25519, HKDF, AES-GCM-SIV, etc.) and the NIS2 crypto inventory pass (Phase 30: `Nis2Pass::collect_crypto_inventory()`, BSI TR-02102 table with 33 algorithms). The phase adds three layers: (1) a `[crypto_policy]` section in tallow.toml with `warn_classical`, `reject_classical`, and `min_sym_bits` configuration that integrates with the existing NIS2 pass to make W2002 warnings upgradable to errors, (2) a `tallow crypto-inventory` CLI command that reuses `collect_crypto_inventory()` to produce a structured report with quantum-safety status for each algorithm, and (3) interpreter-level types: `SealedData<Algo>` for algorithm-versioned sealed envelopes, `CryptoAgility.migrate()` for automated re-encryption, `HarvestGuard.protect()` for HNDL defense, and `HybridCert.generate()` for dual-key X.509 certificates.

The existing codebase provides most building blocks: the `Manifest` struct needs a `crypto_policy` field, the NIS2 pass's `BSI_TR_02102_TABLE` and `CLASSICAL_ENCRYPT_WITH_PQC_ALT` already classify algorithms, and `crypto.rs` dispatch handles all crypto operations. The new work is primarily: manifest parsing extension, a compiler pass that reads policy and upgrades warnings to errors, a CLI subcommand, and new crypto dispatch functions for sealed data and key rotation.

**Primary recommendation:** Split into 3 plans: Plan 45-01 (`[crypto_policy]` in tallow.toml + `tallow crypto-inventory` CLI), Plan 45-02 (`SealedData<Algo>` algorithm-versioned types + hybrid default enforcement), Plan 45-03 (key rotation primitives + HNDL protection).

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| QSAFE-01 | `CryptoAgility.migrate(old, new)` -- crypto agility with compile-time deprecation and automated migration | New interp.rs sentinel dispatching to crypto.rs `crypto_agility_migrate()` which re-encrypts data from old algo to new algo; compile-time deprecation via crypto_policy pass checking sealed data algo versions |
| QSAFE-02 | `HarvestGuard.protect(data, shelf_life)` -- harvest-now-decrypt-later protection with quantum-safe re-encryption | New interp.rs sentinel dispatching to `harvest_guard_protect()` which encrypts with hybrid PQC+classical and attaches shelf_life metadata; re-encryption trigger when shelf_life approaches |
| QSAFE-03 | `QuantumKeyDistribution.session(endpoint)` -- QKD integration with classical fallback | Simulated QKD session: produces shared key via BLAKE3 simulation (no real QKD hardware); classical HKDF fallback when QKD unavailable; returns session struct with key material |
| QSAFE-04 | `PqcMigration.audit(codebase)` -- classical crypto audit with replacement recommendations | Leverages existing `Nis2Pass::collect_crypto_inventory()` + `CLASSICAL_ENCRYPT_WITH_PQC_ALT` table; produces structured report with migration recommendations per algorithm |
| QSAFE-05 | `HybridCert.generate(classical, pqc)` -- dual-key X.509 certificates for transition compatibility | New crypto.rs function producing X.509-like struct with both classical (ed25519) and PQC (ml_dsa) keys; simulated cert structure consistent with Phase 29 Cert.generate pattern |
</phase_requirements>

## Standard Stack

### Core (Already in Cargo.toml -- no new dependencies needed)
| Library | Version | Purpose | Status |
|---------|---------|---------|--------|
| blake3 | 1.8 | Hashing for simulations, HNDL domain separation | Already used |
| ml-kem | 0.2 | ML-KEM-768 PQC KEM for hybrid encryption | Already used |
| ml-dsa | 0.0.4 | ML-DSA PQC signatures for hybrid certs | Already used |
| ed25519-dalek | 2.2 | Ed25519 classical signatures for hybrid certs | Already used |
| x25519-dalek | 2.0 | X25519 classical key exchange | Already used |
| hkdf | 0.12 | Key derivation for re-encryption | Already used (Phase 29) |
| aes-gcm | 0.10 | AES-256-GCM symmetric AEAD | Already used |
| chacha20poly1305 | 0.10 | XChaCha20-Poly1305 AEAD | Already used |
| toml | 1.0 | tallow.toml parsing (manifest extension) | Already used |
| serde_json | * | JSON output for crypto-inventory CLI | Already used |

### New Dependencies
None required. All functionality builds on existing deps.

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Simulated QKD | Real QKD hardware crate | No QKD hardware exists in CI/dev environments; simulation is the only practical approach |
| CycloneDX CBOM crate | Manual JSON construction | CycloneDX 1.6 CBOM could be a future extension (Phase 36 SCI-02); for Phase 45 the crypto-inventory CLI uses a simpler custom JSON/text format |

## Architecture Patterns

### Recommended Extension Structure
```
src/pkg/manifest.rs          # Add CryptoPolicy struct + parse [crypto_policy] section
src/crypto_policy_pass.rs    # NEW: compiler pass reading crypto_policy, upgrading W2002->E2003
src/stdlib/crypto.rs         # Add dispatch arms: sealed_data_encrypt, sealed_data_decrypt,
                             #   crypto_agility_migrate, harvest_guard_protect,
                             #   qkd_session, pqc_migration_audit, hybrid_cert_generate
src/interp.rs                # Add sentinels: SealedData.encrypt, SealedData.decrypt,
                             #   CryptoAgility.migrate, HarvestGuard.protect,
                             #   QuantumKeyDistribution.session, PqcMigration.audit,
                             #   HybridCert.generate
src/main.rs                  # Add Command::CryptoInventory + run_crypto_inventory()
src/nis2_pass.rs             # Add is_quantum_safe() helper (reusable by crypto-inventory)
stdlib/crypto.tl             # Update API stubs
```

### Pattern 1: Manifest Extension for [crypto_policy]
**What:** Add a `CryptoPolicy` struct to `Manifest` and parse `[crypto_policy]` TOML section
**When to use:** Plan 45-01
**Example:**
```rust
// In src/pkg/manifest.rs:
#[derive(Debug, Clone, Default)]
pub struct CryptoPolicy {
    /// "warn" (default) or "reject" — what to do with classical algorithms
    pub classical_policy: ClassicalPolicy,
    /// Minimum symmetric key size in bits (default: 128)
    pub min_sym_bits: u32,
    /// Minimum asymmetric key size in bits (default: 2048 for RSA, 256 for ECC)
    pub min_asym_bits: u32,
    /// List of explicitly allowed algorithms (overrides policy)
    pub allow_list: Vec<String>,
    /// List of explicitly denied algorithms
    pub deny_list: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub enum ClassicalPolicy {
    #[default]
    Allow,      // No warnings (default when section absent)
    Warn,       // W2002 warnings for classical crypto
    Reject,     // E2003 errors for classical crypto
}
```

### Pattern 2: Crypto Policy Compiler Pass
**What:** New pass reading `CryptoPolicy` from manifest, integrating with NIS2's existing algorithm scanning
**When to use:** Plan 45-01
**Example:**
```rust
// In src/crypto_policy_pass.rs:
pub struct CryptoPolicyPass<'a> {
    program: &'a Program,
    policy: CryptoPolicy,
    diags: Diagnostics,
}

impl<'a> CryptoPolicyPass<'a> {
    pub fn check(mut self) -> Diagnostics {
        // Reuse Nis2Pass::collect_crypto_inventory() to get all crypto usages
        let inventory = Nis2Pass::collect_crypto_inventory(self.program);

        for usage in &inventory {
            // Check min_sym_bits
            if let Some(policy) = lookup_bsi_policy(&usage.algorithm) {
                if let Some(min_bits) = policy.min_key_bits {
                    if min_bits < self.policy.min_sym_bits {
                        self.diags.error("E2003", ...);
                    }
                }
            }

            // Check classical_policy
            if self.policy.classical_policy == ClassicalPolicy::Reject {
                if is_classical(&usage.algorithm) {
                    self.diags.error("E2003", ...);
                }
            }

            // Check deny_list
            if self.policy.deny_list.contains(&usage.algorithm) {
                self.diags.error("E2004", ...);
            }
        }
        self.diags
    }
}
```

### Pattern 3: SealedData Algorithm-Versioned Type
**What:** `SealedData.encrypt()` produces a struct that carries the algorithm identifier and version
**When to use:** Plan 45-02
**Example:**
```rust
// In crypto.rs:
fn crypto_sealed_data_encrypt(args: &[Value]) -> StdlibResult {
    let data = get_string_arg(args, 0).ok_or("SealedData.encrypt: missing data")?;
    let algo = get_string_arg(args, 1).unwrap_or_else(|| "hybrid_ml_kem_768_x25519".into());

    // Encrypt using specified algorithm
    let encrypted = do_encrypt(&data, &algo)?;

    Ok(Value::Struct {
        name: "SealedData".into(),
        fields: vec![
            ("ciphertext".into(), Value::String(encrypted.ciphertext)),
            ("nonce".into(), Value::String(encrypted.nonce)),
            ("key_id".into(), Value::String(encrypted.key_id)),
            ("algorithm".into(), Value::String(algo.clone())),
            ("algorithm_version".into(), Value::String("1".into())),
            ("sealed_at".into(), Value::String(timestamp())),
            ("can_decrypt_with".into(), Value::Array(
                compatible_algorithms(&algo).into_iter()
                    .map(|a| Value::String(a.into()))
                    .collect()
            )),
        ],
    })
}
```

### Pattern 4: Module Sentinel for New Namespaces (interp.rs)
**What:** New top-level objects dispatched via call_function sentinels
**When to use:** All QSAFE requirements
**Example:**
```rust
// In interp.rs call_function, alongside existing KeyExchange.hybrid:
"SealedData.encrypt" => { dispatch to crypto::sealed_data_encrypt }
"SealedData.decrypt" => { dispatch to crypto::sealed_data_decrypt }
"CryptoAgility.migrate" => { dispatch to crypto::crypto_agility_migrate }
"HarvestGuard.protect" => { dispatch to crypto::harvest_guard_protect }
"QuantumKeyDistribution.session" => { dispatch to crypto::qkd_session }
"PqcMigration.audit" => { dispatch to crypto::pqc_migration_audit }
"HybridCert.generate" => { dispatch to crypto::hybrid_cert_generate }
```

### Anti-Patterns to Avoid
- **Adding new crate dependencies:** Phase 45 builds entirely on existing deps. Do not add QKD or CBOM crates.
- **Duplicating NIS2 logic:** Reuse `Nis2Pass::collect_crypto_inventory()` and `BSI_TR_02102_TABLE` rather than reimplementing algorithm scanning.
- **Breaking existing W2002 behavior:** The crypto_policy pass ADDS E2003/E2004 errors when policy demands it, but the NIS2 pass's W2002 continues to function independently.
- **Hard-coding policy in compiler:** Policy comes from tallow.toml's `[crypto_policy]` section, not compile-time constants. When section is absent, no policy enforcement occurs (backward compatible).

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Algorithm classification | New algorithm table | `BSI_TR_02102_TABLE` from nis2_pass.rs | Already has 33 algorithms classified with BSI status |
| Crypto inventory scanning | New AST walker | `Nis2Pass::collect_crypto_inventory()` | Already walks AST, finds all crypto method calls |
| Classical-to-PQC mapping | New mapping table | `CLASSICAL_ENCRYPT_WITH_PQC_ALT` from nis2_pass.rs | Already maps 9 classical algorithms to PQC replacements |
| Hybrid key exchange | Custom KEM combination | `crypto_key_exchange_hybrid()` from crypto.rs | Already combines ML-KEM-768 + X25519 with BLAKE3 binding |
| Re-encryption | Manual decrypt-encrypt | Chain existing `decrypt()` + `encrypt()` dispatch | Avoid reimplementing encryption; compose existing verified functions |
| QKD simulation | Complex quantum protocol | BLAKE3 domain-separated simulation | Consistent with Phase 28/29 simulation pattern |

**Key insight:** 90% of Phase 45's building blocks already exist in nis2_pass.rs (algorithm inventory, BSI table, classical-to-PQC mapping) and crypto.rs (hybrid KE, all encryption algorithms). The new work is primarily policy configuration, CLI output formatting, and composing existing crypto operations into higher-level abstractions.

## Common Pitfalls

### Pitfall 1: Manifest Parse Breaking Backward Compatibility
**What goes wrong:** Adding `[crypto_policy]` to manifest parser rejects old tallow.toml files without the section
**Why it happens:** Making crypto_policy a required field
**How to avoid:** `CryptoPolicy` must have `Default` impl with `ClassicalPolicy::Allow` and `min_sym_bits: 128`. When `[crypto_policy]` is absent from tallow.toml, use defaults (no enforcement). Parse failure for unknown keys in existing sections would also break compat.
**Warning signs:** Existing tests in manifest.rs fail

### Pitfall 2: Crypto Policy Pass Without Manifest Access
**What goes wrong:** Compiler passes receive `&Program` (AST), not the manifest. How does crypto_policy_pass get the policy?
**Why it happens:** Other passes (legal, privacy, NIS2) only need the AST
**How to avoid:** In main.rs, parse tallow.toml (if exists in project dir) before running passes, and pass `CryptoPolicy` as constructor argument to the pass. This is how legal config (`default_jurisdiction`, etc.) would work. In main.rs, try-parse manifest from project root, extract crypto_policy, pass to the pass constructor.
**Warning signs:** Policy defaults always used because manifest not loaded

### Pitfall 3: SealedData Re-encryption Key Management
**What goes wrong:** `CryptoAgility.migrate()` needs the old decryption key to re-encrypt with new algorithm
**Why it happens:** Re-encryption requires decrypt-then-encrypt; without the old key, data is lost
**How to avoid:** `migrate()` must accept both old_key and new key material. The SealedData struct's `key_id` field identifies which key to use. For simulation, keys can be passed as arguments. Document that real-world key management needs HSM integration (Phase 43).
**Warning signs:** "missing key" errors in migrate roundtrip tests

### Pitfall 4: Quantum-Safety Classification Ambiguity
**What goes wrong:** AES-256-GCM is quantum-safe (symmetric) but gets flagged by `reject_classical`
**Why it happens:** "classical" is ambiguous — symmetric algorithms are quantum-resistant (Grover's halves effective key length), while asymmetric classical algorithms (RSA, ECC) are quantum-broken
**How to avoid:** `reject_classical` must only target asymmetric classical algorithms (RSA, ECC, DH, Ed25519, X25519). Symmetric algorithms with sufficient key size (>=256 bits, or >=128 bits with Grover's margin) are quantum-safe. Use a `is_quantum_safe()` classifier function.
**Warning signs:** AES-256-GCM flagged as "not quantum safe"

### Pitfall 5: CLI Subcommand Naming Collision
**What goes wrong:** `tallow crypto-inventory` as a clap subcommand needs special handling for hyphens
**Why it happens:** Clap treats hyphens and underscores differently
**How to avoid:** Use `CryptoInventory` as the enum variant name, clap auto-converts to `crypto-inventory` CLI name. Or explicitly set `#[command(name = "crypto-inventory")]`.
**Warning signs:** `unrecognized subcommand 'crypto-inventory'`

## Code Examples

### [crypto_policy] Section in tallow.toml
```toml
[crypto_policy]
# "allow" (default), "warn", or "reject"
classical_policy = "reject"

# Minimum symmetric key bits (default: 128)
min_sym_bits = 256

# Minimum asymmetric key bits (default: 2048)
min_asym_bits = 3072

# Explicitly allowed algorithms (overrides policy)
allow_list = ["x25519"]  # Allow X25519 despite reject_classical

# Explicitly denied algorithms
deny_list = ["md5", "sha1", "triple_des"]
```

### is_quantum_safe() Classifier
```rust
/// Classify whether an algorithm is quantum-safe.
/// Symmetric algorithms with >= 128-bit keys are quantum-safe (Grover's gives 64-bit effective).
/// PQC algorithms are quantum-safe by definition.
/// Classical asymmetric algorithms (RSA, ECC, DH) are NOT quantum-safe.
pub fn is_quantum_safe(algo: &str) -> QuantumSafety {
    match algo {
        // PQC — quantum-safe by design
        "ml_kem_768" | "ml_dsa" | "slh_dsa" | "falcon"
        | "frodo_kem" | "classic_mceliece" => QuantumSafety::Safe,

        // Symmetric — quantum-safe with sufficient key size
        "aes_256_gcm" | "aes_gcm_siv" | "chacha20_poly" | "xchacha20_poly"
        | "aegis_128l" | "aegis_256" => QuantumSafety::Safe,

        // Hash functions — quantum-safe
        "sha2_256" | "sha2_384" | "sha2_512" | "sha3_256" | "sha3_512"
        | "blake3" | "argon2id" => QuantumSafety::Safe,

        // MACs — quantum-safe
        "kmac" | "siphash" | "poly1305" | "hkdf" | "aes_kw" => QuantumSafety::Safe,

        // Classical asymmetric — NOT quantum-safe
        "x25519" | "ed25519" | "ecdsa_p256" | "rsa_2048" | "rsa_4096"
        | "dh_2048" => QuantumSafety::Vulnerable,

        // Hybrid — safe (combines PQC + classical)
        "hybrid_ml_kem_768_x25519" => QuantumSafety::Safe,

        // Deprecated/forbidden — also not quantum-safe
        "md5" | "sha1" | "triple_des" => QuantumSafety::Broken,

        _ => QuantumSafety::Unknown,
    }
}

pub enum QuantumSafety {
    Safe,        // Quantum-resistant (PQC, symmetric >= 128-bit, hash)
    Vulnerable,  // Broken by quantum computer (classical asymmetric)
    Broken,      // Already broken classically (MD5, SHA-1, 3DES)
    Unknown,     // Not in classification table
}
```

### SealedData.encrypt() Pattern
```rust
fn crypto_sealed_data_encrypt(args: &[Value]) -> StdlibResult {
    let data = get_string_arg(args, 0).ok_or("SealedData.encrypt: missing data")?;
    let algo = get_string_arg(args, 1).unwrap_or_else(|| "hybrid_ml_kem_768_x25519".into());

    // Use existing crypto dispatch to perform actual encryption
    let encrypted = match algo.as_str() {
        "hybrid_ml_kem_768_x25519" => {
            // Use existing hybrid KE + symmetric encrypt
            let ke = crypto_key_exchange_hybrid(&[])?;
            let ss = extract_struct_field_value(&ke, "shared_secret");
            crypto_encrypt_with_key(&data, &ss, "aes_256_gcm")?
        }
        "aes_256_gcm" | "chacha20_poly" | "xchacha20_poly" | "aes_gcm_siv" => {
            // Symmetric-only sealing
            crypto_encrypt_direct(&data, &algo)?
        }
        _ => return Err(format!("SealedData: unsupported algorithm '{}'", algo).into()),
    };

    Ok(Value::Struct {
        name: "SealedData".into(),
        fields: vec![
            ("ciphertext".into(), Value::String(encrypted.0)),
            ("nonce".into(), Value::String(encrypted.1)),
            ("key".into(), Value::String(encrypted.2)),
            ("algorithm".into(), Value::String(algo)),
            ("version".into(), Value::Int(1)),
            ("sealed_at".into(), Value::String(chrono_stub())),
            ("quantum_safe".into(), Value::Bool(
                matches!(is_quantum_safe(&algo), QuantumSafety::Safe)
            )),
        ],
    })
}
```

### tallow crypto-inventory CLI Output
```
tallow crypto-inventory: src/main.tl
Cryptographic Algorithm Inventory
══════════════════════════════════════════════════

  Algorithm         Usage              Quantum-Safe  BSI Status
  ─────────         ─────              ────────────  ──────────
  aes_256_gcm       encrypt            SAFE          Recommended
  ml_kem_768        generate           SAFE          Recommended
  ed25519           sign               VULNERABLE    Recommended (classical)
  sha2_256          hash               SAFE          Recommended

Summary:
  Total algorithms: 4
  Quantum-safe:     3 (75%)
  Vulnerable:       1 (25%)
  Broken:           0

Migration Recommendations:
  ed25519 → ml_dsa (PQC digital signatures, FIPS 204)

Policy Status: [crypto_policy] not configured in tallow.toml
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| No crypto inventory | CycloneDX 1.6 CBOM | April 2024 | Standard format for crypto BOM |
| RSA/ECC default | Hybrid PQC+classical | NIST FIPS 203/204/205 (Aug 2024) | Transition period requires hybrid |
| Algorithm hard-coded | Crypto-agile abstraction | NIST IR 8547 (2024) | Algorithms become configurable policy |
| Manual key rotation | Automated re-encryption | Industry best practice 2025 | HNDL defense requires proactive rotation |
| Single-key certs | Dual-key hybrid certs | IETF draft-ounsworth-pq-composite-sigs | Transition compatibility |

**NIST deprecation timeline (from NIST IR 8547):**
- 2030: RSA and ECDSA deprecated for new applications
- 2035: RSA and ECDSA disallowed entirely
- NOW: Begin migration to PQC; hybrid mode recommended during transition

**Deprecated/outdated:**
- Standalone RSA/ECC without PQC hybrid: Should be flagged for migration
- Single-algorithm sealed data: Must carry algorithm version for future-proof deserialization
- Manual crypto audit: Automated inventory is the expectation

## Open Questions

1. **CBOM format integration**
   - What we know: CycloneDX 1.6+ supports CBOM as a standard format
   - What's unclear: Whether Phase 45's crypto-inventory should output CycloneDX CBOM JSON or a simpler custom format
   - Recommendation: Start with custom text/JSON format for `tallow crypto-inventory`. CBOM CycloneDX integration is Phase 36 (SCI-02) scope. Add `--format cbom` flag as future work.

2. **crypto_policy interaction with NIS2 pass**
   - What we know: NIS2 pass already produces W2002 for classical crypto. Crypto policy pass would produce E2003/E2004.
   - What's unclear: Should crypto_policy pass replace NIS2's W2002, or run independently?
   - Recommendation: Run independently. NIS2 pass is regulatory (BSI TR-02102), crypto_policy is project-level. Both can coexist. Users can suppress W2002 via NIS2 config while enforcing stricter rules via crypto_policy.

3. **QKD session realism**
   - What we know: QSAFE-03 requires `QuantumKeyDistribution.session(endpoint)`. No QKD hardware exists in dev/CI.
   - What's unclear: How realistic should the simulation be?
   - Recommendation: Simulate with BLAKE3. Return a struct with `shared_key`, `protocol: "bb84_simulated"`, `entropy_source: "csprng_fallback"`. The value is in the API shape, not the quantum mechanics. Consistent with Phase 28/29 simulation approach.

4. **HybridCert X.509 structure**
   - What we know: IETF draft-ounsworth-pq-composite-sigs defines composite signatures for X.509. Phase 29's `Cert.generate()` already produces simulated X.509 structs.
   - What's unclear: How much of the composite cert structure to implement
   - Recommendation: Extend Phase 29's cert simulation to include both classical (ed25519) and PQC (ml_dsa) public keys + signatures. The struct carries both but doesn't need to produce DER-valid certs.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust #[test] (cargo test) |
| Config file | Cargo.toml (existing) |
| Quick run command | `cargo test crypto_policy -p tallow` |
| Full suite command | `cargo test` |

### Phase Requirements -> Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| QSAFE-01 | CryptoAgility.migrate re-encrypts data | unit | `cargo test crypto_agility_migrate -p tallow` | Wave 0 |
| QSAFE-01 | SealedData.encrypt/decrypt roundtrip | unit | `cargo test sealed_data -p tallow` | Wave 0 |
| QSAFE-02 | HarvestGuard.protect produces PQC-sealed data | unit | `cargo test harvest_guard -p tallow` | Wave 0 |
| QSAFE-03 | QKD session returns shared key struct | unit | `cargo test qkd_session -p tallow` | Wave 0 |
| QSAFE-04 | PqcMigration.audit lists classical algorithms | unit | `cargo test pqc_migration_audit -p tallow` | Wave 0 |
| QSAFE-05 | HybridCert.generate produces dual-key cert | unit | `cargo test hybrid_cert -p tallow` | Wave 0 |
| QSAFE-01 | [crypto_policy] parsed from tallow.toml | unit | `cargo test parse_crypto_policy -p tallow` | Wave 0 |
| QSAFE-01 | crypto_policy reject_classical produces E2003 | unit | `cargo test crypto_policy_reject -p tallow` | Wave 0 |
| QSAFE-01 | crypto_policy warn_classical produces W2003 | unit | `cargo test crypto_policy_warn -p tallow` | Wave 0 |
| QSAFE-01 | crypto_policy min_sym_bits enforced | unit | `cargo test crypto_policy_min_bits -p tallow` | Wave 0 |
| QSAFE-01 | tallow crypto-inventory text output | integration | `cargo test crypto_inventory_cli -p tallow` | Wave 0 |
| QSAFE-01 | tallow crypto-inventory JSON output | integration | `cargo test crypto_inventory_json -p tallow` | Wave 0 |
| QSAFE-04 | is_quantum_safe() classifier correctness | unit | `cargo test is_quantum_safe -p tallow` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test crypto_policy -p tallow && cargo test sealed_data -p tallow && cargo test harvest_guard -p tallow`
- **Per wave merge:** `cargo test`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/crypto_policy_pass.rs` -- new file, covers crypto_policy enforcement
- [ ] Tests in `crypto_policy_pass.rs` mod tests -- covers E2003/E2004/W2003
- [ ] Tests in `crypto.rs` mod tests -- covers SealedData, CryptoAgility, HarvestGuard, QKD, HybridCert
- [ ] Tests in `manifest.rs` mod tests -- covers [crypto_policy] parsing
- [ ] `tallow crypto-inventory` CLI handler in main.rs -- covers inventory output

## Sources

### Primary (HIGH confidence)
- `src/nis2_pass.rs` -- BSI_TR_02102_TABLE (33 algorithms), collect_crypto_inventory(), CLASSICAL_ENCRYPT_WITH_PQC_ALT
- `src/stdlib/crypto.rs` -- crypto_key_exchange_hybrid(), cert_generate(), all AEAD encrypt/decrypt
- `src/pkg/manifest.rs` -- Manifest struct, parse_manifest() pattern for TOML extension
- `src/main.rs` -- Command enum, run_nis2_audit() pattern for CLI subcommand
- `src/interp.rs` -- Existing sentinels for KeyExchange.hybrid, Hsm.connect, Cert.generate

### Secondary (MEDIUM confidence)
- [CycloneDX CBOM](https://cyclonedx.org/capabilities/cbom/) -- CycloneDX 1.6 CBOM standard format
- [NIST IR 8547](https://csrc.nist.gov/pubs/ir/8547/final) -- Transition to PQC standards timeline
- [IETF draft-ounsworth-pq-composite-sigs](https://datatracker.ietf.org/doc/draft-ounsworth-pq-composite-sigs/) -- Composite signatures for dual-key certs

### Tertiary (LOW confidence)
- NIST 2030/2035 deprecation dates for RSA/ECC -- widely cited but exact enforcement timelines may shift

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- zero new dependencies, all building blocks exist in codebase
- Architecture: HIGH -- extends established patterns (manifest parsing, compiler pass, crypto dispatch, CLI subcommand)
- Pitfalls: HIGH -- classical vs symmetric quantum-safety distinction is well-understood; manifest backward compatibility is critical
- Simulation approach: HIGH -- consistent with Phase 28/29 precedent for QKD and advanced crypto

**Research date:** 2026-03-17
**Valid until:** 2026-04-17 (stable domain -- NIST PQC standards are finalized)
