# Phase 9: Agent Intelligence - Research

**Researched:** 2026-03-04
**Domain:** Agent emotional modeling, continual learning, sandboxed extension, LLM integration
**Confidence:** HIGH

## Summary

Phase 9 adds four capabilities to the Tallow agent system: emotional signals (confidence/urgency/uncertainty) that affect agent behavior, continual learning with skill accumulation and memory rollback, sandboxed runtime function creation, and tiered LLM inference routing with cost tracking.

The existing codebase provides strong foundations. The Brain struct (agent_memory.rs) already has four memory regions including ProceduralMemory with versioned skills in SQLite. The AgentRuntime (agent_runtime.rs) already tracks resource budgets. The ReasoningBackend (agent_reasoning.rs) already supports CloudLLM/LocalLLM/RuleEngine with token counting. This phase extends these existing systems rather than building from scratch.

The critical insight is that Tallow is an interpreted language with a tree-walking interpreter -- the interpreter IS the sandbox. Sandboxed extension does NOT require wasmtime or WASM. Runtime-created functions are Tallow AST nodes stored in procedural memory and evaluated through the existing interpreter with restricted permissions. Type modification is blocked by not exposing type-definition AST construction to agents.

**Primary recommendation:** Extend the existing Brain, AgentRuntime, and ReasoningBackend structs with emotional signals, learning loops, memory snapshots, and LLM routing/cost tracking. No new crates needed -- all four sub-features build on rusqlite, ureq, and serde_json already in the dependency tree.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| AGEM-01 | Confidence signal (0.0-1.0) affects decision thresholds | EmotionalState struct on AgentRuntime; confidence modulates checkpoint frequency and decision branching |
| AGEM-02 | Urgency signal affects resource allocation priority | Urgency field scales rate limits and concurrency caps upward when high |
| AGEM-03 | Uncertainty signal triggers checkpoint/human review | When uncertainty > threshold, force StepAction::PauseForHumanCheckpoint |
| AGEM-04 | Signals are observable in agent telemetry | Signals exposed via runtime.summary() and brain telemetry methods |
| AGLR-01 | Skill accumulation -- agents save learned functions to procedural memory | Existing ProceduralMemory.store() extended with AST body serialization |
| AGLR-02 | Strategy refinement -- agents adjust approach based on outcome history | EpisodicMemory outcome records feed back into signal adjustment (confidence decay on failure) |
| AGLR-03 | Memory rollback -- revert to previous memory snapshot | SQLite SAVEPOINT/ROLLBACK TO mechanism on Brain's shared connection |
| AGLR-04 | Memory quarantine -- flag suspect memories for human review | Quarantine boolean column + filter in recall queries |
| AGLR-05 | Sandboxed extension -- agents can create new functions but NOT modify types | Parser.parse_fn() on runtime strings, restricted ExprKind set, no StructDecl/EnumDecl/TypeAlias |
| AGLI-01 | Tiered inference routing -- secret to local only, private to local/TEE, public to any | LlmPolicy enum checked against type sensitivity before routing to backend |
| AGLI-02 | Embedded local inference (llama.cpp-style, bundled with binary) | Existing LocalLLM backend via Ollama HTTP API; true embedded deferred to codegen phase |
| AGLI-03 | External API inference (Anthropic, OpenAI, etc.) | Existing CloudLLM backend extended with Anthropic Messages API format detection |
| AGLI-04 | llm_policy annotation on @agent_task | New annotation field parsed in agent_pass, validated in agent_safety_pass |
| AGLI-05 | Cost tracking per agent (token counts, USD cost, budget remaining) | LlmCostTracker struct on AgentRuntime with per-model pricing table |
</phase_requirements>

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| rusqlite | 0.34 (bundled) | Memory snapshots, skill storage, quarantine flags | Already in project; SAVEPOINT support built into SQLite |
| serde_json | 1 | AST serialization for skill bodies, LLM request/response | Already in project; used for channel messages, LLM APIs |
| ureq | 3 | LLM API calls (OpenAI, Anthropic, Ollama) | Already in project; blocking HTTP matches interpreter model |
| chrono | 0.4 | Timestamps for emotional signal decay, cost tracking | Already in project; used for audit logs |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| sha2 | 0.10 | Content hashing for memory deduplication | Already in project; used for session encryption |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Interpreter sandbox | wasmtime (WASM) | wasmtime adds ~20MB to binary, massive complexity; interpreter-level restriction is simpler and sufficient for v0.1 |
| Ollama HTTP API | llama-cpp-2 crate (embedded) | True embedded inference requires C++ build chain, GGUF model bundling; Ollama API is proven, already works in Phase 7 |
| Manual cost tracking | langfuse/traceloop SDK | External observability platforms add dependencies and network calls; simple in-process tracking matches Tallow's self-contained philosophy |

