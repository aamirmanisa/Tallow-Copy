---
phase: 30-eu-regulatory-compliance-suite
plan: 02
subsystem: compiler
tags: [nis2, bsi-tr-02102, crypto-policy, compliance, audit, pqc]

requires:
  - phase: 30-01
    provides: "CRA pass pattern (CraPass struct, audit handler, main.rs integration)"
provides:
  - "NIS2 compiler pass with BSI TR-02102 algorithm table (33 entries)"
  - "E2000/W2000/W2002 diagnostics for forbidden/deprecated/classical algorithms"
  - "tallow audit --nis2 with Art.21 compliance report (text and JSON)"
  - "Crypto inventory collection API for audit reports"
affects: [30-03-dora, eu-compliance, crypto-policy]

tech-stack:
  added: []
  patterns: ["BSI TR-02102 static algorithm table with BsiStatus enum", "Crypto method call walking for algorithm detection"]

key-files:
  created: [src/nis2_pass.rs]
  modified: [src/main.rs, src/lib.rs]

key-decisions:
  - "Renamed 3des to triple_des in BSI table because DotIdent syntax cannot start with a digit"
  - "W2002 only fires on encrypt/generate methods (not decrypt/hash) to avoid false positives on data-at-rest operations"
  - "Crypto inventory uses separate collect_crypto_inventory static method for audit report generation"

patterns-established:
  - "BSI algorithm table: static &[AlgorithmPolicy] with BsiStatus enum for O(n) lookup"
  - "Crypto call detection: walk ExprKind::MethodCall/Call for crypto method names, extract DotIdent algo args"

requirements-completed: [NIS2-01, NIS2-02, NIS2-03]

duration: 10min
completed: 2026-03-17
---

# Phase 30 Plan 02: NIS2 Crypto Policy Summary

**NIS2 Art.21 compiler pass with BSI TR-02102 algorithm table (33 entries), E2000/W2000/W2002 diagnostics, and tallow audit --nis2 compliance report**

## Performance

- **Duration:** 10 min
- **Started:** 2026-03-17T15:37:21Z
- **Completed:** 2026-03-17T15:47:50Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments
- BSI TR-02102 algorithm table with 33 entries covering all crypto.rs dispatch arms (Recommended/Acceptable/Deprecated/Forbidden)
- E2000 error for forbidden algorithms (MD5), W2000 warning for deprecated (SHA-1, 3DES, RSA-2048), W2002 for classical-where-PQC-exists
- `tallow audit --nis2` generates Art.21 compliance report with crypto inventory, policy compliance checks, and migration recommendations
- 14 unit tests + 3,595 total tests passing (0 regressions)

## Task Commits

Each task was committed atomically:

1. **Task 1: Create NIS2 compiler pass with BSI TR-02102 algorithm table** - `d9ec0ef` (feat)
2. **Task 2: Wire NIS2 pass into compiler and implement --nis2 audit report** - `9ff90ea` (feat)

## Files Created/Modified
- `src/nis2_pass.rs` - NIS2 compiler pass: BsiStatus enum, AlgorithmPolicy, BSI_TR_02102_TABLE (33 entries), Nis2Pass struct, crypto inventory collection
- `src/main.rs` - NIS2 pass integration in compiler pipeline + run_nis2_audit function (text/JSON output)
- `src/lib.rs` - Module registration for nis2_pass

## Decisions Made
- Renamed `3des` to `triple_des` in BSI table: DotIdent parser syntax cannot start with a digit (`.3des` would fail to parse)
- W2002 (classical-where-PQC-exists) only fires on `encrypt` and `generate` method calls, not `decrypt` or `hash`, to avoid false positives on symmetric data-at-rest operations
- Crypto inventory collection is a separate static method `collect_crypto_inventory()` rather than part of `check()`, allowing audit report to build inventory independently of diagnostics

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed ElseBranch variant name**
- **Found during:** Task 1 (initial compilation)
- **Issue:** Plan referenced `ElseBranch::Else` but AST uses `ElseBranch::Block`
- **Fix:** Changed to `ElseBranch::Block` to match actual AST definition
- **Files modified:** src/nis2_pass.rs
- **Committed in:** d9ec0ef (Task 1 commit)

**2. [Rule 1 - Bug] Removed non-existent MatchArm.guard field**
- **Found during:** Task 1 (initial compilation)
- **Issue:** Plan assumed MatchArm has a `guard` field, but Tallow MatchArm only has `pattern`, `body`, `span`
- **Fix:** Removed guard check from match arm walking
- **Files modified:** src/nis2_pass.rs
- **Committed in:** d9ec0ef (Task 1 commit)

**3. [Rule 1 - Bug] Renamed 3des to triple_des in BSI table**
- **Found during:** Task 1 (test execution)
- **Issue:** `.3des` cannot be parsed as a DotIdent (starts with digit)
- **Fix:** Renamed to `triple_des` throughout BSI table and tests
- **Files modified:** src/nis2_pass.rs
- **Committed in:** d9ec0ef (Task 1 commit)

---

**Total deviations:** 3 auto-fixed (3 bugs)
**Impact on plan:** All fixes necessary for correct compilation. No scope creep.

## Issues Encountered
None beyond the auto-fixed deviations above.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- NIS2 pass integrated and running in compiler pipeline
- Art.21 audit report fully functional with text and JSON output
- Ready for Phase 30 Plan 03 (DORA operational resilience)
- DORA incident response placeholder visible in Art.21 compliance checks

---
*Phase: 30-eu-regulatory-compliance-suite*
*Completed: 2026-03-17*
