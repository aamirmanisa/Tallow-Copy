---
phase: 16-codegen-stdlib
plan: 01
subsystem: codegen
tags: [llvm, ffi, c-stdlib, math, env, time, codegen-dispatch]

requires:
  - phase: 13-extended-stdlib
    provides: stable stdlib API for math/env/time modules
provides:
  - Unified emit_stdlib_module_call dispatch for compiled binaries
  - Math module codegen (14 functions + 3 constants via C math library + LLVM intrinsics)
  - Env module codegen (get/cwd/home via getenv/_getcwd)
  - Time module codegen (now via C time())
  - emit_stdlib_field_access for module constant resolution (math.pi/e/tau)
affects: [16-02-PLAN, 17-performance]

tech-stack:
  added: []
  patterns: [emit_stdlib_module_call unified dispatch, C library FFI for stdlib, FieldAccess vs MethodCall constant dispatch]

key-files:
  created:
    - tests/fixtures/stdlib_codegen_test.tl
  modified:
    - src/codegen.rs

key-decisions:
  - "Math constants (pi/e/tau) dispatched via FieldAccess path, not MethodCall, since parser generates FieldAccess for property-style access"
  - "C math functions (sin/cos/tan/pow/log/log2/log10) use direct C library calls; abs/floor/ceil/round/sqrt reuse existing LLVM intrinsics"
  - "env.home uses getenv(USERPROFILE) on Windows; env.cwd uses _getcwd (Windows variant)"
  - "time.now returns epoch seconds (matching codegen inline behavior, not stdlib millis)"
  - "Unified dispatch returns Option<LLValue> so unsupported functions fall through gracefully"

patterns-established:
  - "emit_stdlib_module_call: single dispatch point for all stdlib codegen (match on module name)"
  - "emit_math_unary_c / emit_math_unary_intrinsic: DRY helpers for single-arg math functions"
  - "emit_stdlib_field_access: handles module.constant patterns in FieldAccess codegen path"

requirements-completed: [CODEGEN-01, CODEGEN-02]

duration: 7min
completed: 2026-03-05
---

# Phase 16 Plan 01: Unified Stdlib Codegen Dispatch Summary

**Unified stdlib dispatch in LLVM codegen emitting C library calls for math (14 functions + 3 constants), env (get/cwd/home), and time (now)**

## Performance

- **Duration:** 7 min
- **Started:** 2026-03-05T19:52:08Z
- **Completed:** 2026-03-05T19:59:00Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments
- Created unified `emit_stdlib_module_call` dispatch function as the single entry point for all stdlib codegen (CODEGEN-02)
- Implemented 14 math functions + 3 constants covering sin/cos/tan/sqrt/pow/abs/floor/ceil/round/log/log2/log10/min/max/pi/e/tau
- Implemented env.get/cwd/home and time.now via direct C library calls (getenv, _getcwd, time)
- Added 5 integration tests validating IR contains correct call instructions and declarations
- All 3033+ tests pass with 0 failures

## Task Commits

Each task was committed atomically:

1. **Task 1: Add stdlib module dispatch framework + math/env/time codegen** - `dc2d12e` (feat)
2. **Task 2: Add codegen stdlib integration test + fix constant dispatch** - `69109b4` (test)

## Files Created/Modified
- `src/codegen.rs` - Added C math/env/time declarations, emit_stdlib_module_call dispatch, emit_stdlib_field_access for constants, 5 new tests
- `tests/fixtures/stdlib_codegen_test.tl` - Test fixture exercising math/env/time in compiled mode

## Decisions Made
- Math constants (pi/e/tau) require FieldAccess dispatch since `math.pi` parses as field access not method call
- Reused existing LLVM intrinsics (fabs/floor/ceil/round/sqrt) instead of C library equivalents for abs/floor/ceil/round/sqrt
- math.round returns i64 (fptosi after llvm.round) matching interpreter behavior
- env.home hardcodes "USERPROFILE" (Windows); will need platform switch for Linux

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Math constants dispatched via FieldAccess, not MethodCall**
- **Found during:** Task 2
- **Issue:** `math.pi` parses as FieldAccess{object: Ident("math"), field: "pi"}, not as MethodCall, so the dispatch in emit_stdlib_module_call never fires for constants
- **Fix:** Added emit_stdlib_field_access method called from FieldAccess codegen path, removed redundant constant handling from emit_stdlib_math
- **Files modified:** src/codegen.rs
- **Verification:** codegen_stdlib_math_constants test passes
- **Committed in:** 69109b4

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** Necessary fix for constants to work in compiled binaries. No scope creep.

## Issues Encountered
None beyond the FieldAccess dispatch fix documented above.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Stdlib dispatch framework is in place for 16-02 to add fs module codegen via C stdio
- Pattern established: add new modules to emit_stdlib_module_call match + emit_stdlib_field_access if constants exist

---
*Phase: 16-codegen-stdlib*
*Completed: 2026-03-05*
