# Phase 30: EU Regulatory Compliance Suite - Research

**Researched:** 2026-03-17
**Domain:** EU CRA (Cyber Resilience Act), NIS2 Directive, DORA (Digital Operational Resilience Act), BSI TR-02102 cryptographic policy, SBOM generation, incident logging
**Confidence:** HIGH

## Summary

Phase 30 adds three EU regulatory frameworks to Tallow's compile-time enforcement: the Cyber Resilience Act (CRA) for software product security with SBOM mandates, the NIS2 Directive for network/information security with cryptographic policy mapping, and DORA for digital operational resilience in financial services with ICT incident logging. All three regulations entered force between 2023-2025 with staggered compliance deadlines (NIS2: October 2024 transposition, DORA: January 2025 application, CRA: December 2027 main obligations).

The implementation builds directly on Phase 24's existing SBOM infrastructure (`src/sbom.rs` with CycloneDX 1.6 generation from Cargo.lock/tallow.lock) and Phase 29's crypto algorithm inventory (`src/stdlib/crypto.rs` with 50+ dispatch arms covering PQC, classical, and simulated algorithms). CRA compliance extends the existing `tallow sbom` command with vulnerability cross-referencing and a new `@cra_class` annotation. NIS2 adds a crypto policy compiler pass that validates algorithm usage against BSI TR-02102-1 recommendations. DORA adds ICT incident logging types and severity classification in the interpreter with a `tallow audit --dora` report generator.

**Primary recommendation:** Implement in three plans: (1) CRA SBOM extension + `@cra_class` annotation, (2) NIS2 crypto policy pass + BSI TR-02102 algorithm table, (3) DORA ICT incident logging + severity classification + audit reports.

<phase_requirements>
## Phase Requirements

The roadmap specifies "CRA-01 through CRA-05, NIS2-01 through NIS2-03, DORA-01 through DORA-03" but these IDs are not yet in REQUIREMENTS.md. Based on the phase goal and success criteria, the requirements map as follows:

| ID | Description | Research Support |
|----|-------------|-----------------|
| CRA-01 | `tallow audit --cra` generates CycloneDX/SPDX SBOM with vulnerability cross-references meeting CRA Annex I | Extend existing `sbom.rs` with vulnerabilities array, VEX status, and SPDX output format. Use CycloneDX 1.6 vulnerabilities schema. |
| CRA-02 | `@cra_class(level)` annotation classifies software products (default, class_i, class_ii, critical) | New compiler pass (`cra_pass.rs`) validating annotation; class_ii triggers additional checks (documented vuln handling, SBOM mandatory, third-party assessment flag) |
| CRA-03 | CRA Annex I essential security requirements validated at compile time | Extend `@cra_class` pass to enforce: secure defaults, data protection, update capability, incident reporting hooks |
| CRA-04 | Vulnerability handling obligations tracked per CRA Art.11 | SBOM generation includes known vulnerability lookup against component PURLs; vulnerability disclosure timeline tracking |
| CRA-05 | CRA compliance report generation with Annex I checklist | `tallow audit --cra` text/JSON output with per-requirement pass/fail status |
| NIS2-01 | NIS2 Art.21 crypto policy mapping with BSI TR-02102 compliance | New `nis2_pass.rs` compiler pass scanning crypto function calls, mapping algorithms to BSI TR-02102 recommendation status |
| NIS2-02 | Warn on non-compliant algorithm usage (deprecated/weak algorithms) | BSI TR-02102-1 algorithm table: SHA-1 deprecated, RSA<2048 deprecated, 3DES deprecated, MD5 forbidden, etc. |
| NIS2-03 | `tallow audit --nis2` produces NIS2-specific compliance report | Report covers Art.21 measures: crypto policy, incident response capability, supply chain security, access control |
| DORA-01 | DORA ICT incident logging with all required fields per Art.19 | New `DoraCitIncident` struct with: id, timestamp, detection_time, classification, description, affected_services, impact_assessment, root_cause, recovery_actions |
| DORA-02 | Automatic severity classification per DORA RTS criteria | Classification based on: affected clients count, financial impact, duration, data sensitivity, cross-border impact, criticality of service |
| DORA-03 | `tallow audit --dora` produces DORA-specific compliance report with 24h/72h notification timeline tracking | Report includes: incident inventory, severity stats, notification deadline compliance, ICT risk indicators |
</phase_requirements>

## Standard Stack

### Core (No New Dependencies)

