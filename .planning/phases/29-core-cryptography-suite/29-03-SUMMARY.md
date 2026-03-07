---
phase: 29-core-cryptography-suite
plan: 03
subsystem: crypto
tags: [hkdf, aes-kw, hsm, x509, paseto, key-management, pqc]

requires:
  - phase: 29-core-cryptography-suite (plans 01+02)
    provides: "PQC key exchange, symmetric cipher extensions, 32 existing crypto tests"
provides:
  - "HKDF key derivation (real hkdf crate)"
  - "AES Key Wrap/Unwrap with integrity (real aes-kw crate)"
  - "Simulated HSM/PKCS#11 session management"
  - "Simulated X.509 certificate generation and chain verification"
  - "Simulated PASETO v4 local/public token generation and verification"
  - "5 interp.rs sentinels: Hsm.connect, Cert.generate, Cert.verify_chain, Paseto.v4_local, Paseto.v4_public"
affects: [30-advanced-crypto, privacy-crypto, token-auth]

tech-stack:
  added: [hkdf 0.12, aes-kw 0.2]
  patterns: [simulated-crypto-via-blake3, kek-size-dispatch, paseto-format-strings]

key-files:
  created: []
  modified:
    - src/stdlib/crypto.rs
    - src/interp.rs
    - Cargo.toml

key-decisions:
  - "AES-KW uses KEK-size dispatch (16/24/32 bytes) for AES-128/192/256"
  - "HSM simulation uses BLAKE3 domain-separated hashing (consistent with Plan 01/02 PQC simulations)"
  - "PASETO tokens use v4.local./v4.public. prefix format matching real PASETO spec"
  - "Certificate PEM uses BLAKE3-derived base64 body (deterministic for testing)"

patterns-established:
  - "KEK-size dispatch: match kek_bytes.len() { 16 => AES-128, 24 => AES-192, 32 => AES-256 }"
  - "Interp sentinel pattern: dispatch to crypto module via positional.clone()"

requirements-completed: [KINF-01, KINF-02, KINF-03, KINF-04, KINF-05]

duration: 9min
completed: 2026-03-07
---

# Phase 29 Plan 03: Key Infrastructure Summary

**HKDF key derivation + AES Key Wrap (real crates) plus simulated HSM, X.509, and PASETO v4 token infrastructure with 12 new crypto dispatch arms**

## Performance

- **Duration:** 9 min
- **Started:** 2026-03-07T17:41:11Z
- **Completed:** 2026-03-07T17:50:23Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments
- Real HKDF key derivation via hkdf 0.12 crate (RFC 5869 compliant, deterministic output)
- Real AES Key Wrap via aes-kw 0.2 crate with integrity check (128/192/256-bit KEK support)
- Simulated HSM/PKCS#11 with connect/sign/encrypt/list_keys operations
- Simulated X.509 cert generation with PEM format and chain verification
- Simulated PASETO v4 local + public tokens with proper format strings
- 5 interp.rs sentinels for Hsm/Cert/Paseto dispatch
- 44 total crypto tests passing (12 new from Plan 03, 0 regressions)

## Task Commits

Each task was committed atomically:

1. **Task 1: Real HKDF + AES-KW + new deps** - `3690827` (feat)
2. **Task 2: Simulated HSM, X.509, PASETO + interp.rs sentinels** - `8dbe245` (feat)

## Files Created/Modified
- `src/stdlib/crypto.rs` - 12 new dispatch arms: hkdf_derive, key_wrap, key_unwrap, hsm_connect/sign/encrypt/list_keys, cert_generate/verify_chain, paseto_v4_local/public/verify
- `src/interp.rs` - 5 new sentinels: Hsm.connect, Cert.generate, Cert.verify_chain, Paseto.v4_local, Paseto.v4_public
- `Cargo.toml` - Added hkdf 0.12, aes-kw 0.2 (with alloc feature)

## Decisions Made
- AES-KW uses KEK-size dispatch (16/24/32 bytes map to AES-128/192/256) for flexibility
- HSM/Cert/PASETO simulations use BLAKE3 domain-separated hashing (consistent with Plan 01/02 PQC simulation pattern)
- PASETO tokens use v4.local./v4.public. prefix format matching real PASETO v4 spec
- Certificate PEM body is BLAKE3-derived base64 for deterministic test output
- Value::PartialEq not available -- tests use match-based assertions

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed Value comparison in tests**
- **Found during:** Task 2 (HSM/Cert/PASETO tests)
- **Issue:** Value type doesn't implement PartialEq, so assert_eq! with Value variants failed compilation
- **Fix:** Changed all Value comparisons to match-based assertions
- **Files modified:** src/stdlib/crypto.rs (test section)
- **Verification:** All 12 new tests compile and pass
- **Committed in:** 8dbe245 (Task 2 commit)

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** Minimal -- test assertion style adapted to codebase constraints. No scope creep.

## Issues Encountered
None beyond the Value comparison fix above.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Phase 29 (Core Cryptography Suite) is now complete: all 3 plans done
- 44 crypto tests passing covering PQC, symmetric, and key infrastructure
- Ready for Phase 30+ advanced crypto features

---
*Phase: 29-core-cryptography-suite*
*Completed: 2026-03-07*
