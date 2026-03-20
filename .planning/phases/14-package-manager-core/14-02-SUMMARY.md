---
phase: 14-package-manager-core
plan: 02
subsystem: package-manager
tags: [tar, zstd, blake3, lockfile, cache, symlink, junction, content-addressed]

requires:
  - phase: 14-package-manager-core
    provides: "Manifest struct, PackageRegistry trait, InMemoryRegistry for testing"
provides:
  - "Package archive creation/extraction (.tar.zst) with BLAKE3 integrity"
  - "Deterministic lockfile generation/parsing with BTreeMap ordering and LF line endings"
  - "Content-addressed global cache with 2-char prefix sharding"
  - "Symlink (Unix) / junction (Windows) linking into tallow_modules/"
affects: [14-03 registry/imports, 15 CLI commands]

tech-stack:
  added: [tar 0.4, tempfile 3.26]
  patterns: [content-addressed storage with prefix sharding, deterministic serialization via BTreeMap + explicit LF]

key-files:
  created:
    - src/pkg/archive.rs
    - src/pkg/lockfile.rs
    - src/pkg/cache.rs
    - tests/pkg_archive.rs
    - tests/pkg_lockfile.rs
    - tests/pkg_cache.rs
  modified:
    - Cargo.toml
    - src/pkg/mod.rs

key-decisions:
  - "Custom lockfile format (not TOML) for exact byte control and determinism"
  - "BTreeMap for lockfile packages ensures alphabetical ordering without explicit sort"
  - "2-char prefix sharding in cache to avoid giant flat directories at scale"
  - "Windows junction fallback via cmd mklink /J when symlink_dir fails (no admin needed)"
  - "LF line endings enforced in lockfile for cross-platform determinism"

patterns-established:
  - "Content-addressed cache: store by BLAKE3 hash, 2-char prefix shard, idempotent store"
  - "Archive format: .tar.zst containing tallow.toml + src/*.tl files"

requirements-completed: [PKG-03, PKG-04, PKG-05, PKG-09]

duration: 10min
completed: 2026-03-05
---

# Phase 14 Plan 02: Archive + Lockfile + Cache Summary

**.tar.zst package archives with BLAKE3 integrity, deterministic lockfile, and content-addressed global cache with symlink/junction linking**

## Performance

- **Duration:** 10 min
- **Started:** 2026-03-05T18:07:16Z
- **Completed:** 2026-03-05T18:17:08Z
- **Tasks:** 2
- **Files modified:** 8

## Accomplishments
- Package archive format (.tar.zst) with automatic collection of tallow.toml + src/*.tl and BLAKE3 content hashing
- Deterministic lockfile with BTreeMap ordering, sorted dependency arrays, explicit LF line endings, and round-trip serialize/parse
- Content-addressed global cache with 2-char prefix sharding, idempotent storage, and archive extraction integration
- Cross-platform project linking via symlinks (Unix) or directory junctions (Windows) into tallow_modules/
- 16 new tests (4 archive + 6 lockfile + 6 cache), all passing; 3,145 total tests, 0 failures

## Task Commits

Each task was committed atomically:

1. **Task 1: Archive format and lockfile generation** - `15225bd` (feat)
2. **Task 2: Content-addressed global cache with symlink/junction linking** - `5b5fe68` (test)

## Files Created/Modified
- `Cargo.toml` - Added tar 0.4, tempfile 3.26 dependencies
- `src/pkg/mod.rs` - Added archive, lockfile, cache modules and re-exports
- `src/pkg/archive.rs` - .tar.zst archive creation/extraction with BLAKE3 hashing
- `src/pkg/lockfile.rs` - Deterministic lockfile generation, serialization, parsing, file I/O
- `src/pkg/cache.rs` - Content-addressed global cache with prefix sharding and platform-specific linking
- `tests/pkg_archive.rs` - 4 tests: create/extract, deterministic hash, missing toml, hash consistency
- `tests/pkg_lockfile.rs` - 6 tests: generate, deterministic serialize, round-trip, file I/O, empty, multi-deps
- `tests/pkg_cache.rs` - 6 tests: store by hash, idempotent, link to project, link all, default location, store from archive

## Decisions Made
- Custom lockfile format rather than TOML for exact byte control over output determinism
- BTreeMap used instead of HashMap in lockfile for guaranteed alphabetical ordering
- 2-char prefix sharding in cache (e.g., `ab/abcdef.../`) to prevent flat directory scalability issues
- Windows junction fallback via `cmd mklink /J` when `symlink_dir` requires admin privileges
- LF line endings enforced in lockfile serialization for cross-platform determinism

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Archive, lockfile, and cache modules ready for 14-03 (file-based local registry + import resolution)
- GlobalCache::store_from_archive provides end-to-end flow: archive -> extract -> cache -> link
- All exports available from `tallow::pkg::*` for CLI integration in Phase 15

## Self-Check: PASSED

---
*Phase: 14-package-manager-core*
*Completed: 2026-03-05*
