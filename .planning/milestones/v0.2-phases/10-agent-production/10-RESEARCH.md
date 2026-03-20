# Phase 10: Agent Production — Research

**Researched:** 2026-03-04
**Domain:** Agent observability (OTel spans, metrics), event sourcing, crash recovery, idempotency, graceful shutdown
**Confidence:** HIGH

## Summary

Phase 10 is the FINAL phase. It makes agents production-ready with full observability, crash recovery, and graceful lifecycle management. The existing codebase already provides substantial infrastructure: `AgentRuntime` has heartbeat monitoring, checkpointing (pre_step), resource budgets, `LlmCostTracker`, and `EmotionalState` signals. `Brain` uses SQLite (WAL mode) with snapshot/rollback for persistent memory. `agent_telemetry()` already returns runtime stats + LLM metrics as a struct.

The key architectural decision for this phase is: **do NOT add the `opentelemetry` crate family**. The project has a zero-external-deps preference, and the OTel Rust crate ecosystem pulls in heavy dependencies (tonic, protobuf, opentelemetry-sdk) that are inappropriate for a compiler/interpreter binary. Instead, **emit OTel-compatible JSON** using the existing `serde_json` crate. The OTLP JSON format is well-specified: hex-encoded trace_id (32 chars) and span_id (16 chars), lowerCamelCase field names, integer enums. Any OTel collector can ingest `/v1/traces` JSON. This approach gives full compatibility with zero new dependencies.

**Primary recommendation:** Implement OTel-compatible span generation, event sourcing, SQLite checkpointing, and graceful shutdown entirely with existing dependencies (serde_json, rusqlite, chrono, rand). Add `ctrlc` crate (tiny, cross-platform) for signal handling.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| AGOB-01 | OpenTelemetry span generation per agent step | Hand-rolled OTel-compatible JSON spans using serde_json. Span struct with trace_id, span_id, parent_span_id, name, kind, timestamps, attributes, events, status. Export to file or HTTP POST. |
| AGOB-02 | LLM call metrics (tokens, latency, cost, cache hit rate) | Extend existing LlmCostTracker with cache_hits/cache_misses counters. Emit metrics as OTel span attributes on each reasoning call. Already tracks tokens, cost, latency per call. |
| AGOB-03 | Agent health dashboard data (memory, requests, uptime, goal completion rate) | Extend agent_telemetry() to include uptime_ms, goal_completion_rate. Add AgentHealthData struct. Already has memory_used, requests_used, steps_executed, emotional signals. |
| AGOB-04 | Event sourcing -- every state transition stored as immutable event | New `agent_events` SQLite table with append-only events (id, agent_id, timestamp, event_type, payload JSON, sequence_number). EventStore struct wrapping Brain's shared SQLite connection. |
| AGDU-01 | Checkpoint to SQLite at configurable frequency | Extend existing Brain.snapshot() with auto-checkpoint in pre_step. Add `checkpoint_frequency_steps` to AgentRuntime. Serialize working memory + runtime state to SQLite. |
| AGDU-02 | Resume from last checkpoint after crash | On Brain::new(), check for existing checkpoint tables. Load latest checkpoint state into AgentRuntime and WorkingMemory. WAL recovery is automatic in SQLite. |
| AGDU-03 | Idempotency keys for external operations | New `idempotency_keys` SQLite table (key TEXT PRIMARY KEY, result TEXT, created_at TEXT). Check before fetch/db operations, return cached result if key exists. UUID-based keys. |
| AGDU-04 | Graceful shutdown with state persistence | Add `ctrlc` crate. Set AtomicBool flag on Ctrl-C. Check flag in pre_step. On shutdown: persist working memory, flush event log, create checkpoint, close SQLite cleanly. |
</phase_requirements>

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| serde_json | 1 (existing) | OTel-compatible JSON span serialization | Already in deps, no new dependency |
| rusqlite | 0.34 (existing) | Event store, checkpoint persistence, idempotency keys | Already used for Brain SQLite, WAL mode already enabled |
| chrono | 0.4 (existing) | Timestamps for spans and events | Already in deps |
| rand | 0.9 (existing) | Trace ID and span ID generation (128-bit and 64-bit) | Already in deps |
| ctrlc | 3 (NEW) | Cross-platform Ctrl-C signal handling | Tiny crate (~1 file), zero transitive deps, industry standard for CLI tools |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| sha2 | 0.10 (existing) | Idempotency key derivation from operation parameters | When deterministic keys needed instead of random UUIDs |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Hand-rolled OTel JSON | opentelemetry + opentelemetry_sdk + opentelemetry-otlp crates | OTel crates add 30+ transitive deps, tonic/protobuf, async runtime coupling. Overkill for interpreter-only spans. Hand-rolled JSON matches the OTLP/JSON spec exactly. |
| ctrlc crate | signal-hook crate | signal-hook is more powerful (handles SIGTERM, SIGHUP, etc.) but heavier. ctrlc handles the primary Ctrl-C case which is sufficient for v0.1. |
| SQLite event store | cqrs-es + sqlite-es crates | Full CQRS framework is massive overkill. Our event sourcing is simple: append events, replay on recovery. 50 lines of SQL. |
| AtomicBool shutdown flag | tokio CancellationToken | Interpreter is single-threaded. AtomicBool is the simplest correct approach. No async runtime needed for shutdown signaling. |

