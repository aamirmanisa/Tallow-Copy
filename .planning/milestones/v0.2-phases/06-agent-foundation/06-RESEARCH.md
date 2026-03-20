# Phase 6: Agent Foundation - Research

**Researched:** 2026-03-04
**Domain:** Compile-time agent safety, autonomy levels, trust types, hierarchical constitutions
**Confidence:** HIGH (builds on well-established codebase patterns + proven CS concepts)

## Summary

Phase 6 extends Tallow's existing `@agent_task` annotation system from a flat boolean permission model to a five-level autonomy hierarchy with compile-time safety guarantees, trust/temporal types, and hierarchical constitutions. The existing infrastructure is substantial: `agent_pass.rs` (1268 lines) already validates `can_write`, `can_store`, `can_spawn`, `can_network`, `can_execute` permissions with error codes E0300-E0305. The AST supports annotations with arbitrary named args parsed by the generic annotation parser. The compiler pass pattern is deeply established across four passes (legal, privacy, agent, stealth) that all follow the same `Pass::new(&program, ...).check() -> Diagnostics` architecture.

The core technical challenge is NOT parsing or pass architecture (those are solved) -- it is designing the correct compile-time invariants for five new concepts: (1) autonomy level capability restrictions, (2) permission non-escalation across parent-child agent boundaries, (3) information flow control across agent boundaries, (4) trust/temporal type wrappers, and (5) hierarchical constitution enforcement. Each of these maps to established computer science patterns (capability-based security monotonicity, information flow lattices, phantom type state machines, hierarchical policy engines) that have been implemented in systems like CHERI, Jif, Rust's typestate pattern, and Anthropic's constitutional AI framework.

**Primary recommendation:** Extend `@agent_task` with a `level:` field (L1-L5) that maps to capability presets, refactor `agent_pass.rs` into a richer `AgentSafetyPass` that validates non-escalation/isolation/budget invariants, add `Trusted<T>`/`Unverified<T>`/`Fresh<T, Duration>` as new `TypeExprKind` variants, and implement constitutions as a three-layer config hierarchy parsed from `tallow.toml` + inline annotations. Runtime safety (heartbeats, checkpoints, budgets) goes into `interp.rs` and a new `agent_runtime.rs` module.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| AGNT-01 | L1 (Tool) -- single function call, returns immediately | Autonomy level capability presets; restrict to `can_spawn: false, can_write: false, max_steps: 1` |
| AGNT-02 | L2 (Script) -- fixed sequence of steps | Level preset allows sequencing but no branching/adaptation |
| AGNT-03 | L3 (Reactive) -- chooses between predefined actions | Level preset allows conditional branching within declared action set |
| AGNT-04 | L4 (Autonomous) -- plans, executes, adapts with bounded resources | Level preset allows spawning, planning; requires budget bounds |
| AGNT-05 | L5 (Self-directed) -- sets own sub-goals within constitutional bounds | Level preset allows goal generation; requires constitution + checkpoint |
| AGSF-01 | Permission non-escalation -- child never exceeds parent (compile-time) | Capability monotonicity check: child permissions subset-of parent permissions |
| AGSF-02 | Memory isolation -- agents cannot access each other's memory (compile-time) | Agent scope isolation via variable scope tracking in pass |
| AGSF-03 | Spawn bounds -- max spawn depth and total agents (compile-time) | Annotation fields `max_spawn_depth`, `max_total_agents` validated statically |
| AGSF-04 | Budget bounds -- token/cost/time budgets (compile-time + runtime) | Annotation fields validated statically; runtime counters in agent_runtime.rs |
| AGSF-05 | Info flow control -- private/secret types don't leak across agent boundaries | Extend privacy_pass to check inter-agent data flow at function boundaries |
| AGSF-06 | Dead man's switch -- auto-kill if no heartbeat | Runtime heartbeat timer in agent_runtime.rs with configurable interval |
| AGSF-07 | Human checkpoint -- pause for supervisor at configured frequency | Runtime step counter + pause mechanism in interpreter |
| AGSF-08 | Resource budget -- max_memory, max_requests, max_runtime with counters | Runtime tracking struct wrapping agent execution |
| AGTT-01 | Trusted<T> and Unverified<T> wrappers (compile-time) | New TypeExprKind variants + typeck resolution |
| AGTT-02 | .verify() converts Unverified<T> to Trusted<T> | Method resolution in typeck for wrapper types |
| AGTT-03 | Fresh<T, Duration> -- value expires after duration | TypeExprKind::Generic with duration param + staleness check in agent pass |
| AGTT-04 | Runtime trust scores between agent pairs | Runtime trust score map in agent_runtime.rs |
| AGCO-01 | Global constitution (language-level, cannot be overridden) | Hardcoded constitution rules in agent_safety_pass.rs |
| AGCO-02 | Project constitution (tallow.toml, overrides project defaults) | Parse `[constitution]` section from tallow.toml |
| AGCO-03 | Agent-level constitution (per-agent within project bounds) | `@constitution` annotation or inline `constitution:` field |
| AGCO-04 | Constitution violation is a compile error | Constitution pass emits E06xx errors |
</phase_requirements>