**Installation:** No new crate dependencies required. All four sub-features build on the existing dependency tree.

## Architecture Patterns

### Recommended Project Structure

```
src/
├── agent_memory.rs       # Brain + 4 memory regions (EXTEND: snapshots, quarantine, skill AST storage)
├── agent_reasoning.rs    # ReasoningBackend dispatch (EXTEND: tiered routing, cost tracking)
├── agent_runtime.rs      # AgentRuntime safety (EXTEND: EmotionalState, LlmCostTracker)
├── agent_safety_pass.rs  # Compile-time validation (EXTEND: llm_policy annotation validation)
├── agent_pass.rs         # @agent_task annotation parsing (EXTEND: llm_policy field)
├── interp.rs             # Interpreter (EXTEND: signal-aware branching, runtime fn creation)
└── ast.rs                # AST types (no changes needed for this phase)
```

### Pattern 1: EmotionalState as Runtime Struct

**What:** A simple struct with three f64 signals (confidence, urgency, uncertainty) attached to AgentRuntime, updated after each reasoning step and external operation.
**When to use:** Every agent execution -- signals are always present, always observable.

```rust
/// Emotional signals that modulate agent behavior.
#[derive(Debug, Clone)]
pub struct EmotionalState {
    /// 0.0 = no confidence, 1.0 = fully confident
    pub confidence: f64,
    /// 0.0 = no urgency, 1.0 = maximum urgency
    pub urgency: f64,
    /// 0.0 = certain, 1.0 = maximum uncertainty
    pub uncertainty: f64,
}

impl EmotionalState {
    pub fn new() -> Self {
        Self { confidence: 0.5, urgency: 0.0, uncertainty: 0.5 }
    }

    /// Update signals based on operation outcome.
    pub fn record_outcome(&mut self, success: bool, duration_ms: u64, expected_ms: u64) {
        if success {
            self.confidence = (self.confidence + 0.05).min(1.0);
            self.uncertainty = (self.uncertainty - 0.03).max(0.0);
        } else {
            self.confidence = (self.confidence - 0.1).max(0.0);
            self.uncertainty = (self.uncertainty + 0.08).min(1.0);
        }
        // Urgency increases when operations take longer than expected
        if duration_ms > expected_ms * 2 {
            self.urgency = (self.urgency + 0.1).min(1.0);
        }
    }

    /// Should agent pause for human review based on uncertainty?
    pub fn should_checkpoint(&self, threshold: f64) -> bool {
        self.uncertainty > threshold
    }
}
```

### Pattern 2: SQLite SAVEPOINT for Memory Rollback

**What:** Use SQLite's built-in SAVEPOINT/ROLLBACK TO mechanism to create named snapshots of the Brain's persistent memory regions. Each snapshot captures episodic, semantic, and procedural tables at a point in time.
**When to use:** Before risky operations, at configurable intervals, or when an agent wants an undo point.

```rust
impl Brain {
    /// Create a named memory snapshot. Returns snapshot name for rollback.
    pub fn snapshot(&self, name: &str) -> Result<String, String> {
        let conn = self.episodic.db.borrow();
        conn.execute_batch(&format!("SAVEPOINT \"{}\"", name))
            .map_err(|e| format!("snapshot failed: {e}"))?;
        Ok(name.to_string())
    }

    /// Rollback to a previous snapshot. All changes since snapshot are reverted.
    pub fn rollback_to(&self, name: &str) -> Result<(), String> {
        let conn = self.episodic.db.borrow();
        conn.execute_batch(&format!("ROLLBACK TO \"{}\"", name))
            .map_err(|e| format!("rollback failed: {e}"))?;
        Ok(())
    }

    /// Release a snapshot (commit changes since snapshot).
    pub fn release_snapshot(&self, name: &str) -> Result<(), String> {
        let conn = self.episodic.db.borrow();
        conn.execute_batch(&format!("RELEASE \"{}\"", name))
            .map_err(|e| format!("release failed: {e}"))?;
        Ok(())
    }
}
```