**Installation:**
```bash
cargo add ctrlc@3
```

## Architecture Patterns

### Recommended Project Structure
```
src/
├── agent_runtime.rs     # Extended: checkpoint state, health data
├── agent_memory.rs      # Extended: event store tables, checkpoint persistence
├── agent_observability.rs  # NEW: OTel span types, event sourcing, idempotency
├── interp.rs            # Extended: span emission in pre_step, shutdown handling
└── main.rs              # Extended: ctrlc handler setup
```

### Pattern 1: OTel-Compatible Span Emission (Hand-Rolled)

**What:** Generate OpenTelemetry-compatible JSON spans without the OTel crate dependency. Spans follow the OTLP/JSON wire format so any OTel Collector, Jaeger, or Zipkin can ingest them.

**When to use:** Every agent step, every LLM call, every external operation (fetch, db query).

**Example:**
```rust
use serde_json::json;

/// An OpenTelemetry-compatible span.
pub struct OtelSpan {
    pub trace_id: String,      // 32 hex chars (128-bit)
    pub span_id: String,       // 16 hex chars (64-bit)
    pub parent_span_id: Option<String>,
    pub name: String,
    pub kind: SpanKind,        // 0=unspecified, 1=internal, 2=server, 3=client
    pub start_time_unix_nano: u64,
    pub end_time_unix_nano: u64,
    pub attributes: Vec<(String, serde_json::Value)>,
    pub events: Vec<SpanEvent>,
    pub status: SpanStatus,
}

pub enum SpanKind { Unspecified = 0, Internal = 1, Server = 2, Client = 3, Producer = 4, Consumer = 5 }
pub struct SpanStatus { pub code: u32, pub message: String } // 0=unset, 1=ok, 2=error

impl OtelSpan {
    pub fn to_otlp_json(&self) -> serde_json::Value {
        json!({
            "traceId": self.trace_id,
            "spanId": self.span_id,
            "parentSpanId": self.parent_span_id.as_deref().unwrap_or(""),
            "name": self.name,
            "kind": self.kind as u32,
            "startTimeUnixNano": self.start_time_unix_nano.to_string(),
            "endTimeUnixNano": self.end_time_unix_nano.to_string(),
            "attributes": self.attributes.iter().map(|(k, v)| {
                json!({"key": k, "value": {"stringValue": v.to_string()}})
            }).collect::<Vec<_>>(),
            "status": {"code": self.status.code, "message": &self.status.message}
        })
    }
}

/// Generate a 128-bit trace ID as 32 hex chars.
fn generate_trace_id() -> String {
    let mut bytes = [0u8; 16];
    rand::fill(&mut bytes);
    hex::encode(bytes) // or manual hex formatting
}

/// Generate a 64-bit span ID as 16 hex chars.
fn generate_span_id() -> String {
    let mut bytes = [0u8; 8];
    rand::fill(&mut bytes);
    hex::encode(bytes)
}
```

