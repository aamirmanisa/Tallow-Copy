---
phase: 08-agent-replication-communication
plan: 01
subsystem: agent-runtime
tags: [spawn-agent, catch-unwind, budget-split, channel-encryption, crash-isolation]

requires:
  - phase: 06-agent-foundation
    provides: "AgentRuntime, ResourceBudget, TrustScoreRegistry, @agent_task annotation parsing"
provides:
  - "ResourceBudget::split_for_child for hierarchical budget propagation"
  - "spawn_agent() interpreter builtin with crash isolation"
  - "agent_comm module with encrypt/decrypt channel message helpers"
  - "Spawn depth and total agent tracking on AgentRuntime"
affects: [08-agent-replication-communication, 09-agent-coordination, 10-final-integration]

tech-stack:
  added: []
  patterns: [reservation-based-budget-splitting, catch-unwind-crash-isolation, ctr-mode-channel-encryption]

key-files:
  created: [src/agent_comm.rs]
  modified: [src/agent_runtime.rs, src/interp.rs, src/lib.rs]

key-decisions:
  - "Reservation-based budget splitting (requests_reserved/memory_reserved fields) instead of reducing max_requests -- prevents parent budget check from failing after child allocation"
  - "Value::Err from child bail propagated directly (not wrapped in Value::Ok) so match Err arm works correctly"
  - "Default spawn depth of 3 levels for new AgentRuntime (configurable via with_spawn_limits)"
  - "CTR-mode SHA-256 encryption reused from browser/session.rs pattern for channel messages"

patterns-established:
  - "spawn_agent returns Result: Ok(value) on success, Err(msg) on child error or crash"
  - "Parent runtime save/restore pattern: take() before child, restore after regardless of outcome"
  - "Budget reservation model: split_for_child increments reserved counters, remaining = max - used - reserved"

requirements-completed: [AGSR-01, AGSR-02, AGSR-03, AGSR-04]

duration: 11min
completed: 2026-03-04
---

# Phase 8 Plan 01: Agent Self-Replication Summary

**spawn_agent() builtin with catch_unwind crash isolation, ResourceBudget::split_for_child with reservation tracking, and encrypted agent channel messaging**

## Performance

- **Duration:** 11 min
- **Started:** 2026-03-04T13:34:19Z
- **Completed:** 2026-03-04T13:45:40Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- ResourceBudget::split_for_child correctly carves child budgets from parent remaining using reservation counters
- spawn_agent() interpreter builtin creates isolated child agent execution with catch_unwind crash isolation
- agent_comm.rs provides SHA-256 CTR-mode encrypt/decrypt for inter-agent channel messages
- Spawn depth (remaining_spawn_depth) and total agent count tracking with can_spawn()/record_spawn()
- 30 new tests (10 split_for_child + 4 spawn depth + 7 encryption + 9 spawn_agent integration)

## Task Commits

Each task was committed atomically:

1. **Task 1: ResourceBudget splitting and agent_comm module scaffold** - `bb99d47` (feat)
2. **Task 2: spawn_agent interpreter builtin with crash isolation** - `797a5bf` (feat)

## Files Created/Modified
- `src/agent_comm.rs` - New module: encrypt_channel_message/decrypt_channel_message with SHA-256 CTR+MAC
- `src/agent_runtime.rs` - split_for_child, memory_remaining, requests_reserved/memory_reserved, spawn depth/count tracking, with_spawn_limits constructor
- `src/interp.rs` - spawn_agent() builtin: function lookup, annotation check, budget propagation, catch_unwind isolation, trust tracking
- `src/lib.rs` - Added pub mod agent_comm

## Decisions Made
- **Reservation-based splitting**: Instead of reducing parent's max_requests (which would cause `0 >= 0` budget exhaustion), we track `requests_reserved` and `memory_reserved` counters. `remaining = max - used - reserved`. This lets the parent continue operating after allocating budgets to children.
- **Value::Err propagation**: When a child agent uses `bail`, the interpreter returns `Value::Err(...)`. spawn_agent detects this and returns it directly (not wrapped in `Value::Ok`), so the Tallow match `Err(e)` arm works correctly.
- **Default spawn depth 3**: New AgentRuntime defaults to 3 levels of nesting. Configurable via `with_spawn_limits()`.
- **Channel encryption pattern**: Reused the SHA-256 CTR-mode + MAC pattern from browser/session.rs -- same derive_key, keystream_block, constant-time MAC comparison.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed budget splitting approach**
- **Found during:** Task 2 (spawn_agent integration tests)
- **Issue:** Reducing parent's `max_requests` by child allocation caused `requests_used >= max_requests` (0 >= 0) to trigger budget exhaustion on the parent after allocating all remaining budget to children.
- **Fix:** Changed to reservation-based model: added `requests_reserved` and `memory_reserved` fields to ResourceBudget. `requests_remaining()` now returns `max - used - reserved`. Parent's max stays unchanged.
- **Files modified:** src/agent_runtime.rs
- **Verification:** All 10 split_for_child tests + 9 spawn_agent integration tests pass
- **Committed in:** 797a5bf (Task 2 commit)

**2. [Rule 1 - Bug] Fixed Value::Err wrapping in spawn_agent**
- **Found during:** Task 2 (spawn_agent_child_error_not_crash test)
- **Issue:** Child `bail` returns `Ok(Value::Err(...))` from exec_block, but spawn_agent wrapped it in `Value::Ok(Value::Err(...))`, so Tallow match saw `Ok(Err("..."))` instead of `Err("...")`.
- **Fix:** Added check: if child returns `Value::Err`, propagate directly without wrapping in `Value::Ok`.
- **Files modified:** src/interp.rs
- **Verification:** spawn_agent_child_error_not_crash test passes
- **Committed in:** 797a5bf (Task 2 commit)

---

**Total deviations:** 2 auto-fixed (2 bugs, Rule 1)
**Impact on plan:** Both fixes necessary for correctness. No scope creep.

## Issues Encountered
None beyond the auto-fixed bugs above.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- spawn_agent() builtin ready for use in agent orchestration patterns
- agent_comm encryption ready for inter-agent message passing (Plan 02)
- ResourceBudget::split_for_child provides hierarchical budget propagation for multi-agent systems
- Full test suite passes: 2745 tests, 0 failures

## Self-Check: PASSED

All files exist, all commits verified.

---
*Phase: 08-agent-replication-communication*
*Completed: 2026-03-04*
