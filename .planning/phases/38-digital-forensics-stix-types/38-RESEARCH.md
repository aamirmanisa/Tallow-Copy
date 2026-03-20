# Phase 38: Digital Forensics & STIX Types - Research

**Researched:** 2026-03-17
**Domain:** Digital forensics, structured threat intelligence, evidence chain cryptography, forensic artifact parsing
**Confidence:** HIGH

## Summary

Phase 38 adds digital forensics primitives to Tallow: STIX 2.1 first-class types with compile-time schema validation, MITRE ATT&CK technique taxonomy as enum types, an `EvidenceChain<T>` type that produces cryptographically linked records, forensic artifact parsers for EVTX/MFT/Prefetch/PCAP formats, and timeline construction from multiple evidence sources.

The project already has significant infrastructure to build upon. The `merkle_audit.rs` module provides BLAKE3 hash-chained append-only audit logs with Merkle inclusion proofs -- this is the foundation for `EvidenceChain<T>`. The `osint.rs` module already implements STIX 2.1 export from `IntelGraph` entities with proper `type--uuid` ID formatting and Admiralty-to-STIX confidence mapping. The new STIX types extend this by making the 18 SDO types first-class Tallow structs instead of just export format.

**Primary recommendation:** Implement STIX 2.1 types as Value::Struct with compile-time field validation, MITRE ATT&CK as a static enum with 14 tactics and 216 technique entries, EvidenceChain using the existing merkle_audit.rs BLAKE3 hash chain pattern, and forensic parsers as simulated struct-based format decoders (matching the established simulation pattern used throughout Phases 28-30).

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| FORS-01 | `EvidenceChain<T>` type -- cryptographically linked chain of custody with hash-chained evidence records, timestamps, and handler identity | Builds on existing `merkle_audit.rs` BLAKE3 hash chain; use immutable-update pattern (DoraCitIncident) |
| FORS-02 | `MemoryDump.parse(bytes)` -- process memory forensics with string extraction, heap analysis, PE/ELF header detection | Simulated parser returning typed struct with extracted artifacts |
| FORS-03 | `DiskImage.mount(path)` -- forensic disk image mounting with filesystem timeline reconstruction | Simulated mount returning typed struct; timeline uses sorted entries |
| FORS-04 | `FileCarver.scan(image, signatures)` -- signature-based file carving from disk images | Pattern matching on magic bytes (JPEG FFD8, PDF 2550, ZIP 504B) |
| FORS-05 | `NetworkCapture.reconstruct(pcap)` -- PCAP session reconstruction with protocol dissection | Simulated PCAP parser; builds on existing PacketCapture in net.rs |
| FORS-06 | `VolatileData.collect()` -- live system volatile data collection with forensic soundness | Collects process list, connections, open files via std::process::Command |
</phase_requirements>

**Note:** The ROADMAP.md success criteria reference FORS-01 through FORS-06 and additionally require:
- STIX 2.1 types with compile-time schema validation (maps to FORS-01 context + new STIX type system)
- MITRE ATT&CK technique IDs as enum type (new taxonomy type)
- `Timeline.build(sources)` merging evidence sources (FORS-07 in REQUIREMENTS.md)
- Forensic artifact parsers for EVTX, MFT, Prefetch, PCAP (FORS-05/FORS-11 in REQUIREMENTS.md)

## Standard Stack

### Core (Already Available in Cargo.toml)

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| blake3 | 1.8 | Hash chain for EvidenceChain, content hashing | Already used in merkle_audit.rs |
| uuid | 1.x (v4) | STIX 2.1 ID generation (`type--uuid`) | Already used in osint.rs stix_id() |
| serde_json | 1.x | STIX bundle serialization, forensic report output | Already a project dependency |
| chrono | 0.4 | Forensic timestamps (ISO 8601) | Already a project dependency |

### Supporting (No New Dependencies Required)