## Standard Stack

### Core (All In-Tree -- No External Dependencies)

This phase adds NO new Rust crate dependencies. Everything is compiler-internal.

| Component | Location | Purpose | Why Standard |
|-----------|----------|---------|--------------|
| AgentSafetyPass | `src/agent_safety_pass.rs` | Replaces/extends agent_pass.rs with L1-L5, non-escalation, isolation, budgets, info flow | Follows established pass pattern |
| ConstitutionPass | `src/constitution_pass.rs` | Validates hierarchical constitutions at compile time | New pass, same architecture |
| Trust types | `src/typeck.rs` additions | Trusted<T>, Unverified<T>, Fresh<T, Duration> in type system | Extends existing Type enum |
| Agent runtime | `src/agent_runtime.rs` | Dead man's switch, checkpoints, budget counters | Runtime-only; no compile-time deps |
| AST extensions | `src/ast.rs` additions | New annotation fields, TypeExprKind variants | Extends existing AST nodes |

### Supporting (Existing Infrastructure Reused)

| Component | Location | Purpose | Reuse Pattern |
|-----------|----------|---------|---------------|
| Diagnostics | `src/error.rs` | Error/warning emission | Exact same Diagnostic/Diagnostics types |
| TypeEnv | `src/typeck.rs` | Type environment for downstream passes | AgentSafetyPass takes &TypeEnv like LegalPass/PrivacyPass |
| Annotation parser | `src/parser.rs` | Parses `@agent_task(level: .L3, ...)` | Already supports DotIdent, BoolLit, IntLit, MethodCall in args |
| Interpreter | `src/interp.rs` | Executes agent tasks with runtime safety | Add heartbeat/checkpoint/budget tracking to existing agent execution |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Separate constitution_pass.rs | Merge into agent_safety_pass.rs | Keep separate -- constitutions are conceptually distinct, easier to maintain |
| New `AgentLevel` enum in AST | Reuse string matching in pass | Use enum -- 5 fixed levels should be first-class AST concept for exhaustive matching |
| Runtime-only budget tracking | Compile-time-only budget checks | Both -- static validation of declared budgets + runtime enforcement of actual usage |

## Architecture Patterns

### Recommended Project Structure (New/Modified Files)

```
src/
  ast.rs                 # ADD: AgentLevel enum, trust type variants, constitution AST nodes
  typeck.rs              # ADD: Trusted/Unverified/Fresh type resolution, agent function registry
  agent_pass.rs          # KEEP: Backward compat (tests), but delegate to agent_safety_pass
  agent_safety_pass.rs   # NEW: L1-L5 validation, non-escalation, isolation, budgets, info flow
  constitution_pass.rs   # NEW: Hierarchical constitution enforcement
  agent_runtime.rs       # NEW: Runtime safety (heartbeat, checkpoints, budget counters)
  privacy_pass.rs        # MODIFY: Add inter-agent info flow checks for AGSF-05
  interp.rs              # MODIFY: Agent execution with runtime safety wrappers
  main.rs                # MODIFY: Wire new passes into pipeline
  lib.rs                 # MODIFY: Add new modules
```

### Pattern 1: Autonomy Level as Capability Preset

**What:** Each autonomy level (L1-L5) maps to a fixed set of allowed/denied capabilities. The compiler validates that the agent body doesn't exceed its level's capabilities.

**When to use:** Every `@agent_task` declaration with a `level:` field.

