---
phase: 20-osint-type-system
plan: 01
subsystem: osint
tags: [osint, target, subdomain, fingerprint, provenance]
dependency_graph:
  requires: [stdlib-dispatch, interp-sentinels]
  provides: [osint-dispatch, target-types, subdomain-enum, tech-fingerprint]
  affects: [interp.rs, stdlib/mod.rs]
tech_stack:
  added: [whois-rust, lopdf, kamadak-exif]
  patterns: [provenance-tracking, pii-private-wrapping, signature-matching]
key_files:
  created:
    - src/stdlib/osint.rs
    - stdlib/osint.nx
  modified:
    - Cargo.toml
    - Cargo.lock
    - src/stdlib/mod.rs
    - src/interp.rs
decisions:
  - Used ureq Agent pattern with timeout_global for HTTP calls (matches existing http.rs pattern)
  - Embedded ~200 subdomain wordlist directly in source (no external file dependency)
  - CT log failure is non-fatal (continues to DNS brute on error)
  - TechStack signature matching uses multi-signal confidence scoring (high/medium/low)
  - Email targets wrapped in Value::Private for automatic PII protection
metrics:
  duration: 12m
  completed: "2026-03-06T14:54:00Z"
  tests_added: 13
  tests_passing: 3221
  tests_ignored: 12
requirements:
  - OSINT-01
  - OSINT-02
  - OSINT-03
---

# Phase 20 Plan 01: OSINT Type System Foundation Summary

OSINT intelligence seed types with provenance tracking, subdomain enumeration via CT logs and DNS brute-force, and Wappalyzer-style technology fingerprinting with ~50 signatures.

## Tasks Completed

| Task | Name | Commit | Status |
|------|------|--------|--------|
| 1 | Cargo deps, osint.rs skeleton, dispatch wiring | 5392ea8 | Done |
| 2 | Subdomain enumeration, tech fingerprinting, tests | 5392ea8 | Done |

## What Was Built

### Target Constructors (OSINT-01)
- `Target.domain("example.com")` -- creates typed struct with kind="domain", value, provenance
- `Target.ip("1.2.3.4")` -- kind="ip" with provenance
- `Target.email("user@ex.com")` -- kind="email", value wrapped in `Value::Private` for PII
- `Target.org("Acme Corp")` -- kind="org" with provenance
- All constructors produce `Value::Struct { name: "Target", fields: [...] }` with automatic provenance tracking

### Subdomain Enumeration (OSINT-02)
- `target.enumerate_subdomains()` method on domain targets
- CT log source: queries `crt.sh/?q=%.domain&output=json`, deduplicates, sorts
- DNS brute-force: ~200 common prefixes (www, mail, api, admin, cdn, staging, etc.) resolved via `std::net::ToSocketAddrs`
- Returns `[]SubdomainResult` with source ("ct_logs" or "dns_brute") and chained provenance
- CT log failure is non-fatal -- gracefully falls back to DNS brute only

### Technology Fingerprinting (OSINT-03)
- `TechStack.detect(url)` fetches URL and matches against 50 technology signatures
- Signature categories: web-server, cdn, cms, js-framework, js-library, language, analytics, css-framework, font-service, security, payment, monitoring, build-tool
- Multi-signal matching: HTTP headers, HTML body patterns, meta generator tags
- Confidence scoring: high (all signals match), medium (50%+ match), low (any match)
- Returns `TechStack` struct with url, technologies array, provenance

### Infrastructure
- Module sentinels: `Target` and `TechStack` registered as capitalized namespace sentinels in interp.rs
- Lowercase `osint` module namespace also registered
- Dispatch routing in stdlib/mod.rs for both static calls and method calls
- Provenance helpers: `make_provenance(source, operation)` and `chain_provenance(existing, source, operation)`

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] ureq v3 API differences**
- **Found during:** Task 1
- **Issue:** ureq v3 removed `ureq::get().timeout()` convenience method; headers API uses `http::Response` types
- **Fix:** Used `Agent::config_builder().timeout_global()` pattern matching existing http.rs code; headers via `.headers().iter()` with `name.as_str()` and `value.to_str()`
- **Files modified:** src/stdlib/osint.rs

**2. [Rule 3 - Blocking] `gen` is reserved keyword in Rust 2024 edition**
- **Found during:** Task 1
- **Issue:** Variable name `gen` in meta generator loop collides with Rust 2024 reserved keyword
- **Fix:** Renamed to `meta_gen`
- **Files modified:** src/stdlib/osint.rs

**3. [Rule 1 - Bug] Value enum lacks PartialEq**
- **Found during:** Task 2 (tests)
- **Issue:** `assert_eq!` on Value types fails compilation since Value doesn't derive PartialEq
- **Fix:** Used `matches!()` macro with guard patterns instead of `assert_eq!` for Value comparisons
- **Files modified:** src/stdlib/osint.rs (tests only)

## Test Results

- 13 new tests added (10 active, 3 ignored network tests)
- Full suite: 3,221 passed, 0 failed, 12 ignored
- No regressions

## Self-Check: PASSED

- src/stdlib/osint.rs: FOUND
- stdlib/osint.nx: FOUND
- Commit 5392ea8: FOUND