| Library | Purpose | Why No New Dep |
|---------|---------|----------------|
| std::io | Binary file reading for artifact parsers | Rust stdlib |
| std::process::Command | VolatileData collection (process list, netstat) | Rust stdlib |
| std::collections::BTreeMap | Sorted timeline entries | Rust stdlib |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Simulated EVTX parser | evtx crate (omerbenamram) | Real parsing but large dependency; simulation matches project pattern |
| Simulated MFT parser | mft crate (omerbenamram) | Same tradeoff -- real parsing vs. consistent simulation pattern |
| Real PCAP parsing | pcap crate | Already optional behind `packet-capture` feature flag |

**Decision: No new Cargo dependencies.** All forensic parsers will be simulated using struct-based format decoders, consistent with Phases 28-30 (ZK, enclave, MPC, DORA all use simulation). The project has `blake3`, `uuid`, `serde_json`, and `chrono` already -- that's sufficient.

## Architecture Patterns

### Recommended Project Structure

```
src/
├── stdlib/
│   ├── forensics.rs       # NEW: forensics module (STIX types, ATT&CK enum, EvidenceChain, artifact parsers, Timeline)
│   └── mod.rs             # Add forensics module + dispatch routing
├── interp.rs              # Add __module_ sentinels for forensic types + call_function routing
└── (no new compiler passes -- forensics is runtime, not compile-time)
```

### Pattern 1: Module Sentinel Dispatch (Established Project Pattern)

**What:** Types are registered as `__module_TypeName__` sentinels in interp.rs, routed through stdlib dispatch.
**When to use:** All new forensic types (StixObject, AttackTechnique, EvidenceChain, etc.)
**Example:**
```rust
// In interp.rs variable resolution:
"EvidenceChain" => Ok(Value::String("__module_EvidenceChain__".to_string())),
"StixObject" => Ok(Value::String("__module_StixObject__".to_string())),
"AttackTechnique" => Ok(Value::String("__module_AttackTechnique__".to_string())),
"Timeline" => Ok(Value::String("__module_Timeline__".to_string())),

// In call_function:
"EvidenceChain.new" => { /* create chain */ }
"EvidenceChain.add" => { /* immutable-update: add evidence record */ }
"StixObject.indicator" => { /* create STIX Indicator SDO */ }
```

### Pattern 2: Immutable-Update Struct Pattern (DoraCitIncident / MpcSession)

**What:** Methods return a new struct with updated fields rather than mutating in place.
**When to use:** EvidenceChain (add_record returns new chain), Timeline (add_source returns new timeline).
**Example:**
```rust
// EvidenceChain.add(chain, evidence, handler) -> new chain with appended record
fn evidence_chain_add(chain: Value, evidence: Value, handler: Value) -> StdlibResult {
    let mut records = extract_records(&chain);
    let prev_hash = records.last().map(|r| hash_of(r)).unwrap_or(genesis_hash());
    let new_record = make_record(evidence, handler, prev_hash);
    records.push(new_record);
    Ok(Value::Struct {
        name: "EvidenceChain".to_string(),
        fields: vec![
            ("records".to_string(), Value::Array(records)),
            ("count".to_string(), Value::Int(records.len() as i128)),
            // ... hash chain fields
        ],
    })
}
```

### Pattern 3: STIX 2.1 Type System as Value::Struct with Validation

**What:** Each STIX 2.1 SDO type maps to a Tallow struct with required/optional fields validated at construction.
**When to use:** StixObject.indicator(), StixObject.malware(), etc.
**Example:**
```rust
// StixObject.indicator(name, pattern, pattern_type) -> validated STIX Indicator
fn stix_indicator(args: Vec<Value>) -> StdlibResult {
    let name = require_string(&args, 0, "name")?;
    let pattern = require_string(&args, 1, "pattern")?;
    let pattern_type = require_string(&args, 2, "pattern_type")?;

    // Validate pattern_type is one of: stix, snort, sigma, yara, ...
    validate_pattern_type(&pattern_type)?;

    Ok(Value::Struct {
        name: "StixIndicator".to_string(),
        fields: vec![
            ("type".into(), Value::String("indicator".into())),
            ("spec_version".into(), Value::String("2.1".into())),
            ("id".into(), Value::String(stix_id("indicator"))),
            ("created".into(), Value::String(now_iso8601())),
            ("modified".into(), Value::String(now_iso8601())),
            ("name".into(), Value::String(name)),
            ("pattern".into(), Value::String(pattern)),
            ("pattern_type".into(), Value::String(pattern_type)),
            ("valid_from".into(), Value::String(now_iso8601())),
        ],
    })
}
```

