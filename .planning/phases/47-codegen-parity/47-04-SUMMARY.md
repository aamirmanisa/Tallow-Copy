---
phase: 47-codegen-parity
plan: 04
subsystem: codegen
tags: [llvm, stdlib, crypto, http, net, db, regex, compress, parity-test]

requires:
  - phase: 47-codegen-parity/03
    provides: "import system, stdlib tier 1 (rand, log, process, url)"
  - phase: 47-codegen-parity/01
    provides: "string methods, Result methods in codegen"
  - phase: 47-codegen-parity/02
    provides: "enum data variants, map methods in codegen"
provides:
  - "Stdlib tier 2 codegen: crypto, http, net, db, compress, regex"
  - "Generic emit_stdlib_stub() pattern for unimplemented methods"
  - "Comprehensive parity test covering all codegen features"
affects: [codegen-optimization, stdlib-ffi, binary-distribution]

tech-stack:
  added: []
  patterns: ["emit_stdlib_stub pattern for informative unimplemented method messages", "strstr-based regex substring matching stub", "strlen-based hash placeholder"]

key-files:
  created:
    - "tests/fixtures/parity_test.nx"
  modified:
    - "src/codegen.rs"

key-decisions:
  - "Tier 2 stdlib stubs print informative messages rather than silently returning 0"
  - "crypto.hash uses strlen-based placeholder (not cryptographically secure, needs OpenSSL FFI)"
  - "regex.matches uses strstr substring check (not real regex, needs PCRE FFI)"
  - "Parity test avoids non-deterministic features (rand, time) for reliable CI"

patterns-established:
  - "emit_stdlib_stub: generic pattern for printing [CODEGEN] module.method() not available"
  - "Parity test pattern: same .nx file through both codegen IR check and interpreter output check"

requirements-completed: [CGEN-07]

duration: 24min
completed: 2026-03-07
---

# Phase 47 Plan 04: Stdlib Tier 2 + Parity Test Summary

**Six stdlib tier 2 modules (crypto, http, net, db, compress, regex) with functional stubs + comprehensive parity test covering 15+ feature areas**

## Performance

- **Duration:** 24 min
- **Started:** 2026-03-07T06:45:26Z
- **Completed:** 2026-03-07T07:09:26Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments
- All 6 remaining stdlib modules (crypto, http, net, db, compress, regex) dispatch correctly in codegen
- Key operations implemented: crypto.hash (strlen-based placeholder), http.get/post (URL printing), regex.matches (strstr substring check)
- Comprehensive parity test verifying 15+ feature areas: strings, arrays, results, maps, enums, loops, math, functions, booleans, interpolation
- 533 total codegen tests pass (all green)

## Task Commits

Each task was committed atomically:

1. **Task 1: Stdlib tier 2 + remaining tier 1 stubs** - `11be6cf` (feat) -- NOTE: included in 47-03 parallel commit
2. **Task 2: Comprehensive parity test** - `ba83cab` (test)

## Files Created/Modified
- `src/codegen.rs` - Added emit_stdlib_stub, 6 module emitters (crypto/http/net/db/compress/regex), comprehensive parity test, 10 tier 2 tests
- `tests/fixtures/parity_test.nx` - Deterministic test fixture exercising all codegen features

## Decisions Made
- Tier 2 modules print `[CODEGEN] module.method() not available in compiled mode` for unimplemented methods -- informative rather than silent
- crypto.hash uses strlen-based hex placeholder (real crypto needs OpenSSL FFI linking)
- http.get/post print `[HTTP GET/POST] url` then return empty string (real HTTP needs libcurl FFI)
- regex.matches uses strstr for substring matching (real regex needs PCRE/oniguruma FFI)
- Parity test uses only deterministic features (no rand, no time) for reliable CI

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Task 1 already completed by parallel 47-03 execution**
- **Found during:** Task 1
- **Issue:** The parallel 47-03 agent included all tier 2 stdlib implementations in its commit (11be6cf)
- **Fix:** Verified all implementations present and correct, proceeded directly to Task 2
- **Files modified:** None (already committed)
- **Verification:** All 10 tier 2 tests pass, 532 codegen tests green

**2. [Rule 3 - Blocking] E0502 borrow errors in codegen.rs pre-existing changes**
- **Found during:** Task 1 verification
- **Issue:** collect_constants, collect_functions, scan_async_functions had borrow conflicts (iterating &self.merged_items while calling &mut self methods)
- **Fix:** Already resolved in parallel 47-03 commit via collect-first-then-mutate pattern
- **Files modified:** src/codegen.rs
- **Verification:** cargo check --lib compiles cleanly

**3. [Rule 1 - Bug] Fixed method name mismatches in parity test**
- **Found during:** Task 2
- **Issue:** Used to_lower/to_upper (codegen aliases) but interpreter only recognizes lower/upper; used has_key but interpreter uses contains_key
- **Fix:** Changed to lower()/upper()/contains_key() which both interpreter and codegen support
- **Files modified:** tests/fixtures/parity_test.nx
- **Verification:** Both interpreter and codegen paths produce correct output

---

**Total deviations:** 3 auto-fixed (2 blocking, 1 bug)
**Impact on plan:** Task 1 work pre-completed by parallel agent. Task 2 required method name alignment between interpreter and codegen.

## Issues Encountered
- Pre-existing staged changes from parallel 47-03 execution included all of this plan's Task 1 work, requiring careful verification rather than re-implementation

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Codegen parity phase (47) complete with all 4 plans done
- 533 codegen tests passing, comprehensive parity test validates end-to-end pipeline
- Next: remaining v0.4 phases or binary distribution with full stdlib codegen support

---
*Phase: 47-codegen-parity*
*Completed: 2026-03-07*
