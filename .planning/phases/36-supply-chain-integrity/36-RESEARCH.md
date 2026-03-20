# Phase 36: Supply Chain Integrity - Research

**Researched:** 2026-03-17
**Domain:** SPDX 3.0, CycloneDX 1.6, CBOM (Cryptography Bill of Materials), Sigstore keyless signing, SLSA Level 3 provenance, author key pinning, maintainer trust verification
**Confidence:** HIGH

## Summary

Phase 36 upgrades Tallow's supply chain security from the Phase 24 foundation (basic CycloneDX 1.6 SBOM, Ed25519 signing, SLSA v1 provenance) and Phase 30 additions (CRA SBOM with vulnerabilities, SPDX 2.3, NIS2 crypto inventory) into a comprehensive supply chain integrity system. The seven requirements (SCI-01 through SCI-07) cover three areas: (1) SBOM format upgrades to SPDX 3.0 and dependency graph enrichment, (2) CBOM generation from the NIS2 crypto inventory, (3) Sigstore keyless signing with SLSA Level 3 provenance, and (4) maintainer trust verification with key pinning.

The existing infrastructure is substantial. `src/sbom.rs` already generates CycloneDX 1.6 and SPDX 2.3 JSON with vulnerability cross-references. `src/signing.rs` provides Ed25519 package signing with SLSA v1 in-toto provenance. `src/nis2_pass.rs` has `collect_crypto_inventory()` that extracts all crypto algorithm usages from the AST -- this is the foundation for CBOM. The primary new work is: (a) upgrading SPDX output to 3.0 JSON-LD format, (b) adding a CycloneDX CBOM section with `cryptoProperties`, (c) simulating Sigstore keyless flow (Fulcio certificate + Rekor log entry), (d) enriching SLSA provenance for Level 3 (isolated build, unforgeable provenance), and (e) adding maintainer key pinning to the package manager.

**Primary recommendation:** Implement in three plans: (1) SBOM upgrades (SPDX 3.0, CycloneDX dependency graph) + CBOM crypto inventory, (2) Sigstore keyless signing simulation + SLSA Level 3 provenance, (3) author key pinning + maintainer trust + `tallow audit --supply-chain`.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| SCI-01 | `tallow sbom` generates SPDX 3.0 and CycloneDX 1.6 with full dependency graph | Upgrade existing `generate_spdx()` to SPDX 3.0 JSON-LD format (`@context`, `type: SpdxDocument`, element-based model). Extend CycloneDX with `dependencies` array mapping component relationships. Existing `parse_cargo_lock`/`parse_tallow_lock` already extract deps. |
| SCI-02 | CBOM inventories all crypto algorithms used in the binary | Use `Nis2Pass::collect_crypto_inventory()` to extract algorithm usages, then emit CycloneDX components with `type: "cryptographic-asset"` and `cryptoProperties` fields per CycloneDX 1.6 CBOM spec. Map to `algorithmProperties` (primitive, mode, parameterSetIdentifier, nistQuantumSecurityLevel). |
| SCI-03 | Sigstore keyless signing produces verifiable build provenance without long-lived keys | Simulate Sigstore flow: generate ephemeral Ed25519 keypair, create short-lived "Fulcio certificate" (self-signed with OIDC identity claim), sign artifact, log to simulated Rekor transparency log entry. Real Sigstore integration deferred (requires OIDC + Fulcio CA + Rekor server). |
| SCI-04 | SLSA Level 3 provenance attestation accompanies every release build | Extend existing `generate_slsa_provenance()` with L3 fields: `builder.id` with hardened platform indicator, `buildDefinition.resolvedDependencies` with source digests, `runDetails.metadata.buildInvocationId` unique per build, isolated build environment flag. |
| SCI-05 | Author key pinning detects supply chain compromise attempts | Add `[trust]` section to `tallow.lock` storing per-package author public key fingerprints. On `tallow install`/`tallow update`, verify package signature matches pinned key. Alert on key rotation (new key != pinned key). |
| SCI-06 | Maintainer change alerts detect supply chain compromise | Extend package verification to check author identity in provenance. If author identity changes between versions, emit warning W2200. If key fingerprint changes, emit error E2200 requiring explicit `--trust-new-key` override. |
| SCI-07 | `tallow audit --supply-chain` produces comprehensive supply chain report | New audit mode combining: SBOM completeness check, CBOM crypto inventory, signature verification status, SLSA provenance level assessment, key pinning status, maintainer change history. |
</phase_requirements>

