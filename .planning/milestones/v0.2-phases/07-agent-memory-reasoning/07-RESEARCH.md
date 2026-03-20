# Phase 7: Agent Memory & Reasoning - Research

**Researched:** 2026-03-04
**Domain:** Cognitive memory architecture + pluggable reasoning engine for AI agents
**Confidence:** HIGH

## Summary

Phase 7 adds two major subsystems to the Tallow agent infrastructure: (1) a cognitive memory system modeled as a `Brain` struct with four memory regions (working, episodic, semantic, procedural), each with distinct storage characteristics and lifecycle rules, and (2) a pluggable reasoning engine behind a `reason()` trait interface that supports cloud LLM, local LLM (Ollama), and rule-based backends.

The existing codebase provides strong foundations. The interpreter already supports: `Value::Struct` with field access and impl method dispatch, `Value::DbConnection` wrapping rusqlite for SQLite persistence, `AgentRuntime` with budget tracking/heartbeat/checkpoints, and a mature annotation parsing pipeline. The memory system maps cleanly to these patterns -- `Brain` becomes a `Value::Struct` with four region fields, each region is itself a `Value::Struct` with builtin methods. Reasoning backends use the existing `ureq` HTTP client for API calls (both cloud LLM and Ollama share an HTTP/JSON interface) and can be dispatched via a simple string-keyed backend selector.

**Primary recommendation:** Implement memory regions as interpreter-native `Value::Struct` types with builtin method dispatch (like `BrowserObject`), backed by in-memory `Vec`/`HashMap` for working memory, and rusqlite for persistent episodic/semantic/procedural memory. Reasoning backends are simple HTTP POST wrappers over ureq (cloud LLM, Ollama) plus an in-process rule evaluator -- no new crate dependencies needed.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| AGMM-01 | Working memory (short-term, in-process, bounded capacity) | Bounded VecDeque in-process, capacity enforced on store(), oldest evicted on overflow. No persistence needed. |
| AGMM-02 | Episodic memory (experiences, timestamped, queryable by similarity) | SQLite table with timestamp, content JSON, embedding vector. Query by time range or keyword match. Similarity via simple TF-IDF or exact match (no vector DB dependency). |
| AGMM-03 | Semantic memory (facts/knowledge, persistent, graph-structured) | SQLite triple store (subject, predicate, object) with indexes. Graph queries via recursive SQL CTEs. |
| AGMM-04 | Procedural memory (learned skills/functions, versioned) | SQLite table with skill name, version number, function body as serialized AST or source text. Version increment on update. |
| AGMM-05 | Memory consolidation (working -> long-term transfer during idle) | Consolidation function triggered when agent enters idle (post-step, no pending work). Scans working memory, transfers items matching retention criteria to episodic/semantic. |
| AGMM-06 | Brain struct with named regions (brain.working, brain.episodic, brain.semantic, brain.procedural) | Brain as registered struct in interpreter with four fields. Field access returns region objects. Constructor `Brain.new()` initializes all regions. |
| AGRN-01 | reason() as trait/interface -- pluggable backends | Method on agent or Brain struct: `brain.reason(prompt)` dispatches to configured backend. Backend selected via `reasoning_backend:` annotation arg or Brain constructor param. |
| AGRN-02 | Default LLM reasoning backend (cloud API) | HTTP POST to OpenAI-compatible `/v1/chat/completions` endpoint via ureq. API key from env var or annotation. Returns String result. |
| AGRN-03 | Local LLM reasoning backend (Ollama/llama.cpp) | HTTP POST to `http://localhost:11434/api/generate` via ureq. Same trait interface, different URL/payload format. Model name configurable. |
| AGRN-04 | Rule-based reasoning backend (for deterministic logic) | In-process forward-chaining rule engine. Rules as condition-action pairs stored in procedural memory. Pattern match against working memory facts. |
| AGRN-05 | Reasoning chain logging (every step recorded for audit) | Each reason() call appends to a reasoning_chain Vec on Brain: {step_number, backend, prompt, response, timestamp, duration_ms}. Accessible via brain.reasoning_chain(). |
</phase_requirements>

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| rusqlite | 0.34 (bundled) | Persistent storage for episodic/semantic/procedural memory | Already in Cargo.toml, bundled SQLite, zero external deps |
| ureq | 3 (with json) | HTTP client for LLM API calls (cloud + Ollama) | Already in Cargo.toml, blocking API matches interpreter model |
| serde_json | 1 | JSON serialization for LLM request/response and memory entries | Already in Cargo.toml |
| chrono | 0.4 | Timestamps for episodic memory entries and reasoning chain | Already in Cargo.toml |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| sha2 | 0.10 | Content hashing for deduplication in memory consolidation | Already in Cargo.toml |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| SQLite triple store | Dedicated graph DB (e.g., sled + custom) | SQLite is already bundled, recursive CTEs handle graph traversal, no new deps |
| TF-IDF keyword match | Vector embeddings + cosine similarity | Would require embedding model or external API call per query -- too heavy for v0.2 |
| ureq for LLM calls | reqwest | reqwest pulls in tokio as hard dep, ureq is already used and blocking matches interpreter |