| Component | Implementation | Purpose |
|-----------|---------------|---------|
| `src/cra_pass.rs` | New compiler pass | `@cra_class` annotation validation, Annex I requirement checks |
| `src/nis2_pass.rs` | New compiler pass | NIS2 Art.21 crypto policy mapping, BSI TR-02102 algorithm validation |
| `src/sbom.rs` | Extended | Add SPDX output, vulnerability cross-references, VEX status |
| `src/main.rs` | Extended | `tallow audit --cra`, `--nis2`, `--dora` subcommand flags; DORA incident logging |
| `src/interp.rs` | Extended | DoraCitIncident type sentinels, NIS2 crypto policy runtime |
| `src/lib.rs` | Extended | Register `cra_pass` and `nis2_pass` modules |
| `stdlib/legal.tl` | Extended | Add CRA/NIS2/DORA type stubs and reporting functions |

### Supporting (Already in Cargo.toml)

| Library | Purpose | Already Available |
|---------|---------|-------------------|
| `serde_json` | CycloneDX JSON, SPDX JSON, DORA incident JSON | Yes |
| `blake3` | Content hashing for SBOM integrity | Yes |
| `sha2` | SHA-256 for SBOM artifact hashes | Yes |
| `chrono` (stub) | ISO 8601 timestamps for incidents | Yes (timestamp function in main.rs) |
| `toml` | Reading tallow.toml for CRA class configuration | Yes |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Hand-rolled SPDX JSON | `spdx-rs` crate | Adds dependency; SPDX 2.3 JSON is simple enough for serde_json |
| In-memory vuln DB | NVD API calls | Phase 30 uses offline PURL-based matching; live NVD integration is Phase 36 (supply chain integrity) |
| Full DORA incident management | External ITSM | Tallow provides the logging/classification primitives; integration with ITSM tools is out of scope |

**Installation:** No new `cargo add` commands needed. All features implemented using existing dependencies.

## Architecture Patterns

### Recommended New Files Structure
```
src/
  cra_pass.rs           # @cra_class annotation validation + Annex I checks
  nis2_pass.rs          # NIS2 crypto policy mapping + BSI TR-02102 table
  sbom.rs               # Extended: SPDX output + vulnerabilities + VEX
  main.rs               # Extended: --cra/--nis2/--dora audit flags + DORA incident types
  interp.rs             # Extended: DoraCitIncident sentinels, nis2 crypto policy dispatch
stdlib/
  legal.tl              # Extended: CRA/NIS2/DORA type stubs
```

### Pattern 1: @cra_class Annotation (Compiler Pass)

**What:** New annotation classifying software products per CRA categories.
**When to use:** Any Tallow project that ships software in the EU market.
**Follows:** Existing `@ai_risk_level` annotation pass pattern (ai_act_pass.rs).

```nx
// CRA product classification
@cra_class(.default)          // General digital product
@cra_class(.class_i)          // Annex III Class I (password managers, VPNs, etc.)
@cra_class(.class_ii)         // Annex III Class II (firewalls, IDS, HSMs, etc.)
@cra_class(.critical)         // Annex IV critical products (smart meters, gateways)
```

Implementation (follows ai_act_pass.rs pattern):
```rust
// src/cra_pass.rs
pub struct CraPass<'a> {
    program: &'a Program,
    pub diags: Diagnostics,
}

impl<'a> CraPass<'a> {
    pub fn new(program: &'a Program) -> Self {
        Self { program, diags: Diagnostics::new() }
    }

    pub fn check(mut self) -> Diagnostics {
        for item in &self.program.items {
            if let Item::Fn(f) = item {
                self.validate_fn(f);
            }
        }
        self.diags
    }

    fn validate_fn(&mut self, f: &FnDecl) {
        let cra_anns: Vec<&Annotation> = f.annotations.iter()
            .filter(|a| a.name == "cra_class")
            .collect();

        for ann in &cra_anns {
            self.validate_cra_class(ann, f);
        }
    }

    fn validate_cra_class(&mut self, ann: &Annotation, f: &FnDecl) {
        let level = extract_dot_ident(ann);
        match level.as_deref() {
            Some("default") | Some("class_i") => { /* basic checks */ }
            Some("class_ii") => {
                // Class II: must have @legal, must produce SBOM, must have vuln handling
                self.check_class_ii_requirements(f);
            }
            Some("critical") => {
                // Critical: all class_ii checks + third-party assessment flag
                self.check_critical_requirements(f);
            }
            _ => {
                self.diags.error("E1900", "unknown CRA class", ann.span);
            }
        }
    }
}
```

