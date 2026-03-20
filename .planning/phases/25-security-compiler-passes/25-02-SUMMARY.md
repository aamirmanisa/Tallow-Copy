---
phase: 25-security-compiler-passes
plan: 02
subsystem: compiler
tags: [contracts, property-testing, requires, ensures, invariant, annotations]

requires:
  - phase: 24-supply-chain-audit
    provides: compiler pass infrastructure (two-phase pattern)
provides:
  - "@requires/@ensures/@invariant contract annotations with compile-time validation"
  - "@property annotation with 100-trial random testing and shrinking"
  - "Runtime contract enforcement in interpreter"
  - "Expression-capable annotation argument parser"
affects: [codegen, lsp, stdlib-test]

tech-stack:
  added: []
  patterns: ["contract annotation two-phase validation", "expression args in annotations", "property-based test runner with shrinking"]

key-files:
  created:
    - src/contract_pass.rs
    - tests/fixtures/contracts.tl
  modified:
    - src/lib.rs
    - src/main.rs
    - src/interp.rs
    - src/parser.rs

key-decisions:
  - "Parser extended to support full expressions in annotation args (backtrack on operator detection)"
  - "Contract checks injected at user-defined function call site in interpreter (line 3828)"
  - "Property test runner discovers @property functions alongside test_* functions"
  - "E13xx error code range for contract pass diagnostics"

patterns-established:
  - "Expression annotation args: backtrack in parse_annotation_arg when operator follows ident"
  - "Property test random generation: type-keyed dispatch for i32/i64/u32/u64/f64/bool/String"

requirements-completed: [SECPASS-02, SECPASS-03]

duration: 23min
completed: 2026-03-07
---

# Phase 25 Plan 02: Contract Programming and Property-Based Testing Summary

**@requires/@ensures/@invariant contract annotations with compile-time validation + @property random testing (100 trials with shrinking)**

## Performance

- **Duration:** 23 min
- **Started:** 2026-03-07T00:43:59Z
- **Completed:** 2026-03-07T01:07:25Z
- **Tasks:** 3
- **Files modified:** 6

## Accomplishments
- ContractPass validates @requires, @ensures, @invariant, @property with E1300-E1306 error codes
- Runtime contract enforcement: precondition/postcondition/invariant checks in interpreter
- Property-based test runner: 100 random trials per @property function with basic shrinking
- Parser extended to support full expressions as annotation arguments

## Task Commits

Each task was committed atomically:

1. **Task 1: Create contract_pass.rs** - `705f81c` (feat)
2. **Task 2: Interpreter contract checks + property execution** - `d94de2a` (feat)
3. **Task 3: Wire into pipeline + test fixture** - `d309843` (feat)

## Files Created/Modified
- `src/contract_pass.rs` - Two-phase validation pass for contract and property annotations (10 unit tests)
- `src/interp.rs` - @requires precondition, @ensures postcondition, @invariant checks at call site; call_fn_with_args() API
- `src/main.rs` - ContractPass wired as Phase 16; property test discovery and execution in tallow test
- `src/parser.rs` - Expression annotation args: backtrack when operator follows ident in annotation
- `src/lib.rs` - pub mod contract_pass registration
- `tests/fixtures/contracts.tl` - factorial + absolute + prop_absolute_non_negative property test

## Decisions Made
- Parser extended to support full expressions in annotation args via backtrack on operator detection (Rule 3 -- blocking: annotations like `@requires(n > 0)` failed to parse without this)
- E13xx error codes allocated for contract pass (E1300-E1306, W1300)
- Property test runner generates random values in range -1000..1000 for integers, 0..20 length for strings
- Basic shrinking tries zero/empty values as counterexample simplification

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Parser cannot handle expression annotation args**
- **Found during:** Task 3 (running contracts.tl fixture)
- **Issue:** `@requires(n > 0)` failed to parse -- parser treated `n` as positional ident and choked on `>`
- **Fix:** Added operator lookahead in `parse_annotation_arg` with backtrack to full expression parsing
- **Files modified:** src/parser.rs
- **Verification:** contracts.tl parses and runs correctly
- **Committed in:** d309843 (Task 3 commit)

---

**Total deviations:** 1 auto-fixed (1 blocking)
**Impact on plan:** Parser fix essential for contract annotations to work. No scope creep.

## Issues Encountered
None beyond the parser fix above.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Contract system fully operational for compile-time validation and runtime enforcement
- Property-based testing integrated into `tallow test` command
- Ready for Phase 26+ features that may use contract annotations

---
*Phase: 25-security-compiler-passes*
*Completed: 2026-03-07*
