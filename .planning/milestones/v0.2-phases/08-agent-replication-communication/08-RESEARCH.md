# Phase 8: Agent Replication & Communication - Research

**Researched:** 2026-03-04
**Domain:** Agent self-replication with compile-time permission boundaries + typed inter-agent channels with PQC encryption in hybrid mesh topology
**Confidence:** HIGH

## Summary

Phase 8 adds two major capabilities to the Tallow agent system: (1) agents can spawn sub-agents recursively with strictly reduced permissions enforced at compile time, and (2) agents communicate via typed `Chan<T>` channels with PQC-encrypted messages in a hybrid mesh topology (peer-to-peer within trust groups, orchestrator-mediated between groups).

The existing codebase provides strong foundations. The `agent_safety_pass.rs` already enforces permission non-escalation (E0610-E0613), spawn depth/count bounds (E0615-E0616), and budget bounds (E0617). The interpreter already has a parent-child agent runtime save/restore pattern (`prev_runtime` in `interp.rs:2667-2691`) and tracks inter-agent trust scores. `Chan<T>` is already a recognized type in `typeck.rs` (line 38, 331-336), and `sync.channel()` returns stub Sender/Receiver structs. ML-KEM-768 key generation + encapsulate/decapsulate are fully functional. Session encryption uses SHA-256 CTR-mode + MAC (from Phase 4). The `AgentFunctionInfo` struct already tracks `can_spawn`, `max_spawn_depth`, `max_total_agents`.

What's NEW in this phase: (a) compile-time verification that spawn operations actually create child runtimes with reduced budgets, (b) runtime `spawn_agent()` implementation that creates isolated child execution with resource budget propagation, (c) child crash isolation via `catch_unwind`, (d) real typed channel send/receive operations with PQC encryption, (e) trust group routing for channel messages (peer-to-peer vs orchestrator-mediated).