## Standard Stack

### Core (No New Dependencies)

| Component | Implementation | Purpose |
|-----------|---------------|---------|
| `src/sbom.rs` | Extended | SPDX 3.0 JSON-LD output, CycloneDX dependency graph, CBOM section |
| `src/signing.rs` | Extended | Sigstore keyless simulation, Fulcio cert, Rekor log entry |
| `src/supply_chain.rs` | New module | Author key pinning, maintainer trust verification, supply-chain audit |
| `src/main.rs` | Extended | `tallow audit --supply-chain` CLI, CBOM flag on `tallow sbom` |
| `src/nis2_pass.rs` | Read-only | Use `collect_crypto_inventory()` for CBOM data source |

### Supporting (Already in Cargo.toml)

| Library | Purpose | Already Available |
|---------|---------|-------------------|
| `serde_json` | SPDX 3.0 JSON-LD, CycloneDX CBOM JSON, provenance JSON | Yes |
| `blake3` | Key fingerprints, content hashing | Yes |
| `ed25519-dalek` | Ephemeral keypair for Sigstore simulation, package signing | Yes |
| `sha2` | SHA-256 for SLSA subject digests | Yes |
| `toml` / `toml_edit` | Reading/writing tallow.lock trust section | Yes |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Simulated Sigstore | `sigstore-rs` crate | sigstore-rs adds massive dependency tree and requires OIDC provider + Fulcio CA + Rekor server; simulation captures the API shape and data model while deferring infrastructure requirements |
| Hand-rolled SPDX 3.0 JSON-LD | `spdx-rs` crate | spdx-rs does not yet support SPDX 3.0; hand-rolling JSON-LD with `@context` reference is straightforward with serde_json |
| CBOM via external tool | Built-in via NIS2 inventory | Already have `collect_crypto_inventory()` that extracts all crypto algorithm usages from AST; generating CBOM is just formatting this data into CycloneDX `cryptoProperties` |

**Installation:** No new `cargo add` commands needed. All features implemented using existing dependencies.

## Architecture Patterns

### Recommended New Files Structure
```
src/
  sbom.rs              # Extended: SPDX 3.0 JSON-LD, CycloneDX deps, CBOM
  signing.rs           # Extended: Sigstore keyless sim, Rekor entry
  supply_chain.rs      # NEW: key pinning, maintainer trust, audit --supply-chain
  main.rs              # Extended: --supply-chain audit, --cbom sbom flag
```

### Pattern 1: SPDX 3.0 JSON-LD Output

**What:** Upgrade from SPDX 2.3 flat JSON to SPDX 3.0 JSON-LD with `@context`, `SpdxDocument` type, and element-based model.
**When to use:** `tallow sbom --format spdx3` or `tallow audit --supply-chain`.

SPDX 3.0 uses JSON-LD with an RDF data model. Key structural changes from SPDX 2.3:
- Top-level `@context` pointing to SPDX 3.0 context
- `type: "SpdxDocument"` instead of `spdxVersion: "SPDX-2.3"`
- `spdxId` replaces `SPDXID`
- `creationInfo` as a nested object with `created` and `createdBy`
- Elements are independent entities (Package, File, Snippet) with their own `spdxId`
- Relationships are explicit typed objects connecting elements

Minimal SPDX 3.0 document:
```json
{
  "@context": "https://spdx.org/rdf/3.0.1/spdx-context.jsonld",
  "type": "SpdxDocument",
  "spdxId": "urn:spdx:tallow-project-hash",
  "creationInfo": {
    "specVersion": "3.0.1",
    "created": "2026-03-17T00:00:00Z",
    "createdBy": ["urn:spdx:tool-tallow"],
    "createdUsing": ["urn:spdx:tool-tallow"]
  },
  "rootElement": ["urn:spdx:pkg-root"],
  "element": [
    {
      "type": "software_Package",
      "spdxId": "urn:spdx:pkg-root",
      "name": "my-project",
      "software_packageVersion": "0.1.0",
      "externalIdentifier": [{
        "externalIdentifierType": "purl",
        "identifier": "pkg:tallow/my-project@0.1.0"
      }]
    }
  ]
}
```

Implementation: Add `generate_spdx3()` alongside existing `generate_spdx()`. Keep SPDX 2.3 as fallback for backward compatibility.

