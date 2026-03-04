# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-03-03)

**Core value:** Privacy, legal compliance, and AI safety enforced at compile time — not bolted on after.
**Current focus:** Phase 10: Agent Production & Deployment

## Current Position

Phase: 10 of 10 (Agent Production & Deployment)
Plan: 3 of 3 in current phase -- COMPLETE
Status: Phase 10 COMPLETE. All 10 phases done.
Last activity: 2026-03-04 -- Completed 10-03 (idempotency, graceful shutdown, trace propagation)

Progress: [██████████████████████████████████████] 100%

## Performance Metrics

**Velocity:**
- Total plans completed: 24
- Average duration: 15min
- Total execution time: 5.9 hours

**By Phase:**

| Phase | Plans | Total | Avg/Plan |
|-------|-------|-------|----------|
| 01-browser-foundation | 3/3 | 34min | 11.3min |
| 02-browser-core-interaction | 3/3 | 14min | 4.7min |
| 03-browser-stealth-network | 3/3 | 47min | 15.7min |
| 04-browser-sessions-pools-advanced | 4/5 | 98min | 24.5min |
| 05-browser-codegen-integration | 3/3 | ~85min | ~28.3min |

**Recent Trend:**
- Last 5 plans: 26min, 25min, 35min, 38min, 12min
- Trend: Variable (integration/glue tasks faster than implementation)

*Updated after each plan completion*
| Phase 02 P01 | 4min | 2 tasks | 3 files |
| Phase 02 P02 | 4min | 1 task | 6 files |
| Phase 02 P03 | 6min | 2 tasks | 7 files |
| Phase 03 P02 | 17min | 2 tasks | 6 files |
| Phase 03 P03 | 8min | 2 tasks | 3 files |
| Phase 03 P01 | 22min | 2 tasks | 10 files |
| Phase 04 P01 | 21min | 2 tasks | 5 files |
| Phase 04 P02 | 26min | 2 tasks | 3 files |
| Phase 04 P03 | 26min | 2 tasks | 4 files |
| Phase 04 P04 | 25min | 2 tasks | 6 files |
| Phase 05 P02 | 38min | 2 tasks | 6 files |
| Phase 05 P03 | 12min | 2 tasks | 3 files |
| Phase 06 P01 | 17min | 2 tasks | 6 files |
| Phase 06 P02 | 22min | 2 tasks | 3 files |
| Phase 06 P03 | 30min | 2 tasks | 4 files |
| Phase 06 P04 | 12min | 2 tasks | 3 files |
| Phase 06 P05 | 18min | 2 tasks | 3 files |
| Phase 07 P01 | 7min | 2 tasks | 2 files |
| Phase 07 P02 | 34min | 2 tasks | 2 files |
| Phase 07 P03 | 22min | 2 tasks | 4 files |
| Phase 08 P01 | 11min | 2 tasks | 4 files |
| Phase 08 P02 | 9min | 2 tasks | 3 files |
| Phase 09 P01 | 9min | 2 tasks | 2 files |
| Phase 09 P02 | 25min | 2 tasks | 2 files |
| Phase 09 P03 | 23min | 2 tasks | 6 files |
| Phase 10 P01 | 7min | 2 tasks | 3 files |
| Phase 10 P02 | 12min | 2 tasks | 4 files |
| Phase 10 P03 | 16min | 2 tasks | 5 files |

## Accumulated Context

### Decisions

Decisions are logged in PROJECT.md Key Decisions table.
Recent decisions affecting current work:

