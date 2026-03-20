# Phase 22: Intelligence Platform - Research

**Researched:** 2026-03-06
**Domain:** OSINT intelligence graphs, IOC enrichment, web archives, network scanning, OPSEC enforcement
**Confidence:** HIGH

## Summary

Phase 22 builds on the OSINT type system from Phase 20 to deliver a full intelligence analyst platform within Tallow's stdlib and compiler. The phase covers seven requirements (OSINT-07 through OSINT-13) spanning: typed intelligence graphs with STIX 2.1 export, multi-source IOC enrichment, Wayback Machine integration, port scanning with compile-time scope enforcement, unified scan database queries, OPSEC profile compartmentalization via a new compiler pass, and structured intelligence report generation.

The implementation follows established patterns: stdlib dispatch/dispatch_method in `src/stdlib/osint.rs` for runtime operations, a new `OpsecPass` compiler pass (following dp_pass.rs/consent_pass.rs patterns) for `@opsec` annotation enforcement, and Value::Struct-based typed results throughout. All external API integrations (VirusTotal, AbuseIPDB, Shodan, Censys, Wayback Machine) use `ureq` (already a dependency) with serde_json for response parsing.

**Primary recommendation:** Split into 4-5 plans: (1) IntelGraph + Admiralty codes + STIX export, (2) IOC enrichment + ScanDB, (3) WebArchive + Scanner with ScanScope, (4) @opsec compiler pass, (5) IntelReport builder with multi-format export.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| OSINT-07 | IntelGraph with Admiralty codes, typed nodes/edges, STIX 2.1 export | STIX 2.1 bundle format documented; Admiralty A-F/1-6 system mapped; graph as adjacency list of Value::Struct |
| OSINT-08 | IOC enrichment across VirusTotal, AbuseIPDB, Shodan | API response schemas documented; unified EnrichmentResult struct design; ureq+serde_json for HTTP |
| OSINT-09 | WebArchive.snapshots/diff via Wayback Machine CDX API | CDX API format documented; timestamp-based queries; diff as string comparison |
| OSINT-10 | Scanner.syn_scan with ScanScope compile-time enforcement | Raw socket scanning impractical on Windows; use connect-scan; ScanScope as struct with CIDR validation |
| OSINT-11 | ScanDB unified Shodan/Censys/FOFA query interface | API response normalization to typed ScanRecord; ureq HTTP with API key auth |
| OSINT-12 | @opsec annotation compiler pass for identity compartmentalization | New OpsecPass following dp_pass.rs pattern; prevents cross-profile resource sharing |
| OSINT-13 | IntelReport.build with confidence scoring, multi-format export | Builder pattern struct; STIX bundle, Markdown, HTML export; Admiralty code aggregation |
</phase_requirements>

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| ureq | 3.x | HTTP client for API calls | Already in Cargo.toml, blocking, simple |
| serde_json | 1.x | JSON serialization for STIX export | Already in Cargo.toml |
| serde | 1.x | Derive serialization | Already in Cargo.toml |
| chrono | (existing) | Timestamps for STIX objects, provenance | Already in use by osint.rs |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| uuid | (existing) | STIX object IDs (bundle--UUID format) | All STIX 2.1 export |
| ipnet | n/a | CIDR range parsing for ScanScope | NOT needed -- use manual parsing |

### No New Dependencies Required
All functionality builds on existing deps (ureq, serde_json, serde, chrono, uuid). CIDR parsing is simple enough to hand-roll (parse "10.0.0.0/24" into base IP + mask). No new crate additions needed.

## Architecture Patterns

### Recommended Module Structure
```
src/stdlib/osint.rs          # Extend existing -- add IntelGraph, IOC, Scanner, WebArchive, IntelReport
src/opsec_pass.rs            # NEW -- @opsec annotation compiler pass
src/main.rs                  # Wire OpsecPass into compilation pipeline
```

All intelligence platform types live in the existing `osint.rs` module since they extend the OSINT type system. The `@opsec` compiler pass is a separate file following the established pattern (dp_pass.rs, consent_pass.rs, erasure_pass.rs).

### Pattern 1: Graph as Value::Struct with Adjacency Lists
**What:** IntelGraph stores nodes as `Vec<Value>` (each a Struct with Admiralty code) and edges as `Vec<Value>` (each a typed relationship). Graph traversal via method dispatch.
**When to use:** All graph operations (add_node, add_edge, neighbors, shortest_path, export_stix).
```rust
// IntelGraph internal representation
Value::Struct {
    name: "IntelGraph",
    fields: vec![
        ("nodes", Value::Array(vec![/* Entity structs */])),
        ("edges", Value::Array(vec![/* Relationship structs */])),
    ],
}

// Each node:
Value::Struct {
    name: "IntelEntity",
    fields: vec![
        ("id", Value::String("indicator--uuid".into())),
        ("type", Value::String("indicator".into())),  // STIX SDO type
        ("name", Value::String("malware-domain.com".into())),
        ("reliability", Value::String("B".into())),    // A-F
        ("credibility", Value::Int(2)),                 // 1-6
        ("properties", Value::Map(vec![...])),
    ],
}
```