Error codes: **E19xx** range for CRA pass.
- E1900: Unknown CRA class level
- E1901: Class II product missing vulnerability handling annotation
- E1902: Class II product missing SBOM generation capability
- E1903: Critical product missing third-party assessment documentation
- W1900: Product with network operations but no CRA classification

### Pattern 2: BSI TR-02102 Algorithm Table (NIS2 Crypto Policy)

**What:** Static table mapping crypto algorithms to BSI recommendation status, used by a compiler pass to warn on non-compliant usage.
**When to use:** Any function calling crypto operations in a NIS2-applicable context.

BSI TR-02102-1 (Cryptographic Mechanisms: Recommendations and Key Lengths) key rules:

| Algorithm | BSI Status | Min Key Size | Notes |
|-----------|-----------|--------------|-------|
| AES-128/192/256 | Recommended | 128 bits | All modes acceptable |
| ChaCha20-Poly1305 | Recommended | 256 bits | IETF standard |
| AES-GCM | Recommended | 128 bits | Nonce reuse is critical |
| AES-GCM-SIV | Recommended | 128 bits | Nonce-misuse resistant |
| 3DES | Deprecated (2023+) | - | Forbidden for new systems |
| SHA-256/384/512 | Recommended | - | SHA-2 family |
| SHA-3 | Recommended | - | All variants |
| SHA-1 | Deprecated | - | Collision-broken; forbidden for signatures |
| MD5 | Forbidden | - | Completely broken |
| BLAKE3 | Acceptable | - | Not in BSI list but equivalent security |
| RSA signing | Recommended | 2048 bits (3072+ preferred) | 2048 until 2028, then 3072 |
| RSA encryption | Recommended | 2048 bits | OAEP only, PKCS#1v1.5 deprecated |
| Ed25519 | Recommended | 256 bits | Curve25519 family |
| ECDSA P-256 | Recommended | 256 bits | NIST curves |
| X25519 | Recommended | 256 bits | Key exchange |
| ML-KEM | Recommended | Level 3+ | PQC KEM (NIST FIPS 203) |
| ML-DSA | Recommended | Level 3+ | PQC signatures (NIST FIPS 204) |
| SLH-DSA | Recommended | Level 3+ | Stateless hash-based PQC (NIST FIPS 205) |
| Argon2id | Recommended | - | Password hashing |
| bcrypt | Acceptable | - | Legacy, Argon2id preferred |
| HKDF | Recommended | - | Key derivation |

Implementation:
```rust
// src/nis2_pass.rs
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BsiStatus {
    Recommended,
    Acceptable,     // usable but not preferred
    Deprecated,     // warn: should migrate
    Forbidden,      // error: must not use
}

pub struct AlgorithmPolicy {
    pub name: &'static str,
    pub status: BsiStatus,
    pub min_key_bits: Option<u32>,
    pub note: &'static str,
    pub recommended_replacement: Option<&'static str>,
}

const BSI_TR_02102_TABLE: &[AlgorithmPolicy] = &[
    AlgorithmPolicy { name: "aes_256_gcm", status: BsiStatus::Recommended, min_key_bits: Some(128), note: "", recommended_replacement: None },
    AlgorithmPolicy { name: "chacha20_poly", status: BsiStatus::Recommended, min_key_bits: Some(256), note: "", recommended_replacement: None },
    AlgorithmPolicy { name: "3des", status: BsiStatus::Deprecated, min_key_bits: None, note: "BSI TR-02102: 3DES deprecated since 2023", recommended_replacement: Some("aes_256_gcm") },
    AlgorithmPolicy { name: "sha1", status: BsiStatus::Deprecated, min_key_bits: None, note: "collision-broken; forbidden for digital signatures", recommended_replacement: Some("sha2_256") },
    AlgorithmPolicy { name: "md5", status: BsiStatus::Forbidden, min_key_bits: None, note: "BSI TR-02102: MD5 completely broken", recommended_replacement: Some("sha2_256") },
    // ... full table
];
```

The NIS2 pass scans the AST for:
1. `@legal` annotated functions calling crypto operations
2. Crypto dispatch calls (matching `crypto.*` sentinel patterns)
3. Algorithm selection arguments (`.aes_256_gcm`, `.sha1`, etc.)

Error codes: **E20xx** range for NIS2 pass (note: check no collision).
- W2000: Algorithm is deprecated per BSI TR-02102
- E2000: Algorithm is forbidden per BSI TR-02102
- E2001: Key size below BSI minimum
- W2001: No crypto policy declared in tallow.toml
- W2002: Classical algorithm used where PQC alternative exists

