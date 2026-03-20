---
phase: 12-core-stdlib-modules
plan: 04
subsystem: stdlib
tags: [json, serialization, parsing, round-trip]

requires:
  - phase: 11-stdlib-dispatch
    provides: stdlib dispatch infrastructure and json module skeleton
provides:
  - json.to_string serialization for all Value types
  - JSON round-trip (parse -> to_string) verified
  - Typed access on parsed JSON (field access, array indexing) verified
affects: [13-advanced-stdlib, codegen]

tech-stack:
  added: []
  patterns: [privacy-safe serialization with REDACTED output]

key-files:
  created:
    - tests/stdlib_json.rs
  modified:
    - src/stdlib/json.rs
    - src/stdlib/mod.rs

key-decisions:
  - "json.to_string uses local tallow_value_to_json (not interp.rs value_to_json) to avoid cross-module coupling"
  - "Privacy/Secret values serialize as [REDACTED] in json.to_string (stricter than interp.rs which passes Private through)"
  - "NaN/Infinity floats serialize as null per JSON spec"

patterns-established:
  - "Privacy-safe serialization: Private and Secret types always emit [REDACTED] in JSON output"

requirements-completed: [JSON-01, JSON-02, JSON-03]

duration: 6min
completed: 2026-03-05
---

# Phase 12 Plan 04: JSON Module Summary

**json.to_string serialization with privacy-safe output, round-trip verification, and typed access on parsed JSON**

## Performance

- **Duration:** 6 min
- **Started:** 2026-03-05T15:28:36Z
- **Completed:** 2026-03-05T15:34:59Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments
- Implemented json.to_string() handling all Value variants including privacy redaction
- Verified JSON round-trip: map -> json.to_string -> json.parse -> json.to_string preserves data
- Verified typed access (JSON-03): field access on parsed JSON Maps and array indexing both work
- Backward compatibility confirmed: json.stringify and json.encode still function

## Task Commits

Each task was committed atomically:

1. **Task 1: Implement json.to_string and verify JSON typed access** - `735fc38` (feat)
2. **Task 2: Add integration tests for JSON round-trip and typed access** - `cbd1119` (feat)

## Files Created/Modified
- `src/stdlib/json.rs` - json.to_string implementation with tallow_value_to_json helper + 11 unit tests
- `src/stdlib/mod.rs` - Updated stub test to reflect json.to_string implementation
- `tests/stdlib_json.rs` - 11 integration tests covering serialization, round-trip, backward compat, typed access

## Decisions Made
- Implemented local `tallow_value_to_json` in json.rs rather than calling interp.rs `value_to_json` to avoid cross-module coupling and maintain stdlib module independence
- Privacy/Secret types serialize as `"[REDACTED]"` (stricter than interp.rs which passes Private through) -- json.to_string should be privacy-safe by default
- Ok(inner) unwraps to inner value; Err(inner) wraps as `{"error": inner}` -- different from interp.rs which uses `{"Ok": ...}` / `{"Err": ...}`

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Fixed time.rs type_name() compile error**
- **Found during:** Task 2 (integration tests wouldn't compile)
- **Issue:** `src/stdlib/time.rs` called `.type_name()` method on Value which doesn't exist (from 12-03)
- **Fix:** Replaced 3 occurrences of `other.type_name()` with `other.as_string()`
- **Files modified:** src/stdlib/time.rs
- **Verification:** Full test suite passes (3048 tests, 0 failures)
- **Committed in:** cbd1119 (Task 2 commit)

**2. [Rule 1 - Bug] Fixed Tallow string escape in test code**
- **Found during:** Task 2 (integration tests)
- **Issue:** Tallow lexer doesn't support `\"` escape sequences in string literals; test JSON strings with backslash escapes caused lex errors
- **Fix:** Used map literal -> json.to_string -> json.parse round-trip pattern instead of escaped JSON string literals
- **Files modified:** tests/stdlib_json.rs
- **Verification:** All 11 integration tests pass

---

**Total deviations:** 2 auto-fixed (1 blocking, 1 bug)
**Impact on plan:** Both fixes necessary for correctness. No scope creep.

## Issues Encountered
None beyond the auto-fixed deviations.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- JSON module complete (parse, decode, stringify, encode, to_string)
- Ready for Phase 12-05 (remaining stdlib modules)
- Test count: 3048 passing (0 failures)

---
*Phase: 12-core-stdlib-modules*
*Completed: 2026-03-05*
