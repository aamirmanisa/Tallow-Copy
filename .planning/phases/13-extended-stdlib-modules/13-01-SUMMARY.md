---
phase: 13-extended-stdlib-modules
plan: 01
subsystem: stdlib
tags: [regex, process, agent-safety, E0306, stdlib-dispatch]

requires:
  - phase: 11-stdlib-dispatch-infrastructure
    provides: dispatch routing, StdlibResult type, dispatch_method pattern
  - phase: 12-core-stdlib-modules
    provides: stdlib module patterns, dispatch-before-match hook
provides:
  - Real regex matching via regex crate (linear-time, no ReDoS)
  - process.exec/spawn/exit/pid with ChildProcess handle
  - E0306 agent can_execute compile-time check
affects: [13-02-crypto, 13-03-compress-http, 16-codegen-stdlib]

tech-stack:
  added: [regex 1.12]
  patterns: [global CHILD_PROCESSES store for spawn handles, is_execute_method_call with object+method check]

key-files:
  created: []
  modified:
    - Cargo.toml
    - src/stdlib/process.rs
    - src/stdlib/regex.rs
    - src/stdlib/mod.rs
    - src/agent_pass.rs
    - src/interp.rs

key-decisions:
  - "regex.find returns RegexMatch struct {matched, start, end} instead of Ok(index)"
  - "regex.replace arg order is (pattern, text, replacement) matching regex crate convention"
  - "ChildProcess handles stored in global LazyLock<Mutex<HashMap<u32, Child>>> keyed by pid"
  - "is_execute_method_call checks both method name AND object identity to avoid false positives"

patterns-established:
  - "Global handle store pattern: static LazyLock<Mutex<HashMap<K, V>>> for system resources"
  - "Execute permission check: match on process.* MethodCall with object identity verification"

requirements-completed: [PROC-01, PROC-02, PROC-03, PROC-04, REGEX-01, REGEX-02, REGEX-03, REGEX-04]

duration: 15min
completed: 2026-03-05
---

# Phase 13 Plan 01: Process & Regex Stdlib Summary

**Real regex matching via regex crate with process spawn/exec and E0306 agent safety check**

## Performance

- **Duration:** 15 min
- **Started:** 2026-03-05T16:01:27Z
- **Completed:** 2026-03-05T16:16:55Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments
- process.exec/run returns ProcessResult struct with stdout/stderr/status/success via stdlib dispatch
- process.spawn creates ChildProcess with .wait() and .kill() methods via global handle store
- regex.is_match/find/replace use real regex::Regex engine with linear-time guarantees (no ReDoS)
- E0306 compile error blocks process.exec/spawn/run in @agent_task without can_execute permission
- 10 new tests (4 agent_pass E0306, 6 interpreter integration)

## Task Commits

Each task was committed atomically:

1. **Task 1: Add regex crate, implement process.spawn and regex module** - `517e06b` (feat)
2. **Task 2: Add agent can_execute permission check and integration tests** - `3a26518` (feat)

## Files Created/Modified
- `Cargo.toml` - Added regex = "1.12" dependency
- `src/stdlib/process.rs` - Full process module: exec, spawn, exit, pid, ChildProcess.wait/kill
- `src/stdlib/regex.rs` - Full regex module: new, is_match, find, replace using real regex crate
- `src/stdlib/mod.rs` - Wired ChildProcess and Regex dispatch_method, updated tests
- `src/agent_pass.rs` - E0306 check_no_execute_calls with full AST walk, 4 new tests
- `src/interp.rs` - Marked inline regex/process as dead code, updated test expectations, 6 new tests

## Decisions Made
- regex.find returns RegexMatch struct {matched, start, end} instead of the old Ok(index) - richer data
- regex.replace arg order changed to (pattern, text, replacement) matching regex crate convention
- ChildProcess handles stored in global LazyLock<Mutex<HashMap>> keyed by pid - needed for .wait()/.kill()
- is_execute_method_call checks both method name AND that object is `process` identifier - avoids false positives on unrelated .exec() methods

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed regex test expectations for new API**
- **Found during:** Task 1
- **Issue:** Existing regex_find_returns_index and regex_replace_basic tests assumed old string-based API
- **Fix:** Updated test to check RegexMatch struct fields; fixed replace arg order
- **Files modified:** src/interp.rs
- **Committed in:** 517e06b

**2. [Rule 1 - Bug] Fixed Tallow string escape for regex patterns in tests**
- **Found during:** Task 2
- **Issue:** `\d` is not a valid Tallow string escape; need `\\d` to produce literal `\d+` regex pattern
- **Fix:** Changed all test patterns to use `\\d+` in Tallow source strings
- **Files modified:** src/interp.rs
- **Committed in:** 3a26518

**3. [Rule 1 - Bug] Fixed agent_pass execute check for MethodCall AST form**
- **Found during:** Task 2
- **Issue:** `process.spawn("ls")` parses as MethodCall{object: process, method: spawn}, not Call{name: "process.spawn"}
- **Fix:** Added is_execute_method_call() that checks both method name and object identity
- **Files modified:** src/agent_pass.rs
- **Committed in:** 3a26518

---

**Total deviations:** 3 auto-fixed (3 bugs)
**Impact on plan:** All fixes necessary for correctness. No scope creep.

## Issues Encountered
None beyond the auto-fixed deviations above.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Process and regex modules fully operational
- Ready for 13-02 (crypto module) and 13-03 (compress + HTTP)
- 2983 tests passing, 0 failures

---
*Phase: 13-extended-stdlib-modules*
*Completed: 2026-03-05*
