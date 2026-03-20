---
phase: 11-stdlib-dispatch-infrastructure
plan: 02
subsystem: infra
tags: [stdlib, dispatch, interpreter, typeck, privacy-pass, legal-pass, module-qualified]

# Dependency graph
requires:
  - phase: 11-01
    provides: "src/stdlib/ dispatch infrastructure with central router and 14 skeleton modules"
provides:
  - "Interpreter dispatch hook routing module-qualified calls through src/stdlib/"
  - "typeck network detection for http.get/post and net.connect/listen"
  - "privacy_pass I/O sink detection for fs.write_file, http.post, log.info etc."
  - "17 integration tests proving end-to-end dispatch, backward compat, privacy, and @legal enforcement"
affects: [12-stdlib-core-functions, 13-stdlib-io-system]

# Tech tracking
tech-stack:
  added: []
  patterns: [dispatch-before-match fallthrough for module-qualified calls, inline-implemented functions return None from stubs]

key-files:
  created:
    - tests/stdlib_dispatch.rs
  modified:
    - src/interp.rs
    - src/typeck.rs
    - src/privacy_pass.rs
    - src/stdlib/fs.rs
    - src/stdlib/math.rs
    - src/stdlib/time.rs
    - src/stdlib/env.rs
    - src/stdlib/log.rs
    - src/stdlib/json.rs
    - src/stdlib/url.rs
    - src/stdlib/regex.rs
    - src/stdlib/http.rs
    - src/stdlib/compress.rs
    - src/stdlib/process.rs
    - src/stdlib/mod.rs

key-decisions:
  - "Skeleton stubs return None for functions with inline interp.rs implementations (fallthrough), Some(not_yet()) only for truly unimplemented functions"
  - "Network detection for http/net modules added to typeck expr_touches_network(), legal enforcement via existing LegalPass"
  - "I/O sink and module logging checks added to privacy_pass MethodCall handler before existing recursion"

patterns-established:
  - "Dispatch-before-match: stdlib dispatch hook fires before the built-in match block in call_function(), returns None for fallthrough"
  - "is_module_io_sink/is_module_logging: privacy helpers for module-qualified method calls on AST MethodCall nodes"

requirements-completed: [INFRA-03, INFRA-04]

# Metrics
duration: 11min
completed: 2026-03-04
---

# Phase 11 Plan 02: Stdlib Dispatch Wiring Summary

**Interpreter dispatch hook with typeck network detection and privacy I/O sink enforcement for module-qualified stdlib calls, plus 17 integration tests**

## Performance

- **Duration:** 11 min
- **Started:** 2026-03-04T21:16:05Z
- **Completed:** 2026-03-04T21:27:32Z
- **Tasks:** 2
- **Files modified:** 16

## Accomplishments
- Wired stdlib dispatch hook into interpreter call_function() -- module-qualified calls (e.g., fs.read_file) route through crate::stdlib::dispatch() before the existing match block
- Extended typeck expr_touches_network() to detect http.get/post/put/delete/request/server and net.connect/listen as network-touching (triggering @legal requirement)
- Extended privacy_pass check_expr_privacy() with is_module_io_sink() and is_module_logging() helpers -- catches secret/private data flowing into fs.write_file, http.post, log.info, etc.
- Created 17 integration tests in tests/stdlib_dispatch.rs covering all four INFRA requirements
- All 2988 tests pass (2952 unit + 19 browser integration + 17 stdlib dispatch) with zero regressions

## Task Commits

Each task was committed atomically:

1. **Task 1: Wire stdlib dispatch hook into interpreter call_function()** - `9d3f32c` (feat)
2. **Task 2: Extend typeck and privacy pass for module-qualified calls, add integration tests** - `0891798` (feat)

**Plan metadata:** pending (docs: complete plan)

