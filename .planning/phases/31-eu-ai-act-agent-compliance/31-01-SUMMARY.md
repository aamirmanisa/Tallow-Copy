---
phase: 31-eu-ai-act-agent-compliance
plan: 01
subsystem: compiler-passes
tags: [ai-act, eu-regulation, annotations, risk-management, art9]

# Dependency graph
requires:
  - phase: 25-security-compiler-passes
    provides: AI Act pass (@ai_risk_level validation, E14xx errors)
  - phase: 30-eu-regulatory-compliance-suite
    provides: EU regulatory framework (CRA, NIS2, DORA)
provides:
  - "@ai_system annotation with Art.9 risk management sub-field validation"
  - "E1403 error for missing Art.9 fields, E1406 for non-function usage"
  - "W1402 migration warning from @ai_risk_level to @ai_system"
  - "AiRiskLevel enum and AiSystemInfo struct stubs in stdlib/legal.tl"
affects: [31-02-PLAN, 31-03-PLAN]

# Tech tracking
tech-stack:
  added: []
  patterns: [dual-annotation-validation, named-arg-risk-extraction]

key-files:
  created: []
  modified:
    - src/ai_act_pass.rs
    - stdlib/legal.tl

key-decisions:
  - "@ai_system uses named arg (risk: .high) vs @ai_risk_level positional (.high) -- distinguishes new vs legacy"
  - "W1402 emitted for both legacy @ai_risk_level(.high) and @ai_system(.high) without art9 -- encourages migration"
  - "Art.9 sub-fields (risk_assessment, mitigation_measures, testing_metrics, residual_risk) are independent of existing HIGH_RISK_REQUIRED_FIELDS"

patterns-established:
  - "extract_risk_level helper handles both annotation formats uniformly"
  - "has_field_true helper for boolean annotation arg checking"

requirements-completed: [AIAC-01, AIAC-02]

# Metrics
duration: 4min
completed: 2026-03-17
---

# Phase 31 Plan 01: @ai_system Annotation & Art.9 Validation Summary

**Dual @ai_system/@ai_risk_level annotation support with Art.9 risk management sub-field validation for EU AI Act high-risk systems**

## Performance

- **Duration:** 4 min
- **Started:** 2026-03-17T19:21:05Z
- **Completed:** 2026-03-17T19:25:59Z
- **Tasks:** 2/2
- **Files modified:** 2

## Accomplishments
- Extended ai_act_pass.rs with @ai_system annotation accepting named `risk:` arg and Art.9 sub-fields
- Added E1403 (missing Art.9 fields), E1406 (non-function), W1402 (migration/missing art9) error codes
- Full backward compatibility: all 8 existing @ai_risk_level tests pass unchanged
- 17 total tests passing (8 existing + 9 new)
- AiRiskLevel enum and AiSystemInfo struct stubs added to stdlib/legal.tl

## Task Commits

Each task was committed atomically:

1. **Task 1: Extend ai_act_pass.rs with @ai_system annotation and Art.9 validation** - `34e4b40` (feat)
2. **Task 2: Add AI Act type stubs to stdlib/legal.tl** - `466b4c3` (feat)

## Files Created/Modified
- `src/ai_act_pass.rs` - Extended with @ai_system annotation, Art.9 validation, extract_risk_level/has_field_true helpers, E1403/E1406/W1402 codes, 9 new tests
- `stdlib/legal.tl` - Added AiRiskLevel enum (Prohibited/High/Limited/Minimal) and AiSystemInfo struct for Art.71 registration

## Decisions Made
- @ai_system uses named arg `risk: .high` to distinguish from @ai_risk_level positional `.high` -- enables richer annotation syntax
- W1402 emitted for both: legacy @ai_risk_level(.high) suggesting migration AND @ai_system(risk: .high) without art9: true
- Art.9 sub-fields (risk_assessment, mitigation_measures, testing_metrics, residual_risk) are separate from existing HIGH_RISK_REQUIRED_FIELDS (human_oversight, risk_assessment, data_governance, transparency)

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- @ai_system annotation foundation ready for Art.12 logging (plan 02) and Art.13/14 transparency/oversight (plan 03)
- All error codes in E14xx range, consistent with existing AI Act pass pattern

## Self-Check: PASSED

- [x] src/ai_act_pass.rs exists
- [x] stdlib/legal.tl exists
- [x] 31-01-SUMMARY.md exists
- [x] Commit 34e4b40 exists (Task 1)
- [x] Commit 466b4c3 exists (Task 2)