**Important nuance:** SQLite SAVEPOINT only works within a transaction. The Brain's WAL mode needs to be complemented with explicit transaction management for snapshot/rollback to work. Alternatively, implement snapshot as a full table copy to a `_snapshot_{name}` backup table set, which is transaction-independent and survives across connection reopens.

### Pattern 3: Sandboxed Function Creation via Parser Reuse

**What:** Agents create new functions by providing Tallow source as a string. The existing parser parses it into AST. A restriction pass strips any type definitions (struct, enum, type alias). The resulting FnDecl is stored in procedural memory and callable through the interpreter.
**When to use:** AGLR-05 -- agents extending their own capabilities at runtime.

```rust
/// Parse a Tallow function string into an AST FnDecl, rejecting type definitions.
fn parse_sandboxed_function(source: &str) -> Result<FnDecl, String> {
    let tokens = crate::lexer::lex(source).map_err(|e| format!("lex error: {e}"))?;
    let program = crate::parser::parse(tokens).map_err(|e| format!("parse error: {e}"))?;

    // Reject any type-modifying constructs
    for item in &program.items {
        match item {
            Item::Struct(_) => return Err("sandboxed extension cannot define structs".into()),
            Item::Enum(_) => return Err("sandboxed extension cannot define enums".into()),
            Item::TypeAlias(_) => return Err("sandboxed extension cannot define type aliases".into()),
            Item::Impl(_) => return Err("sandboxed extension cannot define impl blocks".into()),
            _ => {}
        }
    }

    // Extract the single function
    let fns: Vec<_> = program.items.into_iter().filter_map(|i| {
        if let Item::Fn(f) = i { Some(f) } else { None }
    }).collect();

    match fns.len() {
        0 => Err("no function found in source".into()),
        1 => Ok(fns.into_iter().next().unwrap()),
        _ => Err("sandboxed extension must contain exactly one function".into()),
    }
}
```

### Pattern 4: Tiered LLM Routing by Type Sensitivity

**What:** Before dispatching an LLM inference call, check the data sensitivity level of the prompt contents against the agent's llm_policy. Route secret data to local-only, private data to local/TEE, public data to any backend.
**When to use:** AGLI-01 -- every LLM inference call goes through this router.

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum LlmPolicy {
    LocalOnly,       // secret data: only local inference
    RedactPrivate,   // redact private fields before sending to cloud
    TeeRequired,     // requires trusted execution environment attestation
    AllowCloud,      // public data: any backend is fine
}

#[derive(Debug, Clone, PartialEq)]
pub enum DataSensitivity {
    Secret,
    Private,
    Public,
}

/// Route inference to appropriate backend based on data sensitivity.
fn route_inference(
    sensitivity: DataSensitivity,
    policy: &LlmPolicy,
    backends: &[ReasoningBackend],
) -> Result<&ReasoningBackend, String> {
    match sensitivity {
        DataSensitivity::Secret => {
            // MUST use local-only
            backends.iter()
                .find(|b| matches!(b, ReasoningBackend::LocalLLM { .. } | ReasoningBackend::RuleEngine { .. }))
                .ok_or_else(|| "secret data requires local inference but no local backend configured".into())
        }
        DataSensitivity::Private => match policy {
            LlmPolicy::LocalOnly => { /* same as secret */ }
            LlmPolicy::RedactPrivate => { /* any backend, but redact first */ }
            _ => { /* local or TEE */ }
        }
        DataSensitivity::Public => {
            // Any backend is fine
            backends.first().ok_or_else(|| "no inference backend configured".into())
        }
    }
}
```

### Pattern 5: Per-Agent Cost Tracking

**What:** An LlmCostTracker struct on AgentRuntime that accumulates token counts, calculates USD cost using a static pricing table, and enforces budget limits.
**When to use:** AGLI-05 -- every LLM call updates the tracker.

```rust
#[derive(Debug, Clone)]
pub struct LlmCostTracker {
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub total_cost_usd: f64,
    pub budget_usd: Option<f64>,
    pub calls: u32,
}