**Installation:**
No new dependencies needed. All required crates are already in Cargo.toml.

## Architecture Patterns

### Recommended Project Structure

```
src/
├── agent_memory.rs      # Brain struct, memory regions, consolidation
├── agent_reasoning.rs   # reason() trait, LLM/Ollama/rule backends
├── agent_runtime.rs     # (existing) runtime safety -- add Brain field
├── interp.rs            # (existing) add Brain/memory/reason builtin dispatch
```

### Pattern 1: Memory Region as Interpreter-Native Struct

**What:** Each memory region (Working, Episodic, Semantic, Procedural) is a Rust struct with methods, exposed to Tallow code as `Value::Struct` with builtin method dispatch in `call_method()`.

**When to use:** For all four memory regions and the Brain container.

**How it works in the existing codebase:**
The interpreter already dispatches methods on `Value::Struct` via `runtime_type_name()` -> `self.methods.get("TypeName::method")`. For builtin types that need Rust-side state (like `DbConnection`, `BrowserObject`), the pattern is to add a new `Value` variant. However, for memory regions we can take a simpler approach: store state inside the `AgentRuntime` (which already lives on `self.agent_runtime`) and dispatch memory operations through a new match arm in `call_method()` that recognizes `Value::Struct { name: "Brain" | "WorkingMemory" | ... }`.

```rust
// In agent_memory.rs
pub struct Brain {
    pub working: WorkingMemory,
    pub episodic: EpisodicMemory,
    pub semantic: SemanticMemory,
    pub procedural: ProceduralMemory,
    pub reasoning_chain: Vec<ReasoningStep>,
    pub reasoning_backend: ReasoningBackend,
}

pub struct WorkingMemory {
    pub items: VecDeque<MemoryItem>,
    pub capacity: usize, // bounded
}

pub struct EpisodicMemory {
    pub db: rusqlite::Connection, // persistent
}

pub struct SemanticMemory {
    pub db: rusqlite::Connection, // graph-structured triples
}

pub struct ProceduralMemory {
    pub db: rusqlite::Connection, // versioned skills
}
```

### Pattern 2: Brain as Value Variant (like BrowserObject)

**What:** Add `Value::Brain(BrainHandle)` variant to the interpreter's Value enum, similar to how `Value::BrowserObject(BrowserHandle)` works.

**When to use:** This is the recommended approach because Brain needs mutable Rust-side state (SQLite connections, VecDeque) that cannot be represented as plain `Value::Struct` fields.

```rust
// New Value variant
pub struct BrainHandle(pub Rc<RefCell<Brain>>);

impl fmt::Debug for BrainHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<brain>")
    }
}

// In Value enum:
Brain(BrainHandle),
```

**Method dispatch:** Add a `Value::Brain(_)` arm in `call_method()` that handles:
- `brain.working` -> returns a memory region accessor
- `brain.store(region, key, value)`
- `brain.recall(region, query)`
- `brain.reason(prompt)` -> dispatches to configured backend
- `brain.consolidate()` -> manual trigger
- `brain.reasoning_chain()` -> returns audit log

### Pattern 3: Reasoning Backend Selection

**What:** The reasoning backend is selected at Brain construction time, stored as an enum, and dispatched through a single `reason()` entry point.

**When to use:** For all reasoning calls from Tallow agent code.

```rust
pub enum ReasoningBackend {
    CloudLLM {
        api_url: String,    // e.g., "https://api.openai.com/v1/chat/completions"
        api_key: String,    // from env or annotation
        model: String,      // e.g., "gpt-4"
    },
    LocalLLM {
        url: String,        // e.g., "http://localhost:11434"
        model: String,      // e.g., "llama3.2"
    },
    RuleEngine {
        rules: Vec<Rule>,   // condition-action pairs
    },
}

pub struct Rule {
    pub name: String,
    pub conditions: Vec<Condition>,  // pattern match against working memory
    pub action: String,              // conclusion/action to take
    pub priority: i32,
}
```

