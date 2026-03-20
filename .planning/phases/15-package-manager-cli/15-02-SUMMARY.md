---
phase: 15-package-manager-cli
plan: 02
subsystem: package-manager
tags: [auto-install, offline, cli, tallow-run, dependency-management]

requires:
  - phase: 15-package-manager-cli (plan 01)
    provides: pkg_add, pkg_remove, pkg_update, pkg_install CLI functions
provides:
  - auto_install_if_needed() for transparent dependency install on tallow run
  - auto_install_with_registry() testable variant for integration tests
  - Validated offline install mode (DX-06 end-to-end)
affects: [phase-16-codegen-stdlib, phase-17-performance]

tech-stack:
  added: []
  patterns: [auto-install-before-execution, registry-override-for-testing]

key-files:
  created: []
  modified:
    - src/pkg/cli.rs
    - src/main.rs
    - tests/pkg_cli.rs

key-decisions:
  - "auto_install_with_registry() as testable variant (avoids env var override for registry path)"
  - "Auto-install failure is a warning, not fatal -- standalone scripts still run"

patterns-established:
  - "Registry override pattern: public testable variant alongside convenience wrapper using default_registry_path()"

requirements-completed: [DX-05, DX-06]

duration: 7min
completed: 2026-03-05
---

# Phase 15 Plan 02: Auto-Install on Run + Offline Mode Summary

**tallow run auto-installs missing deps before execution; offline install validated end-to-end with cache hit/miss paths**

## Performance

- **Duration:** 7 min
- **Started:** 2026-03-05T19:28:21Z
- **Completed:** 2026-03-05T19:35:35Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments
- `tallow run` transparently installs missing dependencies before interpreter execution
- Standalone .tl scripts (no tallow.toml) are completely unaffected
- Fast-path: when all locked packages exist in tallow_modules/, zero overhead
- 6 new integration tests covering auto-install and offline mode scenarios
- Total test count: 3,166 passing (14 pkg_cli tests)

## Task Commits

Each task was committed atomically:

1. **Task 1: Add auto_install_if_needed and wire into tallow run** - `31e1581` (feat)
2. **Task 2: Integration tests for auto-install and offline mode** - `c8e73ab` (test)

## Files Created/Modified
- `src/pkg/cli.rs` - Added auto_install_if_needed() and auto_install_with_registry() functions
- `src/main.rs` - Wired auto-install call before interpreter execution in Command::Run
- `tests/pkg_cli.rs` - 6 new tests (standalone noop, no-deps noop, creates modules, skips if installed, offline success, offline fail)

## Decisions Made
- Created `auto_install_with_registry()` as a testable public variant rather than using env var overrides for registry path -- cleaner API, no global state pollution in tests
- Auto-install failure prints a warning but does not exit(1) -- allows scripts that don't actually use the missing deps to still run

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Phase 15 (Package Manager CLI) is now complete (2/2 plans)
- All DX requirements (DX-01 through DX-06) are satisfied
- Ready for Phase 16 (Codegen Stdlib) or Phase 17 (Performance Optimization)

---
*Phase: 15-package-manager-cli*
*Completed: 2026-03-05*