impl LlmCostTracker {
    pub fn record_call(&mut self, model: &str, input_tokens: u32, output_tokens: u32) {
        self.total_input_tokens += input_tokens as u64;
        self.total_output_tokens += output_tokens as u64;
        self.calls += 1;

        let (input_price, output_price) = model_pricing(model);
        self.total_cost_usd += (input_tokens as f64 / 1_000_000.0) * input_price
                             + (output_tokens as f64 / 1_000_000.0) * output_price;
    }

    pub fn budget_remaining(&self) -> Option<f64> {
        self.budget_usd.map(|b| (b - self.total_cost_usd).max(0.0))
    }

    pub fn is_over_budget(&self) -> bool {
        self.budget_usd.map(|b| self.total_cost_usd >= b).unwrap_or(false)
    }
}

/// Static pricing table (USD per 1M tokens). Updated as models change.
fn model_pricing(model: &str) -> (f64, f64) {
    match model {
        m if m.contains("gpt-4o") => (2.50, 10.00),
        m if m.contains("gpt-4") => (30.00, 60.00),
        m if m.contains("gpt-3.5") => (0.50, 1.50),
        m if m.contains("claude-opus") => (5.00, 25.00),
        m if m.contains("claude-sonnet") => (3.00, 15.00),
        m if m.contains("claude-haiku") => (1.00, 5.00),
        _ => (0.0, 0.0), // local models: free
    }
}
```

### Anti-Patterns to Avoid

- **Full WASM sandbox for interpreted extensions:** The interpreter already provides sandboxing. Wasmtime would add ~20MB to the binary and weeks of integration work for no safety gain in the interpreter context.
- **Persistent emotional state across agent invocations:** Emotional signals are ephemeral per-execution. Persisting them to SQLite would create stale signals that don't reflect current conditions. Record outcomes in episodic memory instead; signals reset each run.
- **Token counting via string splitting:** Do NOT estimate tokens by splitting on whitespace. Use the `usage` field returned by LLM APIs (OpenAI returns `prompt_tokens`/`completion_tokens`, Ollama returns `prompt_eval_count`/`eval_count`). Only the API knows its own tokenizer.
- **Blocking on snapshot creation:** SAVEPOINT is near-instant in SQLite. Do not add async/threading complexity for snapshot operations.
- **Allowing agents to define struct methods via sandboxed extension:** Restrict to standalone `fn` only. `impl` blocks would allow agents to modify behavior of existing types, violating the "cannot modify types" constraint.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Memory snapshots | Custom file-based snapshot system | SQLite SAVEPOINT/ROLLBACK TO | Battle-tested, ACID-compliant, zero-copy within WAL |
| Token counting | Whitespace-based token estimation | API response `usage` fields | Only the LLM provider knows its tokenizer; estimates are wrong |
| AST parsing for sandboxed fns | Custom mini-parser for runtime fns | Existing `lexer::lex()` + `parser::parse()` | The full parser already exists and handles all Tallow syntax |
| JSON serialization of AST | Custom serialization format | serde_json + #[derive(Serialize)] on AST nodes | serde is already in the dep tree, proven, handles all edge cases |
| Cost calculation | Hard-coded single-provider math | Model pricing lookup table | Providers change pricing frequently; table is easy to update |

**Key insight:** This phase is almost entirely about extending existing infrastructure. The Brain, AgentRuntime, and ReasoningBackend already do 70% of what's needed. The new code is wiring, not foundation.

## Common Pitfalls

### Pitfall 1: SQLite SAVEPOINT Requires Active Transaction

**What goes wrong:** Calling `SAVEPOINT x` outside a transaction. In WAL mode with autocommit, each statement is its own transaction, so a savepoint created in one statement is immediately committed.
**Why it happens:** SQLite's SAVEPOINT documentation says it "starts a new transaction" if not in one, but the semantics differ from PostgreSQL.
**How to avoid:** Either (a) wrap snapshot/rollback in an explicit `BEGIN`/`COMMIT` pair, or (b) implement snapshots as table-copy (`CREATE TABLE episodic_snap_X AS SELECT * FROM episodic`) which works regardless of transaction state. Option (b) is more robust for the Brain's long-lived connection.
**Warning signs:** Rollback appears to succeed but data is unchanged.

### Pitfall 2: Emotional Signal Oscillation

**What goes wrong:** Confidence/uncertainty signals oscillate wildly between 0 and 1 after every success/failure, providing no useful signal.
**Why it happens:** Update deltas are too large relative to the 0-1 range, or there's no decay/smoothing.
**How to avoid:** Use exponential moving average (EMA) for updates: `new = alpha * observation + (1 - alpha) * old`, with alpha = 0.1-0.2. This smooths noise while still responding to trends.
**Warning signs:** Signal values alternating between extremes in telemetry output.

### Pitfall 3: Sandboxed Functions Accessing Parent Scope

**What goes wrong:** A runtime-created function captures variables from the agent's scope, enabling indirect state mutation or data exfiltration.
**Why it happens:** The interpreter's closure/variable resolution walks up scope chains by default.
**How to avoid:** Execute sandboxed functions in a fresh Environment (scope) with only explicit parameters visible. Do NOT give them access to the agent's working memory, brain, or runtime directly. They receive arguments and return values; that's it.
**Warning signs:** Runtime-created function referencing a variable name that exists in the calling agent's scope.

### Pitfall 4: LLM Cost Tracking Drift

**What goes wrong:** Tracked costs diverge from actual API bills because cached tokens, prompt caching discounts, or batch API pricing aren't accounted for.
**Why it happens:** OpenAI/Anthropic have complex pricing with cached tokens at reduced rates, batch API at 50% off, and long-context premium pricing.
**How to avoid:** Use the `usage` fields from the API response directly for token counts. For cost, use the base pricing table as an upper bound estimate. Log raw usage for reconciliation. Don't try to model every discount.
**Warning signs:** Cost estimates consistently 2-3x higher than actual bills.

### Pitfall 5: Quarantine Blocking All Recall

**What goes wrong:** Quarantined memories are excluded from recall, but the quarantine flag applies too broadly, blocking legitimate memories.
**Why it happens:** Quarantine is implemented as a filter on the same query path, and an overly aggressive quarantine heuristic flags normal memories.
**How to avoid:** Quarantine is always manual (human or explicit agent action), never automatic. Query methods have a `include_quarantined: bool` parameter defaulting to false. A separate `quarantined()` method lists only quarantined items for human review.
**Warning signs:** Agent repeatedly failing because it can't recall knowledge that was previously stored.

### Pitfall 6: Anthropic API Format vs OpenAI Format

**What goes wrong:** Sending OpenAI-format requests to Anthropic's Messages API (or vice versa) results in 400 errors.
**Why it happens:** OpenAI uses `{"messages": [...], "model": "..."}` at `/v1/chat/completions`. Anthropic uses `{"messages": [...], "model": "...", "max_tokens": N}` at `/v1/messages` with different auth header (`x-api-key` vs `Authorization: Bearer`).
**How to avoid:** Detect provider from URL pattern or explicit configuration. The existing `resolve_cloud_url()` function can be extended with a provider enum that selects the correct request/response format.
**Warning signs:** HTTP 400/401 errors when switching between providers.

## Code Examples

### Emotional State Integration with Pre-Step

```rust
// In agent_runtime.rs, extend pre_step() to check emotional signals