**Design:**
```rust
// In ast.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AgentLevel {
    L1, // Tool: single fn call, immediate return
    L2, // Script: fixed sequence, no branching
    L3, // Reactive: conditional branching, predefined actions
    L4, // Autonomous: planning, spawning, adaptation
    L5, // Self-directed: goal generation, requires constitution
}

// In agent_safety_pass.rs
impl AgentLevel {
    fn max_capabilities(&self) -> AgentCapabilities {
        match self {
            L1 => AgentCapabilities {
                can_spawn: false, can_write: false, can_store: false,
                can_branch: false, can_loop: false, max_steps: Some(1),
                requires_constitution: false,
            },
            L2 => AgentCapabilities {
                can_spawn: false, can_write: false, can_store: false,
                can_branch: false, can_loop: true, max_steps: None,
                requires_constitution: false,
            },
            L3 => AgentCapabilities {
                can_spawn: false, can_write: true, can_store: true,
                can_branch: true, can_loop: true, max_steps: None,
                requires_constitution: false,
            },
            L4 => AgentCapabilities {
                can_spawn: true, can_write: true, can_store: true,
                can_branch: true, can_loop: true, max_steps: None,
                requires_constitution: false,
            },
            L5 => AgentCapabilities {
                can_spawn: true, can_write: true, can_store: true,
                can_branch: true, can_loop: true, max_steps: None,
                requires_constitution: true, // MUST have constitution
            },
        }
    }
}
```

**Tallow syntax:**
```nx
// L1: Tool -- single function, immediate return
@agent_task(id: price_check, level: .L1, timeout: 5.seconds)
fn check_price(url: URL) -> f64 {
    fetch(url).json::<Price>()?.value
}

// L3: Reactive -- chooses actions based on input
@agent_task(id: scraper, level: .L3, timeout: 60.seconds, max_requests: 100)
fn smart_scrape(urls: []URL) -> []Data {
    urls.map { url ->
        let resp = fetch(url)?
        match resp.status {
            200 -> parse_data(resp.body)?
            429 -> { wait(1.seconds); fetch(url)?.body |> parse_data }
            _   -> skip
        }
    }
}

// L5: Self-directed -- requires constitution
@agent_task(
    id: researcher, level: .L5, timeout: 5.minutes,
    constitution: .project,
    checkpoint_frequency: 10,
    heartbeat_interval: 30.seconds
)
async fn research(topic: String) -> EncryptedReport { ... }
```

### Pattern 2: Permission Non-Escalation (Capability Monotonicity)

**What:** When an agent spawns a child, the child's permissions must be a strict subset of the parent's. This is enforced at compile time.

**When to use:** Any `@agent_task` function that calls `spawn` or invokes another `@agent_task` function.

**Design:**
```rust
// In agent_safety_pass.rs
fn check_non_escalation(&mut self, parent: &AgentInfo, child_call: &Expr) {
    // Resolve the called function's @agent_task annotation
    if let Some(child_info) = self.resolve_agent_info(child_call) {
        // Check each capability
        if child_info.can_write && !parent.can_write {
            self.diags.push(Diagnostic::error(
                "E0310",
                "child agent cannot escalate: parent has can_write: false but child has can_write: true",
                child_call.span,
            ));
        }
        if child_info.level > parent.level {
            self.diags.push(Diagnostic::error(
                "E0311",
                format!("child agent level {:?} exceeds parent level {:?}", child_info.level, parent.level),
                child_call.span,
            ));
        }
        // ... repeat for all capabilities
    }
}
```

### Pattern 3: Trust Type Wrappers (Phantom Type Pattern)

**What:** `Trusted<T>`, `Unverified<T>`, and `Fresh<T, Duration>` are type wrappers that enforce data provenance and freshness at compile time. You cannot pass `Unverified<T>` where `Trusted<T>` is expected.

**When to use:** Any inter-agent data exchange, external data ingestion, or time-sensitive operations.

**Design:**
```rust
// In typeck.rs -- extend the Type enum
pub enum Type {
    // ... existing variants ...

    // Trust wrappers
    Trusted(Box<Type>),      // Data verified by explicit .verify() call
    Unverified(Box<Type>),   // Data from untrusted source
    Fresh(Box<Type>, u64),   // Data with TTL in milliseconds
}

impl Type {
    pub fn is_trusted(&self) -> bool { matches!(self, Type::Trusted(_)) }
    pub fn is_unverified(&self) -> bool { matches!(self, Type::Unverified(_)) }
    pub fn is_fresh(&self) -> bool { matches!(self, Type::Fresh(_, _)) }

    pub fn strip_trust(&self) -> &Type {
        match self {
            Type::Trusted(inner) | Type::Unverified(inner) => inner,
            Type::Fresh(inner, _) => inner,
            other => other,
        }
    }
}
```

