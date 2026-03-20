---
phase: 26-stdlib-package-evolution
plan: 02
subsystem: pkg
tags: [legal-propagation, interface-files, script-runner, nxi, toml]

# Dependency graph
requires:
  - phase: 15-package-manager-cli
    provides: pkg_add, pkg_remove, auto_install_if_needed, CLI infrastructure
provides:
  - Legal metadata composition through transitive dependency trees (E0112/E0113/E0114)
  - .nxi interface file generation for cross-package type checking
  - Script runner with inline //! [dependencies] declarations
affects: [legal-pass, package-manager, build-pipeline]

# Tech tracking
tech-stack:
  added: []
  patterns: [legal-composition-union-semantics, interface-file-generation, inline-dep-declarations]

key-files:
  created:
    - src/pkg/legal_propagation.rs
    - src/pkg/interface_gen.rs
    - src/pkg/script_runner.rs
  modified:
    - src/pkg/mod.rs
    - src/legal_pass.rs
    - src/pkg/cli.rs
    - src/main.rs

key-decisions:
  - "E0112/E0113/E0114 error codes (not E0109/E0110/E0111 from plan) because E0109 was already used for browser save operations"
  - "Conflicting bases limited to consent+public_data pair, extensible via CONFLICTING_PAIRS constant"
  - ".nxi uses semicolon-terminated function signatures (not directly parseable as Tallow, but roundtrip-testable with body stubs)"
  - "Script runner uses hash-based temp directory naming for caching across runs"

patterns-established:
  - "Legal composition: union semantics for bases/jurisdictions, AND for personal_data, MIN for retention"
  - "Interface generation: AST walk emitting only public surface (sigs, types, consts, no bodies)"
  - "Inline deps: //! [dependencies] TOML blocks in script comment headers"

requirements-completed: [PKGX-03, PKGX-04, PKGX-05]

# Metrics
duration: 31min
completed: 2026-03-07
---

# Phase 26 Plan 02: Legal Propagation, Interface Files, and Script Runner Summary

**Legal metadata composition through transitive deps with E0112-E0114 errors, .nxi interface generation for cross-package type checking, and tallow run --script with inline dependency declarations**

## Performance

- **Duration:** 31 min
- **Started:** 2026-03-07T01:39:11Z
- **Completed:** 2026-03-07T02:10:29Z
- **Tasks:** 3
- **Files modified:** 7

## Accomplishments
- Legal metadata from transitive dependencies composes via union semantics with conflict detection
- .nxi interface files contain function signatures, structs, enums, type aliases, and constants (no bodies)
- Script runner auto-detects inline //! [dependencies] blocks, creates temp project, installs deps

## Task Commits

Each task was committed atomically:

1. **Task 1: Legal propagation through dependency tree** - `1685391` (feat)
2. **Task 2: Package interface files (.nxi generation)** - `f3fab9c` (feat)
3. **Task 3: Script runner with inline dependencies** - `82e1746` (feat)

## Files Created/Modified
- `src/pkg/legal_propagation.rs` - LegalMetadata, ComposedLegal, compose_legal(), validate_consumer_legal()
- `src/pkg/interface_gen.rs` - generate_interface() and write_interface() for .nxi files
- `src/pkg/script_runner.rs` - parse_script_manifest(), prepare_script(), has_inline_deps()
- `src/pkg/mod.rs` - Added module declarations
- `src/legal_pass.rs` - Extended with set_composed_legal() and composed validation
- `src/pkg/cli.rs` - Added pkg_generate_interface()
- `src/main.rs` - Added --script flag to Run command

## Decisions Made
- Used E0112/E0113/E0114 instead of plan's E0109/E0110/E0111 because E0109 was already taken by browser save operation validation
- Conflicting legal bases detection is limited to consent+public_data pair (most common real conflict)
- .nxi format uses semicolons for function signature termination rather than empty bodies
- Script temp directories use hash-based naming to enable caching across runs

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Changed error codes E0109/E0110/E0111 to E0112/E0113/E0114**
- **Found during:** Task 1 (Legal propagation implementation)
- **Issue:** Plan specified E0109 for legal basis conflict, but E0109 was already used by the existing browser save operations validation in legal_pass.rs
- **Fix:** Used E0112 (basis conflict/consent ref missing), E0113 (missing personal_data), E0114 (jurisdiction gap)
- **Files modified:** src/pkg/legal_propagation.rs, src/legal_pass.rs
- **Verification:** All 12 legal propagation tests pass, all 68 existing legal_pass tests unchanged
- **Committed in:** 1685391

---

**Total deviations:** 1 auto-fixed (1 bug in plan)
**Impact on plan:** Error code renumbering was necessary to avoid collision. No scope change.

## Issues Encountered
- Pre-existing compilation errors in codebase (net functions, crypto_verify_mldsa) are unrelated to this plan and don't affect test execution

## Next Phase Readiness
- Legal propagation ready for integration into package manager build pipeline
- Interface generation ready to be called during pkg_publish
- Script runner ready for end-to-end testing with real registry

---
*Phase: 26-stdlib-package-evolution*
*Completed: 2026-03-07*
