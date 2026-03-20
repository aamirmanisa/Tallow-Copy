# Phase 20: OSINT Type System - Research

**Researched:** 2026-03-06
**Domain:** OSINT intelligence primitives (target types, subdomain enumeration, tech fingerprinting, domain/email/ASN intel, document metadata)
**Confidence:** HIGH

## Summary

Phase 20 adds typed OSINT intelligence primitives to Tallow's interpreter and stdlib. This means a new `src/stdlib/osint.rs` module (following the same dispatch pattern as `net.rs`, `http.rs`, `crypto.rs`) that provides: Target seed types with provenance tracking, subdomain enumeration via CT logs and DNS brute-force, Wappalyzer-style technology fingerprinting, WHOIS/DNS/ASN intelligence queries, email intelligence (SPF/DMARC/breach checking), and document metadata extraction (PDF/Office/EXIF) with `private` type enforcement on PII fields.

All six requirements (OSINT-01 through OSINT-06) are interpreter-level stdlib implementations. The core pattern is: register capitalized type names (Target, DomainIntel, ASNIntel, EmailIntel, TechStack) as `__module_X__` sentinels in the interpreter's Ident handler, route `Type.method()` static calls through `call_function` to `stdlib::osint::dispatch`, and route instance method calls through `stdlib::dispatch_method`. Provenance tracking is implemented as a `provenance` field on all result structs -- an array of provenance entries recording source, timestamp, and parent operation. Privacy enforcement uses `Value::Private` wrapping on PII fields (author names, email addresses, GPS coordinates in EXIF data).

New Rust crate dependencies: `whois-rust` for WHOIS queries, `lopdf` for PDF metadata extraction, `kamadak-exif` for EXIF/GPS parsing. CT log queries use the existing `ureq` HTTP client to hit `crt.sh` API. DNS brute-force uses `hickory-resolver` (already a dependency). SPF/DMARC checking is DNS TXT record parsing (no new deps). Technology fingerprinting is a data-driven signature table matching HTTP headers, HTML meta tags, and script URLs against known patterns (no external deps needed -- pure pattern matching on fetch responses).

**Primary recommendation:** Create `src/stdlib/osint.rs` with ~800-1200 lines following the net.rs dispatch pattern. Register 6 new struct types in `stdlib/mod.rs` dispatch_method. Add 3 new Cargo dependencies (whois-rust, lopdf, kamadak-exif). All provenance tracking is structural (fields on Value::Struct), not a new runtime concept.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| OSINT-01 | `Target.domain()` / `.ip()` / `.email()` / `.org()` -- typed intelligence seed with provenance tracking | New `Target` struct type with `kind`, `value`, `provenance` fields. Static constructors via `__module_Target__` sentinel. Provenance is an array of `{source, timestamp, operation}` structs |
| OSINT-02 | `target.enumerate_subdomains(sources: [.ct_logs, .dns_brute])` -- multi-source subdomain enumeration | CT logs via crt.sh JSON API (ureq GET), DNS brute-force via hickory-resolver with wordlist. Returns array of SubdomainResult structs with source provenance |
| OSINT-03 | `TechStack.detect(url)` -- Wappalyzer-equivalent technology fingerprinting | Data-driven signature table matching HTTP response headers, HTML content patterns, script URLs, meta generator tags. Returns TechStack struct with detected technologies array |
| OSINT-04 | `DomainIntel.whois()`, `.dns_history()`, `ASNIntel.lookup()` -- typed domain/IP/ASN intelligence | whois-rust crate for WHOIS queries. DNS history via multiple DNS record type queries. ASN lookup via WHOIS on IP. All return typed structs with relevant fields |
| OSINT-05 | `EmailIntel.breach_check()`, `.check_spf()`, `.check_dmarc()` -- email intelligence | SPF/DMARC via DNS TXT record parsing (hickory-resolver). Breach check returns count only (privacy-safe) via HIBP-style k-anonymity API. Private type on email addresses |
| OSINT-06 | `bytes.parse_document().metadata` -- PDF/Office/EXIF metadata extraction | lopdf for PDF metadata (Title, Author, Creator, dates). kamadak-exif for EXIF/GPS from images. Office XML via zip crate (already a dep) for docProps/core.xml. PII fields wrapped in Value::Private |
</phase_requirements>

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| whois-rust | 1.5 | WHOIS domain/IP queries | Most maintained Rust WHOIS client, async support, handles WHOIS server routing |
| lopdf | 0.34 | PDF document parsing and metadata extraction | Pure Rust, low-level PDF access to Info dict (Author, Title, dates), no C deps |
| kamadak-exif | 0.5 | EXIF metadata extraction from JPEG/TIFF images | Pure Rust, mature, GPS coordinate extraction, widely used |

