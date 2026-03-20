---
phase: 04-browser-sessions-pools-advanced
plan: 02
subsystem: browser
tags: [pool, semaphore, crash-detection, proxy-rotation, recycling, CDP]

# Dependency graph
requires:
  - phase: 01-browser-foundation
    provides: BrowserProcess::launch and CdpClient::connect for instance management
provides:
  - BrowserPool with semaphore-gated acquire/release lifecycle
  - Crash detection via CDP health check and automatic replacement
  - Instance recycling (cookie/cache clearing) between tasks
  - Round-robin proxy routing per instance from IPPool-style list
  - Observable PoolSnapshot stats (active/idle/crashed counts)
  - PoolHandle with automatic semaphore permit release
affects: [05-browser-testing-quality, agent-task-system]

# Tech tracking
tech-stack:
  added: [tokio::sync::Semaphore, tokio::sync::OwnedSemaphorePermit]
  patterns: [semaphore-gated-pool, lazy-instance-creation, health-check-before-use, round-robin-proxy]

key-files:
  created: [src/browser/pool.rs]
  modified: [src/browser/error.rs, src/browser/mod.rs]

key-decisions:
  - "Lazy instance creation -- no browsers launched at pool construction, only on first acquire()"
  - "PoolHandle with OwnedSemaphorePermit instead of PoolGuard with Arc<BrowserPool> -- avoids circular reference"
  - "Health check on idle instances before returning in acquire() -- callers never get a dead browser"
  - "Best-effort recycling -- release() does not fail if cookie/cache clearing fails"
  - "Instance retirement after max_tasks_per_instance -- slot cleared, fresh browser on next acquire"

patterns-established:
  - "Pool pattern: Semaphore limits concurrency, Mutex<Vec<Option<T>>> for slot management"
  - "Health check pattern: Send Browser.getVersion with 2s timeout to detect crashed processes"
  - "Proxy assignment: index % proxies.len() for deterministic round-robin routing"

requirements-completed: [BRPL-01, BRPL-02, BRPL-03, BRPL-04, BRPL-05]

# Metrics
duration: 26min
completed: 2026-03-03
---

# Phase 4 Plan 2: Browser Pool Summary

**Semaphore-gated BrowserPool with lazy creation, crash detection via health checks, cookie/cache recycling, round-robin proxy routing, and 25 unit tests**

## Performance

- **Duration:** 26 min
- **Started:** 2026-03-03T21:03:32Z
- **Completed:** 2026-03-03T21:30:01Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments
- BrowserPool lazily creates browser instances up to configurable max_size with tokio Semaphore gating
- Crash detection via Browser.getVersion health check with 2-second timeout; crashed instances automatically replaced
- Instance recycling clears cookies (Network.clearBrowserCookies) and cache (Network.clearBrowserCache) on release
- Instances retired after max_tasks_per_instance completions; fresh browser created on next acquire
- Round-robin proxy assignment from IPPool-style proxy list (index % proxies.len())
- PoolSnapshot provides real-time observable stats (active, idle, crashed, total_tasks, total_created, total_recycled)
- 25 unit tests covering all pool operations, config defaults, proxy wrapping, edge cases

## Task Commits

Each task was committed atomically:

1. **Task 1 + 2: BrowserPool core with acquire/release, crash detection, proxy rotation, recycling** - `3cfaf42` (feat)

**Plan metadata:** (pending)

## Files Created/Modified
- `src/browser/pool.rs` - BrowserPool with full lifecycle management (834 lines)
- `src/browser/error.rs` - Added PoolError and PoolExhausted variants
- `src/browser/mod.rs` - Added pool module declaration and re-exports

## Decisions Made
- Lazy instance creation: no browsers launched at pool construction, only on first acquire() -- avoids unnecessary resource usage
- PoolHandle with OwnedSemaphorePermit instead of PoolGuard with Arc<BrowserPool> -- avoids circular reference concern
- Health check on idle instances before returning in acquire() -- callers never receive a dead browser
- Best-effort recycling: release() does not fail if cookie/cache clearing fails on CDP
- Instance retirement after max_tasks_per_instance: slot cleared silently, fresh browser spawned on next acquire

## Deviations from Plan

None - plan executed exactly as written. Core pool code was already committed in a prior batch execution (16e5392). This execution added 10 additional unit tests for comprehensive coverage of edge cases (invalid index release, empty slot release, health check on empty pool, replace_crashed with invalid index, etc.).

## Issues Encountered
None.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- BrowserPool ready for integration with session management and advanced browser features
- Pool can be extended with with_browser() higher-order function for automatic crash recovery in closures
- Proxy rotation integrates cleanly with IPPool concept from Tallow language spec

## Self-Check: PASSED

- FOUND: src/browser/pool.rs (834 lines)
- FOUND: src/browser/error.rs (PoolError + PoolExhausted variants)
- FOUND: src/browser/mod.rs (pool module declared and re-exported)
- FOUND: commit 3cfaf42 (feat(04-02))
- All 25 pool tests pass
- All 2411 tests pass (full suite, no regressions)
- Release build compiles without warnings

---
*Phase: 04-browser-sessions-pools-advanced*
*Completed: 2026-03-03*