### Pattern 3: DORA ICT Incident Logging

**What:** Typed incident records with automatic severity classification per DORA RTS criteria.
**When to use:** Financial entities or their software providers must log ICT incidents.

DORA (Regulation (EU) 2022/2554) Article 17-19 defines:
- **Major ICT incident** criteria: affected clients >10%, duration >2h, transactions >500k affected, >3 member states, data breach of >5000 records, critical function impaired
- **Reporting timeline**: Initial notification within 4 hours of classification, intermediate report within 72 hours, final report within 1 month
- **Required fields**: unique ID, detection timestamp, classification timestamp, description, root cause (when known), affected services, financial impact estimate, geographic scope, recovery timeline, remediation actions

Implementation in interpreter (follows existing struct sentinel pattern):
```rust
// DoraCitIncident dispatched via interp.rs sentinel
// "DoraCitIncident.new" -> creates incident struct
// "DoraCitIncident.classify" -> auto-severity based on criteria
// "DoraCitIncident.report" -> generates notification-ready JSON
```

Severity classification algorithm:
```
CRITICAL: critical function impaired AND (duration >24h OR financial impact >significant threshold)
HIGH:     critical function impaired OR affected_clients >10% OR data_breach >5000
MEDIUM:   affected_clients >1% OR duration >2h OR cross_border
LOW:      all others
```

### Pattern 4: Audit Report Extension

**What:** Extend the existing `tallow audit` CLI command with `--cra`, `--nis2`, `--dora` flags.
**Follows:** Existing audit implementation pattern in main.rs (line 1794+).

```rust
// Extend the Command::Audit enum:
Audit {
    #[arg()] file: PathBuf,
    #[arg(long, default_value = "text")] format: String,
    #[arg(long)] jurisdiction: Option<String>,
    #[arg(long)] cra: bool,        // NEW: CRA compliance report
    #[arg(long)] nis2: bool,       // NEW: NIS2 compliance report
    #[arg(long)] dora: bool,       // NEW: DORA compliance report
}
```

Each flag triggers a specialized report:
- `--cra`: CRA Annex I checklist + SBOM with vulnerabilities + product classification
- `--nis2`: Crypto algorithm inventory + BSI TR-02102 compliance + Art.21 measures
- `--dora`: ICT incident log summary + severity distribution + notification timeline compliance

### Pattern 5: SPDX Output (CRA Requirement)

**What:** Add SPDX 2.3 JSON output alongside existing CycloneDX.
**Why:** CRA references both CycloneDX and SPDX as acceptable SBOM formats.

SPDX 2.3 JSON minimal structure:
```json
{
    "spdxVersion": "SPDX-2.3",
    "dataLicense": "CC0-1.0",
    "SPDXID": "SPDXRef-DOCUMENT",
    "name": "tallow-project-sbom",
    "documentNamespace": "https://tallow-lang.org/spdx/project-name-uuid",
    "creationInfo": {
        "created": "2026-03-17T00:00:00Z",
        "creators": ["Tool: tallow-0.3.0"],
        "licenseListVersion": "3.25"
    },
    "packages": [
        {
            "SPDXID": "SPDXRef-Package-serde-json-1.0.140",
            "name": "serde_json",
            "versionInfo": "1.0.140",
            "downloadLocation": "https://crates.io/crates/serde_json",
            "externalRefs": [{
                "referenceCategory": "PACKAGE-MANAGER",
                "referenceType": "purl",
                "referenceLocator": "pkg:cargo/serde_json@1.0.140"
            }],
            "checksums": [{
                "algorithm": "SHA256",
                "checksumValue": "abc123..."
            }]
        }
    ]
}
```

### Anti-Patterns to Avoid