### Already Available (no new deps needed)
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| ureq | 3.x | HTTP client for crt.sh API, HIBP API | CT log queries, breach checking |
| hickory-resolver | 0.24 | DNS resolution for brute-force, SPF/DMARC | Subdomain brute-force, TXT record queries |
| zip | 2.x | Office document (OOXML) parsing | Extract docProps/core.xml from .docx/.xlsx/.pptx |
| regex | 1.12 | Pattern matching in tech fingerprinting | Match HTTP headers, HTML content against signatures |
| serde_json | 1.x | Parse crt.sh JSON API responses | CT log query results |
| chrono | 0.4 | Timestamp handling in provenance records | All provenance entries need timestamps |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| whois-rust | Raw TCP to port 43 | whois-rust handles server routing per TLD, referral following -- don't hand-roll |
| lopdf | pdf-extract | pdf-extract is for text extraction; lopdf gives raw metadata dict access which is what we need |
| kamadak-exif | rexiv2 | rexiv2 requires C library (gexiv2); kamadak-exif is pure Rust |
| crt.sh API | Direct CT log queries | crt.sh aggregates all CT logs into searchable PostgreSQL -- no need to query individual logs |

**Installation:**
```bash
cargo add whois-rust@1.5 lopdf@0.34 kamadak-exif@0.5
```

## Architecture Patterns

### Recommended Project Structure
```
src/stdlib/
  mod.rs            # Add "osint" to dispatch router + 6 new struct types in dispatch_method
  osint.rs          # NEW: ~800-1200 lines, all OSINT dispatch
src/interp.rs       # Add 5 module sentinels: Target, DomainIntel, ASNIntel, EmailIntel, TechStack
                    # Add bytes.parse_document() in call_method
stdlib/
  osint.tl          # NEW: API stub file for documentation/LSP
```

### Pattern 1: Module Sentinel + Static Constructor (established pattern)
**What:** Capitalized type names resolve to `__module_TypeName__` sentinels in the interpreter. Method calls on sentinels route through `call_function` to `stdlib::osint::dispatch`.
**When to use:** All static constructors (Target.domain, Target.ip, TechStack.detect, DomainIntel.whois, ASNIntel.lookup, EmailIntel.from).
**Example:**
```rust
// In src/interp.rs ExprKind::Ident handler:
"Target" => Ok(Value::String("__module_Target__".to_string())),
"DomainIntel" => Ok(Value::String("__module_DomainIntel__".to_string())),
"ASNIntel" => Ok(Value::String("__module_ASNIntel__".to_string())),
"EmailIntel" => Ok(Value::String("__module_EmailIntel__".to_string())),
"TechStack" => Ok(Value::String("__module_TechStack__".to_string())),

// This causes Target.domain("example.com") to call:
// call_function("Target.domain", [("example.com")]) -> stdlib::osint::dispatch
```

### Pattern 2: Struct-Based Type with Method Dispatch (established pattern)
**What:** Functions return `Value::Struct { name: "Target", fields: [...] }`. Instance methods dispatch through `stdlib::dispatch_method` -> `osint::dispatch_method`.
**When to use:** All instance methods (target.enumerate_subdomains, emailIntel.check_spf, etc.).
**Example:**
```rust
// In src/stdlib/mod.rs dispatch_method:
"Target" => osint::dispatch_method(object, method, args),
"DomainIntel" => osint::dispatch_method(object, method, args),
"ASNIntel" => osint::dispatch_method(object, method, args),
"EmailIntel" => osint::dispatch_method(object, method, args),
"TechStack" => osint::dispatch_method(object, method, args),
"DocumentMeta" => osint::dispatch_method(object, method, args),
```

