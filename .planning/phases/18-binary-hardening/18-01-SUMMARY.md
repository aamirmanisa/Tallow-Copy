---
phase: 18-binary-hardening
plan: 01
subsystem: codegen
tags: [llvm, hardening, sspstrong, cet, stack-canary, control-flow-integrity]

requires:
  - phase: none
    provides: standalone codegen.rs changes
provides:
  - LLVM IR attribute group #0 with sspstrong and uwtable on all define statements
  - CET module flags (cf-protection-branch and cf-protection-return) in emitted IR
  - Clang -fcf-protection=full and /CETCOMPAT flags for compiled binaries
affects: [codegen, binary-output, security]

tech-stack:
  added: []
  patterns: [LLVM attribute groups for hardening, module-level metadata flags]

key-files:
  created: []
  modified: [src/codegen.rs]

key-decisions:
  - "Emit hardening attributes unconditionally -- all Tallow binaries get stack canaries and CET"
  - "Use attribute group #0 pattern -- standard LLVM approach, extensible for future attributes"

patterns-established:
  - "All define statements must include #0 attribute reference"
  - "Hardening metadata emitted after all function definitions, before Ok(ir)"

requirements-completed: [HARDEN-01, HARDEN-02, HARDEN-03]

duration: 59min
completed: 2026-03-06
---

# Phase 18 Plan 01: Binary Hardening Summary

**LLVM IR hardening with sspstrong stack canaries, uwtable unwind tables, and Intel CET control-flow integrity on all emitted functions**

## Performance

- **Duration:** 59 min
- **Started:** 2026-03-06T05:22:43Z
- **Completed:** 2026-03-06T06:22:05Z
- **Tasks:** 2
- **Files modified:** 1

## Accomplishments
- All 6 define emission sites in codegen.rs now include #0 attribute reference
- Attribute group emits sspstrong (stack canaries) and uwtable (unwind tables) for every function
- CET module flags enable Intel IBT (indirect branch tracking) and shadow stack protection
- Clang invocation includes -fcf-protection=full and /CETCOMPAT (Windows linker flag)
- 3 new hardening-specific tests verify all mechanisms
- 22 existing test assertions updated for #0 specificity
- Full suite: 3041 passed, 0 failed

## Task Commits

Each task was committed atomically:

1. **Task 1: Add hardening attributes, module flags, and clang flags** (TDD)
   - `0d4a13e` (test: add failing hardening tests)
   - `fe95714` (feat: add binary hardening to LLVM IR codegen)
2. **Task 2: Update existing test assertions for #0 attribute suffix** - `192f0d6` (chore)

## Files Created/Modified
- `src/codegen.rs` - Added #0 suffix to 6 define sites, attribute group block, CET module flags, clang hardening flags, 3 new tests, 22 updated assertions

## Decisions Made
- Hardening is unconditional: every compiled Tallow binary gets stack canaries and CET flags regardless of optimization level
- Used LLVM attribute group #0 pattern which is extensible for future hardening attributes (e.g., shadow-call-stack)
- CET uses behavior ID 8 (Error) for cf-protection flags -- strictest enforcement

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- All codegen hardening complete, binary output now includes security metadata
- Ready for Phase 18 Plan 02 (if any additional hardening plans exist)
- CET enforcement requires Intel Tiger Lake+ or AMD Zen 3+ CPUs; gracefully ignored on older hardware

---
*Phase: 18-binary-hardening*
*Completed: 2026-03-06*