### Pattern 4: Static Enum Taxonomy (MITRE ATT&CK)

**What:** Technique IDs are validated against a static lookup table; tactic/technique/sub-technique hierarchy encoded in data.
**When to use:** AttackTechnique type, mapping detection rules to ATT&CK.
**Example:**
```rust
struct TechniqueEntry {
    id: &'static str,       // "T1059"
    name: &'static str,     // "Command and Scripting Interpreter"
    tactic: &'static str,   // "execution"
    is_subtechnique: bool,
    parent: Option<&'static str>,
}

static TECHNIQUES: &[TechniqueEntry] = &[
    TechniqueEntry { id: "T1059", name: "Command and Scripting Interpreter", tactic: "execution", is_subtechnique: false, parent: None },
    TechniqueEntry { id: "T1059.001", name: "PowerShell", tactic: "execution", is_subtechnique: true, parent: Some("T1059") },
    // ... ~200 most common techniques (not all 691 -- curated set)
];
```

### Anti-Patterns to Avoid

- **Mutable EvidenceChain:** Never mutate chain in place -- immutable-update preserves cryptographic integrity. Each `.add()` returns a NEW chain.
- **Unvalidated STIX IDs:** All STIX IDs must follow `type--uuid` format. Do not allow arbitrary ID strings.
- **Real binary parsing without feature flags:** Do not add heavy parsing dependencies (evtx, mft) without feature gating. Use simulation pattern.
- **Storing secrets in EvidenceChain:** Evidence records may reference private/secret types -- ensure `.redact()` is applied before chain insertion if the data is private-typed.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| BLAKE3 hashing | Custom hash function | `blake3::hash()` | Already in merkle_audit.rs, proven correct |
| UUID generation | Random string IDs | `uuid::Uuid::new_v4()` | Already used in osint.rs STIX export |
| ISO 8601 timestamps | Manual formatting | `chrono::Utc::now().to_rfc3339()` | Handles timezone, nanoseconds correctly |
| Hash chain linking | Custom chain logic | Adapt `merkle_audit.rs` pattern | Already tested with 1000-entry chains |
| JSON serialization | String concatenation | `serde_json::json!()` macro | Already pervasive in project |

## Common Pitfalls

### Pitfall 1: STIX 2.1 ID Format Violations
**What goes wrong:** STIX IDs must be `type--uuid` where type matches the SDO type field exactly.
**Why it happens:** Easy to use wrong type string or skip the double-dash separator.
**How to avoid:** Reuse the existing `stix_id()` function from osint.rs. Validate type string against STIX_SDO_TYPES constant.
**Warning signs:** Tests for ID format should check `starts_with("indicator--")` etc.

### Pitfall 2: EvidenceChain Hash Chain Breaks
**What goes wrong:** If a record is inserted without linking to the previous hash, chain verification fails.
**Why it happens:** Forgetting to pass prev_hash when computing new record hash.
**How to avoid:** Always compute: `new_hash = blake3(data || prev_hash)`. The merkle_audit.rs `hash_entry()` function does this correctly.
**Warning signs:** `verify_chain()` returns false after seemingly correct insertions.

### Pitfall 3: MITRE ATT&CK Tactic ID Confusion
**What goes wrong:** Tactic IDs are NOT sequential (TA0001..TA0014). They jump: TA0001-TA0011, TA0040, TA0042, TA0043.
**Why it happens:** Tactics were added over time. Reconnaissance (TA0043) and Resource Development (TA0042) were added later.
**How to avoid:** Use a static lookup table, not sequential generation.
**Warning signs:** Tests that assume sequential IDs will fail for Reconnaissance and Resource Development.

### Pitfall 4: Forensic Timestamp Ordering
**What goes wrong:** Timeline merging produces incorrect order when mixing timestamp formats or timezones.
**Why it happens:** Different evidence sources use different time formats.
**How to avoid:** Normalize all timestamps to UTC epoch milliseconds before sorting. Use chrono parsing.
**Warning signs:** Timeline entries appear out of order when sources mix UTC and local time.