### Pattern 3: Provenance Tracking via Structural Fields
**What:** Every OSINT result struct carries a `provenance` field -- an array of `Value::Struct { name: "Provenance", fields: [source, timestamp, operation, parent_id] }` entries. When a derived operation occurs (e.g., target.enumerate_subdomains), the result includes the parent's provenance plus the new entry.
**When to use:** All OSINT types.
**Example:**
```rust
fn make_provenance(source: &str, operation: &str) -> Value {
    Value::Struct {
        name: "Provenance".to_string(),
        fields: vec![
            ("source".to_string(), Value::String(source.to_string())),
            ("operation".to_string(), Value::String(operation.to_string())),
            ("timestamp".to_string(), Value::String(chrono::Utc::now().to_rfc3339())),
        ],
    }
}
```

### Pattern 4: Privacy Enforcement on PII Fields
**What:** Fields containing PII (author names, email addresses, GPS coordinates) are wrapped in `Value::Private(Box::new(...))`. This triggers the existing privacy pass enforcement -- cannot print/log without `.redact()`.
**When to use:** OSINT-05 (email addresses), OSINT-06 (document metadata author, GPS coords).
**Example:**
```rust
// PDF metadata with privacy enforcement
Value::Struct {
    name: "DocumentMeta".to_string(),
    fields: vec![
        ("title".to_string(), Value::String(title)),
        ("author".to_string(), Value::Private(Box::new(Value::String(author)))),  // PII!
        ("creator".to_string(), Value::String(creator)),
        ("gps".to_string(), Value::Private(Box::new(gps_value))),  // PII!
    ],
}
```

### Anti-Patterns to Avoid
- **Don't create new Value variants:** Use `Value::Struct` with named fields for all OSINT types. No new enum variants on Value.
- **Don't make network calls synchronous:** Use `block_on_async` pattern from net.rs for all network operations (crt.sh queries, WHOIS lookups, DNS resolution).
- **Don't store raw breach data:** OSINT-05 specifically says "count only, no passwords" -- breach_check returns only the count of breaches, never leaked data.
- **Don't forget provenance chaining:** When a derived operation runs on a Target, the result must carry the parent Target's provenance plus the new entry.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| WHOIS protocol | Raw TCP socket to port 43 | whois-rust crate | WHOIS has complex referral chains, TLD-specific servers, response parsing quirks |
| PDF metadata | Custom PDF parser | lopdf crate | PDF is a complex binary format with cross-reference tables, streams, encryption |
| EXIF parsing | Byte-level TIFF/EXIF parser | kamadak-exif | EXIF has nested IFDs, maker notes, GPS coordinate encoding (DMS to decimal) |
| CT log aggregation | Query individual CT logs | crt.sh JSON API | crt.sh already aggregates all CT logs, deduplicates, provides search API |
| SPF record parsing | Regex on TXT records | Structured parser | SPF has `include:`, `redirect=`, `ip4:`, `ip6:`, `a:`, `mx:` mechanisms with qualifiers |
| Technology detection | Simple header matching | Signature table with categories | Wappalyzer-style detection needs multi-vector matching (headers + HTML + scripts + cookies) |

**Key insight:** OSINT operations deal with messy real-world protocols (WHOIS, PDF, EXIF, DNS TXT). Each has decades of quirks and edge cases. Use battle-tested parsers for the binary/protocol parts; build the Tallow type system integration yourself.

## Common Pitfalls

### Pitfall 1: WHOIS Rate Limiting
**What goes wrong:** WHOIS servers rate-limit aggressively (some at 1 query/second, others ban after 10 queries).
**Why it happens:** No standard rate limit headers; each registrar has different policies.
**How to avoid:** Add a default delay between WHOIS queries. Document that production use needs paid WHOIS API access. The interpreter implementation should include a basic rate limiter.
**Warning signs:** "Connection refused" or "Query rate limit exceeded" responses.

### Pitfall 2: crt.sh API Reliability
**What goes wrong:** crt.sh can be slow (5-30 second responses) or temporarily unavailable.
**Why it happens:** Free public service with high load from security researchers worldwide.
**How to avoid:** Set generous timeouts (30s), handle errors gracefully returning partial results, cache responses when possible.
**Warning signs:** Timeout errors, 502/503 responses.

### Pitfall 3: PDF Metadata Encoding
**What goes wrong:** PDF metadata strings can be in PDFDocEncoding, UTF-16BE with BOM, or UTF-8. Raw bytes look like garbage.
**Why it happens:** PDF spec evolved over decades; older PDFs use PDFDocEncoding, newer use UTF-16BE.
**How to avoid:** lopdf handles most encoding; add fallback for PDFDocEncoding to UTF-8 conversion.
**Warning signs:** Garbled author names, question marks in titles.