**Tallow syntax:**
```nx
// External data arrives as Unverified
fn fetch_price(url: URL) -> Unverified<f64> {
    let raw = fetch(url)?.json::<PriceData>()
    Unverified(raw.price)
}

// Must explicitly verify before using in trusted context
fn process_price(price: Unverified<f64>) -> Trusted<f64> {
    if price.value() > 0.0 && price.value() < 1_000_000.0 {
        price.verify()  // Unverified<f64> -> Trusted<f64>
    } else {
        bail "price out of range: {price.value()}"
    }
}

// Fresh<T, Duration> -- expires after duration
fn get_market_data() -> Fresh<MarketData, 5.minutes> {
    let data = fetch_market_api()?
    Fresh(data, 5.minutes)
}

// Compiler rejects stale data
fn trade(data: Fresh<MarketData, 5.minutes>) {
    // If data was fetched > 5 minutes ago, compile error
    // (or runtime error for dynamic freshness)
    execute_trade(data.value())
}
```

### Pattern 4: Hierarchical Constitutions

**What:** Three-level constitution hierarchy: global (hardcoded in compiler), project (`tallow.toml`), agent-level (annotation). Each level can only restrict, never expand, the level above.

**When to use:** L5 agents require constitution. L4 agents optionally take constitution. Lower levels inherit project defaults.

**Design:**
```rust
// In constitution_pass.rs
#[derive(Debug, Clone)]
pub struct Constitution {
    pub max_autonomy: AgentLevel,
    pub allowed_domains: Option<Vec<String>>,      // URL patterns
    pub blocked_domains: Option<Vec<String>>,
    pub max_spawn_depth: u32,
    pub max_total_agents: u32,
    pub require_encryption_output: bool,
    pub require_legal_annotation: bool,
    pub max_budget_usd: Option<f64>,
    pub max_requests_per_minute: Option<u32>,
    pub prohibited_actions: Vec<String>,            // e.g., "delete_file", "drop_table"
}

// Global constitution (hardcoded, cannot be overridden)
const GLOBAL_CONSTITUTION: Constitution = Constitution {
    max_autonomy: AgentLevel::L5,
    max_spawn_depth: 10,          // No infinite spawn chains
    max_total_agents: 1000,       // Reasonable upper bound
    require_encryption_output: true,
    require_legal_annotation: true,
    // ... cannot delete these rules
};
```

**tallow.toml syntax:**
```toml
[constitution]
max_autonomy = "L4"              # Project caps autonomy at L4
max_spawn_depth = 3
max_total_agents = 50
require_encryption_output = true
allowed_domains = ["api.example.com", "*.internal.corp"]
blocked_domains = ["*.darkweb.onion"]
max_budget_usd = 100.0
prohibited_actions = ["drop_table", "delete_database"]
```

**Agent-level constitution (inline):**
```nx
@agent_task(
    id: researcher,
    level: .L4,
    constitution: {
        max_requests_per_minute: 30,
        allowed_domains: ["api.research.org"],
    }
)
```

### Pattern 5: Runtime Safety (Dead Man's Switch + Checkpoints + Budgets)

**What:** Runtime safety mechanisms that cannot be checked at compile time: heartbeat monitoring, human checkpoint pausing, and resource budget tracking.

**Design:**
```rust
// In agent_runtime.rs
pub struct AgentRuntime {
    pub heartbeat_interval: Option<Duration>,
    pub last_heartbeat: Instant,
    pub checkpoint_frequency: Option<u32>,    // pause every N steps
    pub steps_since_checkpoint: u32,
    pub budget: ResourceBudget,
}

pub struct ResourceBudget {
    pub max_requests: Option<u32>,
    pub requests_used: u32,
    pub max_memory_bytes: Option<u64>,
    pub max_runtime: Option<Duration>,
    pub started_at: Instant,
}

impl AgentRuntime {
    /// Called before each agent step. Returns Err if agent should be killed.
    pub fn pre_step(&mut self) -> Result<StepAction, AgentKillReason> {
        // Dead man's switch
        if let Some(interval) = self.heartbeat_interval {
            if self.last_heartbeat.elapsed() > interval {
                return Err(AgentKillReason::HeartbeatTimeout);
            }
        }

        // Budget check
        if let Some(max) = self.budget.max_requests {
            if self.budget.requests_used >= max {
                return Err(AgentKillReason::BudgetExhausted("requests"));
            }
        }
        if let Some(max) = self.budget.max_runtime {
            if self.budget.started_at.elapsed() > max {
                return Err(AgentKillReason::BudgetExhausted("runtime"));
            }
        }

        // Human checkpoint
        self.steps_since_checkpoint += 1;
        if let Some(freq) = self.checkpoint_frequency {
            if self.steps_since_checkpoint >= freq {
                self.steps_since_checkpoint = 0;
                return Ok(StepAction::PauseForHumanCheckpoint);
            }
        }

        Ok(StepAction::Continue)
    }

    pub fn heartbeat(&mut self) { self.last_heartbeat = Instant::now(); }
    pub fn record_request(&mut self) { self.budget.requests_used += 1; }
}
```