### Pitfall 5: Large Struct Size in interp.rs
**What goes wrong:** Adding too many dispatch arms to interp.rs call_function causes stack overflow in tests.
**Why it happens:** Known pattern -- large match statements cause deep stack frames.
**How to avoid:** Keep forensics dispatch in `stdlib/forensics.rs`, minimize interp.rs additions to just sentinels and routing. Set `RUST_MIN_STACK=8388608` for tests.
**Warning signs:** Stack overflow in test threads.

## Code Examples

### STIX 2.1 Indicator Creation (Verified Pattern from osint.rs)
```rust
// Existing pattern from src/stdlib/osint.rs:1768-1771
fn stix_id(sdo_type: &str) -> String {
    format!("{sdo_type}--{}", Uuid::new_v4())
}

// New: Create validated STIX 2.1 Indicator SDO
fn stix_indicator(args: Vec<Value>) -> StdlibResult {
    let name = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("StixObject.indicator: name required".into()),
    };
    let pattern = match args.get(1) {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("StixObject.indicator: pattern required".into()),
    };
    let now = chrono::Utc::now().to_rfc3339();
    Ok(Value::Struct {
        name: "StixIndicator".to_string(),
        fields: vec![
            ("type".into(), Value::String("indicator".into())),
            ("spec_version".into(), Value::String("2.1".into())),
            ("id".into(), Value::String(stix_id("indicator"))),
            ("created".into(), Value::String(now.clone())),
            ("modified".into(), Value::String(now)),
            ("name".into(), Value::String(name)),
            ("pattern".into(), Value::String(pattern)),
            ("pattern_type".into(), Value::String("stix".into())),
            ("valid_from".into(), Value::String(chrono::Utc::now().to_rfc3339())),
        ],
    })
}
```

### EvidenceChain Hash Chain (Adapted from merkle_audit.rs)
```rust
// Adapted from src/merkle_audit.rs:43-48
fn hash_evidence_record(data: &[u8], prev_hash: &[u8; 32]) -> [u8; 32] {
    let mut input = Vec::with_capacity(data.len() + 32);
    input.extend_from_slice(data);
    input.extend_from_slice(prev_hash);
    *blake3::hash(&input).as_bytes()
}

// EvidenceChain.add uses immutable-update pattern (like DoraCitIncident.set_field)
fn evidence_chain_add(args: Vec<Value>) -> StdlibResult {
    let chain = match args.first() { /* extract chain struct */ };
    let evidence = match args.get(1) { /* extract evidence value */ };
    let handler = match args.get(2) { /* extract handler string */ };

    let mut records = extract_field_array(&chain, "records");
    let prev_hash = extract_field_string(&chain, "last_hash");

    let evidence_json = serde_json::to_string(&value_to_json(&evidence))
        .unwrap_or_default();
    let hash_bytes = hash_evidence_record(
        evidence_json.as_bytes(),
        &decode_hex_hash(&prev_hash),
    );

    let record = Value::Struct {
        name: "EvidenceRecord".to_string(),
        fields: vec![
            ("timestamp".into(), Value::String(chrono::Utc::now().to_rfc3339())),
            ("evidence".into(), evidence.clone()),
            ("handler".into(), handler.clone()),
            ("prev_hash".into(), Value::String(prev_hash)),
            ("hash".into(), Value::String(hex_encode(&hash_bytes))),
        ],
    };
    records.push(record);

    Ok(Value::Struct {
        name: "EvidenceChain".to_string(),
        fields: vec![
            ("records".into(), Value::Array(records)),
            ("count".into(), Value::Int(records.len() as i128)),
            ("last_hash".into(), Value::String(hex_encode(&hash_bytes))),
            ("genesis_hash".into(), extract_field(&chain, "genesis_hash")),
        ],
    })
}
```