impl AgentRuntime {
    pub fn pre_step(&mut self) -> Result<StepAction, AgentKillReason> {
        // ... existing checks (killed, heartbeat, budget) ...

        // Emotional signal check: uncertainty triggers checkpoint
        if let Some(threshold) = self.uncertainty_checkpoint_threshold {
            if self.emotional_state.uncertainty > threshold {
                self.steps_since_checkpoint = 0;
                return Ok(StepAction::PauseForHumanCheckpoint);
            }
        }

        // ... existing step counting and checkpoint logic ...
        Ok(StepAction::Continue)
    }
}
```

### Memory Quarantine via SQLite Column

```sql
-- Add quarantine column to existing tables (migration)
ALTER TABLE episodic ADD COLUMN quarantined INTEGER DEFAULT 0;
ALTER TABLE semantic ADD COLUMN quarantined INTEGER DEFAULT 0;
ALTER TABLE procedural ADD COLUMN quarantined INTEGER DEFAULT 0;

-- Normal recall excludes quarantined
SELECT * FROM episodic WHERE quarantined = 0 ORDER BY timestamp DESC LIMIT ?;

-- Quarantine review query
SELECT * FROM episodic WHERE quarantined = 1;

-- Quarantine a specific memory
UPDATE episodic SET quarantined = 1 WHERE id = ?;