### Pattern 2: CycloneDX CBOM (Cryptographic Bill of Materials)

**What:** Extend CycloneDX output with `type: "cryptographic-asset"` components describing all crypto algorithms found in the program.
**When to use:** `tallow sbom --cbom` or `tallow audit --supply-chain`.

CycloneDX 1.6 CBOM uses components with `cryptoProperties`:
```json
{
  "type": "cryptographic-asset",
  "name": "AES-256-GCM",
  "bom-ref": "crypto-aes-256-gcm",
  "cryptoProperties": {
    "assetType": "algorithm",
    "algorithmProperties": {
      "primitive": "ae",
      "parameterSetIdentifier": "256",
      "mode": "gcm",
      "cryptoFunctions": ["encrypt", "decrypt"],
      "classicalSecurityLevel": 256,
      "nistQuantumSecurityLevel": 0
    },
    "oid": "2.16.840.1.101.3.4.1.46"
  }
}
```

Data source: `Nis2Pass::collect_crypto_inventory()` returns `Vec<CryptoUsage>` with algorithm name, method, function context, and BSI status. Map each unique algorithm to a CBOM entry.

Algorithm-to-CBOM mapping table:
| Tallow Algorithm | CBOM Primitive | Mode | NIST PQC Level | OID |
|---------------|---------------|------|----------------|-----|
| aes_256_gcm | ae | gcm | N/A (classical) | 2.16.840.1.101.3.4.1.46 |
| chacha20_poly | ae | stream | N/A | 1.2.840.113549.1.9.16.3.18 |
| ml_kem_768 | kem | N/A | 3 | 2.16.840.1.101.3.4.4.2 |
| ml_dsa | signature | N/A | 3 | 2.16.840.1.101.3.4.3.17 |
| ed25519 | signature | N/A | N/A | 1.3.101.112 |
| argon2id | kdf | N/A | N/A | N/A |
| blake3 | hash | N/A | N/A | N/A |
| sha2_256 | hash | N/A | N/A | 2.16.840.1.101.3.4.2.1 |

### Pattern 3: Sigstore Keyless Signing Simulation

**What:** Simulate the Sigstore keyless flow without requiring Fulcio CA or Rekor server infrastructure.
**When to use:** `tallow sign --keyless` (new mode alongside existing Ed25519 key-based signing).

Sigstore keyless flow (simulated):
1. Generate ephemeral Ed25519 keypair (short-lived, destroyed after signing)
2. Create a "Fulcio certificate" -- a self-signed X.509-style JSON document binding the ephemeral public key to a builder identity (e.g., `tallow-builder@tallow-lang.org`)
3. Sign the artifact with the ephemeral key
4. Create a "Rekor log entry" -- a JSON record with: artifact hash, signature, certificate, timestamp, log index
5. Bundle: signature + certificate + Rekor entry = verifiable provenance without long-lived keys

Simulated Fulcio certificate:
```json
{
  "version": 1,
  "issuer": "tallow-lang.org/fulcio-sim/v1",
  "subject": {
    "identity": "tallow-builder@tallow-lang.org",
    "identity_provider": "local"
  },
  "public_key": "<ephemeral-ed25519-pubkey-hex>",
  "not_before": "2026-03-17T00:00:00Z",
  "not_after": "2026-03-17T00:10:00Z",
  "extensions": {
    "build_signer_uri": "https://tallow-lang.org/builder/v1"
  }
}
```

Simulated Rekor entry:
```json
{
  "log_index": 1,
  "body": {
    "kind": "hashedrekord",
    "apiVersion": "0.0.1",
    "spec": {
      "data": {
        "hash": { "algorithm": "sha256", "value": "<artifact-sha256>" }
      },
      "signature": {
        "content": "<base64-signature>",
        "publicKey": { "content": "<base64-certificate>" }
      }
    }
  },
  "integratedTime": 1742169600,
  "logID": "<blake3-hash-of-rekor-pubkey>"
}
```

Verification: Check signature against certificate public key, verify certificate issuer, verify Rekor entry timestamp and hash match.

Key design choice: Real Sigstore integration requires OIDC identity provider + Fulcio CA server + Rekor transparency log server. The simulation captures the correct data model and verification flow so that a future upgrade to real Sigstore infrastructure is a configuration change, not an API redesign.

### Pattern 4: SLSA Level 3 Provenance