### Anti-Patterns to Avoid

- **Stringly-typed levels:** Do NOT represent autonomy levels as strings like `"L3"`. Use a proper enum with `PartialOrd` for comparison. The existing codebase uses `DotIdent` for `.respect`/`.ignore` patterns -- use `.L1`/`.L2` etc. via the same mechanism, then map to enum in the pass.
- **Runtime-only permission checks:** The existing agent_pass checks permissions at compile time via AST walking. Do NOT regress to runtime-only checks for non-escalation. Keep compile-time as primary, runtime as secondary.
- **Mutable global constitution:** The global constitution MUST be immutable/hardcoded. If it were configurable, a malicious `tallow.toml` could disable safety guarantees.
- **Trust types as runtime wrappers only:** `Trusted<T>` and `Unverified<T>` MUST be compile-time types, not runtime wrapper structs. The compiler should reject `Unverified<T>` where `Trusted<T>` is expected -- don't defer this to runtime.
- **Monolithic agent pass:** Don't try to cram all new checks into the existing 1268-line `agent_pass.rs`. Create `agent_safety_pass.rs` for the new, richer checks. Keep backward compat by having both passes run.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| AST walking for permission checks | New recursive walker | Follow existing pattern in agent_pass.rs (check_stmt_no_write/check_expr_no_write) | 3 passes already use this exact pattern; consistency matters |
| Annotation parsing | Custom annotation parser for agent fields | Existing `parse_annotation()` in parser.rs | Already handles DotIdent, BoolLit, IntLit, StringLit, MethodCall in annotation args |
| Diagnostic emission | Custom error reporting | Existing `Diagnostic::error("E0310", msg, span)` pattern | Consistent error rendering, LSP integration |
| Type resolution for trust wrappers | Custom type resolver | Extend existing `resolve_type_expr()` in typeck.rs | TypeExprKind::Generic already handles `Result<T>`, `Map<K,V>` -- add Trusted/Unverified/Fresh |
| Pass pipeline orchestration | Custom pass runner | Follow main.rs pattern: `AgentSafetyPass::new(&program, &env).check()` | Every pass follows this exact interface |
| Constitution TOML parsing | Custom TOML parser | Existing project manifest parsing pattern from `tallow.toml` | Build toolchain already reads tallow.toml |

**Key insight:** The Tallow compiler already has four annotation-driven passes with the exact same architecture. Phase 6 adds two more passes following the identical pattern. The planner should treat this as "more of the same" -- not a new paradigm.

## Common Pitfalls

### Pitfall 1: Level Capabilities Are Too Rigid
**What goes wrong:** L1 is defined as "single function call" but the compiler is too strict -- it rejects legitimate L1 agents that do a function call + error handling.
**Why it happens:** Overly literal interpretation of "single function call."
**How to avoid:** L1 means "single external action" -- allow error handling, local variable bindings, and match expressions. Restrict multi-step *external* operations (multiple fetch calls, spawns).
**Warning signs:** Users can't write a useful L1 agent because even `let result = fetch(url)?` is two "steps."

### Pitfall 2: Non-Escalation Requires Cross-Function Analysis
**What goes wrong:** Agent A calls function B which is also `@agent_task`. The pass needs to compare A's permissions to B's permissions. But B might be in a different file.
**Why it happens:** Current agent_pass only checks within a single function body.
**How to avoid:** During type-checking, build a registry of all `@agent_task` functions and their declared capabilities in `TypeEnv`. The safety pass then looks up callee capabilities from this registry.
**Warning signs:** Non-escalation only works when parent and child are in the same file.

### Pitfall 3: Fresh<T, Duration> Cannot Be Fully Checked at Compile Time
**What goes wrong:** Trying to implement freshness as purely compile-time when it's inherently a runtime property (time passes).
**Why it happens:** Over-commitment to "everything at compile time."
**How to avoid:** Fresh<T, Duration> has TWO enforcement layers: (1) compile-time: ensure the Duration parameter is specified and positive, ensure Fresh values aren't stored permanently. (2) runtime: check elapsed time against Duration before use, return Err if stale.
**Warning signs:** Test suite for Fresh types requires `sleep()` calls but compile-time tests pass trivially.

