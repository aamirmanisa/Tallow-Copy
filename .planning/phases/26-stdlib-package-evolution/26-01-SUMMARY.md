---
phase: 26-stdlib-package-evolution
plan: 01
subsystem: package-manager
tags: [workspace, monorepo, registry, publish, search, lockfile, pubgrub]

# Dependency graph
requires:
  - phase: 15-package-manager-cli
    provides: pkg_add, pkg_remove, pkg_install, auto_install_if_needed, LocalRegistry
provides:
  - Workspace manifest parsing with [workspace] members glob patterns
  - Path dependency support (foo = { path = "../foo" })
  - WorkspaceRegistry for unified PubGrub resolution across members
  - HostedRegistry with publish, search, get_versions, download API
  - CLI commands: tallow publish, tallow search
  - Workspace-aware auto-install with shared lockfile
affects: [26-02, 26-03, package-ecosystem, monorepo-workflows]

# Tech tracking
tech-stack:
  added: []
  patterns: [workspace-registry-wrapper, member-local-symlinks, hosted-registry-api-simulation]

key-files:
  created:
    - src/pkg/workspace.rs
    - src/pkg/hosted_registry.rs
  modified:
    - src/pkg/manifest.rs
    - src/pkg/registry.rs
    - src/pkg/cli.rs
    - src/pkg/mod.rs
    - src/main.rs

key-decisions:
  - "Workspace-only roots use synthetic name/version (workspace-root/0.0.0) when no [package] section"
  - "Path deps without version get wildcard (*) constraint for PubGrub compatibility"
  - "WorkspaceRegistry serves local members first, falls back to external registry"
  - "HostedRegistry simulates REST API contract without actual HTTP server"
  - "Workspace auto-install separates local members from external deps to avoid cache lookup failures"

patterns-established:
  - "WorkspaceRegistry pattern: combine local + external registries behind PackageRegistry trait"
  - "Workspace members get symlinks in tallow_modules/ instead of cache-based linking"

requirements-completed: [PKGX-01, PKGX-02]

# Metrics
duration: 35min
completed: 2026-03-07
---

# Phase 26 Plan 01: Workspace Support and Hosted Registry Server Summary

**Monorepo workspace support with glob member discovery, shared lockfile via PubGrub, and hosted registry API (publish/search/download)**

## Performance

- **Duration:** 35 min
- **Started:** 2026-03-07T01:39:29Z
- **Completed:** 2026-03-07T02:14:44Z
- **Tasks:** 3
- **Files modified:** 7

## Accomplishments
- Workspace manifest parsing with [workspace] members glob patterns and path dependency support
- HostedRegistry with full publish/search/get_versions/download API and duplicate rejection
- CLI commands `tallow publish` and `tallow search` wired into main binary
- Workspace-aware auto-install that resolves all members together and creates shared lockfile
- 15 new tests across workspace (5), hosted_registry (5), and cli (5) modules

## Task Commits

Each task was committed atomically:

1. **Task 1: Workspace manifest parsing and shared lockfile** - committed in `db5f413` (prior agent, part of 26-03 bootstrap)
2. **Task 2: Hosted registry server** - `10b60a9` (feat)
3. **Task 3: Wire workspace and registry CLI commands** - `8cf8aaf` (feat)

## Files Created/Modified
- `src/pkg/workspace.rs` - Workspace discovery, loading, resolution with WorkspaceRegistry
- `src/pkg/hosted_registry.rs` - HostedRegistry: publish, search, get_versions, download
- `src/pkg/manifest.rs` - WorkspaceConfig, path deps in DependencySpec, workspace-only manifests
- `src/pkg/registry.rs` - Exposed read_index() and archive_path() for hosted registry
- `src/pkg/cli.rs` - pkg_publish, pkg_search, find_workspace_root, auto_install_workspace_aware
- `src/pkg/mod.rs` - Added workspace and hosted_registry modules
- `src/main.rs` - Added Publish and Search CLI subcommands

## Decisions Made
- Workspace-only roots (no [package] section) get synthetic "workspace-root" 0.0.0 identity for PubGrub
- Path dependencies without explicit version use wildcard (*) constraint
- HostedRegistry wraps LocalRegistry (no actual HTTP server), simulating the API contract
- Workspace members are symlinked into tallow_modules/ rather than cached (they're local code)
- External deps separated from workspace members to avoid cache lookup on uncacheable local packages

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed workspace auto-install cache lookup failure**
- **Found during:** Task 3 (workspace auto-install test)
- **Issue:** `cache.link_all` failed on workspace members because they have no content hash in cache
- **Fix:** Separated workspace members from external deps; only external deps use cache linking; members get symlinks
- **Files modified:** src/pkg/cli.rs
- **Verification:** test_workspace_auto_install passes
- **Committed in:** 8cf8aaf

**2. [Rule 1 - Bug] Fixed duplicate publish error chain assertion**
- **Found during:** Task 2 (hosted registry tests)
- **Issue:** anyhow context wrapping hid "already exists" message from `.to_string()`
- **Fix:** Used `{:#}` format for full error chain in assertion
- **Files modified:** src/pkg/hosted_registry.rs
- **Verification:** test_publish_duplicate_rejected passes
- **Committed in:** 10b60a9

---

**Total deviations:** 2 auto-fixed (2 bugs)
**Impact on plan:** Both fixes necessary for correct test assertions and workspace functionality. No scope creep.

## Issues Encountered
- Task 1 workspace code was already committed by a concurrent 26-03 agent; verified existing work and continued
- Linker lock contention from concurrent test processes required process termination before re-running

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Workspace and hosted registry APIs ready for integration with package ecosystem
- `tallow publish` and `tallow search` functional from CLI
- Workspace-aware auto-install available for monorepo workflows

## Self-Check: PASSED

All files verified present. Commits 10b60a9 and 8cf8aaf verified in git log. 65 pkg tests passing.

---
*Phase: 26-stdlib-package-evolution*
*Completed: 2026-03-07*
