---
phase: 30-eu-regulatory-compliance-suite
plan: 01
subsystem: compiler-passes
tags: [cra, cyber-resilience-act, sbom, spdx, cyclonedx, vex, eu-compliance, audit]

# Dependency graph
requires:
  - phase: 25-security-compiler-passes
    provides: "AI Act pass pattern, annotation validation infrastructure"
  - phase: 24-supply-chain-integrity
    provides: "SBOM generation (CycloneDX 1.6), parse_cargo_lock, parse_tallow_lock"
provides:
  - "@cra_class annotation compiler pass with E19xx error codes"
  - "SPDX 2.3 JSON generation for CRA compliance"
  - "CycloneDX with vulnerability cross-references and VEX status"
  - "tallow audit --cra CLI with Annex I compliance checklist"
  - "--nis2 and --dora audit flag placeholders"
affects: [30-02-nis2-directive, 30-03-dora-act, eu-compliance-tooling]

# Tech tracking
tech-stack:
  added: []
  patterns: [cra-pass-pattern, dual-sbom-format, vex-status-tracking, annex-i-checklist]

key-files:
  created:
    - src/cra_pass.rs
  modified:
    - src/sbom.rs
    - src/lib.rs
    - src/main.rs

key-decisions:
  - "CRA pass follows AiActPass pattern exactly (collect annotations, validate per-function)"
  - "SPDX namespace uses blake3 hash for deterministic document identity"
  - "Static known-vulnerability table for offline PURL matching (5 common RustSec advisories)"
  - "CRA class priority: critical > class_ii > class_i > default (highest wins for report header)"
  - "Dual SBOM format: CycloneDX CRA + SPDX 2.3 both generated in JSON mode"

patterns-established:
  - "CRA annotation pattern: @cra_class(.level, third_party_assessed: true) for critical products"
  - "VEX status tracking: not_affected/affected/under_investigation/fixed per vulnerability"
  - "EU regulatory audit flags: --cra/--nis2/--dora as separate modes on audit command"

requirements-completed: [CRA-01, CRA-02, CRA-03, CRA-04, CRA-05]

# Metrics
duration: 12min
completed: 2026-03-17
---

# Phase 30 Plan 01: CRA Compliance Infrastructure Summary

**@cra_class compiler pass with E19xx error codes, SPDX 2.3 + CycloneDX vulnerability SBOMs, and tallow audit --cra Annex I compliance checklist**

## Performance

- **Duration:** 12 min
- **Started:** 2026-03-17T15:21:40Z
- **Completed:** 2026-03-17T15:33:51Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- CraPass validates @cra_class(.default|.class_i|.class_ii|.critical) with 5 error/warning codes
- SPDX 2.3 JSON generation with proper documentNamespace and PURL external references
- CycloneDX extended with vulnerabilities array, VEX status, and CRA metadata properties
- tallow audit --cra produces CRA Annex I compliance checklist (4/5 checks pass by default)
- --nis2 and --dora flags registered as placeholders for Phase 30 Plans 02/03

## Task Commits

Each task was committed atomically:

1. **Task 1: Create @cra_class compiler pass and extend SBOM** - `8f74d65` (feat)
2. **Task 2: Wire CRA pass into pipeline and add --cra audit CLI** - `6e5b110` (feat)

## Files Created/Modified
- `src/cra_pass.rs` - CRA annotation compiler pass (E1900-E1903, W1900)
- `src/sbom.rs` - Extended with SbomVulnerability, generate_spdx(), generate_cyclonedx_cra()
- `src/lib.rs` - Registered pub mod cra_pass
- `src/main.rs` - CRA pass in pipeline, --cra/--nis2/--dora flags, run_cra_audit()

## Decisions Made
- CRA pass follows AiActPass pattern exactly for consistency across EU regulatory passes
- SPDX 2.3 documentNamespace uses blake3 hash of project name+version for deterministic identity
- Static known-vulnerability table (5 RustSec advisories) for offline PURL cross-referencing
- CRA class priority system: report header shows highest classification found in program
- Dual SBOM format output in JSON mode (CycloneDX CRA + SPDX 2.3 together)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Fixed AST pattern matching for StmtKind and ExprKind**
- **Found during:** Task 1 (CRA pass compilation)
- **Issue:** Plan's code patterns used incorrect AST field names (func vs callee, Option<Expr> vs Expr for Let/Var values, tuple Expr variant vs struct Expr)
- **Fix:** Updated to match actual AST: ExprKind::Call uses `callee`, StmtKind::Let/Var have `value: Expr` not `Option<Expr>`, StmtKind::Expr is `{ expr: Expr }` struct variant, Block is a struct with `stmts` field
- **Files modified:** src/cra_pass.rs
- **Verification:** All 8 CRA pass tests pass
- **Committed in:** 8f74d65 (Task 1 commit)

---

**Total deviations:** 1 auto-fixed (1 blocking)
**Impact on plan:** Necessary correction to match actual AST structure. No scope creep.

## Issues Encountered
- Pre-existing flaky test (interp::tests::test_mesh_dht_from_tallow) fails non-deterministically in full suite but passes in isolation -- unrelated to this plan's changes

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- CRA pass and SBOM infrastructure ready for NIS2 and DORA plans to build on
- --nis2 flag ready for Phase 30 Plan 02 implementation
- --dora flag ready for Phase 30 Plan 03 implementation
- Vulnerability tracking infrastructure (SbomVulnerability, VEX status) reusable for future security audits

## Self-Check: PASSED

- [x] src/cra_pass.rs exists
- [x] src/sbom.rs exists (modified)
- [x] src/lib.rs exists (modified)
- [x] src/main.rs exists (modified)
- [x] Commit 8f74d65 found (Task 1)
- [x] Commit 6e5b110 found (Task 2)

---
*Phase: 30-eu-regulatory-compliance-suite*
*Completed: 2026-03-17*