### Pitfall 4: Constitution Hierarchy Merge Order Matters
**What goes wrong:** Project constitution says `max_spawn_depth: 5` but agent-level says `max_spawn_depth: 10`. Which wins?
**Why it happens:** Unclear merge semantics.
**How to avoid:** Strict rule: each level can only RESTRICT (lower bounds, fewer permissions), never EXPAND. Agent-level `max_spawn_depth: 10` when project says `5` is a compile error (E0620: "agent constitution cannot exceed project constitution").
**Warning signs:** Conflicting constitutions silently pick one value without error.

### Pitfall 5: Breaking Existing agent_pass Tests
**What goes wrong:** Refactoring agent_pass.rs breaks the 30+ existing tests that validate E0300-E0305.
**Why it happens:** Over-aggressive refactoring.
**How to avoid:** Keep `agent_pass.rs` with its existing tests intact. Create `agent_safety_pass.rs` as a NEW pass that runs AFTER agent_pass. Both produce diagnostics that merge in main.rs. Once stable, optionally consolidate.
**Warning signs:** `cargo test` failures in existing agent_pass tests after Phase 6 changes.

### Pitfall 6: Info Flow Across Agent Boundaries is Subtle
**What goes wrong:** An agent receives `private Email` as input and returns it in a result that another agent consumes -- the privacy leak is across the call boundary, not within the function body.
**Why it happens:** privacy_pass only checks within function bodies, not across call boundaries.
**How to avoid:** In agent_safety_pass, check that if an `@agent_task` function receives private/secret typed parameters, its return type either: (a) strips privacy (returns non-sensitive), (b) explicitly declares it handles sensitive data, or (c) encrypts before returning (`EncryptedResult`).
**Warning signs:** Private data flows freely between agents without any compiler diagnostic.

## Code Examples

### Example 1: Extending TypeExprKind for Trust Types

```rust
// In ast.rs -- TypeExprKind already has Generic { name, args }
// Trusted<T>, Unverified<T> will parse as Generic { name: "Trusted", args: [T] }
// Fresh<T, Duration> will parse as Generic { name: "Fresh", args: [T, Duration] }
// No new AST nodes needed -- reuse existing Generic variant.

// In typeck.rs -- resolve_type_expr()
fn resolve_type_expr(&self, te: &TypeExpr) -> Type {
    match &te.kind {
        TypeExprKind::Generic { name, args } => {
            match name.as_str() {
                "Trusted" if args.len() == 1 => {
                    Type::Trusted(Box::new(self.resolve_type_expr(&args[0])))
                }
                "Unverified" if args.len() == 1 => {
                    Type::Unverified(Box::new(self.resolve_type_expr(&args[0])))
                }
                "Fresh" if args.len() == 2 => {
                    let inner = self.resolve_type_expr(&args[0]);
                    // Duration is a const -- resolve to milliseconds
                    let ttl_ms = self.resolve_duration_const(&args[1]);
                    Type::Fresh(Box::new(inner), ttl_ms)
                }
                "Result" if args.len() == 1 => { /* existing */ }
                // ... existing generic resolution
            }
        }
        // ... existing cases
    }
}
```

### Example 2: AgentLevel Enum and Registry in TypeEnv

```rust
// In typeck.rs -- add to TypeEnv
pub struct TypeEnv {
    pub functions: HashMap<String, FnSignature>,
    pub type_aliases: HashMap<String, Type>,
    pub network_functions: Vec<String>,
    pub browser_nav_functions: Vec<String>,
    // NEW: agent function registry for cross-function analysis
    pub agent_functions: HashMap<String, AgentFunctionInfo>,
}

#[derive(Debug, Clone)]
pub struct AgentFunctionInfo {
    pub name: String,
    pub level: AgentLevel,
    pub can_write: bool,
    pub can_store: bool,
    pub can_spawn: bool,
    pub can_network: bool,
    pub can_execute: bool,
    pub max_spawn_depth: Option<u32>,
    pub max_total_agents: Option<u32>,
    pub budget: Option<BudgetInfo>,
    pub constitution: Option<String>,  // "global" | "project" | inline
    pub span: Span,
}
```

### Example 3: Non-Escalation Check