- **Live NVD API calls in SBOM:** Do NOT fetch vulnerabilities from NVD/OSV at SBOM generation time. Use offline PURL matching or a local cache. Live API calls add latency and network dependency to a build tool. Live vulnerability scanning belongs to Phase 36 (supply chain integrity).
- **Full DORA incident management system:** Tallow provides logging primitives and severity classification. Do NOT build a full incident response workflow -- that's operational tooling, not a language feature.
- **Overcomplicating CRA class enforcement:** `@cra_class` is a declaration with validation. Do NOT try to auto-detect the correct CRA class from code analysis -- the product classification is a business/legal decision.
- **BSI TR-02102 as hard errors by default:** Algorithm deprecation should be WARNINGS, not errors, to avoid breaking existing code. Only `Forbidden` algorithms (MD5) are errors. Provide `[crypto_policy]` tallow.toml override for strictness level.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| SPDX JSON format | Custom SPDX serializer | `serde_json` with SPDX 2.3 schema | SPDX JSON is well-defined, serde_json is sufficient |
| Vulnerability lookup | Custom CVE database | Offline PURL matching table | Live NVD API is out of scope; offline is fast and deterministic |
| Timestamp handling | Custom date parsing | Existing `chrono_stub()` pattern in main.rs | Consistent with current audit timestamp approach |
| BLAKE3 hashing | Custom hash | `blake3` (already in deps) | Already used throughout the codebase |
| JSON report generation | Custom formatter | `serde_json::json!()` macro | Already the standard pattern (see sbom.rs, legal_pass.rs) |

**Key insight:** Phase 30 is primarily a "wiring and reporting" phase -- it connects existing infrastructure (SBOM, crypto inventory, audit framework) to EU regulatory requirements. The heavy lifting (crypto algorithms, SBOM generation, Merkle audit logs) was done in Phases 24 and 29.

## Common Pitfalls

### Pitfall 1: Error Code Range Collision
**What goes wrong:** New E19xx/E20xx codes may collide with existing ranges.
**Why it happens:** The codebase has E01xx through E18xx already allocated.
**How to avoid:** Check STATE.md error code registry. Current allocation: E01xx=legal, E02xx=privacy, E03xx=agent, E04xx=browser/traits, E06xx=agent safety, E07xx=trust, E08xx=constitutions, E09xx=opsec, E10xx=identity, E11xx=sandbox, E12xx=constant-time, E13xx=contracts, E14xx=AI Act, E15xx=ZK, E16xx=enclave, E17xx=HW safety, E18xx=MPC. **E19xx is free for CRA, E20xx is free for NIS2, E21xx is free for DORA.**
**Warning signs:** Test failures showing duplicate error codes.

### Pitfall 2: BSI TR-02102 Table Completeness
**What goes wrong:** Missing algorithm entries cause false negatives (no warning for deprecated algorithms).
**Why it happens:** BSI TR-02102 covers ~50 algorithms across 4 parts; easy to miss some.
**How to avoid:** Map every algorithm dispatched in `crypto.rs` to a BSI status. If an algorithm is not in BSI TR-02102, mark it `Acceptable` with a note. Unknown algorithms should emit W2003 (unclassified algorithm).
**Warning signs:** Crypto code using deprecated algorithms without any compiler warnings.

### Pitfall 3: Audit Flag Interaction
**What goes wrong:** `tallow audit --cra --nis2 --dora` simultaneously may produce garbled output.
**Why it happens:** Each audit mode generates different report sections.
**How to avoid:** When multiple flags are set, generate a combined report with clearly separated sections. When no flag is set, fall back to the existing `@legal` audit behavior.
**Warning signs:** Reports mixing CRA and DORA fields, unclear section boundaries.

### Pitfall 4: SPDX Namespace Uniqueness
**What goes wrong:** SPDX `documentNamespace` must be globally unique per spec. Generating the same namespace for different projects violates the spec.
**Why it happens:** Using a fixed namespace template without project-specific components.
**How to avoid:** Include project name, version, and a UUID or content hash in the namespace: `https://tallow-lang.org/spdx/{project_name}-{version}-{blake3_first8}`
**Warning signs:** SPDX validation tools rejecting the generated SBOM.

### Pitfall 5: DORA Severity Classification Thresholds
**What goes wrong:** Hardcoding severity thresholds that don't match the actual DORA RTS values.
**Why it happens:** DORA delegated RTS (regulatory technical standards) define specific quantitative criteria that evolved during the legislative process.
**How to avoid:** Make severity thresholds configurable via `[dora]` section in tallow.toml. Default to the values in the DORA RTS (Art.18 of Delegated Regulation 2024/1772): >10% clients for major, >2h duration for significant, etc.
**Warning signs:** Severity classifications that don't match auditor expectations.

## Code Examples