### Pattern 2: Compiler Pass for @opsec (Following dp_pass.rs)
**What:** Two-phase pass: (1) collect all `@opsec(profile: "name")` annotations, (2) verify no cross-profile resource sharing in function bodies.
**When to use:** `@opsec` annotation enforcement.
```rust
pub struct OpsecPass<'a> {
    program: &'a Program,
    pub diags: Diagnostics,
    profile_map: HashMap<String, String>,  // fn_name -> profile
}
```

Cross-profile violation detection:
- If function A has `@opsec(profile: "alpha")` and calls function B with `@opsec(profile: "beta")`, emit E0900.
- If function passes a variable from profile "alpha" scope to profile "beta" function, emit E0901.

### Pattern 3: API Integration via ureq with Typed Results
**What:** All external API calls (VT, AbuseIPDB, Shodan, CDX) use ureq GET/POST with serde_json parsing into Value::Struct results.
**When to use:** IOC enrichment, ScanDB queries, WebArchive lookups.
```rust
fn enrich_virustotal(ioc: &str, api_key: &str) -> StdlibResult {
    let url = format!("https://www.virustotal.com/api/v3/ip_addresses/{}", ioc);
    let resp = ureq::get(&url)
        .header("x-apikey", api_key)
        .call()
        .map_err(|e| format!("VT API error: {e}"))?;
    let body: serde_json::Value = resp.body_mut().read_json()
        .map_err(|e| format!("VT parse error: {e}"))?;
    // Convert to Value::Struct
    Ok(vt_response_to_value(&body))
}
```

### Anti-Patterns to Avoid
- **Don't add new Value variants:** Use Value::Struct for all new types (IntelGraph, IntelEntity, ScanRecord, etc.)
- **Don't use async for API calls:** ureq is blocking, matches interpreter's synchronous execution model
- **Don't add new dependencies for CIDR parsing:** Simple string parsing + bit math suffices
- **Don't make Scanner use raw sockets:** Use TCP connect scan (std::net::TcpStream) -- works without privileges on all platforms

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| UUID generation | Manual random hex | uuid crate (already dep) | RFC 4122 compliance |
| HTTP requests | Manual socket TCP | ureq (already dep) | TLS, redirects, headers |
| JSON serialization | Manual string concat | serde_json (already dep) | Escaping, nesting, correctness |
| Timestamp formatting | Manual date formatting | chrono (already dep) | RFC 3339, timezone handling |

**Key insight:** This phase is mostly stdlib functions returning Value::Struct -- the patterns are well-established from Phase 20's osint.rs. The only novel work is the @opsec compiler pass.

## Common Pitfalls

### Pitfall 1: STIX 2.1 ID Format
**What goes wrong:** Using plain UUIDs instead of STIX-formatted IDs (`type--uuid` format).
**Why it happens:** STIX requires IDs like `indicator--a932fcc6-e032-176c-126f-cb970a5a1ade`, not bare UUIDs.
**How to avoid:** Helper function `stix_id(sdo_type: &str) -> String` that formats `"{type}--{uuid}"`.
**Warning signs:** Tests pass but STIX validators reject output.

### Pitfall 2: Admiralty Code Validation
**What goes wrong:** Accepting invalid codes like "G3" or "A7".
**Why it happens:** Reliability is A-F (6 values), credibility is 1-6 (6 values). Easy to mix up ranges.
**How to avoid:** Validate on construction: reliability in ['A','B','C','D','E','F'], credibility in [1,2,3,4,5,6].
**Warning signs:** Invalid confidence codes silently accepted.

### Pitfall 3: ScanScope Enforcement at Compile Time
**What goes wrong:** Trying to validate CIDR ranges at compile time when the range is a runtime variable.
**Why it happens:** Compile-time enforcement sounds like it means static analysis of values.
**How to avoid:** ScanScope is enforced structurally: Scanner.syn_scan requires a `ScanScope` argument which can only be constructed with `ScanScope.authorize(range)`. The compiler checks that `syn_scan` is called with a ScanScope, not a bare string. Runtime validates the CIDR.
**Warning signs:** Overly complex static analysis that doesn't actually prevent misuse.

