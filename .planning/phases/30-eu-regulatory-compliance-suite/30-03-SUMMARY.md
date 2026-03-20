---
phase: 30-eu-regulatory-compliance-suite
plan: 03
subsystem: legal
tags: [dora, ict-incident, severity-classification, cra, nis2, eu-compliance, audit]

# Dependency graph
requires:
  - phase: 30-eu-regulatory-compliance-suite
    provides: "CRA pass, NIS2 crypto policy, --cra/--nis2 audit"
provides:
  - "DoraCitIncident sentinel type with new/classify/report/set_field methods"
  - "DORA RTS severity classification (critical/high/medium/low)"
  - "tallow audit --dora with Art.17/Art.19/Art.21 compliance checks"
  - "CRA/NIS2/DORA type stubs in stdlib/legal.tl"
  - "Test fixture with @cra_class, NIS2, and DoraCitIncident usage"
affects: [31-eu-ai-act-agent-compliance, financial-compliance, incident-response]

# Tech tracking
tech-stack:
  added: []
  patterns: [dora-rts-severity-classification, ast-identifier-walker, ict-incident-sentinel]

key-files:
  created:
    - tests/fixtures/cra_valid.tl
  modified:
    - src/interp.rs
    - src/main.rs
    - stdlib/legal.tl

key-decisions:
  - "DORA RTS severity uses cascading priority: critical > high > medium > low with compound conditions"
  - "DoraCitIncident uses immutable-update set_field pattern (consistent with MpcSession)"
  - "program_mentions_identifier() walks full AST for DoraCitIncident detection in Art.19 check"
  - "Notification timeline is informational-only (runtime enforcement, not compile-time)"

patterns-established:
  - "DORA ICT incident logging via DoraCitIncident sentinel type"
  - "AST identifier walker for audit feature detection (reusable for future passes)"

requirements-completed: [DORA-01, DORA-02, DORA-03]

# Metrics
duration: 13min
completed: 2026-03-17
---

# Phase 30 Plan 03: DORA ICT Incident Logging and Audit Summary

**DORA Art.19 ICT incident sentinels with RTS severity classification, --dora audit report, and CRA/NIS2/DORA stdlib type stubs**

## Performance

- **Duration:** 13 min
- **Started:** 2026-03-17T15:50:24Z
- **Completed:** 2026-03-17T16:03:49Z
- **Tasks:** 2 (Task 1 TDD: 3 commits, Task 2: 1 commit)
- **Files modified:** 4

## Accomplishments
- DoraCitIncident.new/classify/report/set_field sentinels in interpreter with 14 DORA Art.19 required fields
- DORA RTS severity classification: critical (impaired + long duration/massive data), high (impaired or >10% clients or >5K records), medium (>1% clients or >2h or cross-border), low (all else)
- `tallow audit --dora` generates structured compliance report with Art.17 ICT risk mgmt, Art.19 incident reporting capability, Art.21 notification timeline (text and JSON output)
- stdlib/legal.tl now documents all three EU regulatory frameworks (CRA, NIS2, DORA) with complete type stubs
- Test fixture cra_valid.tl with @cra_class, NIS2 sha1, and DoraCitIncident incident logging

## Task Commits

Each task was committed atomically:

1. **Task 1 RED: Add failing DORA tests** - `52108e3` (test)
2. **Task 1 GREEN: Implement DoraCitIncident sentinels** - `3b11086` (feat)
3. **Task 2: DORA audit, stdlib stubs, test fixture** - `886da98` (feat)

_Note: Task 1 used TDD (RED then GREEN). No refactor phase needed._

## Files Created/Modified
- `src/interp.rs` - DoraCitIncident module sentinel + new/set_field/classify/report dispatch + dora_classify_severity() helper + 8 tests
- `src/main.rs` - run_dora_audit() replacing placeholder + program_mentions_identifier/stmt/expr AST walkers
- `stdlib/legal.tl` - CRA (CraClass, CraReport, CraCheckItem), NIS2 (BsiStatus, AlgorithmPolicy, Nis2Report, Nis2Measure), DORA (DoraSeverity, DoraCitIncident) type stubs
- `tests/fixtures/cra_valid.tl` - Test fixture with @cra_class, NIS2 sha1 usage, and DoraCitIncident incident logging

## Decisions Made
- DORA RTS severity uses cascading priority (critical > high > medium > low) with compound conditions matching the regulatory text
- DoraCitIncident uses the same immutable-update pattern as MpcSession (set_field returns new struct)
- Art.19 incident detection uses full AST walk via program_mentions_identifier() -- reusable for future audit features
- Notification timeline (4h/72h/1mo) is informational only -- actual enforcement is runtime, not compile-time

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed i128 to i64 conversion for serde_json**
- **Found during:** Task 1 GREEN (implementing DoraCitIncident.report)
- **Issue:** Value::Int is i128 in Tallow but serde_json::Number::from() only accepts up to i64
- **Fix:** Cast i128 to i64 before passing to serde_json
- **Files modified:** src/interp.rs
- **Verification:** Compilation succeeds, report test passes
- **Committed in:** 3b11086

**2. [Rule 1 - Bug] Fixed AST type mismatches in identifier walker**
- **Found during:** Task 2 (implementing program_mentions_identifier)
- **Issue:** Used ExprKind::Identifier (doesn't exist) instead of ExprKind::Ident; StmtKind::Expr(expr) vs Expr{expr}; Block vs &[Stmt]
- **Fix:** Corrected all AST pattern matches to actual Tallow AST types
- **Files modified:** src/main.rs
- **Verification:** Compilation succeeds, audit produces correct output
- **Committed in:** 886da98

---

**Total deviations:** 2 auto-fixed (2 bugs)
**Impact on plan:** Both fixes necessary for correct compilation. No scope creep.

## Issues Encountered
None beyond the auto-fixed type issues above.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Phase 30 (EU Regulatory Compliance Suite) is now fully complete: CRA pass + SBOM (Plan 01), NIS2 crypto policy (Plan 02), DORA ICT incidents (Plan 03)
- All three EU frameworks have compiler passes, audit commands, and stdlib type stubs
- Ready for Phase 31 (EU AI Act Agent Compliance) or other downstream phases

---
*Phase: 30-eu-regulatory-compliance-suite*
*Completed: 2026-03-17*
