---
phase: 24-supply-chain-audit
plan: 01
subsystem: supply-chain
tags: [sbom, cyclonedx, reproducible-builds, deterministic-codegen, btreemap]

requires:
  - phase: 16-codegen-stdlib
    provides: codegen infrastructure and clang invocation
provides:
  - CycloneDX 1.6 SBOM generation from Cargo.lock and tallow.lock
  - tallow sbom CLI command
  - Deterministic IR emission via sorted collections
  - Reproducible build flags for clang
affects: [24-supply-chain-audit, codegen, cli]

tech-stack:
  added: [CycloneDX 1.6, PURL spec, BTreeMap for IR ordering]
  patterns: [deterministic-emission, reproducible-build-flags]

key-files:
  created: [src/sbom.rs]
  modified: [src/codegen.rs, src/main.rs, src/lib.rs]

key-decisions:
  - "BTreeMap for struct_layouts instead of HashMap for deterministic IR emission order"
  - "CycloneDX 1.6 JSON format for SBOM (industry standard)"
  - "Custom tallow.lock parser in sbom.rs (reuses format but not lockfile.rs code to avoid coupling)"
  - "Reproducible clang flags: -Wdate-time, -fno-ident, -Wl,/Brepro (Windows), --build-id=sha1 (Linux)"

patterns-established:
  - "BTreeMap for any HashMap that affects output ordering in codegen"
  - "build_deterministic_clang_args() centralizes reproducible build flags"

requirements-completed: [HARDEN-05, HARDEN-06]

duration: 59min
completed: 2026-03-06
---

# Phase 24 Plan 01: SBOM Generation and Reproducible Builds Summary

**CycloneDX 1.6 SBOM generation from Cargo.lock/tallow.lock with deterministic codegen via BTreeMap-sorted IR emission and reproducible clang flags**

## Performance

- **Duration:** 59 min
- **Started:** 2026-03-06T23:03:27Z
- **Completed:** 2026-03-06T23:55:52Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- SBOM generation module (src/sbom.rs) parsing Cargo.lock TOML and tallow.lock custom format
- `tallow sbom` CLI command producing CycloneDX 1.6 JSON with tools metadata, root component, and dependency components with PURLs and hashes
- Deterministic IR emission by replacing struct_layouts HashMap with BTreeMap
- Reproducible build flags integrated into clang invocation (-Wdate-time, -fno-ident, platform-specific linker flags)

## Task Commits

Each task was committed atomically (TDD: RED then GREEN):

1. **Task 1: SBOM generation module** (TDD)
   - `a3e2594` test(24-01): add failing SBOM tests for CycloneDX generation
   - `8cdb43d` feat(24-01): implement SBOM generation and tallow sbom CLI command

2. **Task 2: Reproducible builds -- deterministic codegen** (TDD)
   - `bb985a9` test(24-01): add failing reproducible build tests for deterministic codegen
   - `ebf3ae0` feat(24-01): deterministic codegen with sorted collections and reproducible clang flags

## Files Created/Modified
- `src/sbom.rs` - CycloneDX SBOM generation: parse_cargo_lock, parse_tallow_lock, generate_cyclonedx, generate_sbom
- `src/codegen.rs` - BTreeMap for struct_layouts, build_deterministic_clang_args(), reproducible flags in compile()
- `src/main.rs` - Sbom CLI subcommand with --format and --output flags, run_sbom() handler
- `src/lib.rs` - Added pub mod sbom

## Decisions Made
- Used BTreeMap (not sorted Vec) for struct_layouts -- simpler, no performance concern for type definitions
- CycloneDX 1.6 chosen as SBOM format (latest spec, widely adopted)
- Custom tallow.lock parsing in sbom.rs rather than depending on pkg::lockfile -- simpler for SBOM use case
- Centralized reproducible flags in build_deterministic_clang_args() for testability

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
- Pre-existing compilation errors from sandbox_pass.rs (from another phase) initially blocked builds; resolved by cargo clean removing stale cache (the source was actually correct, just cached errors from a different state)

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- SBOM generation complete and testable via `tallow sbom`
- Reproducible builds enabled for all compiled binaries
- 11 new tests (5 SBOM + 6 reproducible) all passing

## Self-Check: PASSED

All 4 files verified present. All 4 commit hashes verified in git log.

---
*Phase: 24-supply-chain-audit*
*Completed: 2026-03-06*