### Pitfall 4: API Rate Limits and Missing Keys
**What goes wrong:** IOC enrichment fails hard when API key is missing or rate-limited.
**Why it happens:** External APIs require keys and have quotas.
**How to avoid:** Return `Value::Err` with descriptive message when key is missing. Use `env::var("VIRUSTOTAL_API_KEY")` pattern. Never panic.
**Warning signs:** Tests that mock APIs vs tests that hit real APIs.

### Pitfall 5: @opsec Cross-Profile Detection Scope
**What goes wrong:** Only checking direct calls, missing indirect sharing via variables.
**Why it happens:** Variable flow analysis is harder than call graph analysis.
**How to avoid:** Start with call-graph-level enforcement (function A in profile X cannot call function B in profile Y). Variable-level tracking is Phase 2.
**Warning signs:** Complex data flow analysis that delays the phase.

## Code Examples

### STIX 2.1 Bundle JSON Structure
```json
{
  "type": "bundle",
  "id": "bundle--cf20f99b-3ed2-4a9f-b4f1-d660a7fc8241",
  "objects": [
    {
      "type": "indicator",
      "spec_version": "2.1",
      "id": "indicator--a932fcc6-e032-176c-126f-cb970a5a1ade",
      "created": "2026-03-06T12:00:00.000Z",
      "modified": "2026-03-06T12:00:00.000Z",
      "name": "Malicious Domain",
      "pattern": "[domain-name:value = 'evil.example.com']",
      "pattern_type": "stix",
      "valid_from": "2026-03-06T12:00:00Z",
      "indicator_types": ["malicious-activity"],
      "confidence": 85
    },
    {
      "type": "relationship",
      "spec_version": "2.1",
      "id": "relationship--uuid",
      "created": "2026-03-06T12:00:00.000Z",
      "modified": "2026-03-06T12:00:00.000Z",
      "relationship_type": "indicates",
      "source_ref": "indicator--uuid",
      "target_ref": "malware--uuid"
    }
  ]
}
```

### STIX SDO Types (18 total)
attack-pattern, campaign, course-of-action, grouping, identity, indicator, infrastructure, intrusion-set, location, malware, malware-analysis, note, observed-data, opinion, report, threat-actor, tool, vulnerability

### Admiralty Code Implementation
```rust
fn validate_admiralty(reliability: &str, credibility: i128) -> Result<(), String> {
    if !["A", "B", "C", "D", "E", "F"].contains(&reliability) {
        return Err(format!("Invalid reliability '{}': must be A-F", reliability));
    }
    if !(1..=6).contains(&credibility) {
        return Err(format!("Invalid credibility {}: must be 1-6", credibility));
    }
    Ok(())
}
// A1 = confirmed by completely reliable source
// F6 = cannot be judged from untested source
```

### Wayback Machine CDX API
```
GET https://web.archive.org/cdx/search/cdx?url=example.com&output=json&fl=timestamp,original,statuscode,digest&from=20200101&to=20260101
```
Response: JSON array of arrays, first row is field names.
Snapshot URL: `https://web.archive.org/web/{timestamp}/{original_url}`

### VirusTotal v3 API Pattern
```
GET https://www.virustotal.com/api/v3/ip_addresses/{ip}
Header: x-apikey: {key}
```
Response: `{ "data": { "type": "ip_address", "id": "1.2.3.4", "attributes": { "last_analysis_stats": { "malicious": 5, "suspicious": 1, ... } } } }`

### AbuseIPDB v2 API Pattern
```
GET https://api.abuseipdb.com/api/v2/check?ipAddress={ip}&maxAgeInDays=90
Header: Key: {key}, Accept: application/json
```
Response: `{ "data": { "ipAddress": "...", "abuseConfidenceScore": 100, "totalReports": 5, "countryCode": "CN", ... } }`

### TCP Connect Scan (no raw sockets needed)
```rust
use std::net::TcpStream;
use std::time::Duration;

fn connect_scan(ip: &str, port: u16, timeout_ms: u64) -> bool {
    let addr = format!("{}:{}", ip, port);
    TcpStream::connect_timeout(
        &addr.parse().unwrap(),
        Duration::from_millis(timeout_ms)
    ).is_ok()
}
```