### MITRE ATT&CK Technique Lookup (Static Table)
```rust
// Static technique table (curated representative set)
const ATTACK_TACTICS: &[(&str, &str)] = &[
    ("TA0043", "reconnaissance"),
    ("TA0042", "resource-development"),
    ("TA0001", "initial-access"),
    ("TA0002", "execution"),
    ("TA0003", "persistence"),
    ("TA0004", "privilege-escalation"),
    ("TA0005", "defense-evasion"),
    ("TA0006", "credential-access"),
    ("TA0007", "discovery"),
    ("TA0008", "lateral-movement"),
    ("TA0009", "collection"),
    ("TA0011", "command-and-control"),
    ("TA0010", "exfiltration"),
    ("TA0040", "impact"),
];

fn attack_technique_lookup(technique_id: &str) -> StdlibResult {
    if let Some(entry) = TECHNIQUES.iter().find(|t| t.id == technique_id) {
        Ok(Value::Struct {
            name: "AttackTechnique".to_string(),
            fields: vec![
                ("id".into(), Value::String(entry.id.to_string())),
                ("name".into(), Value::String(entry.name.to_string())),
                ("tactic".into(), Value::String(entry.tactic.to_string())),
                ("is_subtechnique".into(), Value::Bool(entry.is_subtechnique)),
                ("parent".into(), entry.parent.map_or(
                    Value::String("".into()),
                    |p| Value::String(p.to_string()),
                )),
            ],
        })
    } else {
        Err(format!("Unknown ATT&CK technique ID: {technique_id}"))
    }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| STIX 1.x XML | STIX 2.1 JSON | 2021 (OASIS standard) | JSON-native, relationship-first |
| Unstructured ATT&CK references | ATT&CK v18 (Oct 2025) | Ongoing, bi-annual updates | 216 techniques + 475 sub-techniques |
| Manual evidence logging | Hash-chained evidence chains | Industry standard (RFC 3161++) | Tamper-evident, court-admissible |
| Separate forensic tools | Integrated type-safe parsers | Emerging trend (Velociraptor, etc.) | Compile-time format guarantees |

**Current STIX 2.1 SDO count: 18 types** (attack-pattern, campaign, course-of-action, grouping, identity, indicator, infrastructure, intrusion-set, location, malware, malware-analysis, note, observed-data, opinion, report, threat-actor, tool, vulnerability)

**Current STIX 2.1 SRO count: 2 types** (relationship, sighting)

**STIX 2.1 SCO count: 18+ types** (artifact, autonomous-system, directory, domain-name, email-addr, email-message, file, ipv4-addr, ipv6-addr, mac-addr, mutex, network-traffic, process, software, url, user-account, windows-registry-key, x509-certificate)

**MITRE ATT&CK Enterprise (v18, Oct 2025): 14 tactics, 216 techniques, 475 sub-techniques**

## Open Questions

1. **How many ATT&CK techniques to include in static table?**
   - What we know: Full set is 691 entries (216 techniques + 475 sub-techniques). Including all would add ~40KB of static data.
   - What's unclear: Whether users expect the full set or a curated representative set.
   - Recommendation: Include ~100 most commonly referenced techniques covering all 14 tactics. Add `AttackTechnique.custom(id, name, tactic)` for user-defined entries.

2. **Should STIX SCOs (STIX Cyber-observable Objects) be included?**
   - What we know: STIX 2.1 has 18+ SCO types (file, ipv4-addr, process, etc.). Phase 38 requirements mention SDOs specifically.
   - What's unclear: Whether SCO support is expected or deferred.
   - Recommendation: Include 5-6 most common SCOs (file, ipv4-addr, domain-name, url, process) as bonus. SDOs are priority.

3. **Should artifact parsers read real files or only byte arrays?**
   - What we know: Requirements say `ArtifactParser.parse(path, type: .evtx)` (path-based) and `NetworkCapture.reconstruct(pcap)` (data-based).
   - What's unclear: Whether real file I/O is expected or simulated.
   - Recommendation: Accept file path, read bytes via `std::fs::read()`, then parse the byte structure. For simulation, generate representative structs from the path name.

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | Rust `#[test]` (built-in) |
| Config file | None -- standard `cargo test` |
| Quick run command | `cargo test forensics --lib -- --test-threads=1` |
| Full suite command | `cargo test --lib -- --test-threads=1` |