-- Restore from quarantine
UPDATE episodic SET quarantined = 0 WHERE id = ?;
```

### LLM Cost Tracking in Reasoning Dispatch

```rust
// In interp.rs, after brain.reason() call:
if let Some(ref mut runtime) = self.agent_runtime {
    if let Some(tokens) = reasoning_result.tokens_used {
        let model_name = &brain.reasoning_backend.model_name();
        runtime.llm_cost_tracker.record_call(
            model_name,
            tokens / 2,  // approximate split (or use separate fields)
            tokens / 2,
        );

        // Check LLM budget
        if runtime.llm_cost_tracker.is_over_budget() {
            return Err(RuntimeError::Error(
                format!("LLM budget exhausted: ${:.4} spent of ${:.4} budget",
                    runtime.llm_cost_tracker.total_cost_usd,
                    runtime.llm_cost_tracker.budget_usd.unwrap_or(0.0))
            ));
        }
    }
}
```

### Tiered Routing Compile-Time Validation

```rust
// In agent_safety_pass.rs, validate llm_policy against agent return types

fn check_llm_policy(info: &AgentInfo, env: &TypeEnv, func: &FnDecl) {
    if let Some(policy) = &info.llm_policy {
        // If function handles secret types, policy MUST be local_only
        if func_handles_secret_types(func, env) && *policy != LlmPolicy::LocalOnly {
            emit_error(E0950, "agent handling secret types requires llm_policy: .local_only");
        }
        // If function handles private types and policy is allow_cloud
        if func_handles_private_types(func, env) && *policy == LlmPolicy::AllowCloud {
            emit_warning(W0951, "agent handling private types with allow_cloud policy; consider .redact_private");
        }
    }
}
```

### Ollama Token Extraction (Extending Existing Code)

```rust
// In agent_reasoning.rs, extend parse_local_response to extract token counts