**What:** Upgrade SLSA provenance from basic v1 to Level 3 with isolated build indicators and source dependency tracking.
**When to use:** `tallow build --release` (automatically generated for release builds).

SLSA Level 3 requirements beyond existing Level 1:
- **Isolation**: Build runs in isolated environment (hardened build platform)
- **Unforgeability**: Provenance cannot be falsified by build service users
- **Source tracking**: `resolvedDependencies` lists all source inputs with cryptographic digests

Extended provenance fields:
```json
{
  "_type": "https://in-toto.io/Statement/v1",
  "subject": [{"name": "...", "digest": {"sha256": "..."}}],
  "predicateType": "https://slsa.dev/provenance/v1",
  "predicate": {
    "buildDefinition": {
      "buildType": "https://tallow-lang.org/TallowBuild/v1",
      "externalParameters": {
        "source": {"uri": "...", "digest": {"sha256": "..."}},
        "builderImage": {"uri": "tallow-lang.org/builder", "digest": {"sha256": "..."}}
      },
      "internalParameters": {
        "tallow_version": "0.3.0",
        "platform": "x86_64-windows",
        "reproducible": true
      },
      "resolvedDependencies": [
        {"uri": "pkg:cargo/serde@1.0", "digest": {"sha256": "..."}}
      ]
    },
    "runDetails": {
      "builder": {
        "id": "https://tallow-lang.org/builder/v1",
        "builderDependencies": [],
        "version": {"tallow": "0.3.0"}
      },
      "metadata": {
        "invocationId": "<uuid>",
        "startedOn": "...",
        "finishedOn": "...",
        "buildInvocationId": "<unique-per-build>"
      }
    }
  }
}
```

`resolvedDependencies` populated from the same Cargo.lock/tallow.lock data used for SBOM, plus SHA-256 hashes of all source .tl files.

### Pattern 5: Author Key Pinning

**What:** Store and verify package maintainer key fingerprints in tallow.lock.
**When to use:** `tallow install`, `tallow update` -- verified automatically.

Add `[trust]` sections to tallow.lock:
```toml
[[trust]]
package = "my-lib"
author_key_fingerprint = "blake3:abc123..."
first_seen = "2026-03-01"
last_verified = "2026-03-17"

[[trust]]
package = "other-lib"
author_key_fingerprint = "blake3:def456..."
first_seen = "2026-01-15"
last_verified = "2026-03-17"
```

On install/update:
1. Verify package signature (existing `verify_package`)
2. Compute BLAKE3 fingerprint of signer's public key
3. If package is new (no trust entry): add trust entry, inform user
4. If fingerprint matches: proceed normally
5. If fingerprint DOES NOT match: emit E2200 "maintainer key changed" -- require `--trust-new-key` to override

This catches the primary supply chain attack vector: compromised maintainer credentials publishing malicious packages.

### Anti-Patterns to Avoid

- **Real OIDC integration for Sigstore:** Do NOT implement actual OIDC flows or connect to Fulcio/Rekor servers. Simulate the data model. Real integration is a future infrastructure task.
- **Real X.509 certificate parsing:** The "Fulcio certificate" is a JSON document simulating the certificate data model, not a real X.509 DER/PEM certificate. Adding ASN.1 parsing adds complexity with no value for the simulation.
- **Breaking SPDX 2.3 output:** Keep `generate_spdx()` for SPDX 2.3 backward compatibility. SPDX 3.0 is a new function `generate_spdx3()`. Let the user choose via `--format spdx2|spdx3`.
- **Live vulnerability scanning:** CBOM inventories crypto algorithms, it does not check for CVEs. Live vulnerability checking is separate from crypto asset inventory.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Crypto algorithm inventory | Custom AST walker | `Nis2Pass::collect_crypto_inventory()` | Already implemented in Phase 30, extracts all crypto usages from program AST |
| Ed25519 signing | Custom crypto | `ed25519-dalek` (already in deps) | Constant-time, audited implementation |
| BLAKE3 fingerprints | Custom hash | `blake3` (already in deps) | Already used throughout codebase |
| SHA-256 digests | Custom hash | `sha2` (already in deps) | Standard for SBOM/SLSA hashes |
| JSON serialization | Custom format | `serde_json` (already in deps) | CycloneDX, SPDX, SLSA are all JSON |
| Cargo.lock parsing | Custom parser | `parse_cargo_lock()` in sbom.rs | Already implemented in Phase 24 |

