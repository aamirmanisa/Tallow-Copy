---
phase: 13-extended-stdlib-modules
plan: 02
subsystem: stdlib
tags: [crypto, blake3, aes-gcm, chacha20, argon2, bcrypt, scrypt, ed25519, x25519, post-quantum]

requires:
  - phase: 11-stdlib-dispatch-infrastructure
    provides: dispatch routing, StdlibResult type
  - phase: 13-01
    provides: stdlib module patterns, rand_core_06 OsRng pattern
provides:
  - Real BLAKE3 and SHA-256 hashing via crypto.hash
  - AES-256-GCM and ChaCha20-Poly1305 authenticated encryption via crypto.encrypt/decrypt
  - Argon2id/bcrypt/scrypt password hashing and verification
  - Ed25519 signing keypair generation, sign, verify
  - X25519 key exchange keypair generation
affects: [13-03-compress-http, 16-codegen-stdlib]

tech-stack:
  added: [blake3 1.8, aes-gcm 0.10, chacha20poly1305 0.10, argon2 0.5, bcrypt 0.16, scrypt 0.11, ed25519-dalek 2.2, x25519-dalek 2.0]
  patterns: [rand_core_06::OsRng for dalek crate RNG compatibility, auto-generate key when empty/missing, PHC-format auto-detect for verify]

key-files:
  created: []
  modified:
    - Cargo.toml
    - src/stdlib/crypto.rs
    - src/stdlib/mod.rs
    - src/interp.rs

key-decisions:
  - "Ed25519/X25519 use rand_core_06::OsRng (not rand 0.9) for dalek crate compatibility"
  - "Empty string key in crypto.encrypt treated as auto-generate (not error)"
  - "Password verify auto-detects algorithm from hash prefix ($argon2/$2b$/$scrypt$)"
  - "crypto.generate_keypair('ml_kem_768') returns informative error pointing to KeyPair.generate()"

patterns-established:
  - "Dalek RNG pattern: use rand_core_06::OsRng for crates depending on rand_core 0.6"
  - "Auto-detect hash format: prefix-based algorithm detection for verify_password"

requirements-completed: [CRYPTO-01, CRYPTO-02, CRYPTO-03, CRYPTO-04, CRYPTO-05, CRYPTO-06, CRYPTO-07, CRYPTO-08]

duration: 19min
completed: 2026-03-05
---

# Phase 13 Plan 02: Crypto Stdlib Summary

**Real crypto operations: BLAKE3/SHA-256 hashing, AES-GCM/ChaCha20 encryption, Argon2/bcrypt/scrypt passwords, Ed25519 signing, X25519 key exchange**

## Performance

- **Duration:** 19 min
- **Started:** 2026-03-05T16:21:13Z
- **Completed:** 2026-03-05T16:40:18Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- 8 crypto functions implemented with real cryptographic operations (not stubs)
- AES-256-GCM and ChaCha20-Poly1305 authenticated encryption with auto-generated keys and nonces
- Three password hashing algorithms (Argon2id default, bcrypt, scrypt) with auto-detect verification
- Ed25519 digital signatures and X25519 key exchange via dalek crates
- 20 total crypto tests (11 unit + 8 integration + 1 ML-KEM backward compat)
- 8 new crate dependencies added to Cargo.toml

## Task Commits

Each task was committed atomically:

1. **Task 1: Add crypto crates and implement all crypto functions** - `0b5bc10` (feat)
2. **Task 2: Integration tests and mod.rs wiring** - `ca474c3` (feat)

## Files Created/Modified
- `Cargo.toml` - Added 8 crypto crate dependencies (blake3, aes-gcm, chacha20poly1305, argon2, bcrypt, scrypt, ed25519-dalek, x25519-dalek)
- `src/stdlib/crypto.rs` - Full crypto module: hash, encrypt, decrypt, hash_password, verify_password, generate_keypair, sign, verify (700+ lines)
- `src/stdlib/mod.rs` - Removed crypto.hash and crypto.encrypt from stub list
- `src/interp.rs` - 8 integration tests for all crypto operations + ML-KEM backward compat

## Decisions Made
- Ed25519/X25519 use `rand_core_06::OsRng` instead of `rand::rng()` because dalek crates depend on rand_core 0.6, not 0.9
- Empty string key in `crypto.encrypt` treated as auto-generate rather than returning hex decode error
- Password verification auto-detects algorithm from hash prefix ($argon2, $2b$, $scrypt$) -- no algo argument needed
- `crypto.generate_keypair("ml_kem_768")` returns descriptive error pointing to `KeyPair.generate()` rather than duplicating ML-KEM implementation

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed rand RNG compatibility for dalek crates**
- **Found during:** Task 1
- **Issue:** ed25519-dalek and x25519-dalek require rand_core 0.6 CryptoRng trait, but `rand::rng()` provides rand_core 0.9
- **Fix:** Used `rand_core_06::OsRng` (already aliased in Cargo.toml for ML-KEM)
- **Files modified:** src/stdlib/crypto.rs
- **Committed in:** 0b5bc10

**2. [Rule 1 - Bug] Fixed empty key string causing hex decode error**
- **Found during:** Task 2
- **Issue:** Passing `""` as key to crypto.encrypt for ChaCha20 algo selection caused "key must be 32 bytes, got 0"
- **Fix:** Added `.filter(|s| !s.is_empty())` to treat empty string as None (auto-generate key)
- **Files modified:** src/stdlib/crypto.rs
- **Committed in:** ca474c3

**3. [Rule 1 - Bug] Fixed ML-KEM backward compat test field name**
- **Found during:** Task 2
- **Issue:** ML-KEM KeyPair uses `.algo` field, not `.algorithm` (different from crypto.generate_keypair struct)
- **Fix:** Changed test to use `kp.algo` matching existing keypair_generate test pattern
- **Files modified:** src/interp.rs
- **Committed in:** ca474c3

---

**Total deviations:** 3 auto-fixed (3 bugs)
**Impact on plan:** All fixes necessary for correctness. No scope creep.

## Issues Encountered
None beyond the auto-fixed deviations above.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- All 8 CRYPTO requirements complete
- Ready for 13-03 (compress + HTTP server)
- 3002 tests passing, 0 failures

---
*Phase: 13-extended-stdlib-modules*
*Completed: 2026-03-05*