### Phase Requirements -> Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| FORS-01 | EvidenceChain creation + hash linking | unit | `cargo test evidence_chain --lib` | Wave 0 |
| FORS-02 | MemoryDump.parse returns typed struct | unit | `cargo test memory_dump --lib` | Wave 0 |
| FORS-03 | DiskImage.mount returns typed struct | unit | `cargo test disk_image --lib` | Wave 0 |
| FORS-04 | FileCarver.scan magic byte matching | unit | `cargo test file_carver --lib` | Wave 0 |
| FORS-05 | NetworkCapture.reconstruct PCAP parsing | unit | `cargo test network_capture --lib` | Wave 0 |
| FORS-06 | VolatileData.collect system info | unit | `cargo test volatile_data --lib` | Wave 0 |
| SC-1 | STIX 2.1 SDO creation + validation | unit | `cargo test stix --lib` | Wave 0 |
| SC-2 | MITRE ATT&CK technique lookup | unit | `cargo test attack_technique --lib` | Wave 0 |
| SC-3 | EvidenceChain.verify hash chain integrity | unit | `cargo test chain_verify --lib` | Wave 0 |
| SC-4 | Timeline.build sorted merge | unit | `cargo test timeline --lib` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test forensics --lib -- --test-threads=1`
- **Per wave merge:** `cargo test --lib -- --test-threads=1`
- **Phase gate:** Full suite green before verification

### Wave 0 Gaps
- [ ] `src/stdlib/forensics.rs` -- new module covering all forensic types
- [ ] Module registration in `src/stdlib/mod.rs`
- [ ] Sentinel registration in `src/interp.rs`

## Sources

### Primary (HIGH confidence)
- [STIX 2.1 OASIS Standard](https://docs.oasis-open.org/cti/stix/v2.1/os/stix-v2.1-os.html) -- 18 SDO types, 2 SRO types, common properties schema
- [MITRE ATT&CK Enterprise Techniques](https://attack.mitre.org/techniques/enterprise/) -- 216 techniques, 475 sub-techniques, 14 tactics
- [MITRE ATT&CK Enterprise Tactics](https://attack.mitre.org/tactics/enterprise/) -- Complete tactic ID list (TA0001-TA0043)
- Existing codebase: `src/stdlib/osint.rs` (STIX export), `src/merkle_audit.rs` (hash chains), `src/stdlib/net.rs` (PacketCapture)

### Secondary (MEDIUM confidence)
- [evtx Rust crate (omerbenamram)](https://github.com/omerbenamram/evtx) -- Reference for EVTX binary format structure
- [mft Rust crate (omerbenamram)](https://github.com/omerbenamram/mft) -- Reference for MFT entry structure (1024-byte entries, 42-byte header)
- [libevtx EVTX format docs](https://github.com/libyal/libevtx/blob/main/documentation/Windows%20XML%20Event%20Log%20(EVTX).asciidoc) -- Binary XML format details
- [Windows Prefetch format (forensics.wiki)](https://forensics.wiki/windows_prefetch_file_format/) -- MAM header, version 31 for Win11
- [Understanding STIX 2.1 Objects (dogesec)](https://www.dogesec.com/blog/beginners_guide_stix_objects/) -- SDO/SRO/SCO classification

### Tertiary (LOW confidence)
- PCAP global header format (24 bytes: magic 0xA1B2C3D4, version, snaplen, linktype) -- from training data, widely documented
- ATT&CK tactic IDs are non-sequential (TA0043=recon, TA0042=resource-dev added later) -- verified via search but exact ordering needs ATT&CK API validation

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- no new dependencies, all existing crates verified in Cargo.toml
- Architecture: HIGH -- follows established module sentinel + immutable-update patterns from Phases 22/28/30
- STIX 2.1 types: HIGH -- 18 SDOs verified from OASIS standard, existing export code in osint.rs
- MITRE ATT&CK: MEDIUM -- 14 tactics and 216 techniques count verified, but curated subset selection is a judgment call
- Forensic artifact formats: MEDIUM -- format structures well-documented but parsers are simulated, not real binary parsing
- Pitfalls: HIGH -- hash chain breaks, ID format, timestamp ordering are well-understood from existing code

**Research date:** 2026-03-17
**Valid until:** 2026-04-17 (stable domain -- STIX 2.1 and ATT&CK update bi-annually)
