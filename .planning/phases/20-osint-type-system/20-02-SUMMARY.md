---
phase: 20-osint-type-system
plan: 02
subsystem: osint
tags: [osint, whois, asn, spf, dmarc, hibp, pdf, exif, ooxml, document-metadata, privacy]
dependency_graph:
  requires:
    - phase: 20-01
      provides: Target types, subdomain enum, tech fingerprinting, osint dispatch infrastructure
  provides:
    - DomainIntel.whois with IANA referral and WHOIS field parsing
    - ASNIntel.lookup via ARIN WHOIS for IP-to-ASN resolution
    - EmailIntel with SPF/DMARC/breach intelligence
    - Document metadata extraction (PDF/EXIF/OOXML) with Private PII wrapping
  affects: [interp.rs, stdlib/mod.rs, privacy-pass]
tech_stack:
  added: [lopdf, kamadak-exif, cloudflare-doh]
  patterns: [raw-tcp-whois, dns-over-https-txt, hibp-kanonymity, magic-byte-detection, pii-private-wrapping]
key_files:
  created: []
  modified:
    - src/stdlib/osint.rs
    - src/stdlib/mod.rs
    - src/interp.rs
    - stdlib/osint.nx
    - Cargo.toml
key_decisions:
  - "Replaced whois-rust crate with raw TCP WHOIS queries (simpler, no servers.json dependency)"
  - "WHOIS server discovery via IANA referral with TLD fallback table"
  - "DNS TXT lookups via Cloudflare DNS-over-HTTPS JSON API (no extra resolver deps)"
  - "HIBP breach check uses SHA1 k-anonymity (only 5-char prefix sent, count-only return)"
  - "Document format detection via magic bytes: %PDF, FF D8, 49 49/4D 4D, PK, D0 CF"
  - "GPS DMS-to-decimal conversion with N/S/E/W hemisphere sign handling"
  - "OLE2 format explicitly rejected with helpful error message"
patterns_established:
  - "Raw TCP WHOIS pattern: connect port 43, send query + CRLF, read response"
  - "DNS-over-HTTPS for TXT records: Cloudflare endpoint with application/dns-json accept header"
  - "HIBP k-anonymity: SHA1 hash, 5-char prefix query, suffix match for count"
  - "Document PII wrapping: author/artist/creator/GPS always Value::Private"
requirements_completed: [OSINT-04, OSINT-05, OSINT-06]
duration: 21min
completed: 2026-03-06
---

# Phase 20 Plan 02: OSINT Intelligence and Document Metadata Summary

**Domain/IP/ASN WHOIS intelligence, email SPF/DMARC/breach analysis via k-anonymity, and privacy-safe document metadata extraction for PDF/EXIF/OOXML with automatic PII wrapping.**

## Performance

- **Duration:** 21 min
- **Started:** 2026-03-06T15:05:03Z
- **Completed:** 2026-03-06T15:26:00Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments

- DomainIntel.whois performs raw TCP WHOIS with IANA referral, parses registrar/dates/NS/status
- ASNIntel.lookup queries ARIN WHOIS for IP-to-ASN/org/country/netrange mapping
- EmailIntel with Private-wrapped email, SPF mechanism parsing, DMARC tag parsing, HIBP breach count
- Document metadata extraction from PDF (lopdf), EXIF/GPS (kamadak-exif), OOXML (zip) with PII enforcement
- 32 osint tests total (26 active, 6 ignored network), full suite 3237 passed, 0 failed

## Task Commits

1. **Task 1: Domain/IP/ASN intelligence and email intelligence** - `9d006c3` (feat)
2. **Task 2: Document metadata extraction, test suite, API docs** - `123abe9` (test)

## Files Created/Modified

- `src/stdlib/osint.rs` - Added DomainIntel, ASNIntel, EmailIntel, document metadata + 16 new tests
- `src/stdlib/mod.rs` - Added dispatch routing for DomainIntel/ASNIntel/EmailIntel/DocumentMeta
- `src/interp.rs` - Added sentinels for DomainIntel, ASNIntel, EmailIntel
- `stdlib/osint.nx` - Complete API docs for all 12 OSINT types
- `Cargo.toml` - Removed whois-rust (replaced with raw TCP WHOIS)

## Decisions Made

- Replaced whois-rust crate with raw TCP WHOIS queries -- the crate requires a servers.json config file and has heavy dependencies (trust-dns-client), while raw TCP to port 43 is simpler and more reliable
- WHOIS server discovery uses IANA referral chain with TLD fallback table for common TLDs
- DNS TXT lookups use Cloudflare DNS-over-HTTPS JSON API rather than adding a resolver dependency
- HIBP breach check returns count ONLY via SHA1 k-anonymity (never passwords or breach details)
- Document format detection uses magic byte prefixes for reliable format routing
- OLE2 (.doc/.xls/.ppt) explicitly returns "unsupported format" error with OOXML suggestion

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] whois-rust crate requires servers.json, not simple API**
- **Found during:** Task 1
- **Issue:** Plan specified `WhoIs::from_string(IANA_WHOIS_SERVER)` but no such constant exists; the crate expects a JSON server list string, not a server address
- **Fix:** Implemented raw TCP WHOIS queries (port 43) with IANA referral chain -- simpler, no extra deps, works for both domain and IP lookups
- **Files modified:** src/stdlib/osint.rs, Cargo.toml
- **Verification:** Build succeeds, WHOIS parsing tests pass

**2. [Rule 1 - Bug] i64 vs i128 type mismatch in breach count**
- **Found during:** Task 1
- **Issue:** Value::Int uses i128 but breach count was declared as i64
- **Fix:** Changed count type to i128 to match Value::Int
- **Files modified:** src/stdlib/osint.rs

---

**Total deviations:** 2 auto-fixed (1 blocking, 1 bug)
**Impact on plan:** Both fixes necessary for compilation. Raw TCP WHOIS is actually simpler than the crate-based approach.

## Issues Encountered

None beyond the deviations noted above.

## User Setup Required

None - no external service configuration required. All network-dependent tests are marked `#[ignore]`.

## Next Phase Readiness

- All 6 OSINT requirements (OSINT-01 through OSINT-06) are satisfied
- Phase 20 complete -- OSINT type system fully implemented
- Ready for Phase 21 (Privacy Enforcement) which builds on the Private-wrapped PII types established here

---
*Phase: 20-osint-type-system*
*Completed: 2026-03-06*