## Files Created/Modified
- `src/interp.rs` - Added dispatch hook in call_function() before match block
- `src/typeck.rs` - Added http/net module detection in expr_touches_network()
- `src/privacy_pass.rs` - Added is_module_io_sink(), is_module_logging() helpers and MethodCall check
- `src/stdlib/mod.rs` - Updated unit tests for stub vs fallthrough behavior
- `src/stdlib/fs.rs` - Inline-implemented functions return None; read_file, write_file, rename, stat, temp_file remain stubs
- `src/stdlib/math.rs` - Inline-implemented functions return None; tan, round, log2, log10, tau, infinity, nan remain stubs
- `src/stdlib/time.rs` - now/monotonic return None; sleep, parse, format remain stubs
- `src/stdlib/env.rs` - get/cwd/home/args return None; set, all remain stubs
- `src/stdlib/log.rs` - All functions return None (all implemented inline)
- `src/stdlib/json.rs` - parse/decode/stringify/encode return None; to_string remains stub
- `src/stdlib/url.rs` - All functions return None (all implemented inline)
- `src/stdlib/regex.rs` - is_match/find/replace return None; new remains stub
- `src/stdlib/http.rs` - get/post/put/delete/Client/Server return None; server (lowercase) remains stub
- `src/stdlib/compress.rs` - gzip/deflate/gunzip/inflate return None; zstd/unzstd/brotli/unbrotli remain stubs
- `src/stdlib/process.rs` - exec/run/exit/pid return None; spawn remains stub
- `tests/stdlib_dispatch.rs` - 17 integration tests for dispatch, backward compat, privacy, @legal

## Decisions Made
- Skeleton stubs changed from `Some(not_yet())` to `None` for functions already implemented inline in interp.rs -- this was required to prevent dispatch from intercepting working code paths (auto-fixed during Task 1)
- Legal enforcement tests use `run_legal_pass()` helper (typeck + LegalPass) since E0100 is produced by legal_pass.rs, not typeck.rs
- I/O sink detection includes fs.write and fs.append (not just fs.write_file) to cover all existing inline write operations

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed skeleton stubs intercepting inline implementations**
- **Found during:** Task 1
- **Issue:** Skeleton modules returned `Some(Err("not yet implemented"))` for ALL functions, including those already implemented inline in interp.rs (fs.exists, math.sqrt, time.now, log.info, etc.). This caused 28 test failures because the dispatch hook intercepted calls before they reached the working match arms.
- **Fix:** Changed skeleton stubs to return `None` (fallthrough) for functions with existing inline implementations. Only truly unimplemented functions (fs.read_file, fs.write_file, math.tan, etc.) return `Some(not_yet())`.
- **Files modified:** All 14 src/stdlib/*.rs skeleton modules + src/stdlib/mod.rs (unit tests updated)
- **Verification:** All 2952 existing tests pass
- **Committed in:** 9d3f32c

**2. [Rule 1 - Bug] Fixed integration tests using wrong pass for E0100 detection**
- **Found during:** Task 2
- **Issue:** Integration tests called `typecheck()` to check for E0100 errors, but E0100 is produced by `LegalPass`, not `TypeChecker`. The typeck pass only marks functions as network-touching; the legal pass produces the diagnostic.
- **Fix:** Added `run_legal_pass()` helper that runs both TypeChecker and LegalPass. Changed all @legal enforcement tests to use this helper.
- **Files modified:** tests/stdlib_dispatch.rs
- **Verification:** All 17 integration tests pass
- **Committed in:** 0891798

**3. [Rule 1 - Bug] Fixed JSON parse test backslash escaping**
- **Found during:** Task 2
- **Issue:** Test used `\"` (Rust backslash escape) inside Tallow source string, but Tallow lexer doesn't support backslash-escaped characters in string literals.
- **Fix:** Changed test to build JSON from map literal (`.to_json()`) then parse it back, matching existing test patterns.
- **Files modified:** tests/stdlib_dispatch.rs
- **Verification:** Test passes
- **Committed in:** 0891798

---

**Total deviations:** 3 auto-fixed (3 bug fixes)
**Impact on plan:** All fixes were required for correctness. No scope creep. The skeleton stub fix was the most significant -- it was architecturally necessary to make dispatch-before-match work without breaking existing code.

## Issues Encountered
None beyond the auto-fixed deviations above.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Stdlib dispatch infrastructure is complete -- modules can be wired with real implementations
- Phase 12 can add actual implementations to skeleton dispatch() functions (replacing `None` returns with `Some(Ok(...))`)
- Privacy and @legal enforcement for module-qualified calls is in place
- The fallthrough pattern ensures new stdlib implementations automatically take priority over inline match arms

## Self-Check: PASSED

- All 16 key files verified present
- Commit 9d3f32c verified in git log (Task 1)
- Commit 0891798 verified in git log (Task 2)
- 2988 tests passing, 0 failures

---
*Phase: 11-stdlib-dispatch-infrastructure*
*Completed: 2026-03-04*