pub fn parse_local_response(json: &serde_json::Value) -> Result<(String, Option<u32>), String> {
    let response = json.get("response")
        .and_then(|r| r.as_str())
        .ok_or_else(|| { /* ... existing error handling ... */ })?;

    // Extract token counts from Ollama response
    let prompt_tokens = json.get("prompt_eval_count")
        .and_then(|t| t.as_u64())
        .map(|t| t as u32);
    let completion_tokens = json.get("eval_count")
        .and_then(|t| t.as_u64())
        .map(|t| t as u32);

    let total = match (prompt_tokens, completion_tokens) {
        (Some(p), Some(c)) => Some(p + c),
        (Some(p), None) => Some(p),
        (None, Some(c)) => Some(c),
        (None, None) => None,
    };

    Ok((response.to_string(), total))
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Emotion as personality trait (static) | Emotion as adaptive signal (dynamic, per-task) | 2024-2025 (EBDI research) | Signals modulate real-time decisions, not just flavor |
| Catastrophic forgetting mitigation via replay buffers | Structured memory regions with consolidation | 2025-2026 (ICLR MemAgents) | Tallow's Brain architecture aligns with current SOTA |
| Single LLM endpoint | Privacy-aware tiered routing (PRISM pattern) | 2025-2026 (arxiv 2511.22788) | Secret/private/public routing is emerging standard |
| Token estimation via word count | API-reported usage fields | Always (but now universal) | OpenAI, Anthropic, Ollama all return token counts |
| Monolithic agent sandbox (containers/VMs) | WASM component model for plugins | 2025 (wasmtime 40, WASI P3) | For compiled code; interpreter sandboxing is simpler |
| Hand-rolled snapshot systems | SQLite SAVEPOINT (built-in) | Always available | ACID-compliant, zero additional code for point-in-time rollback |

**Deprecated/outdated:**
- **Emotion wheel / categorical emotions (Plutchik, Ekman):** These are for human emotion simulation. For agent systems, continuous signals (confidence, urgency, uncertainty) are more actionable and computationally efficient.
- **Full differential privacy for LLM prompts:** Academically unsolved for maintaining coherent reasoning (explicitly out of scope in REQUIREMENTS.md). Redaction and routing are the practical alternatives in 2026.

## Open Questions

1. **Snapshot implementation: SAVEPOINT vs table-copy**
   - What we know: SQLite SAVEPOINT works within transactions; Brain uses WAL mode with autocommit
   - What's unclear: Whether long-lived SAVEPOINT within an explicit transaction conflicts with Brain's WAL concurrent reads
   - Recommendation: Implement table-copy approach (`CREATE TABLE X_snapshot_N AS SELECT * FROM X`) for robustness. More disk space but zero transaction-management complexity. Can always optimize to SAVEPOINT later.

2. **AST serialization for procedural memory**
   - What we know: Skills currently store `body` as a String in ProceduralMemory. For runtime function creation, we need to round-trip AST through storage.
   - What's unclear: Whether to store the original source text (re-parse on recall) or serialized AST (serde_json)
   - Recommendation: Store original source text. Re-parsing is fast (<1ms for single functions) and avoids AST versioning issues if the parser evolves. Source is also human-readable in SQLite for debugging.

3. **Anthropic Messages API integration**
   - What we know: CloudLLM backend currently assumes OpenAI format. Anthropic uses different URL, auth header, and response format
   - What's unclear: Whether to add provider detection to the existing backend or create a separate AnthropicLLM variant
   - Recommendation: Add a `provider` field to CloudLLM (Auto/OpenAI/Anthropic) that selects request/response format. URL-based auto-detection: if URL contains "anthropic.com", use Messages format; otherwise OpenAI format.

4. **Urgency signal source**
   - What we know: Confidence and uncertainty derive naturally from operation outcomes (success/failure, reasoning quality)
   - What's unclear: What drives urgency? Time pressure? Budget depletion? External events?
   - Recommendation: Urgency = f(budget_remaining, time_remaining). As budget or time approaches exhaustion, urgency increases automatically. This ties urgency to concrete resource constraints rather than abstract notions.

## Sources

### Primary (HIGH confidence)
- SQLite SAVEPOINT documentation: https://sqlite.org/lang_savepoint.html -- verified SAVEPOINT/ROLLBACK TO semantics
- SQLite WAL documentation: https://sqlite.org/wal.html -- verified WAL mode interaction with savepoints
- OpenAI API usage fields: https://developers.openai.com/api/reference/resources/completions -- prompt_tokens, completion_tokens, total_tokens
- Ollama API token fields: https://github.com/ollama/ollama/blob/main/docs/api.md -- prompt_eval_count, eval_count
- Anthropic Claude API pricing: https://platform.claude.com/docs/en/about-claude/pricing -- input_tokens, output_tokens, model pricing
- wasmtime crate v40.0.1: https://crates.io/crates/wasmtime -- current version, WASM sandbox capabilities
- Tallow codebase: `src/agent_memory.rs`, `src/agent_reasoning.rs`, `src/agent_runtime.rs` -- existing Brain, ReasoningBackend, AgentRuntime implementations

### Secondary (MEDIUM confidence)
- PRISM: Privacy-Aware Routing for Cloud-Edge LLM Inference (arxiv 2511.22788) -- tiered routing pattern for data sensitivity
- Lifelong Learning of LLM-based Agents (arxiv 2501.07278, TPAMI 2026) -- continual learning taxonomy and memory architecture
- ICLR 2026 MemAgents Workshop: https://openreview.net/forum?id=U51WxL382H -- current state of agent memory research
- Designing emotional BDI agents (Cambridge KER) -- emotional signal integration patterns in BDI architectures
- Emotional BDI Agent Model (IJARAI Vol.2 No.2) -- confidence/urgency as decision modulators

### Tertiary (LOW confidence)
- BDI Wikipedia article -- general overview, used only for terminology
- Developer blog posts on local LLM practices for 2026 -- anecdotal but consistent across multiple sources

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all libraries already in the project's Cargo.toml; no new dependencies needed
- Architecture: HIGH -- all four sub-features extend existing structs with clear attachment points; codebase reviewed line-by-line
- Pitfalls: HIGH -- SQLite savepoint semantics verified against official docs; API format differences verified against provider docs
- Emotional modeling: MEDIUM -- signal magnitudes and EMA parameters are best-practice recommendations from BDI literature but will need tuning in practice
- Sandboxed extension: HIGH -- interpreter-level restriction is a well-understood pattern; parser reuse is already proven in the codebase

**Research date:** 2026-03-04
**Valid until:** 2026-04-04 (30 days -- stable domain, no fast-moving dependencies)