### Pattern 4: Consolidation as Idle-Triggered Sweep

**What:** Memory consolidation runs when the agent has no pending work. Working memory items that match retention criteria (age, access count, importance score) are promoted to long-term stores.

**When to use:** Automatically during agent idle periods, or manually via `brain.consolidate()`.

**Algorithm:**
1. Scan working memory items oldest-first
2. For each item with age > threshold OR access_count > threshold:
   a. If item is an "experience" (has timestamp + outcome) -> episodic memory
   b. If item is a "fact" (subject-predicate-object structure) -> semantic memory
   c. If item is a "procedure" (function/skill pattern) -> procedural memory
3. Remove consolidated items from working memory
4. Log consolidation event to reasoning chain

### Anti-Patterns to Avoid

- **Adding a vector DB dependency for similarity search.** The requirements say "queryable by similarity" for episodic memory, but for v0.2 this is achievable with keyword matching and timestamp proximity. Full embedding-based similarity search would require either an embedding model API call per query or a heavy local model -- defer to v0.3.

- **Making Brain a global singleton.** Each agent should have its own Brain instance. The Brain is created when an agent with `brain: true` annotation starts, and destroyed (with persistence flush) when the agent ends.

- **Trying to share SQLite connections across agents.** Each Brain gets its own SQLite database file (or in-memory for working memory). Agent memory isolation (AGSF-02, already enforced) means agents cannot access each other's Brain.

- **Over-engineering the rule engine.** The rule-based backend needs to handle simple if-then rules with pattern matching, not a full Rete algorithm. Forward chaining with linear scan is sufficient for the number of rules agents will have.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| SQLite schema migration | Custom migration system | CREATE TABLE IF NOT EXISTS | Only 3-4 tables, schemas are stable, IF NOT EXISTS handles first-run |
| JSON serialization of memory items | Custom serializer | serde_json | Already a dependency, handles all Value types |
| HTTP request construction for LLM APIs | Raw TCP/string building | ureq with .send_json() | Already a dependency, handles headers/encoding/TLS |
| Timestamp formatting | Manual string formatting | chrono::Utc::now().to_rfc3339() | Already a dependency |
| Graph traversal for semantic memory | Custom graph library | SQLite recursive CTEs | `WITH RECURSIVE` handles transitive closure, no new dep |

**Key insight:** Every external dependency this phase needs is already in Cargo.toml. The entire implementation is internal Rust code + SQLite schemas + HTTP POST calls using existing crates.

## Common Pitfalls

### Pitfall 1: SQLite Connection Lifetime Management
**What goes wrong:** SQLite connections opened in Brain::new() get dropped prematurely or cause borrow checker issues when shared across method calls.
**Why it happens:** Brain needs mutable access to its SQLite connections during method dispatch, but the interpreter's `call_method` takes `&mut self`.
**How to avoid:** Use `Rc<RefCell<Brain>>` (matching the `DbConn` pattern already in the codebase). The `BrainHandle` wrapper provides interior mutability.
**Warning signs:** "cannot borrow as mutable" errors, or "use of moved value" on Brain after first method call.

### Pitfall 2: Working Memory Unbounded Growth
**What goes wrong:** Working memory grows without bound if consolidation doesn't run or capacity isn't enforced.
**Why it happens:** Developers store items but forget to check capacity.
**How to avoid:** Enforce capacity on every `store()` call -- if at capacity, evict oldest item before inserting. This is a hard requirement per AGMM-01 ("bounded capacity").
**Warning signs:** Memory usage grows linearly with agent runtime.

### Pitfall 3: LLM API Timeout Blocking Interpreter
**What goes wrong:** A cloud LLM call takes 30+ seconds, blocking the entire interpreter thread.
**Why it happens:** ureq is blocking, and the interpreter is single-threaded.
**How to avoid:** Set aggressive timeouts on ureq calls (10s default for cloud, 30s for local). The agent's `timeout` budget from `AgentRuntime` should cap total reasoning time. Consider: if the agent has 60s timeout and a single reason() call takes 30s, that's already half the budget.
**Warning signs:** Agent timeouts during reasoning, or interpreter appearing to hang.