### CycloneDX SBOM with Vulnerabilities (CRA Extension)
```rust
// Extend existing generate_cyclonedx() in sbom.rs
fn generate_cyclonedx_cra(
    components: &[SbomComponent],
    vulnerabilities: &[SbomVulnerability],
    project_name: &str,
    project_version: &str,
    cra_class: &str,
) -> serde_json::Value {
    let mut bom = generate_cyclonedx(components, project_name, project_version);

    // Add vulnerabilities array (CycloneDX 1.6)
    let vuln_array: Vec<serde_json::Value> = vulnerabilities.iter().map(|v| {
        serde_json::json!({
            "id": v.id,
            "source": { "name": v.source, "url": v.url },
            "ratings": [{ "severity": v.severity, "method": "CVSSv3" }],
            "affects": [{ "ref": v.component_ref }],
            "analysis": {
                "state": v.vex_status,  // "not_affected", "affected", "under_investigation"
                "justification": v.justification
            }
        })
    }).collect();

    bom["vulnerabilities"] = serde_json::Value::Array(vuln_array);
    bom["metadata"]["properties"] = serde_json::json!([
        { "name": "cra:class", "value": cra_class },
        { "name": "cra:annex_i_compliant", "value": "true" }
    ]);

    bom
}
```

### NIS2 Crypto Policy Validation
```rust
// src/nis2_pass.rs -- scan for crypto algorithm usage
fn check_crypto_call(&mut self, fn_name: &str, args: &[AnnotationArg], span: Span) {
    // Match algorithm names from crypto dispatch args
    for arg in args {
        if let ExprKind::DotIdent(algo) = &arg.value.kind {
            if let Some(policy) = lookup_bsi_policy(algo) {
                match policy.status {
                    BsiStatus::Forbidden => {
                        self.diags.error("E2000",
                            format!("algorithm '{}' is forbidden per BSI TR-02102: {}", algo, policy.note),
                            span);
                    }
                    BsiStatus::Deprecated => {
                        let msg = match policy.recommended_replacement {
                            Some(r) => format!("algorithm '{}' is deprecated per BSI TR-02102; use '{}' instead", algo, r),
                            None => format!("algorithm '{}' is deprecated per BSI TR-02102: {}", algo, policy.note),
                        };
                        self.diags.warning("W2000", msg, span);
                    }
                    _ => {} // Recommended or Acceptable -- no action
                }
            }
        }
    }
}
```

### DORA Incident Struct (Interpreter Sentinel)
```rust
// In interp.rs, handle "DoraCitIncident.new" sentinel
fn dora_incident_new(args: &[Value]) -> Value {
    let description = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => "Unspecified ICT incident".to_string(),
    };

    Value::Struct("DoraCitIncident".into(), vec![
        ("id".into(), Value::String(uuid_v4())),
        ("detection_time".into(), Value::String(iso_now())),
        ("classification_time".into(), Value::Nil),
        ("description".into(), Value::String(description)),
        ("severity".into(), Value::String("unclassified".into())),
        ("affected_clients_pct".into(), Value::Float(0.0)),
        ("duration_hours".into(), Value::Float(0.0)),
        ("financial_impact".into(), Value::Float(0.0)),
        ("data_records_affected".into(), Value::Int(0)),
        ("cross_border".into(), Value::Bool(false)),
        ("critical_function_impaired".into(), Value::Bool(false)),
        ("root_cause".into(), Value::Nil),
        ("recovery_actions".into(), Value::Array(vec![])),
        ("notification_status".into(), Value::String("pending".into())),
    ])
}

// Auto-classification based on DORA RTS criteria
fn dora_classify_severity(incident: &Value) -> String {
    let clients_pct = get_float_field(incident, "affected_clients_pct");
    let duration = get_float_field(incident, "duration_hours");
    let data_records = get_int_field(incident, "data_records_affected");
    let critical = get_bool_field(incident, "critical_function_impaired");
    let cross_border = get_bool_field(incident, "cross_border");

    if critical && (duration > 24.0 || data_records > 100_000) {
        "critical".to_string()
    } else if critical || clients_pct > 10.0 || data_records > 5000 {
        "high".to_string()
    } else if clients_pct > 1.0 || duration > 2.0 || cross_border {
        "medium".to_string()
    } else {
        "low".to_string()
    }
}
```