### Pattern 2: Event Sourcing via SQLite Append-Only Table

**What:** Every agent state transition (step start, step end, checkpoint, LLM call, error, shutdown) is stored as an immutable event in SQLite. Events are never deleted or updated.

**When to use:** Every state change in AgentRuntime.

**Example:**
```rust
pub struct AgentEvent {
    pub id: i64,             // auto-increment
    pub agent_id: String,
    pub sequence: u64,       // monotonic per agent
    pub timestamp: String,   // ISO 8601
    pub event_type: String,  // "step_started", "step_completed", "llm_call", "checkpoint", "error", "shutdown"
    pub payload: String,     // JSON blob with event-specific data
    pub trace_id: Option<String>,
    pub span_id: Option<String>,
}

// SQL schema
const EVENT_STORE_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS agent_events (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        agent_id TEXT NOT NULL,
        sequence INTEGER NOT NULL,
        timestamp TEXT NOT NULL DEFAULT (datetime('now')),
        event_type TEXT NOT NULL,
        payload TEXT NOT NULL DEFAULT '{}',
        trace_id TEXT,
        span_id TEXT
    );
    CREATE INDEX IF NOT EXISTS idx_events_agent ON agent_events(agent_id, sequence);
    CREATE INDEX IF NOT EXISTS idx_events_type ON agent_events(event_type);
";

// Append-only: insert, never update/delete
fn append_event(db: &Connection, event: &AgentEvent) -> Result<(), String> {
    db.execute(
        "INSERT INTO agent_events (agent_id, sequence, timestamp, event_type, payload, trace_id, span_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params![
            event.agent_id, event.sequence, event.timestamp,
            event.event_type, event.payload, event.trace_id, event.span_id
        ],
    ).map_err(|e| format!("event store insert failed: {e}"))?;
    Ok(())
}
```

### Pattern 3: Checkpoint State Serialization

**What:** Serialize AgentRuntime state + WorkingMemory to SQLite at configurable frequency. On crash recovery, deserialize and resume.

**When to use:** Every N steps (configurable via `checkpoint_interval` in @agent_task annotation).

**Example:**
```rust
const CHECKPOINT_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS agent_checkpoints (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        agent_id TEXT NOT NULL,
        timestamp TEXT NOT NULL DEFAULT (datetime('now')),
        steps_executed INTEGER NOT NULL,
        requests_used INTEGER NOT NULL,
        memory_used INTEGER NOT NULL,
        confidence REAL NOT NULL,
        urgency REAL NOT NULL,
        uncertainty REAL NOT NULL,
        working_memory TEXT NOT NULL,  -- JSON serialized
        llm_tracker TEXT NOT NULL,     -- JSON serialized
        event_sequence INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_checkpoints_agent ON agent_checkpoints(agent_id, timestamp);
";

fn save_checkpoint(db: &Connection, runtime: &AgentRuntime, working: &WorkingMemory) -> Result<(), String> {
    let wm_json = serialize_working_memory(working);
    let llm_json = serialize_llm_tracker(&runtime.llm_cost_tracker);
    db.execute(
        "INSERT INTO agent_checkpoints (...) VALUES (...)",
        rusqlite::params![...],
    ).map_err(|e| format!("checkpoint save failed: {e}"))?;
    Ok(())
}

fn load_latest_checkpoint(db: &Connection, agent_id: &str) -> Result<Option<CheckpointData>, String> {
    // SELECT ... FROM agent_checkpoints WHERE agent_id = ?1 ORDER BY timestamp DESC LIMIT 1
}
```

### Pattern 4: Idempotency Keys for External Operations

**What:** Before executing fetch() or other external operations, check if the operation was already completed with the same idempotency key. If so, return the cached result.