### Pitfall 4: Reasoning Chain Memory Leak
**What goes wrong:** The reasoning chain Vec grows indefinitely for long-running agents.
**Why it happens:** Every reason() call appends a step, no pruning.
**How to avoid:** Cap reasoning chain at a reasonable size (e.g., 1000 entries). Optionally flush older entries to SQLite for audit persistence while keeping recent entries in memory.
**Warning signs:** Agent memory budget exceeded due to reasoning chain growth.

### Pitfall 5: Semantic Memory Triple Explosion
**What goes wrong:** Consolidation creates millions of triples from verbose working memory contents.
**Why it happens:** Naive extraction creates a triple for every key-value pair in every memory item.
**How to avoid:** Only create triples for items explicitly marked as facts (via a `kind: "fact"` field) or items that match a subject-predicate-object structure. Deduplication via content hash before INSERT.
**Warning signs:** Semantic memory queries become slow (>100ms), SQLite file grows rapidly.

## Code Examples

### Brain Construction in Tallow

```nx
// User-facing Tallow syntax
let brain = Brain {
    working_capacity: 100,
    persistence: "agent_memory.db",
    reasoning: .cloud_llm,
    model: "gpt-4",
    api_key: env.get("OPENAI_API_KEY")
}

// Or with local LLM
let brain = Brain {
    working_capacity: 50,
    persistence: ":memory:",
    reasoning: .local_llm,
    model: "llama3.2",
    url: "http://localhost:11434"
}

// Or with rule engine
let brain = Brain {
    working_capacity: 200,
    reasoning: .rule_engine
}
```

### Memory Operations in Tallow

```nx
// Working memory
brain.working.store("current_task", "price research")
brain.working.store("found_urls", urls)
let task = brain.working.recall("current_task")  // -> "price research"

// Episodic memory
brain.episodic.record("scraped competitor-a.com, found 42 prices")
let recent = brain.episodic.query(since: 1.hours)  // last hour's episodes
let similar = brain.episodic.search("competitor prices")

// Semantic memory (graph-structured)
brain.semantic.store("competitor-a", "sells", "GPUs")
brain.semantic.store("GPUs", "category", "hardware")
let what_sells = brain.semantic.query("competitor-a", "sells", nil)  // -> ["GPUs"]
let gpu_facts = brain.semantic.related("GPUs")  // traverse graph

// Procedural memory (versioned skills)
brain.procedural.store("parse_price", parse_price_fn, version: 2)
let skill = brain.procedural.recall("parse_price")  // latest version
let v1 = brain.procedural.recall("parse_price", version: 1)

// Consolidation (usually automatic, can be manual)
brain.consolidate()

// Reasoning
let analysis = brain.reason("Given these prices {prices}, what is the trend?")
let chain = brain.reasoning_chain()  // audit log of all reasoning steps
```

### Interpreter-Side Brain Construction (Rust)

```rust
// In interp.rs, handle Brain construction
"Brain" => {
    let working_capacity = get_named_arg_int(&evaluated_args, "working_capacity", 100);
    let persistence = get_named_arg_str(&evaluated_args, "persistence", ":memory:");
    let reasoning = get_named_arg_str(&evaluated_args, "reasoning", "cloud_llm");
    let model = get_named_arg_str(&evaluated_args, "model", "gpt-4");

    let brain = Brain::new(BrainConfig {
        working_capacity: working_capacity as usize,
        persistence_path: persistence,
        reasoning_backend: ReasoningBackend::from_str(&reasoning, &model, ...),
    })?;

    Ok(Value::Brain(BrainHandle(Rc::new(RefCell::new(brain)))))
}
```

### LLM Backend HTTP Call (Rust)

```rust
// Cloud LLM (OpenAI-compatible)
fn reason_cloud(prompt: &str, config: &CloudConfig) -> Result<String, String> {
    let body = serde_json::json!({
        "model": config.model,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": 1024
    });

    let resp = ureq::post(&format!("{}/v1/chat/completions", config.api_url))
        .set("Authorization", &format!("Bearer {}", config.api_key))
        .set("Content-Type", "application/json")
        .timeout(std::time::Duration::from_secs(30))
        .send_json(&body)
        .map_err(|e| format!("LLM API error: {e}"))?;

    let json: serde_json::Value = resp.into_json()
        .map_err(|e| format!("JSON parse error: {e}"))?;

    json["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| "no content in LLM response".to_string())
}

// Local LLM (Ollama)
fn reason_local(prompt: &str, config: &LocalConfig) -> Result<String, String> {
    let body = serde_json::json!({
        "model": config.model,
        "prompt": prompt,
        "stream": false
    });

    let resp = ureq::post(&format!("{}/api/generate", config.url))
        .set("Content-Type", "application/json")
        .timeout(std::time::Duration::from_secs(60))
        .send_json(&body)
        .map_err(|e| format!("Ollama error: {e}"))?;

    let json: serde_json::Value = resp.into_json()
        .map_err(|e| format!("JSON parse error: {e}"))?;

    json["response"]
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| "no response from Ollama".to_string())
}
```

