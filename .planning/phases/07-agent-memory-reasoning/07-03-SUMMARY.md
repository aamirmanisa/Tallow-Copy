---
phase: 07-agent-memory-reasoning
plan: 03
subsystem: agent-reasoning
tags: [reasoning, llm, rule-engine, openai, ollama, cloud-llm, local-llm, brain]

# Dependency graph
requires:
  - phase: 07-agent-memory-reasoning (plan 02)
    provides: Brain struct with working/episodic/semantic/procedural memory regions, interpreter dispatch
provides:
  - ReasoningBackend enum with CloudLLM, LocalLLM, RuleEngine variants
  - reason_with_backend() dispatch function with timing and chain logging
  - Cloud LLM backend (OpenAI-compatible HTTP POST)
  - Local LLM backend (Ollama HTTP POST)
  - Rule-based reasoning engine with priority-sorted condition-action evaluation
  - brain.reason(), brain.reasoning_chain(), brain.add_rule() interpreter methods
  - Auditable reasoning chain (capped at 1000 steps)
affects: [08-agent-planning-goals, 09-agent-communication, 10-agent-autonomy]

# Tech tracking
tech-stack:
  added: [ureq Agent with timeout_global for LLM HTTP calls]
  patterns: [pluggable backend enum dispatch, parse helpers for testable JSON response handling, working memory as rule context]

key-files:
  created: [src/agent_reasoning.rs]
  modified: [src/agent_memory.rs, src/interp.rs, src/lib.rs]

key-decisions:
  - "ureq v3 Agent config with timeout_global instead of per-request .timeout() (v3 API change)"
  - "Cloud URL resolution: auto-append /v1/chat/completions if URL doesn't end with /completions or /chat"
  - "Rule engine matches conditions against both key and value of working memory items, case-insensitive"
  - "Reasoning chain capped at 1000 entries with oldest-first eviction"
  - "parse_cloud_response and parse_local_response as public helpers for unit testing without network"
  - "Working memory items collected as Vec<(String, String)> context for rule engine evaluation"

patterns-established:
  - "Pluggable backend enum: ReasoningBackend::from_config() factory from string config values"
  - "Testable HTTP response parsing: extract JSON parse logic into standalone public functions"
  - "Reasoning audit chain: every reason() call auto-logs with step_number, backend, prompt, response, timestamp, duration"

requirements-completed: [AGRN-01, AGRN-02, AGRN-03, AGRN-04, AGRN-05]

# Metrics
duration: 22min
completed: 2026-03-04
---

# Phase 7 Plan 3: Agent Reasoning Engine Summary

**Pluggable reasoning engine with cloud LLM (OpenAI), local LLM (Ollama), and rule-based backends behind brain.reason() with auditable chain logging**

## Performance

- **Duration:** 22 min
- **Started:** 2026-03-04T04:53:08Z
- **Completed:** 2026-03-04T05:14:54Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- Created agent_reasoning.rs with ReasoningBackend enum (CloudLLM, LocalLLM, RuleEngine) and full dispatch logic
- Cloud LLM backend makes OpenAI-compatible HTTP POST with configurable URL, model, and API key
- Local LLM backend calls Ollama API with stream:false for synchronous response
- Rule engine evaluates sorted condition-action rules against working memory context
- brain.reason() dispatches to configured backend, logs step to auditable reasoning chain
- brain.reasoning_chain() returns array of ReasoningStep structs for inspection
- brain.add_rule() dynamically adds rules to the rule engine backend
- 36 total new tests (30 unit + 6 integration), zero regressions in 2715-test suite

## Task Commits

Each task was committed atomically:

1. **Task 1: Reasoning engine module with cloud LLM, local LLM, and rule-based backends** - `6f97a15` (feat)
2. **Task 2: Interpreter reasoning dispatch and end-to-end integration tests** - `0559db5` (feat)

## Files Created/Modified
- `src/agent_reasoning.rs` - Complete reasoning engine: ReasoningBackend enum, reason_with_backend dispatch, cloud/local/rule backends, parse helpers, 30 unit tests
- `src/agent_memory.rs` - Added url field to BrainConfig, reasoning_backend field to Brain, record_reasoning_step/get_reasoning_chain/add_rule methods
- `src/interp.rs` - Added brain.reason(), brain.reasoning_chain(), brain.reasoning_chain_len(), brain.add_rule() dispatch, 6 integration tests
- `src/lib.rs` - Registered pub mod agent_reasoning

## Decisions Made
- Used ureq v3 Agent::config_builder().timeout_global() instead of per-request .timeout() (ureq v3 moved timeout to agent config)
- Cloud URL resolution: if api_url ends with /completions or /chat, use as-is; otherwise append /v1/chat/completions
- Rule engine matches conditions against both key AND value of working memory items, case-insensitive substring match
- Reasoning chain capped at 1000 entries with oldest-first drain eviction
- Extracted parse_cloud_response and parse_local_response as public functions for unit testing with mock JSON
- Working memory items passed as Vec<(String, String)> context, plus prompt itself matched against rules

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Fixed ureq v3 timeout API**
- **Found during:** Task 1 (agent_reasoning.rs creation)
- **Issue:** ureq v3 does not have .timeout() on RequestBuilder; timeout must be set on Agent via config_builder
- **Fix:** Used Agent::config_builder().timeout_global(Some(Duration)).build().new_agent() pattern
- **Files modified:** src/agent_reasoning.rs
- **Verification:** cargo build succeeds, all tests pass
- **Committed in:** 6f97a15 (Task 1 commit)

---

**Total deviations:** 1 auto-fixed (1 blocking)
**Impact on plan:** API compatibility fix required for ureq v3. No scope change.

## Issues Encountered
- Pre-existing stack overflow in `fibonacci` test (naive fib(10) recursion in test harness with default stack). Resolved by running with RUST_MIN_STACK=8388608. Not caused by plan changes.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Agent reasoning engine complete: brain.reason() dispatches to CloudLLM, LocalLLM, or RuleEngine
- Phase 7 (Agent Memory & Reasoning) is now fully complete (all 3 plans done)
- Ready for Phase 8 (Agent Planning & Goals) which builds on memory + reasoning foundation

## Self-Check: PASSED

All created files verified present. Both task commits (6f97a15, 0559db5) confirmed in git log.

---
*Phase: 07-agent-memory-reasoning*
*Completed: 2026-03-04*