**When to use:** Every fetch() call within an @agent_task function that has `idempotent: true` or by default for crash recovery.

**Example:**
```rust
const IDEMPOTENCY_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS idempotency_keys (
        key TEXT PRIMARY KEY,
        result TEXT NOT NULL,
        status_code INTEGER,
        created_at TEXT NOT NULL DEFAULT (datetime('now')),
        expires_at TEXT
    );
";

fn check_idempotency(db: &Connection, key: &str) -> Result<Option<String>, String> {
    let mut stmt = db.prepare("SELECT result FROM idempotency_keys WHERE key = ?1")
        .map_err(|e| format!("idempotency check failed: {e}"))?;
    let result = stmt.query_row(rusqlite::params![key], |row| row.get::<_, String>(0)).optional()
        .map_err(|e| format!("idempotency query failed: {e}"))?;
    Ok(result)
}

fn record_idempotency(db: &Connection, key: &str, result: &str, status: i32) -> Result<(), String> {
    db.execute(
        "INSERT OR IGNORE INTO idempotency_keys (key, result, status_code) VALUES (?1, ?2, ?3)",
        rusqlite::params![key, result, status],
    ).map_err(|e| format!("idempotency record failed: {e}"))?;
    Ok(())
}

/// Generate idempotency key from operation parameters.
/// Uses SHA-256 of (agent_id + url + method + body_hash) for deterministic keys.
fn generate_idempotency_key(agent_id: &str, url: &str, method: &str) -> String {
    use sha2::{Sha256, Digest};
    let mut hasher = Sha256::new();
    hasher.update(agent_id.as_bytes());
    hasher.update(url.as_bytes());
    hasher.update(method.as_bytes());
    format!("idem_{}", hex::encode(&hasher.finalize()[..16]))
}
```

### Pattern 5: Graceful Shutdown with State Persistence

**What:** On Ctrl-C (SIGINT), set a shutdown flag. In pre_step(), detect the flag and perform ordered shutdown: flush events, save checkpoint, close SQLite.

**When to use:** Always active when an agent is running.

**Example:**
```rust
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

// In main.rs
let shutdown_flag = Arc::new(AtomicBool::new(false));
let flag_clone = shutdown_flag.clone();
ctrlc::set_handler(move || {
    flag_clone.store(true, Ordering::SeqCst);
    eprintln!("\n[tallow] Shutdown signal received, persisting state...");
}).expect("Error setting Ctrl-C handler");

// In interpreter, check during pre_step
if shutdown_flag.load(Ordering::SeqCst) {
    // 1. Append shutdown event to event store
    // 2. Save checkpoint (runtime state + working memory)
    // 3. Flush pending OTel spans
    // 4. Close SQLite connections cleanly
    return Err(RuntimeError::Error("agent shutdown: state persisted".to_string()));
}
```

### Anti-Patterns to Avoid

- **Full OTel SDK dependency:** Do NOT pull in `opentelemetry`, `opentelemetry_sdk`, `opentelemetry-otlp`. They bring tonic, protobuf, hyper, and 30+ transitive deps. The OTLP/JSON format is simple enough to emit directly with serde_json.
- **In-memory-only event log:** Events MUST go to SQLite, not a Vec. An in-memory log is useless for crash recovery, which is the entire point.
- **Mutable event records:** Events are APPEND-ONLY. Never UPDATE or DELETE from the event store table. Use sequence numbers for ordering.
- **Blocking SQLite in signal handler:** The ctrlc handler must ONLY set an AtomicBool. All persistence logic runs in the main thread during pre_step. Signal handlers cannot call SQLite.
- **Checkpoint on every step:** Checkpointing has I/O overhead. Use configurable frequency (default: every 100 steps). The event log provides fine-grained recovery between checkpoints.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Signal handling | Custom SIGINT registration | `ctrlc` crate | Cross-platform (Windows + Unix), handles edge cases around reentrancy and thread safety |
| Hex encoding for trace/span IDs | Manual byte-to-hex | `format!("{:02x}", byte)` loop or small helper fn | Simple enough that no crate is needed, but don't reinvent the encoding |
| UUID generation for idempotency keys | Custom UUID format | SHA-256 hash of operation params (deterministic) | Deterministic keys are better than random UUIDs for idempotency -- same operation always produces same key |
| JSON serialization | Manual string building | `serde_json::json!` macro | Already in deps, handles escaping correctly |
| WAL checkpoint management | Manual WAL file manipulation | SQLite `PRAGMA wal_checkpoint(PASSIVE)` via rusqlite | SQLite handles WAL recovery automatically on connection open. Never touch .wal files directly. |