### Pitfall 4: GPS Coordinate Format
**What goes wrong:** EXIF stores GPS as degrees/minutes/seconds (DMS) rationals, not decimal degrees. Returning raw DMS is useless for consumers.
**Why it happens:** EXIF spec uses rational number arrays for GPS coordinates.
**How to avoid:** Convert DMS to decimal degrees in the extraction function. kamadak-exif provides this.
**Warning signs:** GPS values like `[51, 30, 26]` instead of `51.507222`.

### Pitfall 5: Office Document Format Detection
**What goes wrong:** Treating all Office documents the same. Modern .docx/.xlsx/.pptx are ZIP-based OOXML, but .doc/.xls/.ppt are OLE2 compound binary.
**Why it happens:** Two completely different formats sharing similar file extensions.
**How to avoid:** Check magic bytes first. ZIP signature (PK\x03\x04) = OOXML, D0 CF 11 E0 = OLE2. Only implement OOXML extraction initially (modern format), return "unsupported format" for OLE2.
**Warning signs:** Panic on .doc files, missing metadata on .xlsx files.

### Pitfall 6: SPF/DMARC Recursive Lookups
**What goes wrong:** SPF records can include other domains (`include:_spf.google.com`), creating a tree of lookups. Naive implementation follows infinite loops.
**Why it happens:** SPF allows up to 10 DNS lookups via includes/redirects.
**How to avoid:** Cap recursive lookups at 10 (per RFC 7208). Track visited domains to prevent loops.
**Warning signs:** Stack overflow or infinite DNS resolution.

## Code Examples

### Target Seed Creation (OSINT-01)
```rust
// In src/stdlib/osint.rs
fn target_domain(args: Vec<Value>) -> StdlibResult {
    let domain = args.first()
        .map(|v| v.as_string())
        .ok_or("Target.domain requires a domain string argument")?;

    let provenance = make_provenance("user_input", "Target.domain");

    Ok(Value::Struct {
        name: "Target".to_string(),
        fields: vec![
            ("kind".to_string(), Value::String("domain".to_string())),
            ("value".to_string(), Value::String(domain)),
            ("provenance".to_string(), Value::Array(vec![provenance])),
        ],
    })
}
```

### Subdomain Enumeration via crt.sh (OSINT-02)
```rust
// CT log query using existing ureq
fn enumerate_ct_logs(domain: &str) -> Result<Vec<String>, String> {
    let url = format!("https://crt.sh/?q=%.{domain}&output=json");
    let resp = ureq::get(&url)
        .timeout(std::time::Duration::from_secs(30))
        .call()
        .map_err(|e| format!("crt.sh query failed: {e}"))?;

    let body = resp.into_body().read_to_string()
        .map_err(|e| format!("failed to read crt.sh response: {e}"))?;
    let entries: Vec<serde_json::Value> = serde_json::from_str(&body)
        .map_err(|e| format!("failed to parse crt.sh JSON: {e}"))?;

    let mut subdomains: std::collections::HashSet<String> = std::collections::HashSet::new();
    for entry in &entries {
        if let Some(name) = entry.get("name_value").and_then(|v| v.as_str()) {
            for line in name.lines() {
                subdomains.insert(line.trim().to_lowercase());
            }
        }
    }
    Ok(subdomains.into_iter().collect())
}
```

### Technology Fingerprinting Signature Table (OSINT-03)
```rust
struct TechSignature {
    name: &'static str,
    category: &'static str,
    headers: &'static [(&'static str, &'static str)],  // (header_name, regex_pattern)
    html_patterns: &'static [&'static str],             // regex in HTML body
    script_patterns: &'static [&'static str],           // regex in script src URLs
    meta_generators: &'static [&'static str],           // meta generator content
}

static TECH_SIGNATURES: &[TechSignature] = &[
    TechSignature {
        name: "Nginx",
        category: "web_server",
        headers: &[("server", r"nginx(?:/([0-9.]+))?")],
        html_patterns: &[],
        script_patterns: &[],
        meta_generators: &[],
    },
    TechSignature {
        name: "WordPress",
        category: "cms",
        headers: &[],
        html_patterns: &[r"wp-content/", r"wp-includes/"],
        script_patterns: &[r"wp-includes/js/"],
        meta_generators: &[r"WordPress\s*([0-9.]+)?"],
    },
    // ... 30-50 common technology signatures
];
```