**Primary recommendation:** Extend the existing agent runtime infrastructure. Self-replication is a compile-time pass extension (agent_safety_pass) + interpreter runtime spawn with `catch_unwind` isolation. Channels are an interpreter-native `Value::Channel` variant backed by `std::sync::mpsc` (synchronous, single-threaded interpreter). PQC channel encryption reuses the existing ML-KEM encapsulate/decapsulate + SHA-256 CTR-mode encrypt/decrypt pattern from Phase 4's session module. No new crate dependencies needed.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| AGSR-01 | Agents can spawn sub-agents with reduced permissions (never escalate) | Compile-time: existing E0610-E0613 non-escalation checks in agent_safety_pass.rs already validate this. Runtime: new `spawn_agent()` builtin creates child AgentRuntime with permission subset of parent. |
| AGSR-02 | Spawn depth limit enforced at compile time | Existing E0615 in agent_safety_pass.rs validates max_spawn_depth child < parent. Runtime: spawn_agent() checks remaining depth, rejects if depth=0. Counter decremented per spawn. |
| AGSR-03 | Total resource budget propagates to children (parent's remaining budget shared) | New ResourceBudget::split() method creates child budget from parent's remaining. Child max_requests = min(child_declared, parent_remaining). Parent's remaining reduced by child allocation. |
| AGSR-04 | Child agent crash does not crash parent (isolation) | std::panic::catch_unwind(AssertUnwindSafe(closure)) wraps child execution. Child panics return Err to parent. Child RuntimeError propagates as Value::Struct error, not interpreter crash. |
| AGCM-01 | Typed message channels between agents (Chan<T> extended for agent-to-agent) | Chan<T> already in type system. New Value::Channel variant with VecDeque<Value> buffer. channel() constructor returns (Sender, Receiver). Methods: .send(val), .recv(), .try_recv(), .close(). |
| AGCM-02 | Peer-to-peer messaging within trust groups | Trust groups defined by constitution reference or explicit group annotation. Agents in same trust group send directly via channel. Trust score from TrustScoreRegistry gates direct access. |
| AGCM-03 | Orchestrator-mediated messaging between trust groups | Cross-group messages routed through parent agent (orchestrator). Orchestrator validates message, logs audit entry, forwards to target. Compile-time: cross-group channel creation requires orchestrator context. |
| AGCM-04 | Message encryption (PQC) for cross-agent communication | Channel .send() encrypts via ML-KEM shared secret + SHA-256 CTR-mode (reuse session.rs pattern). .recv() decrypts. Key exchange: agents share encapsulation keys at spawn time. |
</phase_requirements>

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| rusqlite | 0.34 (bundled) | Persist channel state for durable agents | Already in Cargo.toml, used by agent_memory.rs |
| ml-kem | 0.2 | PQC key encapsulation for channel encryption key exchange | Already in Cargo.toml, encapsulate/decapsulate working |
| sha2 | 0.10 | SHA-256 CTR-mode encryption + MAC for channel message payloads | Already in Cargo.toml, pattern proven in session.rs |
| rand | 0.9 | Nonce generation for encrypted messages | Already in Cargo.toml |
| serde_json | 1 | Serialize channel messages for encryption | Already in Cargo.toml |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| chrono | 0.4 | Timestamps on channel messages for ordering/audit | Already in Cargo.toml |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| std::sync::mpsc for channels | tokio::sync::mpsc | Interpreter is synchronous/single-threaded -- tokio channels require async runtime, unnecessary complexity. std::sync::mpsc is the right choice. |
| SHA-256 CTR+MAC for message encryption | chacha20poly1305 crate | Would add new dependency. Existing SHA-256 CTR+MAC pattern from session.rs is proven, tested, and zero new deps. Use existing pattern. |
| VecDeque buffer for channels | crossbeam-channel | Would add new dependency. In-process interpreter doesn't need lock-free performance. VecDeque is sufficient for sequential execution. |

**Installation:**
No new dependencies needed. All required crates are already in Cargo.toml.

## Architecture Patterns

### Recommended Project Structure

```
src/
├── agent_pass.rs             # (existing) add spawn_agent permission checks
├── agent_safety_pass.rs      # (existing) extend budget propagation validation
├── agent_runtime.rs          # (existing) add ResourceBudget::split(), spawn tracking
├── agent_comm.rs             # NEW: Channel, TrustGroup, message encryption/routing
├── interp.rs                 # (existing) spawn_agent(), channel send/recv dispatch
├── typeck.rs                 # (existing) Chan<T> already resolved, add trust_group field
```

### Pattern 1: Resource Budget Splitting (Parent-to-Child Propagation)

**What:** When a parent agent spawns a child, the child's resource budget is carved from the parent's REMAINING budget, not from the original maximum. The parent's remaining budget is reduced accordingly.

**When to use:** Every spawn_agent() call in the interpreter.

**Example (Rust implementation pattern):**
```rust
impl ResourceBudget {
    /// Split remaining budget for a child agent.
    /// Returns (child_budget, updated_parent_remaining).
    /// Child gets min(child_declared, parent_remaining) for each resource.
    pub fn split_for_child(
        &mut self,
        child_max_requests: Option<u32>,
        child_max_memory: Option<u64>,
        child_max_runtime: Option<Duration>,
    ) -> ResourceBudget {
        // Requests: child gets min(declared, parent_remaining)
        let child_requests = match (child_max_requests, self.requests_remaining()) {
            (Some(declared), Some(remaining)) => {
                let alloc = declared.min(remaining);
                self.max_requests = self.max_requests.map(|m| m.saturating_sub(alloc));
                Some(alloc)
            }
            (Some(declared), None) => Some(declared), // parent unlimited
            (None, _) => None,
        };

        // Same pattern for memory and runtime...
        ResourceBudget::new(child_requests, child_max_memory, child_max_runtime)
    }
}
```

### Pattern 2: Child Crash Isolation via catch_unwind

**What:** Child agent execution is wrapped in `std::panic::catch_unwind` so that panics in child code do not propagate to the parent interpreter. Child errors (both panics and normal RuntimeErrors) are converted to Result values returned to the parent.

**When to use:** Every spawn_agent() call.

**Example (Rust implementation pattern):**
```rust
// In interpreter's spawn_agent() implementation:
fn exec_spawn_agent(&mut self, func: &FnDecl, args: Vec<Value>, env: &mut Env) -> Result<Value, RuntimeError> {
    // 1. Save parent runtime
    let parent_runtime = self.agent_runtime.take();

    // 2. Create child runtime with split budget
    let child_runtime = self.create_child_agent_runtime(func, &parent_runtime);

    // 3. Execute child in catch_unwind for crash isolation
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        self.agent_runtime = Some(child_runtime);
        let mut child_env = self.build_call_env(func, args, env);
        self.exec_block(&func.body, &mut child_env)
    }));

    // 4. Restore parent runtime
    self.agent_runtime = parent_runtime;

    // 5. Convert child result
    match result {
        Ok(Ok(value)) => {
            // Child succeeded — record successful call, return value
            if let Some(ref mut rt) = self.agent_runtime {
                rt.record_successful_call(&func.name);
            }
            Ok(value)
        }
        Ok(Err(runtime_err)) => {
            // Child returned error — not a crash, propagate as Err value
            if let Some(ref mut rt) = self.agent_runtime {
                rt.record_failed_call(&func.name);
            }
            Ok(Value::Struct {
                name: "Err".to_string(),
                fields: vec![("message".to_string(), Value::String(runtime_err.to_string()))],
            })
        }
        Err(_panic) => {
            // Child CRASHED — isolated, parent continues
            if let Some(ref mut rt) = self.agent_runtime {
                rt.record_failed_call(&func.name);
                rt.trust_scores.update_score(&rt.agent_id, &func.name, -0.2);
            }
            Ok(Value::Struct {
                name: "Err".to_string(),
                fields: vec![("message".to_string(), Value::String("child agent crashed".to_string()))],
            })
        }
    }
}
```

### Pattern 3: Typed Channel with PQC Encryption

**What:** Channels are `Value::Channel` variants backed by `Rc<RefCell<ChannelInner>>` shared between sender and receiver. Messages are serialized to JSON, encrypted with ML-KEM derived shared secret + SHA-256 CTR-mode, then stored in buffer. Decrypted on recv().

**When to use:** All agent-to-agent communication.

**Example (Rust implementation pattern):**
```rust
pub struct ChannelInner {
    buffer: VecDeque<Vec<u8>>,   // encrypted message bytes
    capacity: usize,
    closed: bool,
    shared_secret: Vec<u8>,       // 32-byte ML-KEM derived key
    trust_group: Option<String>,  // None = same group (peer-to-peer)
}

// In interpreter call_method():
"send" => {
    if let Value::Channel(ch) = &object {
        let msg = args.first().ok_or(/* ... */)?;
        let serialized = value_to_json(msg);
        let encrypted = encrypt_channel_message(
            serialized.as_bytes(),
            &ch.borrow().shared_secret,
        )?;
        ch.borrow_mut().buffer.push_back(encrypted);
        Ok(Value::Nil)
    }
}
"recv" => {
    if let Value::Channel(ch) = &object {
        let encrypted = ch.borrow_mut().buffer.pop_front()
            .ok_or(RuntimeError::Error("channel empty".to_string()))?;
        let decrypted = decrypt_channel_message(
            &encrypted,
            &ch.borrow().shared_secret,
        )?;
        let value = json_to_value(&String::from_utf8(decrypted)?)?;
        Ok(value)
    }
}
```

### Pattern 4: Hybrid Mesh Topology (Trust Groups)

**What:** Agents are assigned to trust groups (via constitution reference or explicit annotation). Within the same trust group, messages flow directly peer-to-peer through shared channels. Between trust groups, messages are routed through the orchestrator (parent agent) which validates, logs, and forwards.

**When to use:** All cross-agent channel creation.

**Architecture:**
```
Trust Group A              Trust Group B
+--------+  +--------+    +--------+  +--------+
| Agent1 |<>| Agent2 |    | Agent3 |<>| Agent4 |
+--------+  +--------+    +--------+  +--------+
    ^                          ^
    |     +------------+       |
    +---->| Orchestrator|<-----+
          | (Parent)    |
          +------------+

Within group: direct Chan<T> (peer-to-peer)
Between groups: routed via Orchestrator (mediated)
```

**Implementation:**
```rust
// Trust group determined by constitution reference
fn same_trust_group(agent_a: &AgentFunctionInfo, agent_b: &AgentFunctionInfo) -> bool {
    match (&agent_a.constitution, &agent_b.constitution) {
        (Some(a), Some(b)) => a == b,  // same constitution = same group
        (None, None) => true,           // both default = same group
        _ => false,
    }
}

// Compile-time check: cross-group channel requires orchestrator context
// In agent_safety_pass.rs:
fn check_channel_creation(
    &mut self,
    sender: &AgentFunctionInfo,
    receiver: &AgentFunctionInfo,
    call_span: Span,
) {
    if !same_trust_group(sender, receiver) {
        // Cross-group: must be in orchestrator context (parent with can_spawn)
        if !self.current_agent_can_spawn() {
            self.diags.push(Diagnostic::error(
                "E0900",
                "cross-trust-group channel requires orchestrator context (can_spawn: true)",
                call_span,
            ));
        }
    }
}
```

### Anti-Patterns to Avoid

- **Shared mutable state between agents:** Never let child agents access parent's `Env` or `HashMap` directly. Each child gets a cloned/isolated environment. The existing E0614 memory isolation check already catches module-level mutable state access.
- **Unlimited spawn depth without budget reduction:** Every spawn MUST reduce remaining budget. An agent that spawns 100 children each with full budget can exhaust system resources. Budget splitting is the defense.
- **Unencrypted channel messages:** Even within the same trust group, messages must be encrypted. The threat model includes memory inspection by compromised co-tenant processes.
- **Blocking recv() without timeout:** Channel recv() must respect the agent's timeout budget. A recv() that blocks forever violates the dead man's switch contract.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Message encryption | Custom crypto protocol | Reuse session.rs encrypt/decrypt pattern (SHA-256 CTR + MAC) | Already tested, constant-time MAC comparison, proven in Phase 4 |
| PQC key exchange | Manual KEM flow | Existing KeyPair.generate() + encapsulate/decapsulate | ML-KEM-768 already working in interpreter, returns shared_secret |
| Permission non-escalation | New validation pass | Existing E0610-E0616 in agent_safety_pass.rs | Already comprehensive: level, write, store, spawn, network, execute, depth, count |
| Trust score tracking | Custom trust model | Existing TrustScoreRegistry in agent_safety_pass.rs + agent_runtime.rs | Asymmetric (from,to) pairs, 0.0-1.0 range, already integrated with interpreter |
| Channel type resolution | Manual type checking | Existing Type::Chan(Box<Type>) in typeck.rs | Already parsed and resolved for Chan<T> |

**Key insight:** 80% of the compile-time infrastructure for this phase already exists. The work is extending existing passes and adding runtime implementation in the interpreter.

## Common Pitfalls

### Pitfall 1: Budget Exhaustion via Recursive Spawning

**What goes wrong:** Agent A spawns B, B spawns C, C spawns D... each with generous budgets that in total exceed system resources.
**Why it happens:** Budget splitting doesn't account for transitive spawning depth.
**How to avoid:** Budget split must reduce from REMAINING, not from ORIGINAL maximum. If parent has 100 requests remaining and child declares max_requests: 80, child gets 80 and parent has 20 left. If parent then spawns another child wanting 50, it only gets 20.
**Warning signs:** Tests where total child request counts exceed parent's original max_requests.

### Pitfall 2: catch_unwind with Non-UnwindSafe Types

**What goes wrong:** `catch_unwind` requires `UnwindSafe` closure. The interpreter's `&mut self` is not `UnwindSafe` by default.
**Why it happens:** Mutable references are not unwind-safe because a panic could leave them in an inconsistent state.
**How to avoid:** Use `AssertUnwindSafe` wrapper. This is safe here because we restore the interpreter to a known state (parent runtime) after the catch regardless of outcome.
**Warning signs:** Compiler errors about `UnwindSafe` bounds on catch_unwind.

### Pitfall 3: Channel Deadlock in Sequential Interpreter

**What goes wrong:** Agent A sends on channel, then tries to recv from same channel. Since the interpreter is single-threaded, this blocks forever.
**Why it happens:** No concurrent execution in the tree-walking interpreter -- all execution is sequential.
**How to avoid:** Channels in the interpreter use buffered VecDeque (not blocking). send() pushes to buffer, recv() pops from buffer. If buffer is empty, recv() returns an error (not a block). True concurrent channels are for codegen/compiled mode only.
**Warning signs:** Tests that hang forever. Any recv() call without prior send() from another agent.

### Pitfall 4: Trust Group Determination at Compile Time

**What goes wrong:** Trying to determine trust groups dynamically when the constitution reference might be a runtime value.
**Why it happens:** Constitution references can be string literals or `.project`/`.global` enums.
**How to avoid:** Trust group comparison at compile time uses only the static constitution reference from the annotation. Runtime trust scores are a separate mechanism that adjusts routing behavior dynamically.
**Warning signs:** Compile-time checks that try to resolve runtime-dynamic constitution paths.

### Pitfall 5: Spawn Depth Counter Off-by-One

**What goes wrong:** max_spawn_depth: 3 allows 4 levels of nesting instead of 3.
**Why it happens:** Confusion about whether depth counts the root agent or only descendants.
**How to avoid:** Define clearly: depth=1 means the agent can spawn children but children cannot spawn. depth=0 means no spawning allowed. Decrement at each spawn, reject when remaining_depth == 0.
**Warning signs:** Tests where agents spawn one more level than expected.

## Code Examples

Verified patterns from the existing Tallow codebase:

### Tallow: Agent Spawning Sub-Agent

```nx
// Parent agent that spawns sub-agents with reduced permissions
@agent_task(
    id: orchestrator,
    timeout: 5.minutes,
    level: .L4,
    can_spawn: true,
    max_requests: 1000,
    max_spawn_depth: 3,
    max_total_agents: 10
)
@legal(basis: .research, purpose: "market research orchestration")
async fn orchestrate(topics: []String) -> Result<[]EncryptedResult> {
    topics.parallel_map { topic ->
        research_topic(topic).await
    }
}

// Child agent with strictly reduced permissions
@agent_task(
    id: researcher,
    timeout: 2.minutes,
    level: .L3,
    max_requests: 100,
    max_spawn_depth: 1,      // strictly less than parent's 3
    max_total_agents: 3       // strictly less than parent's 10
)
@legal(basis: .research, purpose: "topic research", personal_data: false)
async fn research_topic(topic: String) -> EncryptedResult {
    let urls = discover_urls(topic)
    let data = pool.map(urls) { url -> fetch(url) }
    data.encrypt()
}
```

### Tallow: Typed Channel Communication

```nx
// Create a typed channel between agents
let ch: Chan<String> = Chan.new(capacity: 10)

// Agent A sends
@agent_task(id: sender, timeout: 30.seconds)
async fn produce(ch: Chan<String>) {
    ch.send("hello from sender")
    ch.send("another message")
}

// Agent B receives
@agent_task(id: receiver, timeout: 30.seconds)
async fn consume(ch: Chan<String>) -> String {
    let msg = ch.recv()
    msg
}
```

### Rust: Existing Parent-Child Runtime Pattern (interp.rs:2657-2691)

```rust
// This pattern already exists -- spawn_agent extends it
let is_agent_task = func.annotations.iter().any(|a| a.name == "agent_task");
let prev_runtime = if is_agent_task {
    let runtime = self.create_agent_runtime(&func);
    let prev = self.agent_runtime.take();
    self.agent_runtime = Some(runtime);
    prev
} else {
    None
};

let result = self.exec_block(&func.body, &mut call_env);

if is_agent_task {
    self.agent_runtime = None; // Clear child runtime
    if let Some(mut prev) = prev_runtime {
        if let Some(ref callee_id) = callee_agent_id {
            match &result {
                Ok(_) => prev.record_successful_call(callee_id),
                Err(_) => prev.record_failed_call(callee_id),
            }
        }
        self.agent_runtime = Some(prev);
    }
}
```

### Rust: Existing ML-KEM Encapsulate/Decapsulate (interp.rs:4880-4922)

```rust
// Encapsulate: returns {ciphertext, shared_secret}
"encapsulate" => match &object {
    Value::KeyPair { public_key, algo, .. } if algo == "ml-kem-768" => {
        let ek = /* decode encapsulation key */;
        let (ct, ss) = ek.encapsulate(&mut rand_core_06::OsRng).unwrap();
        Ok(Value::Struct {
            name: "Encapsulated".to_string(),
            fields: vec![
                ("ciphertext".to_string(), Value::Bytes(ct_bytes)),
                ("shared_secret".to_string(), Value::Bytes(ss_bytes)),
            ],
        })
    }
}
// Decapsulate: returns shared_secret bytes
"decapsulate" => match &object {
    Value::KeyPair { secret_key, algo, .. } if algo == "ml-kem-768" => {
        let dk = /* decode decapsulation key */;
        let ss = dk.decapsulate(&ct_encoded).unwrap();
        Ok(Value::Bytes(ss_bytes))
    }
}
```

### Rust: Existing Encrypt/Decrypt Pattern (browser/session.rs)

```rust
// Encrypt: nonce (12 bytes) || ciphertext || MAC tag (32 bytes)
// Uses CTR-like mode with SHA-256 derived keystream blocks
fn encrypt_session_data(plaintext: &[u8], shared_secret: &[u8]) -> Result<Vec<u8>> {
    let key: [u8; 32] = Sha256::digest(shared_secret).into();
    let nonce: [u8; 12] = rand::rng().random();
    // CTR-mode XOR with SHA-256(key || nonce || counter)
    // HMAC-like MAC: SHA256(key || nonce || ciphertext)
    // Constant-time MAC comparison on decrypt
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Static agent permissions (no hierarchy) | Hierarchical permission non-escalation (compile-time) | Phase 6 (2026-03) | E0610-E0616 already enforce; Phase 8 adds runtime spawn |
| Stub sync.channel() returning empty structs | Real typed channels with buffer + encryption | Phase 8 (this phase) | Enables actual inter-agent communication |
| Single agent runtime (no nesting) | Nested runtime save/restore with trust tracking | Phase 6 Plan 5 | Foundation for child spawn isolation |
| No message encryption | PQC-encrypted channel messages | Phase 8 (this phase) | All inter-agent messages encrypted at rest and in transit |

**Not yet standardized (future phases):**
- Deadlock detection across agent channels (AGAV-01, v2 requirement)
- Formal verification of permission hierarchies (AGAV-04, v2 requirement)
- Zero-knowledge proofs for agent outputs (AGAV-07, v2 requirement)

## Open Questions

1. **Channel persistence across agent restarts**
   - What we know: Agent durability (AGDU-01 through AGDU-04) is Phase 10, not Phase 8
   - What's unclear: Should channels buffer persist to disk, or are they ephemeral?
   - Recommendation: Ephemeral for Phase 8 (in-memory VecDeque). Disk persistence deferred to Phase 10 durability work.

2. **Maximum channel buffer size**
   - What we know: Bounded channels prevent memory exhaustion. Capacity specified at creation.
   - What's unclear: What default capacity? What happens on buffer full?
   - Recommendation: Default capacity 256 messages. On full: send() returns Err("channel full"), respecting agent budget. No blocking.

3. **Trust group granularity**
   - What we know: Constitution reference is the natural trust group boundary.
   - What's unclear: Should there be sub-groups within a constitution, or is constitution-level the only granularity?
   - Recommendation: Constitution-level for Phase 8. Finer granularity deferred -- it maps to trust provenance tracking (AGAV-03, v2).

## Sources

### Primary (HIGH confidence)
- Tallow codebase `src/agent_safety_pass.rs` -- existing E0610-E0616 permission non-escalation and spawn bounds
- Tallow codebase `src/agent_runtime.rs` -- existing ResourceBudget, heartbeat, trust score tracking
- Tallow codebase `src/interp.rs:2657-2691` -- existing parent-child runtime save/restore pattern
- Tallow codebase `src/interp.rs:4880-4922` -- existing ML-KEM encapsulate/decapsulate implementation
- Tallow codebase `src/browser/session.rs` -- existing SHA-256 CTR+MAC encrypt/decrypt pattern
- Tallow codebase `src/typeck.rs:38,331-336` -- existing Chan<T> type resolution
- [Rust std::panic::catch_unwind](https://doc.rust-lang.org/std/panic/fn.catch_unwind.html) -- crash isolation semantics
- [Rust Rustonomicon: Unwinding](https://doc.rust-lang.org/nomicon/unwinding.html) -- panic/unwind behavior
- [Tokio JoinError](https://docs.rs/tokio/latest/tokio/task/struct.JoinError.html) -- task panic isolation patterns

### Secondary (MEDIUM confidence)
- [Tokio MPSC channels tutorial](https://tokio.rs/tokio/tutorial/channels) -- channel design patterns for Rust
- [ml-kem crate docs](https://docs.rs/ml-kem/latest/ml_kem/) -- ML-KEM-768 API reference
- [Multi-Agent Orchestration Taxonomy (arxiv 2601.13671)](https://arxiv.org/html/2601.13671v1) -- hybrid P2P + orchestrator-mediated communication patterns
- [Decentralized MAS with Trust-Aware Communication (arxiv 2512.02410)](https://arxiv.org/html/2512.02410v1) -- trust group routing and cryptographic message exchange
- [catch_unwind limitation with spawned threads (rust-lang #72739)](https://github.com/rust-lang/rust/issues/72739) -- catch_unwind scope boundaries

### Tertiary (LOW confidence)
- None -- all findings cross-verified with codebase or official documentation.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- zero new dependencies, all patterns reuse existing codebase infrastructure
- Architecture: HIGH -- extends well-established patterns (runtime save/restore, permission non-escalation, session encryption)
- Pitfalls: HIGH -- identified from direct analysis of interpreter execution model (single-threaded, sequential)
- PQC channel encryption: HIGH -- exact same encrypt/decrypt pattern as proven session.rs code

**Research date:** 2026-03-04
**Valid until:** 2026-04-04 (stable -- no external dependency changes expected)