### SPDX 2.3 JSON Generation
```rust
// In sbom.rs -- new function alongside generate_cyclonedx
pub fn generate_spdx(
    components: &[SbomComponent],
    project_name: &str,
    project_version: &str,
) -> serde_json::Value {
    let timestamp = chrono_stub();
    let namespace_hash = blake3::hash(format!("{project_name}-{project_version}").as_bytes());
    let namespace = format!(
        "https://tallow-lang.org/spdx/{project_name}-{project_version}-{}",
        &hex_encode(&namespace_hash.as_bytes()[..8])
    );

    let packages: Vec<serde_json::Value> = components.iter().enumerate().map(|(i, c)| {
        serde_json::json!({
            "SPDXID": format!("SPDXRef-Package-{}-{}", c.name.replace("/", "-"), i),
            "name": c.name,
            "versionInfo": c.version,
            "downloadLocation": "NOASSERTION",
            "filesAnalyzed": false,
            "externalRefs": [{
                "referenceCategory": "PACKAGE-MANAGER",
                "referenceType": "purl",
                "referenceLocator": c.purl
            }],
            "checksums": if !c.hash_sha256.is_empty() {
                serde_json::json!([{ "algorithm": "SHA256", "checksumValue": c.hash_sha256 }])
            } else {
                serde_json::json!([])
            }
        })
    }).collect();

    serde_json::json!({
        "spdxVersion": "SPDX-2.3",
        "dataLicense": "CC0-1.0",
        "SPDXID": "SPDXRef-DOCUMENT",
        "name": format!("{project_name}-sbom"),
        "documentNamespace": namespace,
        "creationInfo": {
            "created": timestamp,
            "creators": [format!("Tool: tallow-{}", env!("CARGO_PKG_VERSION"))],
            "licenseListVersion": "3.25"
        },
        "packages": packages
    })
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| No SBOM requirement | CRA mandates SBOM for all digital products | CRA entered force Dec 2024, SBOM required by Sep 2026 | Every EU software product needs SBOM |
| GDPR-only crypto rules | NIS2 Art.21 + BSI TR-02102 mandatory crypto policy | NIS2 transposition deadline Oct 2024 | Specific algorithm requirements for essential entities |
| Ad-hoc incident reporting | DORA structured ICT incident classification | DORA application Jan 2025 | Financial entities need typed incident logging |
| CycloneDX-only SBOM | CycloneDX + SPDX dual format | CRA references both formats | SPDX support needed alongside CycloneDX |
| Post-hoc compliance checks | Compile-time regulatory enforcement | Tallow innovation | Violations caught before deployment |

**Regulatory timeline summary:**
- **CRA**: Entry into force Dec 10, 2024. Reporting obligations Sep 11, 2026. Main obligations Dec 11, 2027.
- **NIS2**: Entry into force Jan 16, 2023. Member state transposition deadline Oct 17, 2024.
- **DORA**: Entry into force Jan 16, 2023. Application date Jan 17, 2025.
- **BSI TR-02102**: Last major update 2023; recommends PQC migration timeline aligned with NIST 2030/2035 deadlines.

## Open Questions

1. **Vulnerability database for CRA SBOM**
   - What we know: CRA requires SBOM with known vulnerabilities cross-referenced. OSV and NVD provide PURL-based vulnerability lookup.
   - What's unclear: Should `tallow audit --cra` do live vulnerability checks or use a cached/bundled database?
   - Recommendation: Phase 30 uses a static PURL lookup table (bundled known vulns for common crates). Live NVD/OSV integration is deferred to Phase 36 (supply chain integrity) where `DependencyAudit.check(lockfile)` is defined.

2. **NIS2 scope detection**
   - What we know: NIS2 applies to "essential" and "important" entities. Not every Tallow project is subject to NIS2.
   - What's unclear: Should NIS2 warnings be opt-in (via tallow.toml) or always-on?
   - Recommendation: NIS2 checks are triggered by `[nis2]` section in tallow.toml or `--nis2` audit flag. Not on by default.

3. **DORA financial sector specificity**
   - What we know: DORA applies specifically to financial entities (banks, insurance, payment providers, crypto-asset providers).
   - What's unclear: Should DORA types be in core stdlib or a separate `tallow.dora` module?
   - Recommendation: DORA types live in the interpreter as sentinels (consistent with all other Phase 30+ types). The `tallow audit --dora` report is the CLI entry point. A separate `dora.tl` stdlib stub is optional.

4. **@cra_class scope**
   - What we know: CRA classification applies to the entire product, not individual functions.
   - What's unclear: Should `@cra_class` be a file-level or project-level annotation?
   - Recommendation: Support both. Project-level via `[cra]` in tallow.toml (preferred), function-level via `@cra_class` annotation for marking specific modules in a larger product.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust `#[test]` + cargo test |
