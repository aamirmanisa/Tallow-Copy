---
phase: 06-agent-foundation
plan: 04
subsystem: agent-safety
tags: [constitution, hierarchical-enforcement, E08xx, compile-time-safety, agent-boundaries]

# Dependency graph
requires:
  - phase: 06-01
    provides: "AgentLevel enum (L1-L5) and agent_functions registry in TypeEnv"
  - phase: 06-02
    provides: "AgentSafetyPass with level capability validation and inter-agent safety checks"
provides:
  - "Constitution struct with 10 safety constraint fields"
  - "Global constitution hardcoded in compiler (immutable safety floor)"
  - "TOML parsing for [constitution] section in tallow.toml"
  - "Annotation parsing for constitution: .project/.global/path references"
  - "Three-layer merge validation (global > project > agent, restriction-only)"
  - "ConstitutionPass compiler pass with E0800-E0805 error codes"
  - "Prohibited action detection via AST walk"
affects: [06-05, 07-agent-orchestration, 08-agent-memory]

# Tech tracking
tech-stack:
  added: []
  patterns: [three-layer-constitution-hierarchy, restriction-only-merge, prohibited-action-walk]

key-files:
  created: [src/constitution_pass.rs]
  modified: [src/lib.rs, src/main.rs]

key-decisions:
  - "ConstitutionRef enum (.project/.global/path) for annotation-level constitution references"
  - "DotIdent parsing in annotation for constitution: .project and constitution: .global"
  - "L5 agents with explicit constitution fields (max_spawn_depth, etc.) satisfy E0800 even without constitution: reference"
  - "Global constitution require_encryption_output and require_legal_annotation both default true"
  - "Prohibited action detection walks full AST including closures, if-let, match arms"

patterns-established:
  - "Three-layer constitution hierarchy: global (hardcoded) > project (tallow.toml) > agent (annotation)"
  - "Constitution merge is restriction-only: child value must be <= parent for numerics, cannot weaken bools, domains must be subset"
  - "tallow.toml [constitution] section parsed via simple line-by-line string parsing (no TOML crate)"

requirements-completed: [AGCO-01, AGCO-02, AGCO-03, AGCO-04]

# Metrics
duration: 12min
completed: 2026-03-04
---

# Phase 6 Plan 4: Hierarchical Constitution Enforcement Summary

**Three-layer constitution hierarchy (global > project > agent) with E08xx compile-time enforcement, TOML/annotation parsing, and prohibited action detection**

## Performance

- **Duration:** 12 min
- **Started:** 2026-03-04T02:52:19Z
- **Completed:** 2026-03-04T03:04:48Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments
- Hierarchical constitution enforcement with three immutable layers: global (hardcoded), project (tallow.toml), agent (annotation)
- Each layer can only restrict the layer above -- never expand -- validated at compile time
- 6 error codes: E0800 (L5 missing constitution), E0801 (agent exceeds effective), E0802 (project exceeds global), E0804 (prohibited action called), E0805 (missing @legal when constitution requires it)
- Full AST walker for prohibited action detection in agent function bodies
- 36 new tests covering all error codes, merge logic, TOML/annotation parsing

## Task Commits

1. **Task 1: Constitution struct, global constitution, and project constitution parsing** - `pending` (feat)
2. **Task 2: ConstitutionPass compiler pass with E08xx validation** - `pending` (feat)

**Plan metadata:** `pending` (docs: complete plan)

_Note: Commits pending git write permission approval_

## Files Created/Modified
- `src/constitution_pass.rs` - Constitution struct, global constitution, TOML/annotation parsing, merge logic, ConstitutionPass compiler pass, AST walker for prohibited actions, 36 tests
- `src/lib.rs` - Added `pub mod constitution_pass` module registration
- `src/main.rs` - Wired ConstitutionPass into compiler pipeline after AgentSafetyPass, reads tallow.toml for project constitution

## Decisions Made
- **ConstitutionRef enum**: Three modes for annotation: `.project` (inherit from tallow.toml), `.global` (use global only), `"path"` (existing path-based reference)
- **L5 with constitution fields**: L5 agents that specify individual constitution fields (max_spawn_depth, etc.) in the annotation satisfy E0800 even without explicit `constitution: .project/.global`
- **Global defaults**: require_encryption_output=true and require_legal_annotation=true are global defaults, meaning all agents need @legal annotations
- **tallow.toml lookup**: Searches same directory as source file first, then parent directory (handles both `src/main.tl` and `main.tl` layouts)
- **Prohibited action walk**: Full recursive AST traversal covering Call, MethodCall, closures, if/else, match arms, for/while loops, and all expression types

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed AST variant names in walk function**
- **Found during:** Task 1 (initial implementation)
- **Issue:** Used incorrect AST variant names (ArrayLit vs Array, ElseBranch::Else vs ElseBranch::Block, StructLit fields as tuples vs StructLitField)
- **Fix:** Corrected all variant names to match actual ast.rs definitions
- **Files modified:** src/constitution_pass.rs
- **Verification:** Compilation successful, all tests pass

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** Minor naming fix, no scope change.

## Issues Encountered
- Git write operations (git add, git commit) blocked by sandbox permissions during execution. All code is implemented and tested but commits are pending.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Constitution enforcement foundation complete
- Ready for Plan 05 (if applicable) or Phase 7 (Agent Orchestration)
- All 2641 tests passing (36 new in this plan)

## Self-Check: PASSED

- FOUND: src/constitution_pass.rs (56941 bytes)
- FOUND: src/lib.rs (329 bytes)
- FOUND: src/main.rs (76022 bytes)
- FOUND: .planning/phases/06-agent-foundation/06-04-SUMMARY.md (5783 bytes)
- Tests: 2641 passing, 0 failed (36 new in this plan)
- Commits: PENDING (git write operations blocked by sandbox)

---
*Phase: 06-agent-foundation*
*Completed: 2026-03-04*