### @opsec Compiler Pass Error Codes
```
E0900: Cross-profile function call (fn in profile "alpha" calls fn in profile "beta")
E0901: Cross-profile variable sharing (value from profile "alpha" passed to profile "beta" fn)
E0902: Missing @opsec annotation on function called from opsec-annotated function
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| STIX 1.x (XML) | STIX 2.1 (JSON) | 2021 | JSON-native, simpler tooling |
| Raw sockets for scanning | TCP connect scan | Always available | No privileges needed, cross-platform |
| Manual threat intel | Structured IOC enrichment APIs | 2020+ | VirusTotal v3, AbuseIPDB v2 standardized |
| Ad-hoc OPSEC | Compiler-enforced compartmentalization | Tallow-novel | Prevents human error in identity separation |

## Open Questions

1. **SYN scan vs connect scan**
   - What we know: SYN scan requires raw sockets and elevated privileges. Connect scan works everywhere.
   - What's unclear: Should we support both with a fallback, or only connect scan?
   - Recommendation: Implement connect scan only. Name it `Scanner.scan()` rather than `syn_scan()` since it's not actually SYN scanning. Document that true SYN scanning requires OS-level raw socket support which is out of scope for the interpreter.

2. **API key management**
   - What we know: VT, AbuseIPDB, Shodan all require API keys.
   - What's unclear: Should keys come from env vars, a config file, or function arguments?
   - Recommendation: Accept as function arguments with env var fallback. `ioc.enrich(sources: [.virustotal], api_keys: {"virustotal": env.get("VT_API_KEY")})`.

3. **STIX confidence mapping**
   - What we know: STIX 2.1 has an optional `confidence` field (0-100 integer). Admiralty uses A-F/1-6.
   - What's unclear: Exact mapping from Admiralty to STIX confidence score.
   - Recommendation: Use NATO mapping: A1=100, B2=75, C3=50, D4=25, E5=10, F6=0. Linear interpolation for combinations.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in (#[test]) + cargo test |
| Config file | Cargo.toml [dev-dependencies] |
| Quick run command | `RUST_MIN_STACK=8388608 cargo test osint --lib -- --test-threads=1` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test --lib -- --test-threads=1` |

### Phase Requirements to Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| OSINT-07 | IntelGraph creation, node/edge ops, Admiralty validation, STIX export | unit | `cargo test intel_graph --lib` | No -- Wave 0 |
| OSINT-08 | IOC enrichment with mock API responses | unit | `cargo test ioc_enrich --lib` | No -- Wave 0 |
| OSINT-09 | WebArchive snapshot listing and diff | unit | `cargo test web_archive --lib` | No -- Wave 0 |
| OSINT-10 | Scanner with ScanScope authorization | unit | `cargo test scanner --lib` | No -- Wave 0 |
| OSINT-11 | ScanDB unified query interface | unit | `cargo test scan_db --lib` | No -- Wave 0 |
| OSINT-12 | @opsec compiler pass error detection | unit | `cargo test opsec_pass --lib` | No -- Wave 0 |
| OSINT-13 | IntelReport builder, multi-format export | unit | `cargo test intel_report --lib` | No -- Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test osint --lib -- --test-threads=1`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test --lib -- --test-threads=1`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] Tests in `src/stdlib/osint.rs` -- OSINT-07 through OSINT-11, OSINT-13 unit tests
- [ ] Tests in `src/opsec_pass.rs` -- OSINT-12 compiler pass tests
- [ ] Test fixtures in `tests/fixtures/` -- .tl files exercising @opsec annotation

## Sources

### Primary (HIGH confidence)
- OASIS STIX 2.1 specification and examples -- SDO types, common properties, bundle format, relationship SROs
- Admiralty/NATO 6x6 system -- A-F reliability, 1-6 credibility, well-documented standard
- Wayback Machine CDX API -- official Internet Archive developer documentation
- Phase 20 osint.rs source code -- dispatch/dispatch_method pattern, Value::Struct usage, provenance chains

### Secondary (MEDIUM confidence)
- [VirusTotal API v3](https://docs.virustotal.com/reference/overview) -- response structure for IP/file lookups
- [AbuseIPDB API v2](https://docs.abuseipdb.com/) -- check endpoint response schema
- [Shodan API](https://developer.shodan.io/api) -- host search response fields
- [STIX 2.1 Examples (OASIS)](https://oasis-open.github.io/cti-documentation/stix/examples.html) -- concrete JSON bundles

### Tertiary (LOW confidence)
- Censys/FOFA API schemas -- not verified, implement as stretch goal behind Shodan

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all deps already in Cargo.toml, patterns established by Phase 20
- Architecture: HIGH -- follows exact same dispatch/method pattern as existing osint.rs
- Pitfalls: HIGH -- STIX format well-documented, scanning tradeoffs clear
- @opsec pass: MEDIUM -- novel compiler pass, but follows dp_pass.rs pattern closely

**Research date:** 2026-03-06
**Valid until:** 2026-04-06 (stable domain, STIX 2.1 is final spec)