**Key insight:** Phase 36 is primarily a "format upgrade + trust layer" phase. The core data (SBOM components, crypto inventory, signing infrastructure) already exists from Phases 24 and 30. The new work is formatting that data into SPDX 3.0/CBOM standards and adding the trust verification layer.

## Common Pitfalls

### Pitfall 1: SPDX 3.0 JSON-LD Complexity
**What goes wrong:** SPDX 3.0 is a fundamental model change from 2.3. Attempting to implement the full RDF/OWL/SHACL validation stack adds massive complexity.
**Why it happens:** SPDX 3.0 spec is built on semantic web technologies that are heavy for a build tool.
**How to avoid:** Generate conformant JSON-LD with correct `@context` reference, but do NOT implement RDF parsing, OWL ontology validation, or SHACL constraint checking. The JSON-LD output is structurally valid and machine-readable. Full semantic validation can be done by external SPDX tools.
**Warning signs:** Pulling in RDF/OWL crates, spending time on SHACL shapes.

### Pitfall 2: CBOM OID Accuracy
**What goes wrong:** Assigning incorrect OIDs to cryptographic algorithms in the CBOM.
**Why it happens:** Not all algorithms have registered OIDs (e.g., BLAKE3, Argon2id have no IANA-assigned OID).
**How to avoid:** Use OIDs where they exist (AES, SHA-2, Ed25519, ML-KEM). For algorithms without OIDs, omit the `oid` field and rely on the `name` field. Do not invent fake OIDs.
**Warning signs:** CBOM validation tools rejecting unknown OIDs.

### Pitfall 3: Key Pinning False Positives
**What goes wrong:** Legitimate key rotation (maintainer onboarding, key compromise recovery) triggers false positive supply chain alerts.
**Why it happens:** Key pinning is inherently trust-on-first-use (TOFU); any change looks like an attack.
**How to avoid:** (1) Provide `--trust-new-key` override, (2) Log key rotation events in audit trail, (3) Support key rotation announcements in package metadata (future: signed key rotation certificates).
**Warning signs:** Users unable to update packages after maintainer key rotation.

### Pitfall 4: SLSA Level 3 Overclaiming
**What goes wrong:** Claiming SLSA Level 3 without actually satisfying the build isolation requirement.
**Why it happens:** Level 3 requires the build platform to prevent runs from influencing each other. A local `tallow build` on a developer machine does not meet this standard.
**How to avoid:** The SLSA provenance should indicate the build platform's capabilities honestly. For local builds, set `builder.id` to indicate local builder (SLSA Level 1-2 at best). Reserve Level 3 claims for CI/CD builds on hardened platforms. Include a `slsa_build_level` field in provenance that reflects actual build conditions.
**Warning signs:** Audit reports claiming Level 3 for local developer builds.

### Pitfall 5: Trust Section Breaking Existing tallow.lock
**What goes wrong:** Adding `[[trust]]` entries to tallow.lock breaks existing lockfile parsers.
**Why it happens:** The custom tallow.lock parser in `sbom.rs` and `pkg/lockfile.rs` may not handle unknown sections gracefully.
**How to avoid:** Verify that both parsers skip unknown sections. The `parse_tallow_lock()` in sbom.rs already skips unrecognized keys. The `pkg/lockfile.rs` parser needs testing with `[[trust]]` sections to ensure it ignores them.
**Warning signs:** `tallow install` failing on lockfiles that contain trust entries.

## Code Examples

### SPDX 3.0 JSON-LD Generation
```rust
// Source: SPDX 3.0.1 specification
pub fn generate_spdx3(
    components: &[SbomComponent],
    project_name: &str,
    project_version: &str,
) -> serde_json::Value {
    let tallow_version = env!("CARGO_PKG_VERSION");
    let timestamp = iso8601_now();
    let doc_hash = blake3::hash(format!("{project_name}-{project_version}-{tallow_version}").as_bytes());
    let doc_id = format!("urn:spdx:tallow-{}", &doc_hash.to_hex()[..16]);

    let mut elements: Vec<serde_json::Value> = Vec::new();

    // Root package element
    elements.push(json!({
        "type": "software_Package",
        "spdxId": format!("{doc_id}-root"),
        "name": project_name,
        "software_packageVersion": project_version,
    }));

    // Dependency elements
    for (i, c) in components.iter().enumerate() {
        elements.push(json!({
            "type": "software_Package",
            "spdxId": format!("{doc_id}-pkg-{i}"),
            "name": c.name,
            "software_packageVersion": c.version,
            "externalIdentifier": [{
                "externalIdentifierType": "purl",
                "identifier": c.purl,
            }],
        }));
    }

    json!({
        "@context": "https://spdx.org/rdf/3.0.1/spdx-context.jsonld",
        "type": "SpdxDocument",
        "spdxId": doc_id,
        "creationInfo": {
            "specVersion": "3.0.1",
            "created": timestamp,
            "createdBy": [format!("urn:spdx:tool-tallow-{tallow_version}")],
        },
        "rootElement": [format!("{doc_id}-root")],
        "element": elements,
    })
}
```