### PDF Metadata Extraction (OSINT-06)
```rust
fn extract_pdf_metadata(bytes: &[u8]) -> StdlibResult {
    let doc = lopdf::Document::load_mem(bytes)
        .map_err(|e| format!("failed to parse PDF: {e}"))?;

    let mut fields = vec![];

    // PDF Info dictionary contains metadata
    if let Some(info_ref) = doc.trailer.get(b"Info").ok() {
        if let Ok(info) = doc.get_dictionary(info_ref.as_reference().unwrap()) {
            for (key_name, field_name, is_pii) in &[
                (b"Title", "title", false),
                (b"Author", "author", true),      // PII!
                (b"Subject", "subject", false),
                (b"Creator", "creator", false),
                (b"Producer", "producer", false),
                (b"CreationDate", "created", false),
                (b"ModDate", "modified", false),
            ] {
                if let Ok(val) = info.get(*key_name) {
                    let s = pdf_object_to_string(val);
                    let value = if *is_pii {
                        Value::Private(Box::new(Value::String(s)))
                    } else {
                        Value::String(s)
                    };
                    fields.push((field_name.to_string(), value));
                }
            }
        }
    }

    Ok(Value::Struct {
        name: "DocumentMeta".to_string(),
        fields,
    })
}
```

### EXIF GPS Extraction (OSINT-06)
```rust
fn extract_exif_metadata(bytes: &[u8]) -> StdlibResult {
    let reader = exif::Reader::new();
    let exif_data = reader.read_raw(bytes.to_vec())
        .map_err(|e| format!("failed to parse EXIF: {e}"))?;

    let mut fields = vec![];

    // Standard metadata
    for (tag, field_name, is_pii) in &[
        (exif::Tag::Make, "camera_make", false),
        (exif::Tag::Model, "camera_model", false),
        (exif::Tag::DateTime, "datetime", false),
        (exif::Tag::Software, "software", false),
        (exif::Tag::Artist, "artist", true),           // PII!
        (exif::Tag::Copyright, "copyright", false),
    ] {
        if let Some(field) = exif_data.get_field(*tag, exif::In::PRIMARY) {
            let s = field.display_value().to_string();
            let value = if *is_pii {
                Value::Private(Box::new(Value::String(s)))
            } else {
                Value::String(s)
            };
            fields.push((field_name.to_string(), value));
        }
    }

    // GPS coordinates -- always PII (reveals location)
    if let (Some(lat), Some(lon)) = (
        exif_data.get_field(exif::Tag::GPSLatitude, exif::In::PRIMARY),
        exif_data.get_field(exif::Tag::GPSLongitude, exif::In::PRIMARY),
    ) {
        // Convert DMS rationals to decimal degrees
        let lat_dec = dms_to_decimal(lat);
        let lon_dec = dms_to_decimal(lon);
        fields.push(("gps".to_string(), Value::Private(Box::new(
            Value::Struct {
                name: "GpsCoord".to_string(),
                fields: vec![
                    ("latitude".to_string(), Value::Float(lat_dec)),
                    ("longitude".to_string(), Value::Float(lon_dec)),
                ],
            }
        ))));
    }

    Ok(Value::Struct {
        name: "DocumentMeta".to_string(),
        fields,
    })
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Raw WHOIS TCP | RDAP (RFC 7480-7484) | 2015-2024 | RDAP is structured JSON; WHOIS is free-text. Use WHOIS for now (broader coverage), RDAP later |
| Manual CT log queries | crt.sh aggregation API | 2016+ | No need to query individual CT logs; crt.sh provides unified search |
| Wappalyzer browser extension | Wappalyzer open-source fingerprint DB | Ongoing | The fingerprint database is the real asset; detection algorithm is simple pattern matching |
| .doc OLE2 format | .docx OOXML (ZIP) format | Office 2007+ | Modern Office documents are ZIP archives with XML inside; much easier to parse |

**Deprecated/outdated:**
- WHOIS protocol (RFC 3912) is being superseded by RDAP, but WHOIS still has broader server coverage. Support both eventually, start with WHOIS.
- Python-based OSINT tools (Sublist3r, theHarvester) are the dominant ecosystem -- Tallow provides typed alternatives with provenance tracking that these tools lack.

## Open Questions

1. **Breach Check API Source**
   - What we know: Have I Been Pwned (HIBP) offers a k-anonymity API (send first 5 chars of SHA1 hash, get matches). Free for individual use.
   - What's unclear: HIBP API v3 requires an API key for production use ($3.50/month). Should we hardcode HIBP or make it configurable?
   - Recommendation: Default to HIBP k-anonymity API (free, no key needed for hash prefix queries). Make the endpoint configurable for self-hosted alternatives. Return count only, never passwords.

2. **Technology Fingerprint Database Size**
   - What we know: Wappalyzer has 2,000+ technology signatures. Building all of them is impractical for Phase 20.
   - What's unclear: How many signatures to ship initially?
   - Recommendation: Start with ~40-50 of the most common technologies (Nginx, Apache, WordPress, React, jQuery, PHP, etc.) covering web servers, CMS, JS frameworks, programming languages. Make the signature format extensible for future additions.

3. **DNS Brute-Force Wordlist**
   - What we know: Subdomain brute-force needs a wordlist. Common lists range from 100 to 100K+ entries.
   - What's unclear: Should we embed a wordlist or require user-provided?
   - Recommendation: Embed a small default wordlist (~500 common subdomains: www, mail, ftp, api, dev, staging, etc.) and allow user-provided wordlist via optional parameter.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in (`#[test]`) + integration tests |