| Config file | `Cargo.toml` |
| Quick run command | `cargo test --lib -- cra_pass nis2_pass dora` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test` |

### Phase Requirements -> Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| CRA-01 | `tallow audit --cra` generates SBOM with vulns | unit + integration | `cargo test --lib sbom_cra` | No -- Wave 0 |
| CRA-02 | `@cra_class` annotation validation | unit | `cargo test --lib cra_pass` | No -- Wave 0 |
| CRA-03 | CRA Annex I requirement enforcement | unit | `cargo test --lib cra_pass -- annex_i` | No -- Wave 0 |
| CRA-04 | Vulnerability tracking in SBOM | unit | `cargo test --lib sbom -- vuln` | No -- Wave 0 |
| CRA-05 | CRA compliance report generation | integration | `cargo test --lib -- cra_report` | No -- Wave 0 |
| NIS2-01 | BSI TR-02102 algorithm policy table | unit | `cargo test --lib nis2_pass -- bsi` | No -- Wave 0 |
| NIS2-02 | Deprecated algorithm warnings | unit | `cargo test --lib nis2_pass -- deprecated` | No -- Wave 0 |
| NIS2-03 | NIS2 compliance report | integration | `cargo test --lib -- nis2_report` | No -- Wave 0 |
| DORA-01 | ICT incident logging struct | unit | `cargo test --lib -- dora_incident` | No -- Wave 0 |
| DORA-02 | Severity classification | unit | `cargo test --lib -- dora_classify` | No -- Wave 0 |
| DORA-03 | DORA audit report | integration | `cargo test --lib -- dora_report` | No -- Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test --lib -- cra_pass nis2_pass dora sbom_cra`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `src/cra_pass.rs` -- @cra_class compiler pass + Annex I validation + tests
- [ ] `src/nis2_pass.rs` -- NIS2 crypto policy pass + BSI TR-02102 table + tests
- [ ] `src/sbom.rs` -- extend with SPDX output, vulnerabilities, VEX fields
- [ ] `src/main.rs` -- `--cra`/`--nis2`/`--dora` audit flags + DORA incident sentinels
- [ ] `src/interp.rs` -- DoraCitIncident type sentinels + nis2 crypto policy runtime
- [ ] `stdlib/legal.tl` -- CRA/NIS2/DORA type stubs

## Sources

### Primary (HIGH confidence)
- Existing `src/sbom.rs` -- CycloneDX 1.6 generation already implemented (Phase 24)
- Existing `src/stdlib/crypto.rs` -- 50+ algorithm dispatch arms providing algorithm inventory (Phase 29)
- Existing `src/ai_act_pass.rs` -- proven annotation validation pattern for regulatory passes
- Existing `src/legal_pass.rs` -- @legal annotation system with jurisdiction tracking
- Existing `src/main.rs` -- audit command infrastructure (run_audit function, AuditEntry struct)
- CRA Regulation (EU) 2024/2847 -- published in Official Journal Dec 2024, entered into force Dec 10, 2024
- NIS2 Directive (EU) 2022/2555 -- published Jan 2023, transposition deadline Oct 2024
- DORA Regulation (EU) 2022/2554 -- published Jan 2023, application date Jan 17, 2025

### Secondary (MEDIUM confidence)
- BSI TR-02102-1 (Cryptographic Mechanisms: Recommendations and Key Lengths) -- last major update 2023, well-established algorithm classification
- CycloneDX 1.6 specification -- vulnerability and VEX schema from cyclonedx.org
- SPDX 2.3 specification -- JSON schema for SBOM format
- DORA RTS (Delegated Regulation 2024/1772) -- ICT incident classification criteria and reporting timelines

### Tertiary (LOW confidence)
- Specific DORA RTS quantitative thresholds (exact numbers for client percentages, financial impact tiers) -- these evolved during the legislative process and implementation may vary by financial supervisor. Recommend making thresholds configurable.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- zero new dependencies, all patterns proven in prior phases
- Architecture: HIGH -- follows existing annotation pass pattern (ai_act_pass.rs) and SBOM extension (sbom.rs)
- CRA requirements: HIGH -- CRA Annex I and product classification are well-defined in the published regulation
- NIS2/BSI TR-02102: MEDIUM -- BSI algorithm recommendations are well-known but exact policy mapping to Tallow's algorithm names needs implementation-time verification
- DORA incident classification: MEDIUM -- DORA RTS defines criteria but exact thresholds should be configurable
- Pitfalls: HIGH -- error code allocation, audit flag interaction, and SPDX namespace uniqueness are all well-understood

**Research date:** 2026-03-17
**Valid until:** 2026-04-17 (regulations are finalized, 30-day validity)