### CycloneDX CBOM Component Generation
```rust
// Source: CycloneDX 1.6 CBOM specification
fn crypto_usage_to_cbom(usage: &CryptoUsage) -> serde_json::Value {
    let (primitive, mode, param_set, oid, pqc_level) = match usage.algorithm.as_str() {
        "aes_256_gcm" => ("ae", Some("gcm"), Some("256"), Some("2.16.840.1.101.3.4.1.46"), 0),
        "chacha20_poly" => ("ae", Some("stream"), Some("256"), None, 0),
        "ml_kem_768" => ("kem", None, Some("768"), Some("2.16.840.1.101.3.4.4.2"), 3),
        "ml_dsa" => ("signature", None, None, Some("2.16.840.1.101.3.4.3.17"), 3),
        "ed25519" => ("signature", None, Some("256"), Some("1.3.101.112"), 0),
        "argon2id" => ("kdf", None, None, None, 0),
        "blake3" => ("hash", None, None, None, 0),
        "sha2_256" => ("hash", None, None, Some("2.16.840.1.101.3.4.2.1"), 0),
        _ => ("unknown", None, None, None, 0),
    };

    let mut algo_props = json!({
        "primitive": primitive,
        "cryptoFunctions": [usage.method.as_str()],
    });
    if let Some(m) = mode { algo_props["mode"] = json!(m); }
    if let Some(p) = param_set { algo_props["parameterSetIdentifier"] = json!(p); }
    if pqc_level > 0 { algo_props["nistQuantumSecurityLevel"] = json!(pqc_level); }

    let mut component = json!({
        "type": "cryptographic-asset",
        "name": usage.algorithm,
        "bom-ref": format!("crypto-{}", usage.algorithm),
        "cryptoProperties": {
            "assetType": "algorithm",
            "algorithmProperties": algo_props,
        },
    });
    if let Some(o) = oid {
        component["cryptoProperties"]["oid"] = json!(o);
    }
    component
}
```

### Sigstore Keyless Signing Simulation
```rust
// Source: Sigstore documentation (docs.sigstore.dev)
pub fn sign_keyless(
    artifact: &[u8],
    builder_identity: &str,
    tallow_version: &str,
) -> KeylessSignature {
    // 1. Generate ephemeral keypair
    let ephemeral_key = SigningKey::generate(&mut rand_core_06::OsRng);
    let ephemeral_pub = ephemeral_key.verifying_key();

    // 2. Create simulated Fulcio certificate
    let cert = json!({
        "version": 1,
        "issuer": "tallow-lang.org/fulcio-sim/v1",
        "subject": {
            "identity": builder_identity,
            "identity_provider": "local",
        },
        "public_key": hex_encode(ephemeral_pub.as_bytes()),
        "not_before": iso8601_now(),
        "not_after": iso8601_plus_minutes(10),
    });

    // 3. Sign artifact
    let sig_bytes = sign_artifact(artifact, &ephemeral_key);
    let sha256 = sha256_hex(artifact);

    // 4. Create simulated Rekor log entry
    let rekor = json!({
        "log_index": 1,
        "body": {
            "kind": "hashedrekord",
            "apiVersion": "0.0.1",
            "spec": {
                "data": { "hash": { "algorithm": "sha256", "value": sha256 } },
                "signature": {
                    "content": base64_encode(&sig_bytes),
                    "publicKey": { "content": base64_encode(&serde_json::to_vec(&cert).unwrap()) },
                },
            },
        },
        "integratedTime": unix_timestamp_now(),
    });

    // 5. Ephemeral key destroyed (dropped here)
    KeylessSignature { certificate: cert, rekor_entry: rekor, artifact_sha256: sha256 }
}
```