```rust
// In agent_safety_pass.rs
fn check_agent_call_non_escalation(
    &mut self,
    parent: &AgentFunctionInfo,
    callee_name: &str,
    call_span: Span,
) {
    if let Some(child) = self.env.agent_functions.get(callee_name) {
        // Level check
        if child.level > parent.level {
            self.diags.push(Diagnostic::error(
                "E0311",
                format!(
                    "agent `{}` (level {:?}) cannot call agent `{}` (level {:?}) -- child level exceeds parent",
                    parent.name, parent.level, child.name, child.level
                ),
                call_span,
            ).with_help("Child agent level must be <= parent agent level"));
        }

        // Permission subset check
        if child.can_write && !parent.can_write {
            self.diags.push(Diagnostic::error("E0312",
                format!("permission escalation: parent `{}` has can_write: false but child `{}` has can_write: true",
                    parent.name, child.name),
                call_span,
            ));
        }
        if child.can_spawn && !parent.can_spawn {
            self.diags.push(Diagnostic::error("E0313",
                format!("permission escalation: parent `{}` has can_spawn: false but child `{}` has can_spawn: true",
                    parent.name, child.name),
                call_span,
            ));
        }
        // ... repeat for can_store, can_network, can_execute
    }
}
```

### Example 4: Constitution Validation

```rust
// In constitution_pass.rs
pub struct ConstitutionPass<'a> {
    program: &'a Program,
    env: &'a TypeEnv,
    global: Constitution,      // hardcoded
    project: Option<Constitution>, // from tallow.toml
    diags: Diagnostics,
}

impl<'a> ConstitutionPass<'a> {
    pub fn check(mut self) -> Diagnostics {
        for (name, agent_info) in &self.env.agent_functions {
            // L5 agents MUST have a constitution
            if agent_info.level == AgentLevel::L5 && agent_info.constitution.is_none() {
                self.diags.push(Diagnostic::error(
                    "E0600",
                    format!("L5 agent `{name}` requires a constitution (add `constitution: .project` or inline constitution)"),
                    agent_info.span,
                ));
            }

            // Validate agent constitution doesn't exceed project constitution
            if let Some(ref proj) = self.project {
                if let Some(agent_const) = self.resolve_agent_constitution(agent_info) {
                    if agent_const.max_spawn_depth > proj.max_spawn_depth {
                        self.diags.push(Diagnostic::error(
                            "E0620",
                            format!("agent constitution max_spawn_depth ({}) exceeds project constitution ({})",
                                agent_const.max_spawn_depth, proj.max_spawn_depth),
                            agent_info.span,
                        ));
                    }
                    // ... validate all restrictable fields
                }
            }
        }
        self.diags
    }
}
```

### Example 5: Error Code Allocation

```rust
// Error codes for Phase 6 (E03xx already taken by existing agent_pass)
// Use E06xx for new agent safety, E07xx for trust types, E08xx for constitutions

// Agent Safety (E06xx)
"E0610" // permission escalation: child exceeds parent can_write
"E0611" // permission escalation: child level exceeds parent level
"E0612" // permission escalation: child exceeds parent can_spawn
"E0613" // permission escalation: child exceeds parent can_network
"E0614" // memory isolation: agent accesses variable from another agent's scope
"E0615" // spawn depth exceeds max_spawn_depth
"E0616" // total agents exceeds max_total_agents
"E0617" // budget field required for L4+ agents
"E0618" // info flow: private/secret type leaks across agent boundary without declaration
"E0619" // L1 agent has too many external operations

// Trust Types (E07xx)
"E0700" // Unverified<T> used where Trusted<T> expected
"E0701" // Fresh<T> used after expiry (compile-time when statically determinable)
"E0702" // .verify() called on already-Trusted value (warning)
"E0703" // Fresh<T> stored in non-temporal container (loses freshness tracking)

// Constitutions (E08xx)
"E0800" // L5 agent missing constitution
"E0801" // agent constitution exceeds project constitution
"E0802" // project constitution exceeds global constitution
"E0803" // unknown constitution field
"E0804" // prohibited action used in agent body
```

## State of the Art

| Old Approach (Current) | New Approach (Phase 6) | Impact |
|------------------------|------------------------|--------|
| Flat boolean permissions (can_write: true/false) | Hierarchical levels L1-L5 with capability presets | Developers declare intent, compiler infers restrictions |
| No cross-agent validation | Permission non-escalation across parent-child | Prevents privilege escalation chains |
| No data provenance tracking | Trusted<T>/Unverified<T>/Fresh<T> types | Compile-time trust enforcement |
| No policy enforcement | Three-tier constitution hierarchy | Language-level safety guarantees |
| No runtime safety for agents | Dead man's switch, checkpoints, budgets | Production-grade agent execution |

