---
phase: 09-agent-intelligence
plan: 03
subsystem: agent-reasoning
tags: [llm-policy, tiered-routing, anthropic-api, cost-tracking, token-counting, data-sensitivity, inference-routing]

# Dependency graph
requires:
  - phase: 07-agent-memory-reasoning
    provides: "Brain struct with ReasoningBackend, reason_with_backend dispatch"
  - phase: 09-agent-intelligence
    provides: "EmotionalState on AgentRuntime, agent_telemetry builtin"
provides:
  - "LlmPolicy enum (LocalOnly, RedactPrivate, TeeRequired, AllowCloud) for tiered inference routing"
  - "DataSensitivity enum (Secret, Private, Public) with route_inference() validation"
  - "Anthropic Messages API format detection and response parsing"
  - "Token extraction from OpenAI (prompt_tokens/completion_tokens), Anthropic (input_tokens/output_tokens), Ollama (prompt_eval_count/eval_count)"
  - "LlmCostTracker with per-model pricing, budget enforcement, and per-call accumulation"
  - "E0950 compile error: secret types require llm_policy: .local_only"
  - "W0951 warning: private types with allow_cloud policy"
  - "agent_llm_cost() and agent_llm_tokens() builtins for cost telemetry"
  - "Tiered routing check before every brain.reason() call"
affects: [agent-reasoning, agent-runtime, interp]

# Tech tracking
tech-stack:
  added: []
  patterns: [tiered-inference-routing, per-model-pricing, data-sensitivity-policy-matrix, anthropic-messages-api]

key-files:
  created: []
  modified:
    - src/agent_reasoning.rs
    - src/agent_pass.rs
    - src/agent_safety_pass.rs
    - src/agent_runtime.rs
    - src/interp.rs
    - src/typeck.rs

key-decisions:
  - "DataSensitivity derived from LlmPolicy annotation: local_only/tee_required -> Secret, redact_private -> Private, allow_cloud -> Public"
  - "Anthropic detection via URL substring matching (anthropic.com or claude)"
  - "E0950 requires explicit llm_policy: .local_only for secret types (no default safe fallback)"
  - "TeeRequired treated as LocalOnly in runtime routing but not in compile-time E0950 check (future TEE support)"
  - "Model pricing uses substring matching (gpt-4o, gpt-4, gpt-3.5, claude-opus/sonnet/haiku)"
  - "Local/unknown models have zero cost (free inference)"
  - "Budget enforcement checked after each reason() call, not before"
  - "agent_emotional_summary() extended with 4 LLM cost fields for unified observability"
  - "agent_telemetry() extended with 5 LLM fields (input_tokens, output_tokens, cost_usd, calls, budget_remaining)"

patterns-established:
  - "Tiered routing: sensitivity + policy -> backend validation before inference dispatch"
  - "LlmCostTracker on AgentRuntime for per-agent cost accounting"
  - "agent_llm_cost() / agent_llm_tokens() builtins for Tallow-level cost introspection"
  - "CloudProvider detection from API URL for format selection (OpenAI vs Anthropic)"

requirements-completed: [AGLI-01, AGLI-02, AGLI-03, AGLI-04, AGLI-05]

# Metrics
duration: 23min
completed: 2026-03-04
---

# Phase 9 Plan 3: LLM Inference Routing & Cost Tracking Summary

**Tiered LLM inference routing with secret/private/public data sensitivity, Anthropic Messages API support, llm_policy compile-time annotation (E0950/W0951), and per-agent cost tracking with model-specific pricing and budget enforcement**

## Performance

- **Duration:** 23 min
- **Started:** 2026-03-04T15:56:21Z
- **Completed:** 2026-03-04T16:19:17Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments
- LlmPolicy enum with four variants and DataSensitivity-based tiered routing preventing secret data from reaching cloud APIs
- Anthropic Messages API format detection and response parsing with token extraction from all three backends (OpenAI, Anthropic, Ollama)
- E0950 compile error when secret types + non-local policy; W0951 warning for private types + allow_cloud
- LlmCostTracker on AgentRuntime with per-model pricing table (6 models), budget enforcement, and per-call token accumulation
- agent_llm_cost() and agent_llm_tokens() builtins for runtime cost introspection
- 61 new tests (46 reasoning + 7 safety + 4 agent_pass + 8 runtime + 8 interp integration), total suite at 2884 passing

## Task Commits

Each task was committed atomically:

1. **Task 1: LlmPolicy annotation, tiered routing, Anthropic format, compile-time validation** - `42819be` (feat)
2. **Task 2: LLM cost tracking and interpreter integration** - `6186a24` (feat)

## Files Created/Modified
- `src/agent_reasoning.rs` - LlmPolicy/DataSensitivity enums, route_inference(), CloudProvider detection, parse_anthropic_response(), resolve_anthropic_url(), token extraction from all backends (input_tokens/output_tokens), 46 tests
- `src/agent_pass.rs` - llm_policy field acceptance in @agent_task annotation parsing, 4 new tests
- `src/agent_safety_pass.rs` - E0950 (secret+non-local error) and W0951 (private+allow_cloud warning) checks, check_llm_policy method, 7 new tests
- `src/typeck.rs` - llm_policy field on AgentFunctionInfo, DotIdent parsing for llm_policy values
- `src/agent_runtime.rs` - LlmCostTracker struct, model_pricing() function, llm_cost_tracker and llm_policy fields on AgentRuntime, 8 new unit tests
- `src/interp.rs` - Tiered routing check before brain.reason(), cost tracking after brain.reason(), agent_llm_cost() and agent_llm_tokens() builtins, llm_policy/llm_budget annotation parsing, extended agent_emotional_summary() and agent_telemetry(), 8 new integration tests

## Decisions Made
- DataSensitivity derived from LlmPolicy annotation (local_only -> Secret, redact_private -> Private, allow_cloud -> Public) -- simplest mapping for v1, per-value sensitivity tracking is future work
- Anthropic provider detection via URL substring matching -- covers api.anthropic.com and custom Claude proxies
- E0950 requires explicit llm_policy: .local_only -- no implicit safe default, forcing developers to declare intent
- TeeRequired treated as LocalOnly in runtime routing but flagged by E0950 at compile time -- TEE is future work
- Model pricing uses contains-based matching for flexibility (e.g., "claude-sonnet-4" matches "sonnet")
- Local/unknown models have zero cost -- incentivizes local inference for cost-conscious agents
- Budget enforcement is post-call (after tokens consumed) -- prevents partial work loss from pre-call budget check
- agent_emotional_summary() extended with LLM cost data for unified observability in a single call

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- All Phase 9 plans complete (emotional signals, continual learning, LLM routing + cost tracking)
- Secret data routing guarantee: compile-time E0950 + runtime route_inference() double-check
- Cost tracking ready for production use with budget enforcement
- Anthropic API support enables Claude-based agents alongside OpenAI/local
- All 2884 tests passing, zero regressions

## Self-Check: PASSED

- [x] src/agent_reasoning.rs exists
- [x] src/agent_pass.rs exists
- [x] src/agent_safety_pass.rs exists
- [x] src/agent_runtime.rs exists
- [x] src/interp.rs exists
- [x] src/typeck.rs exists
- [x] Commit 42819be (Task 1) exists
- [x] Commit 6186a24 (Task 2) exists

---
*Phase: 09-agent-intelligence*
*Completed: 2026-03-04*