**Key insight:** The existing codebase (serde_json, rusqlite, chrono, rand, sha2) already has everything needed for production observability and durability. The ONLY new dependency is `ctrlc` for signal handling, which is a ~100 line crate with zero transitive deps.

## Common Pitfalls

### Pitfall 1: Trace ID Propagation Across Agent Spawns
**What goes wrong:** Each agent generates its own trace_id, making it impossible to correlate parent and child agent spans in a trace viewer.
**Why it happens:** Forgetting that OTel traces require a SHARED trace_id across the entire operation tree, with parent_span_id linking child spans to parents.
**How to avoid:** Generate trace_id once at the root agent. Pass it to child agents via AgentRuntime. Child spans use the parent's trace_id and set parent_span_id to the parent's span_id.
**Warning signs:** Trace viewer shows disconnected spans per agent instead of a unified trace tree.

### Pitfall 2: Event Sequence Gaps After Crash
**What goes wrong:** After crash recovery, the event sequence counter starts from 0 instead of continuing from the last persisted sequence.
**Why it happens:** Sequence counter stored only in memory (e.g., on AgentRuntime), not derived from the event store.
**How to avoid:** On startup/recovery, query `SELECT MAX(sequence) FROM agent_events WHERE agent_id = ?` to initialize the counter. Or use SQLite AUTOINCREMENT on a per-agent basis.
**Warning signs:** Duplicate sequence numbers in the event log, event ordering ambiguity.

### Pitfall 3: SQLite Lock Contention During Checkpoint
**What goes wrong:** Checkpoint writes block the main interpreter thread for too long, causing heartbeat timeout kills.
**Why it happens:** Large working memory serialization + SQLite FULL checkpoint mode acquires exclusive lock.
**How to avoid:** Use PASSIVE checkpoint mode (non-blocking). Keep checkpoint data small (serialize only deltas or use REPLACE INTO). Reset heartbeat timer after checkpoint completes.
**Warning signs:** HeartbeatTimeout kills that correlate with checkpoint timestamps.

### Pitfall 4: Idempotency Key Collision
**What goes wrong:** Different operations generate the same idempotency key, causing incorrect cached results to be returned.
**Why it happens:** Key generation uses insufficient entropy or doesn't include all distinguishing parameters.
**How to avoid:** Include agent_id + URL + method + request body hash in key derivation. Use SHA-256 for collision resistance. Add timestamp-based expiry to prevent stale returns.
**Warning signs:** Agent receives response for a different URL than requested.

### Pitfall 5: Shutdown State Inconsistency
**What goes wrong:** Checkpoint saved but event log not flushed, or vice versa. Recovery sees partial state.
**Why it happens:** Shutdown persistence operations are not atomic -- if process is killed between checkpoint and event flush.
**How to avoid:** Write shutdown event FIRST (most important for audit trail), then checkpoint, then flush spans. Use SQLite transaction for atomicity where possible. Accept that hard kills (SIGKILL) cannot be handled gracefully -- this is by design.
**Warning signs:** Checkpoint exists but last event is not "shutdown", suggesting hard kill during persistence.

### Pitfall 6: OTel Span Timestamps Wrong on Windows
**What goes wrong:** `Instant::now()` gives monotonic time, not wall clock time. OTel spans need Unix nanoseconds.
**Why it happens:** Using `Instant` for span start/end instead of `SystemTime`.
**How to avoid:** Use `std::time::SystemTime::now().duration_since(UNIX_EPOCH)` for span timestamps. Use `Instant` only for duration calculations.
**Warning signs:** All span timestamps are 0 or negative in OTel viewers.