### Author Key Pinning
```rust
// Trust entry in tallow.lock
pub struct TrustEntry {
    pub package: String,
    pub author_key_fingerprint: String,  // blake3:<hex>
    pub first_seen: String,              // ISO 8601 date
    pub last_verified: String,           // ISO 8601 date
}

pub fn verify_maintainer_trust(
    package_name: &str,
    signer_pubkey: &[u8],
    trust_entries: &[TrustEntry],
) -> TrustResult {
    let fingerprint = format!("blake3:{}", blake3::hash(signer_pubkey).to_hex());

    match trust_entries.iter().find(|t| t.package == package_name) {
        None => TrustResult::NewPackage { fingerprint },
        Some(entry) if entry.author_key_fingerprint == fingerprint => {
            TrustResult::Trusted
        }
        Some(entry) => {
            TrustResult::KeyChanged {
                expected: entry.author_key_fingerprint.clone(),
                actual: fingerprint,
                first_seen: entry.first_seen.clone(),
            }
        }
    }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| SPDX 2.3 flat JSON | SPDX 3.0 JSON-LD with element model | SPDX 3.0 released Apr 2024, 3.0.1 Dec 2024 | RDF-based, more granular, profile-based |
| No crypto inventory | CycloneDX 1.6 CBOM | CycloneDX 1.6 Jun 2024, CBOM from IBM/CycloneDX | US OMB M-23-02 mandates crypto inventory |
| PGP/Ed25519 key signing | Sigstore keyless + Fulcio + Rekor | Sigstore GA 2022, adopted by npm/PyPI/cargo 2023-2025 | Eliminates key management burden |
| SLSA Level 1 (provenance exists) | SLSA Level 3 (hardened platform, isolated builds) | SLSA v1.0 Apr 2023 | Required for high-assurance supply chains |
| Trust on first install | Key pinning + maintainer change alerts | npm trusted publishing 2025, crates.io 2025 | Detects credential compromise attacks |

**Key ecosystem events (2025):**
- September 2025: Major npm supply chain attack (18 packages, 2.6B weekly downloads)
- July 2025: crates.io adds trusted publishing
- November 2025: npm self-replicating worm (796 packages, 132M monthly downloads)
- These attacks validate the need for key pinning and maintainer change detection

## Open Questions

1. **SPDX 3.0 adoption readiness**
   - What we know: SPDX 3.0.1 was released Dec 2024. The format is significantly different from 2.3.
   - What's unclear: How many SBOM consumers can actually parse SPDX 3.0 JSON-LD today?
   - Recommendation: Generate SPDX 3.0 as an option (`--format spdx3`), keep SPDX 2.3 as default. This future-proofs while maintaining compatibility.

2. **CBOM algorithm completeness**
   - What we know: `collect_crypto_inventory()` finds algorithms referenced via `DotIdent` args in crypto method calls.
   - What's unclear: Does it capture all crypto usage, including hardcoded algorithm defaults (e.g., `data.encrypt()` with no algo arg uses ML-KEM-768)?
   - Recommendation: Extend CBOM generation to include implicit defaults. When a crypto method is called without an explicit algorithm, add the default algorithm to the CBOM inventory.

3. **Sigstore simulation vs real integration**
   - What we know: Simulation captures the data model. Real Sigstore requires external infrastructure.
   - What's unclear: Should the simulation be clearly marked as "simulated" in the output?
   - Recommendation: Yes. Include `"simulation": true` in both certificate and Rekor entry. This prevents confusion and makes the upgrade path to real Sigstore explicit.

4. **SLSA Level assessment accuracy**
   - What we know: Local builds are Level 1-2 at best. Level 3 requires hardened CI.
   - What's unclear: Should `tallow build` automatically include SLSA provenance, and if so, at what claimed level?
   - Recommendation: Always generate provenance (Level 1). Include a `claimed_level` field that defaults to 1 for local builds. CI/CD plugins can set higher levels when build isolation is verified.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust `#[test]` + cargo test |