- Roadmap: Two independent tracks (Browser phases 1-5, Agent phases 6-10) — Phase 6 can start in parallel with browser phases
- Roadmap: Browser foundation first (CDP + downloads + @legal + error handling) before any interaction features
- 01-01: Used tungstenite Utf8Bytes API (v0.26 change) with .into()/.to_string() conversions
- 01-01: Arc<Mutex<HashMap>> for CDP response correlation (no DashMap dependency)
- 01-01: broadcast::channel(256) for CDP event multiplexing
- 01-01: Background OS thread for Chrome stderr ws:// URL parsing
- 01-02: Direct CfT JSON API fetch with ureq instead of chrome-for-testing crate (avoids reqwest dep conflict)
- 01-02: dirs::data_dir() for cross-platform browser install directory
- 01-02: Transparent auto-download via ensure_browser_available() instead of embedding Chrome binary
- 01-03: Browser methods detected as network-touching in typeck via static method name list
- 01-03: LegalPass::check() returns (Diagnostics, Vec<BrowserAuditEntry>) tuple
- 01-03: RobotsCache fail-open on all error conditions per robots.txt convention
- 01-03: Exponential backoff with +/- 10% jitter to prevent thundering herd
- 01-03: is_retryable: NavigationError::Timeout retryable, DnsFailure/SslError/ConnectionRefused not
- [Phase 01]: Browser methods detected as network-touching in typeck via static method name list
- 02-01: escape_js_string made pub(crate) for reuse in element.rs
- 02-01: call_function_on_ref as separate helper (returnByValue:false) for remote object references
- 02-01: --disable-gpu moved inside headless conditional
- 02-01: computed_styles batch version uses single JS call returning object literal
- 02-02: Click dispatches 3-event sequence (mouseMoved + mousePressed + mouseReleased) matching Playwright
- 02-02: type_text dispatches keyDown + char + keyUp per character with optional inter-keystroke delay
- 02-02: select_option uses JS injection with dispatchEvent for input + change events
- 02-02: upload_files uses DOM.describeNode + DOM.setFileInputFiles with absolute path resolution
- 02-02: keyboard_shortcut presses modifiers in order, releases in reverse
- 02-03: Hover dispatches single mouseMoved event at element center
- 02-03: Drag-and-drop uses mouse event sequence (move+press+delay+move+release); HTML5 Drag API deferred
- 02-03: Shadow root access: JS this.shadowRoot first (open), CDP DOM.describeNode with pierce (closed)
- 02-03: enter_iframe uses contentDocument via callFunctionOn for same-origin scoping; OOPIF deferred
- 02-03: Iframe-scoped Page uses callFunctionOn against contentDocument objectId instead of Runtime.evaluate
- 03-02: HarRecorderState separated from HarRecorder for testing without live CdpClient
- 03-02: find_matching_rule extracted as standalone fn to avoid unsafe test constructors
- 03-02: Body text in HAR always None in sync process_event (async CDP call needed)
- 03-02: AtomicBool for event loop stop mechanism (simpler than watch channel)
- 03-02: Response interception via Fetch.getResponseBody + Fetch.fulfillRequest pipeline
- [Phase 03]: Stealth scripts injected via Page.addScriptToEvaluateOnNewDocument in nixe-stealth isolated world
- [Phase 03]: Explicit page.apply_stealth() opt-in rather than auto-applying on page creation
- [Phase 03]: E0400 only fires on browser navigation methods, not element interactions
- 03-03: Mobile detection via max_touch_points > 0 in apply_stealth_profile
- 03-03: set_user_agent uses Network.setUserAgentOverride (not Emulation domain)
- 03-03: WebSocket modification via JS-level Proxy wrapping constructor (CDP only supports monitoring)
- 03-03: build_proxy_script as standalone pub fn for testability without CdpClient
- 04-01: SHA-256 CTR-mode + MAC for authenticated encryption (avoids aes-gcm crate dependency)
- 04-01: Session cookies identified by expires <= 0 and expires field omitted in CDP setCookie
- 04-01: DOMStorage.enable called idempotently before every storage operation
- 04-01: Security origin extracted via url::Url with default port suppression
- 04-01: Constant-time MAC comparison to prevent timing attacks
- 04-02: Lazy instance creation -- no browsers launched at pool construction, only on first acquire()
- 04-02: PoolHandle with OwnedSemaphorePermit instead of PoolGuard with Arc<BrowserPool> (avoids circular reference)
- 04-02: Health check on idle instances before returning in acquire() -- callers never get a dead browser
- 04-02: Best-effort recycling -- release() does not fail if cookie/cache clearing fails
- 04-02: Instance retirement after max_tasks_per_instance -- slot cleared, fresh browser on next acquire
- 04-03: Vendored axe-core as stub with include_str! (replaceable with real release for production)
- 04-03: Consent banner detection uses 11 common selectors covering OneTrust, Cookiebot, custom implementations
- 04-03: Two-phase reject strategy: direct reject button first, then customize panel with category toggles
- 04-03: Impact weight function exposed publicly for consumer sorting of WCAG violations
- 04-04: HMAC-SHA1 for TOTP (not SHA-256) -- RFC 6238 default, Google Authenticator compatibility
- 04-04: Manual base32 decoding instead of adding base32 crate -- trivial algorithm
- 04-04: Fragment-first OAuth param parsing -- implicit flow tokens in fragment take precedence
- 04-04: Synchronous/blocking solve_captcha -- solver APIs require multi-second polling intervals
- 05-02: Lib name kept as "nixe" (not nixe_runtime) -- avoids breaking all main.rs imports
- 05-02: Always emit FFI declarations in IR (no-ops if unused) -- avoids compile-time usage detection
- 05-02: Browser variable tracking checked BEFORE string/array method dispatch in codegen
- 05-02: OnceLock global tokio runtime for async-to-sync bridging in runtime shim
- 05-02: unsafe(no_mangle) required for Rust 2024 edition compatibility
- 05-03: W0100 warning placed in legal_pass.rs (not typeck.rs) -- personal_data only available in @legal context
- 05-03: Integration tests use parse_and_typecheck + compile_to_ir helpers matching codegen test patterns
- 05-03: BrowserObject equality test replaced with Display format tests (Value has no PartialEq)
- 05-03: Chrome parity test marked #[ignore] -- requires Chrome installation
- 06-01: Default level L3 (Reactive) when no level: specified -- backward compatible with existing @agent_task code
- 06-01: Level capabilities act as ceiling -- explicit annotation can restrict further but never exceed
- 06-01: Dual-pass design: AgentPass handles boolean permissions, AgentSafetyPass handles level capability validation
- 06-01: External operation detection covers fetch, connect, listen, bind, write_file, create_file, delete_file, read_file, mkdir, remove_dir, spawn, spawn_agent, parallel_map + method variants
- 06-02: Non-escalation checks via callee lookup in env.agent_functions -- only fires when both caller and callee are @agent_task
- 06-02: Memory isolation (E0614) conservative check: var bindings in main() as module-level mutable state proxy
- 06-02: Budget bounds (E0617) requires max_requests OR memory_limit for L4/L5 -- timeout already enforced by E0301
- 06-02: E0618 info flow: EncryptedResult/Encrypted* named types treated as safe encrypted output
- 06-02: Secret types can NEVER appear in agent return types (stricter than private)
- 06-03: Integer literals in generic type position for Fresh<T, 300000> millisecond syntax
- 06-03: Conservative trust checking -- only flag explicit Trusted/Unverified mismatches, not inferred types
- 06-03: TrustScoreRegistry uses asymmetric (from, to) pairs with 0.5 default and 0.0-1.0 clamping
- 06-03: Agent safety error codes E07xx reserved for trust-related violations
- 06-04: ConstitutionRef enum (.project/.global/path) for annotation-level constitution references
- 06-04: DotIdent parsing in annotation for constitution: .project and constitution: .global
- 06-04: L5 agents with explicit constitution fields satisfy E0800 even without constitution: reference
- 06-04: Global constitution require_encryption_output and require_legal_annotation both default true
- 06-04: Prohibited action detection walks full AST including closures, if-let, match arms
- 06-05: Checkpoint output goes to self.output (testable) + stderr (user visible), not stdin blocking
- 06-05: Agent runtime stored as Option<AgentRuntime> on Interpreter struct for minimal coupling
- 06-05: Nested agent calls save/restore parent runtime with trust score updates on child completion
- 06-05: Only fetch() calls record_request() -- other network builtins can be added incrementally
- 06-05: Annotation parsing handles MethodCall (60.seconds, 512.mb) and IntLit values
- 07-01: Shared SQLite connection via Rc<RefCell<Connection>> among three persistent memory regions
- 07-01: WAL journal mode for concurrent read performance on Brain SQLite
- 07-01: Recursive CTE for semantic graph traversal with depth-bounded expansion
- 07-01: Running average for procedural skill success_rate (old_rate * old_count + new_value) / new_count
- 07-01: BrainHandle(Rc<RefCell<Brain>>) wrapper pattern for interpreter Value integration
- 07-02: Early-return dispatch for Brain/memory region methods at top of call_method (avoids conflicts with generic query/count/store handlers)
- 07-02: Region proxy structs: brain.working returns Value::Struct with __brain handle for chained method dispatch
- 07-02: Consolidation threshold: access_count >= 2 OR importance >= 0.7 triggers transfer to long-term stores
- 07-02: Pipe-delimited semantic fact format (subject|predicate|object) for consolidation triple parsing
- 07-03: ureq v3 Agent::config_builder().timeout_global() for LLM HTTP call timeouts (v3 API change)
- 07-03: Cloud URL resolution: auto-append /v1/chat/completions if URL doesn't end with /completions or /chat
- 07-03: Rule engine case-insensitive substring matching against both key and value of working memory items
- 07-03: Reasoning chain capped at 1000 entries with oldest-first drain eviction
- 07-03: parse_cloud_response/parse_local_response as public helpers for unit testing without network calls
- 08-01: Reservation-based budget splitting (requests_reserved/memory_reserved) instead of reducing max_requests
- 08-01: Value::Err from child bail propagated directly (not wrapped in Value::Ok)
- 08-01: Default spawn depth of 3 levels for new AgentRuntime (configurable via with_spawn_limits)
- 08-01: CTR-mode SHA-256 encryption reused from browser/session.rs for channel messages
- 08-02: Channel registry pattern: HashMap<u64, ChannelRef> with integer handles in Value::Struct matching BrainHandle pattern
- 08-02: Single Channel object for both send/recv (not sender/receiver split) since interpreter is single-threaded
- 08-02: Value serialization via serde_json with __type field for struct reconstruction
- 08-02: E0900 restricts channel creation to orchestrator agents (can_spawn: true)
- 08-02: generate_channel_secret() uses 32 random bytes for in-process (ML-KEM available for cross-process)
- 09-01: EMA alpha=0.15 for emotional signal smoothing (responsive but stable, no oscillation)
- 09-01: 2x penalty on failure for confidence decay (failures weigh more than successes)
- 09-01: uncertainty_checkpoint_threshold defaults to None (agents opt-in to uncertainty-driven pausing)
- 09-01: fetch auto-update: success=status<400, expected_ms=5000 default
- 09-01: Set functions clamp to [0.0, 1.0] silently (no error on out-of-range)
- 09-01: agent_telemetry() returns combined struct with runtime stats + emotional signals
- 09-02: Table-copy (CREATE TABLE AS SELECT) for memory snapshots -- simple, atomic, no WAL complexity
- 09-02: Quarantine via integer column with ALTER TABLE migration for backward compatibility
- 09-02: learn_function rejects struct/enum/type_alias/impl -- only fn and const allowed
- 09-02: Learned functions execute in Env::new() -- complete isolation from outer scope
- 09-02: Strategy refinement uses record_outcome repeated N times for proportional confidence decay
- 09-02: Outcome history infers success/failure from content keywords (success/ok vs fail/error)
- 09-03: DataSensitivity derived from LlmPolicy annotation (local_only -> Secret, redact_private -> Private, allow_cloud -> Public)
- 09-03: Anthropic provider detection via URL substring matching (anthropic.com or claude)
- 09-03: E0950 requires explicit llm_policy: .local_only for secret types (no implicit safe default)
- 09-03: TeeRequired treated as LocalOnly in runtime routing (future TEE support)
- 09-03: Model pricing uses substring matching for flexibility (gpt-4o, gpt-4, claude-opus/sonnet/haiku)
- 09-03: Local/unknown models have zero cost (free inference)
- 09-03: Budget enforcement is post-call (after tokens consumed) to prevent partial work loss
- 09-XX: urgency_factor() wired into fetch timeout: base 30s / factor (higher urgency = fail faster)
- 09-XX: AGLI-02 (embedded local inference) deferred to codegen phase -- Ollama HTTP is correct interpreter approach
- 10-01: EventStore shares Brain's SQLite connection via Rc<RefCell<Connection>> -- same pattern as memory regions
- 10-01: OTLP/JSON timestamps as strings per spec; attributes use typed value wrappers
- 10-01: is_some() guard then next_event_sequence() then if-let borrow to satisfy Rust borrow checker
- 10-01: pre_step() auto-emits step spans when EventStore is set -- zero overhead when not observing
- 10-01: Zero new crate dependencies -- uses existing serde_json, rusqlite, rand, chrono
- 10-02: CheckpointStore shares Brain's SQLite connection via Rc<RefCell<Connection>> -- same pattern as EventStore
- 10-02: Auto-checkpoint (checkpoint_interval) separate from human checkpoint (checkpoint_frequency)
- 10-02: Brain.db_connection() exposes shared Rc for external connection sharing
- 10-02: Inline WM collection in exec_stmt to avoid borrow checker conflict with &mut self.agent_runtime
- 10-02: Working memory serialized as JSON array of {key, value} objects for checkpoint persistence
- 10-03: IdempotencyStore shares Brain's SQLite connection via Rc<RefCell<Connection>> -- same pattern as all other stores
- 10-03: SHA-256 idempotency keys with idem_ prefix and 32 hex chars for deterministic deduplication
- 10-03: INSERT OR IGNORE for idempotency records -- first write wins, never overwrite
- 10-03: Shutdown check before pre_step in exec_stmt for earliest possible Ctrl-C interception
- 10-03: Graceful shutdown distinguished via "agent shutdown: state persisted" message pattern (exit 0)
- 10-03: ctrlc handler only for `run` subcommand -- build/fmt/lint don't need agent shutdown
- 10-03: Trace context propagation in spawn_agent via with_trace_context(parent_trace_id, parent_span_id)

### Pending Todos

None yet.

### Blockers/Concerns

- LLVM 18 must be available on build machine for codegen phases (Phase 5)

## Session Continuity

Last session: 2026-03-04
Stopped at: Completed 10-03-PLAN.md -- Phase 10 COMPLETE. All 10 phases done.
Resume file: None