## Code Examples

### Complete OTel Span Lifecycle
```rust
// Start span at beginning of agent step
let trace_id = runtime.current_trace_id.clone(); // propagated from root
let span_id = generate_span_id();
let parent_id = runtime.current_span_id.clone();
let start_ns = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap()
    .as_nanos() as u64;

// ... execute step ...

let end_ns = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap()
    .as_nanos() as u64;

let span = OtelSpan {
    trace_id,
    span_id: span_id.clone(),
    parent_span_id: Some(parent_id),
    name: format!("agent.step.{}", step_number),
    kind: SpanKind::Internal,
    start_time_unix_nano: start_ns,
    end_time_unix_nano: end_ns,
    attributes: vec![
        ("agent.id".to_string(), json!(agent_id)),
        ("agent.step".to_string(), json!(step_number)),
        ("agent.confidence".to_string(), json!(confidence)),
    ],
    events: vec![],
    status: SpanStatus { code: 1, message: String::new() }, // OK
};

// Set current span for child span parenting
runtime.current_span_id = span_id;

// Emit: write to file or buffer for HTTP export
span_buffer.push(span);
```

### Event Sourcing Integration with pre_step
```rust
// In AgentRuntime::pre_step(), after all existing checks:
fn pre_step_with_events(&mut self, event_store: &EventStore) -> Result<StepAction, AgentKillReason> {
    let action = self.pre_step()?; // existing logic

    // Record step event
    event_store.append(AgentEvent {
        agent_id: self.agent_id.clone(),
        sequence: self.next_event_sequence(),
        event_type: "step_started".to_string(),
        payload: json!({
            "step": self.steps_executed,
            "confidence": self.emotional_state.confidence,
            "requests_used": self.budget.requests_used,
        }).to_string(),
        trace_id: self.current_trace_id.clone(),
        span_id: Some(self.current_span_id.clone()),
        ..Default::default()
    });

    Ok(action)
}
```

### Checkpoint + Recovery Round-Trip
```rust
// Save checkpoint
fn save_agent_checkpoint(db: &Connection, rt: &AgentRuntime, wm: &WorkingMemory) {
    let wm_items: Vec<_> = wm.recall_all().iter().map(|item| {
        json!({"key": item.key, "value": item.value, "importance": item.importance})
    }).collect();

    db.execute(
        "INSERT INTO agent_checkpoints (agent_id, steps_executed, requests_used, ..., working_memory)
         VALUES (?1, ?2, ?3, ..., ?N)",
        params![rt.agent_id, rt.steps_executed, rt.budget.requests_used, ...,
                serde_json::to_string(&wm_items).unwrap()],
    ).unwrap();
}

// Load checkpoint
fn load_checkpoint(db: &Connection, agent_id: &str) -> Option<CheckpointData> {
    db.query_row(
        "SELECT * FROM agent_checkpoints WHERE agent_id = ?1 ORDER BY id DESC LIMIT 1",
        params![agent_id],
        |row| Ok(CheckpointData { ... }),
    ).optional().unwrap()
}
```