| Config file | `Cargo.toml` |
| Quick run command | `cargo test --lib -- supply_chain sbom_spdx3 cbom sigstore keyless` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test` |

### Phase Requirements -> Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| SCI-01 | SPDX 3.0 JSON-LD + CycloneDX dependency graph | unit | `cargo test --lib sbom -- spdx3` | No -- Wave 0 |
| SCI-02 | CBOM crypto algorithm inventory as CycloneDX components | unit | `cargo test --lib sbom -- cbom` | No -- Wave 0 |
| SCI-03 | Sigstore keyless signing simulation with certificate + Rekor | unit | `cargo test --lib signing -- keyless` | No -- Wave 0 |
| SCI-04 | SLSA Level 3 provenance with resolvedDependencies | unit | `cargo test --lib signing -- slsa_l3` | No -- Wave 0 |
| SCI-05 | Author key pinning in tallow.lock trust section | unit | `cargo test --lib supply_chain -- pinning` | No -- Wave 0 |
| SCI-06 | Maintainer change detection and alert | unit | `cargo test --lib supply_chain -- maintainer` | No -- Wave 0 |
| SCI-07 | tallow audit --supply-chain comprehensive report | integration | `cargo test --lib -- supply_chain_audit` | No -- Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test --lib -- supply_chain sbom_spdx3 cbom sigstore`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/supply_chain.rs` -- key pinning, maintainer trust, supply-chain audit module + tests
- [ ] `src/sbom.rs` -- extend with `generate_spdx3()`, `generate_cbom()`, CycloneDX dependency graph
- [ ] `src/signing.rs` -- extend with `sign_keyless()`, `generate_slsa_provenance_l3()`
- [ ] `src/main.rs` -- `--supply-chain` audit flag, `--cbom` sbom flag, `--format spdx3` option

## Sources

### Primary (HIGH confidence)
- Existing `src/sbom.rs` -- CycloneDX 1.6 and SPDX 2.3 generation (Phase 24 + Phase 30)
- Existing `src/signing.rs` -- Ed25519 signing and SLSA v1 provenance (Phase 24)
- Existing `src/nis2_pass.rs` -- `collect_crypto_inventory()` for CBOM data (Phase 30)
- [SPDX 3.0.1 Specification](https://spdx.github.io/spdx-spec/v3.0.1/serializations/) -- JSON-LD serialization format
- [CycloneDX CBOM Capabilities](https://cyclonedx.org/capabilities/cbom/) -- Cryptography Bill of Materials
- [CycloneDX Cryptographic Algorithm Use Case](https://cyclonedx.org/use-cases/cryptographic-algorithm/) -- `cryptoProperties` schema
- [SLSA Security Levels](https://slsa.dev/spec/v1.0/levels) -- Level 1-3 requirements
- [Sigstore Documentation](https://docs.sigstore.dev/cosign/signing/overview/) -- Keyless signing flow

### Secondary (MEDIUM confidence)
- [Sigstore Security Model](https://docs.sigstore.dev/about/security/) -- Fulcio, Rekor, OIDC trust model
- [SLSA Provenance Spec](https://slsa.dev/spec/v1.0/provenance) -- in-toto Statement v1 format
- [GitHub npm Supply Chain Plan](https://github.blog/security/supply-chain-security/our-plan-for-a-more-secure-npm-supply-chain/) -- Trusted publishing, provenance attestations
- [OWASP CycloneDX CBOM Blog](https://owasp.org/blog/2023/10/03/CycloneDX-Cryptography-CBOM) -- CBOM integration into CycloneDX 1.6
- US OMB M-23-02 -- Federal mandate for cryptographic system inventory (CBOM driver)

### Tertiary (LOW confidence)
- SPDX 3.0 OWL/SHACL validation requirements -- not implemented, deferred to external tools
- sigstore-rs crate maturity -- experimental, large dependency tree, not used
- CBOM OIDs for newer algorithms (BLAKE3, Argon2id) -- no registered OIDs exist

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- zero new dependencies, all building on Phase 24/30 infrastructure
- SPDX 3.0: MEDIUM -- specification is finalized but JSON-LD is a significant format change; implementation is straightforward but ecosystem adoption is early
- CBOM: HIGH -- CycloneDX 1.6 CBOM spec is well-defined, and we already have the crypto inventory data
- Sigstore keyless: MEDIUM -- simulation is straightforward, but real integration would require external infrastructure
- SLSA Level 3: HIGH -- provenance format is well-defined (in-toto v1), level assessment is honest about local vs CI builds
- Key pinning: HIGH -- pattern is well-established (TOFU), implementation is simple BLAKE3 fingerprint comparison
- Pitfalls: HIGH -- key rotation handling, SPDX 3.0 complexity avoidance, and SLSA level honesty are well-understood

**Research date:** 2026-03-17
**Valid until:** 2026-04-17 (stable standards, 30-day validity)