| Config file | Cargo.toml `[dev-dependencies]` |
| Quick run command | `cargo test osint -- --test-threads=1` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test` |

### Phase Requirements to Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| OSINT-01 | Target.domain/ip/email/org creates typed struct with provenance | unit | `cargo test stdlib_osint::test_target_constructors -x` | Wave 0 |
| OSINT-02 | enumerate_subdomains returns typed results (mock crt.sh) | unit | `cargo test stdlib_osint::test_subdomain_enum -x` | Wave 0 |
| OSINT-03 | TechStack.detect identifies technologies from headers/HTML | unit | `cargo test stdlib_osint::test_techstack_detect -x` | Wave 0 |
| OSINT-04 | DomainIntel.whois returns typed WHOIS data | unit | `cargo test stdlib_osint::test_domain_intel -x` | Wave 0 |
| OSINT-05 | EmailIntel SPF/DMARC parsing, breach count-only | unit | `cargo test stdlib_osint::test_email_intel -x` | Wave 0 |
| OSINT-06 | parse_document extracts PDF/EXIF metadata with Private wrapping | unit | `cargo test stdlib_osint::test_document_meta -x` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test osint`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `tests/stdlib_osint.rs` -- integration tests for all 6 OSINT requirements
- [ ] `src/stdlib/osint.rs` -- new module (does not exist yet)
- [ ] `stdlib/osint.tl` -- API stub file for documentation

## Sources

### Primary (HIGH confidence)
- Tallow codebase: `src/stdlib/net.rs` (1130 lines) -- established dispatch pattern for struct-based types
- Tallow codebase: `src/stdlib/mod.rs` -- central dispatch router pattern
- Tallow codebase: `src/interp.rs` -- module sentinel pattern (`__module_X__`), Value::Private wrapping

### Secondary (MEDIUM confidence)
- [whois-rust crate](https://crates.io/crates/whois-rust) -- WHOIS client library, v1.5, async support
- [lopdf crate](https://crates.io/crates/lopdf) -- PDF manipulation, v0.34, Info dictionary access
- [kamadak-exif crate](https://crates.io/crates/kamadak-exif) -- EXIF parsing, v0.5, GPS coordinate extraction
- [crt.sh](https://crt.sh/) -- Certificate Transparency log aggregator with JSON API
- [Wappalyzer fingerprints.go](https://github.com/projectdiscovery/wappalyzergo/blob/main/fingerprints.go) -- Reference implementation for tech fingerprinting signature format

### Tertiary (LOW confidence)
- HIBP k-anonymity API specifics -- need to verify current rate limits and API key requirements for hash prefix queries

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all crates verified on crates.io, mature and maintained
- Architecture: HIGH -- follows established Tallow patterns exactly (net.rs, http.rs precedent)
- Pitfalls: HIGH -- based on real-world OSINT tool experience and protocol quirks
- Provenance tracking: MEDIUM -- design is sound but implementation details need validation during development

**Research date:** 2026-03-06
**Valid until:** 2026-04-06 (30 days -- stable domain, no fast-moving dependencies)
