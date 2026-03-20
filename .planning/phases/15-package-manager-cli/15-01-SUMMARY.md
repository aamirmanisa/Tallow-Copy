---
phase: 15-package-manager-cli
plan: 01
subsystem: package-manager
tags: [cli, toml_edit, dependency-management, lockfile, tallow-modules]

requires:
  - phase: 14-package-manager-core
    provides: manifest parsing, resolver, lockfile, cache, local registry

provides:
  - pkg_add/pkg_remove/pkg_update/pkg_install CLI functions
  - CLI subcommands wired into tallow binary
  - find_project_root and default_registry_path helpers

affects: [15-02 auto-install, 17-performance]

tech-stack:
  added: []
  patterns: [toml_edit formatting preservation, resolve-and-link shared flow]

key-files:
  created: [src/pkg/cli.rs, tests/pkg_cli.rs]
  modified: [src/pkg/mod.rs, src/pkg/registry.rs, src/main.rs]

key-decisions:
  - "toml_edit::DocumentMut for tallow.toml modification preserves user formatting and comments"
  - "Shared resolve_and_link helper avoids code duplication across add/remove/update"
  - "metadata_path exposed as pub method on LocalRegistry for content hash lookup"

patterns-established:
  - "CLI pkg commands return early from real_main() before file-processing match arm"
  - "find_project_root walks up directory tree looking for tallow.toml"

requirements-completed: [DX-01, DX-02, DX-03, DX-04]

duration: 10min
completed: 2026-03-05
---

# Phase 15 Plan 01: Package Manager CLI Summary

**Four CLI commands (add/remove/update/install) with toml_edit formatting preservation and 8 integration tests**

## Performance

- **Duration:** 10 min
- **Started:** 2026-03-05T18:57:22Z
- **Completed:** 2026-03-05T19:07:00Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- pkg_add: adds dependency to tallow.toml via toml_edit, resolves graph, writes lockfile, links tallow_modules
- pkg_remove: removes from tallow.toml, re-resolves remaining deps, cleans tallow_modules
- pkg_update: fresh resolution to latest compatible versions, rewrites lockfile
- pkg_install: reproduces from tallow.lock, supports --offline mode for CI
- 8 integration tests covering all operations including edge cases

## Task Commits

Each task was committed atomically:

1. **Task 1: Create pkg/cli.rs with add, remove, update, install operations** - `7cd3e17` (feat)
2. **Task 2: Wire CLI subcommands into main.rs and add integration tests** - `1403c8f` (feat)

## Files Created/Modified
- `src/pkg/cli.rs` - Four public functions (pkg_add/remove/update/install) + helpers
- `src/pkg/mod.rs` - Added `pub mod cli;`
- `src/pkg/registry.rs` - Exposed `metadata_path()` as public method
- `src/main.rs` - Added Add/Remove/Update/Install Command variants with match arms
- `tests/pkg_cli.rs` - 8 integration tests with temp project/registry setup

## Decisions Made
- Used toml_edit::DocumentMut (not toml crate) for tallow.toml modification to preserve user formatting and comments
- Shared resolve_and_link() helper function avoids duplicating resolve->fetch->lock->link flow across add/remove/update
- Exposed metadata_path() on LocalRegistry rather than reading metadata directly in cli.rs

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed suspicious_double_ref_op warning**
- **Found during:** Task 1
- **Issue:** `.clone()` on double reference in sort_by_key closure
- **Fix:** Changed `name.clone()` to `(*name).clone()`
- **Files modified:** src/pkg/cli.rs
- **Verification:** cargo build shows no warnings

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** Trivial fix, no scope creep.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- All four CLI commands working and tested
- Ready for 15-02: auto-install on `tallow run` and offline validation

---
*Phase: 15-package-manager-cli*
*Completed: 2026-03-05*