**What stays the same:**
- `@agent_task` syntax (extended, not replaced)
- E0300-E0305 error codes (still valid)
- Annotation parsing mechanism
- Pass architecture (Pass::new().check() -> Diagnostics)
- Agent execution in interpreter

## Open Questions

1. **L1 "single function call" granularity**
   - What we know: L1 should be the most restricted level
   - What's unclear: Does `let x = fetch(url)?` count as 1 or 2 operations? Does error handling count as "branching"?
   - Recommendation: Define "external operation count" -- fetch, write_file, db.insert count. Local bindings, error propagation, match on results do NOT count. L1 allows exactly 1 external operation.

2. **Fresh<T, Duration> compile-time vs runtime enforcement split**
   - What we know: Duration is inherently runtime (time passes)
   - What's unclear: How much can be checked at compile time?
   - Recommendation: Compile-time checks: (a) Duration param exists and is positive, (b) Fresh values aren't stored in struct fields without Fresh wrapper, (c) Fresh values aren't returned from functions that don't declare Fresh return type. Runtime checks: actual elapsed time comparison.

3. **Constitution TOML parsing -- new crate or manual?**
   - What we know: Tallow already reads `tallow.toml` for project manifest
   - What's unclear: Does the existing TOML parsing handle nested `[constitution]` sections?
   - Recommendation: Check existing TOML parsing. If it uses a TOML library, add constitution section. If it's manual string parsing, extend it for the new section.

4. **Should agent_pass.rs be replaced or supplemented?**
   - What we know: 30+ tests depend on current agent_pass behavior
   - What's unclear: Performance impact of running two agent passes
   - Recommendation: Keep both passes in Phase 6 for backward compat. Consolidate in a future cleanup phase. Two AST walks on the same program is negligible (<1ms total for 2000 tests).

## Sources

### Primary (HIGH confidence)
- Tallow `src/agent_pass.rs` -- existing 1268-line pass with E0300-E0305 validation
- Tallow `src/typeck.rs` -- Type enum with Privacy/Secret wrappers, TypeEnv with function registry
- Tallow `src/legal_pass.rs` -- pattern for pass that takes (Program, TypeEnv) and returns Diagnostics
- Tallow `src/stealth_pass.rs` -- pattern for annotation parsing with DotIdent
- Tallow `src/ast.rs` -- TypeExprKind::Generic already handles parameterized types
- Tallow `src/parser.rs` -- annotation parser handles all value types in args
- Tallow `src/error.rs` -- Diagnostic/Diagnostics types with error/warning/help

### Secondary (MEDIUM confidence)
- [CHERI Architecture](https://en.wikipedia.org/wiki/Capability_Hardware_Enhanced_RISC_Instructions) -- capability monotonicity principle
- [Jif Language](https://www.cs.cornell.edu/jif/) -- information flow labels at compile time
- [Rust Typestate Pattern](https://cliffle.com/blog/rust-typestate/) -- phantom types for compile-time state enforcement
- [Anthropic Constitutional AI](https://www.anthropic.com/research/constitutional-ai-harmlessness-from-ai-feedback) -- hierarchical constitution design
- [Claude's Constitution (Jan 2026)](https://www.anthropic.com/news/claudes-constitution) -- 4-tier priority hierarchy
- [Knight Institute Autonomy Levels](https://knightcolumbia.org/content/levels-of-autonomy-for-ai-agents-1) -- L1-L5 taxonomy
- [PermRust](https://arxiv.org/pdf/2506.11701) -- token-based permission system for Rust type system
- [W3C Trusted Types](https://www.w3.org/TR/trusted-types/) -- trusted type wrapper pattern
- [Agent Framework Trust Gap](https://dev.to/saezbaldo/every-ai-agent-framework-trusts-the-agent-thats-the-problem-5gfa) -- no major framework implements formal safety

### Tertiary (LOW confidence)
- Fresh<T, Duration> compile-time enforcement feasibility -- no direct precedent in programming languages; inspired by RTDB validity intervals but adapted for type systems

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all components are compiler-internal, following established patterns
- Architecture: HIGH -- reuses exact same pass architecture from 4 existing passes
- Pitfalls: HIGH -- identified from direct codebase analysis of existing agent_pass.rs limitations
- Trust types: MEDIUM -- novel type system feature; design is sound but details need iteration
- Fresh<T> enforcement: MEDIUM -- compile-time/runtime split needs careful implementation
- Constitutions: MEDIUM -- hierarchical policy is well-understood conceptually but TOML integration details TBD

**Research date:** 2026-03-04
**Valid until:** 2026-04-04 (stable domain -- compiler architecture won't change)