### Rule Engine Evaluation (Rust)

```rust
fn reason_rules(prompt: &str, rules: &[Rule], working_memory: &WorkingMemory) -> String {
    let mut fired_rules = Vec::new();
    let facts: Vec<&str> = working_memory.items.iter()
        .map(|item| item.value.as_str())
        .collect();

    // Forward chaining: apply rules whose conditions match current facts
    for rule in rules.iter().sorted_by_key(|r| -r.priority) {
        let all_match = rule.conditions.iter().all(|cond| {
            facts.iter().any(|fact| fact.contains(&cond.pattern))
        });
        if all_match {
            fired_rules.push(&rule.action);
        }
    }

    if fired_rules.is_empty() {
        format!("No rules matched for: {prompt}")
    } else {
        fired_rules.join("; ")
    }
}
```

### SQLite Schema for Persistent Memory

```sql
-- Episodic memory: timestamped experiences
CREATE TABLE IF NOT EXISTS episodic (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp TEXT NOT NULL DEFAULT (datetime('now')),
    content TEXT NOT NULL,
    context TEXT,          -- JSON metadata
    importance REAL DEFAULT 0.5,
    access_count INTEGER DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_episodic_ts ON episodic(timestamp);

-- Semantic memory: graph-structured triples
CREATE TABLE IF NOT EXISTS semantic (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    subject TEXT NOT NULL,
    predicate TEXT NOT NULL,
    object TEXT NOT NULL,
    confidence REAL DEFAULT 1.0,
    source TEXT,           -- where this fact came from
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(subject, predicate, object)
);
CREATE INDEX IF NOT EXISTS idx_semantic_subj ON semantic(subject);
CREATE INDEX IF NOT EXISTS idx_semantic_obj ON semantic(object);

-- Procedural memory: versioned skills
CREATE TABLE IF NOT EXISTS procedural (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    body TEXT NOT NULL,     -- serialized function/skill
    description TEXT,
    success_rate REAL DEFAULT 0.0,
    usage_count INTEGER DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(name, version)
);
CREATE INDEX IF NOT EXISTS idx_procedural_name ON procedural(name);

-- Reasoning chain: audit log
CREATE TABLE IF NOT EXISTS reasoning_chain (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    step_number INTEGER NOT NULL,
    backend TEXT NOT NULL,  -- "cloud_llm", "local_llm", "rule_engine"
    prompt TEXT NOT NULL,
    response TEXT NOT NULL,
    timestamp TEXT NOT NULL DEFAULT (datetime('now')),
    duration_ms INTEGER,
    tokens_used INTEGER     -- for LLM backends
);
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Flat key-value memory stores | Cognitive-inspired multi-region memory (working/episodic/semantic/procedural) | 2024-2025 | Agents can distinguish short-term context from long-term knowledge |
| Single LLM provider hardcoded | Pluggable backend with trait interface (rig.rs pattern) | 2025 | Backend-agnostic agent logic |
| Embedding-only retrieval | Hybrid retrieval (keyword + semantic + graph) | 2025 | Better recall for exact matches AND conceptual queries |
| Manual memory management | Automatic consolidation (working -> long-term) | 2025-2026 | Reduced cognitive load on agent developers |
| Ollama custom API | Ollama OpenAI-compatible endpoint | 2025 | Can use same client code for cloud and local |

**Current in the field (2025-2026):**
- [A-Mem](https://arxiv.org/pdf/2502.12110) (Feb 2025): Agentic memory with self-organizing knowledge structures
- [Mem0](https://arxiv.org/pdf/2504.19413) (Apr 2025): Production-ready scalable long-term memory for agents
- [MemAgents ICLR 2026 Workshop](https://openreview.net/pdf?id=U51WxL382H): Memory for LLM-based agentic systems
- The four-region taxonomy (working/episodic/semantic/procedural) comes from Tulving (1972) and is now the standard cognitive architecture for AI agents

## Open Questions

1. **Episodic memory similarity search granularity**
   - What we know: Requirements say "queryable by similarity" (AGMM-02). Simple keyword matching and timestamp range queries are straightforward to implement.
   - What's unclear: Whether "similarity" means full vector embedding similarity or simpler text matching.
   - Recommendation: Implement keyword + timestamp queries for v0.2. Add a `brain.episodic.search(query)` that does case-insensitive substring matching. True embedding-based similarity can be added in Phase 9 when LLM integration (AGLI-02) provides an embedding model.

2. **Brain persistence across agent restarts**
   - What we know: Phase 10 adds checkpointing (AGDU-01/02). Brain's SQLite backing means data naturally persists.
   - What's unclear: Should Brain auto-load previous state when an agent restarts with the same persistence path?
   - Recommendation: Yes -- if persistence path points to existing DB, load existing data. Brain::new() should detect existing tables and reuse them. This is natural SQLite behavior.

3. **Reasoning chain privacy implications**
   - What we know: Reasoning chains log prompts and responses. If prompts contain private/secret data, the chain becomes sensitive.
   - What's unclear: Should the existing privacy pass validate that reason() calls don't leak private types into prompts?
   - Recommendation: For v0.2, log a warning if private types are detected in reason() prompts. Full enforcement can come with Phase 9's tiered inference routing (AGLI-01).

4. **Rule engine rule source**
   - What we know: AGRN-04 requires a rule-based reasoning backend.
   - What's unclear: Where do rules come from? Hardcoded in Tallow source? Loaded from file? Learned and stored in procedural memory?
   - Recommendation: Rules can be defined in Tallow source as struct literals and passed to Brain constructor, OR loaded from procedural memory. Both paths should work.

## Sources

### Primary (HIGH confidence)
- Tallow codebase direct inspection: `src/interp.rs`, `src/agent_runtime.rs`, `src/ast.rs`, `Cargo.toml` -- all architecture patterns, Value types, method dispatch, dependency availability
- [Ollama API documentation](https://github.com/ollama/ollama/blob/main/docs/api.md) -- /api/generate endpoint format
- [Rig.rs documentation](https://docs.rig.rs/docs/concepts/completion) -- trait-based LLM provider abstraction pattern
- rusqlite 0.34 -- already bundled in project, recursive CTEs confirmed working

### Secondary (MEDIUM confidence)
- [IBM: What Is AI Agent Memory?](https://www.ibm.com/think/topics/ai-agent-memory) -- four-region cognitive memory taxonomy
- [MachineLearningMastery: 3 Types of Long-term Memory AI Agents Need](https://machinelearningmastery.com/beyond-short-term-memory-the-3-types-of-long-term-memory-ai-agents-need/) -- episodic/semantic/procedural distinction
- [Building a Universal Memory Layer for AI Agents](https://dev.to/varun_pratapbhardwaj_b13/building-a-universal-memory-layer-for-ai-agents-architecture-patterns-and-implementation-4b5h) -- implementation patterns
- [Cognitive Memory in Large Language Models](https://arxiv.org/html/2504.02441v1) -- consolidation algorithms
- [Forward/Backward Chaining in Rule-Based Systems](https://www.geeksforgeeks.org/artificial-intelligence/forward-chaining-and-backward-chaining-inference-in-rule-based-systems/) -- rule engine patterns

### Tertiary (LOW confidence)
- [Rust Libraries for LLM Orchestration in 2026](https://dasroot.net/posts/2026/02/rust-libraries-llm-orchestration-2026/) -- ecosystem overview (blog post, not official source)

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- zero new dependencies, all crates already in Cargo.toml
- Architecture: HIGH -- patterns directly derived from existing codebase (BrowserObject, DbConnection, AgentRuntime)
- Memory model: HIGH -- four-region taxonomy is well-established in cognitive science and AI agent literature
- Reasoning backends: HIGH -- Ollama and OpenAI APIs are well-documented, ureq HTTP calls are trivial
- Rule engine: MEDIUM -- simple forward chaining is well-understood but exact API surface needs design during planning
- Pitfalls: HIGH -- derived from direct codebase analysis of existing patterns

**Research date:** 2026-03-04
**Valid until:** 2026-04-04 (stable domain, 30-day validity)
