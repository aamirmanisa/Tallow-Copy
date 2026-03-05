---
phase: 12-core-stdlib-modules
plan: 03
subsystem: stdlib
tags: [time, log, timestamp, iso8601, structured-logging, privacy-redaction]

requires:
  - phase: 11-stdlib-dispatch
    provides: "stdlib dispatch infrastructure and module sentinel routing"
provides:
  - "time.now() -- epoch milliseconds (upgraded from seconds)"
  - "time.sleep(ms) -- pause execution for specified milliseconds"
  - "time.parse(str) -- ISO 8601 to epoch seconds"
  - "time.format(epoch, pattern) -- epoch seconds to formatted string"
  - "Structured log output with ISO 8601 timestamps: [LEVEL] [timestamp] message"
  - "Runtime belt-and-suspenders privacy redaction for log functions"
  - "epoch_secs_to_iso() public helper for timestamp formatting"
affects: [crypto, http, agent, process]

tech-stack:
  added: []
  patterns: ["Manual UTC date/time conversion (no chrono dep)", "epoch_secs_to_iso for structured timestamps", "belt-and-suspenders privacy: auto-redact Private, mask Secret at runtime"]

key-files:
  created:
    - tests/stdlib_time_log.rs
  modified:
    - src/stdlib/time.rs
    - src/stdlib/mod.rs
    - src/interp.rs
    - tests/stdlib_dispatch.rs

key-decisions:
  - "time.now upgraded from seconds to millis (dispatch-before-match overrides inline)"
  - "Log structured output implemented in interp.rs inline (not stdlib/log.rs) to preserve self.output for test capture"
  - "Privacy belt-and-suspenders: Private values auto-redacted to [REDACTED], Secret to [SECRET] at runtime"
  - "Manual UTC date/time helpers (no chrono dependency) for ISO 8601 parsing and formatting"

patterns-established:
  - "Structured log format: [LEVEL] [YYYY-MM-DDThh:mm:ssZ] message"
  - "epoch_secs_to_iso() reusable across modules needing timestamp formatting"
  - "Runtime privacy redaction as defense-in-depth (compile-time pass is primary guard)"

requirements-completed: [TIME-01, TIME-02, TIME-03, TIME-04, LOG-01, LOG-02]

duration: 8min
completed: 2026-03-05
---

# Phase 12 Plan 03: Time & Log Stdlib Summary

**time.sleep/parse/format with manual UTC helpers, structured log output with ISO 8601 timestamps and runtime privacy redaction**

## Performance

- **Duration:** 8 min
- **Started:** 2026-03-05T15:28:28Z
- **Completed:** 2026-03-05T15:36:00Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- All 4 time functions working: now (millis), sleep, parse (ISO 8601), format (pattern-based)
- Structured log output with ISO 8601 UTC timestamps sent to stderr
- Runtime belt-and-suspenders: Private auto-redacted, Secret auto-masked (compile-time pass is primary guard)
- 10 integration tests, full suite 3058 tests passing (0 failures)

## Task Commits

Each task was committed atomically:

1. **Task 1: Implement time functions + structured log output** - `03ad87e` (feat)
2. **Task 2: Add integration tests for time and log** - `dff56de` (test)

## Files Created/Modified
- `src/stdlib/time.rs` - Full time module: now (millis), sleep, parse, format, UTC helpers
- `src/stdlib/mod.rs` - Updated stub/fallthrough tests for time.now and time.sleep
- `src/interp.rs` - Structured log format with timestamps, privacy auto-redaction
- `tests/stdlib_dispatch.rs` - Updated log format expectations for structured output
- `tests/stdlib_time_log.rs` - 10 integration tests for time and log functions

## Decisions Made
- **time.now millis override:** stdlib dispatch intercepts "now" before inline match, returning millis instead of seconds. Breaking change documented but no external consumers affected.
- **Log in interp.rs, not log.rs:** Structured log output implemented in the inline interp.rs handler rather than stdlib/log.rs to preserve `self.output` vector for test capture. The stdlib log.rs remains as fallthrough (None).
- **Privacy auto-redact vs error:** Changed from runtime error on Private/Secret in log to auto-redaction. Privacy_pass catches this at compile time; runtime is defense-in-depth only.
- **No chrono dependency:** Manual UTC date/time helpers (datetime_to_epoch, epoch_to_datetime) avoid adding chrono as a dependency.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Updated existing log tests for new structured format**
- **Found during:** Task 1
- **Issue:** 5 existing tests expected old format `[LEVEL] message`, new format is `[LEVEL] [timestamp] message`
- **Fix:** Changed assert_eq! to starts_with/contains checks for structured format
- **Files modified:** src/interp.rs, tests/stdlib_dispatch.rs
- **Verification:** All 2973 lib tests pass
- **Committed in:** 03ad87e (Task 1 commit)

**2. [Rule 1 - Bug] Changed privacy log behavior from error to auto-redact**
- **Found during:** Task 1
- **Issue:** Existing test expected runtime error on Private value in log. New belt-and-suspenders approach auto-redacts instead.
- **Fix:** Updated test to verify [REDACTED] output instead of error
- **Files modified:** src/interp.rs
- **Verification:** log_privacy_auto_redacted test passes
- **Committed in:** 03ad87e (Task 1 commit)

**3. [Rule 1 - Bug] Fixed Value PartialEq in time.rs unit tests**
- **Found during:** Task 1 (compilation)
- **Issue:** Value enum doesn't derive PartialEq, assert_eq! on Value fails
- **Fix:** Changed unit tests to extract inner values before comparison
- **Files modified:** src/stdlib/time.rs
- **Committed in:** 03ad87e (Task 1 commit)

---

**Total deviations:** 3 auto-fixed (3 bugs)
**Impact on plan:** All fixes necessary for correctness. Log structured format required updating all existing log tests. No scope creep.

## Issues Encountered
None beyond the auto-fixed deviations.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Time module fully operational (now, sleep, parse, format)
- Log module outputs structured timestamped messages
- epoch_secs_to_iso() helper available for any module needing timestamps
- 3058 tests passing, zero regressions

---
*Phase: 12-core-stdlib-modules*
*Completed: 2026-03-05*