### Graceful Shutdown Flow
```rust
// In main.rs:
let shutdown = Arc::new(AtomicBool::new(false));
let s = shutdown.clone();
ctrlc::set_handler(move || { s.store(true, Ordering::SeqCst); }).unwrap();

// Pass shutdown flag to interpreter
interpreter.set_shutdown_flag(shutdown);

// In interpreter pre_step:
if self.shutdown_flag.as_ref().map_or(false, |f| f.load(Ordering::SeqCst)) {
    // Persist state before exit
    if let Some(ref mut rt) = self.agent_runtime {
        self.persist_shutdown_state(rt);
    }
    return Err(RuntimeError::Error("graceful shutdown: state persisted".to_string()));
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Pull in opentelemetry-rust crate family | Emit OTLP/JSON directly with serde_json | 2025 -- OTel stabilized JSON format | Zero new deps, full compatibility with OTel Collectors |
| Event sourcing with cqrs-es framework | Simple append-only SQLite table | Always valid for embedded use cases | Avoids framework overhead, 50 lines vs 5000 |
| Random UUID idempotency keys | Deterministic SHA-256 from operation params | Standard practice | Same operation always gets same key, enabling true idempotency |
| SIGTERM handler with libc | `ctrlc` crate | ctrlc 3.x stable since 2023 | Cross-platform Windows + Unix with one API |
| WAL manual management | SQLite automatic WAL recovery | SQLite 3.7+ (2010) | Zero application code needed for crash recovery of the DB itself |

**Deprecated/outdated:**
- `signal` crate: abandoned, use `signal-hook` or `ctrlc` instead
- `opentelemetry 0.20-0.24`: Major breaking changes in every minor version, API unstable until 0.27+

## Open Questions

1. **OTel span export destination**
   - What we know: Spans can be written to a JSONL file, exported via HTTP POST to an OTel Collector, or stored in SQLite
   - What's unclear: Should the default be file export (simplest), SQLite (most durable), or both?
   - Recommendation: Default to SQLite storage (consistent with event store). Add optional HTTP export via `tallow.toml` config. File export as `TALLOW_OTEL_FILE=/path` env var.

2. **Checkpoint frequency default**
   - What we know: Existing `checkpoint_frequency` is per-step human checkpoints. New auto-checkpoint for durability is different.
   - What's unclear: What's the right default frequency? Every 100 steps? Every 1000?
   - Recommendation: Default 100 steps. Configurable via `checkpoint_interval: 100` in @agent_task annotation. Low overhead with PASSIVE WAL mode.

3. **Idempotency key expiry**
   - What we know: Keys should expire to prevent unbounded table growth.
   - What's unclear: Default TTL -- 24 hours? 7 days? Per-agent?
   - Recommendation: Default 24 hours. Clean up expired keys during checkpoint. Configurable via annotation.

## Sources

### Primary (HIGH confidence)
- [OpenTelemetry OTLP Specification 1.9.0](https://opentelemetry.io/docs/specs/otlp/) — JSON format, field names, encoding rules
- [SQLite WAL Documentation](https://sqlite.org/wal.html) — Checkpoint modes, crash recovery, PRAGMA controls
- [Rust CLI Signal Handling](https://rust-cli.github.io/book/in-depth/signals.html) — AtomicBool pattern, ctrlc crate usage
- Existing codebase: `src/agent_runtime.rs`, `src/agent_memory.rs`, `src/agent_reasoning.rs`, `src/interp.rs`

### Secondary (MEDIUM confidence)
- [OpenTelemetry Rust Docs](https://opentelemetry.io/docs/languages/rust/) — Traces beta, logs/metrics stable
- [cqrs-es documentation](https://doc.rust-cqrs.org/) — Event sourcing patterns in Rust
- [Idempotency deep dive by Luca Palmieri](https://lpalmieri.com/posts/idempotency/) — Idempotency key implementation patterns
- [Tokio graceful shutdown](https://tokio.rs/tokio/topics/shutdown) — Shutdown patterns (adapted for single-threaded)

### Tertiary (LOW confidence)
- [opentelemetry-rust GitHub issue #3045](https://github.com/open-telemetry/opentelemetry-rust/issues/3045) — Dependency bloat concerns in OTel Rust ecosystem

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — all recommendations use existing deps except ctrlc (well-established, tiny)
- Architecture: HIGH — patterns directly extend existing AgentRuntime/Brain infrastructure. No architectural changes, only additions.
- Pitfalls: HIGH — informed by codebase analysis (existing pre_step flow, WAL mode, heartbeat timer) and known SQLite/signal handling edge cases

**Research date:** 2026-03-04
**Valid until:** 2026-04-04 (stable domain, no fast-moving deps)
