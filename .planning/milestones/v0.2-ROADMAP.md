# Roadmap: Nixe v0.2 — Browser Automation + AI Cognitive Architecture

## Overview

Nixe v0.2 adds two major capability tracks to the existing compiler: browser automation (`nixe.browser`) and a cognitive AI agent architecture. The roadmap delivers browser foundations first (CDP protocol, extraction, interaction), then builds out advanced browser features (stealth, network interception, sessions, pools), followed by agent foundations (autonomy levels, safety, memory), agent intelligence (reasoning, learning, LLM integration), and production hardening for both tracks. Every phase delivers a coherent, verifiable capability that upholds Nixe's core guarantee: privacy, legal compliance, and safety enforced at compile time.

## Phases

**Phase Numbering:**
- Integer phases (1, 2, 3): Planned milestone work
- Decimal phases (2.1, 2.2): Urgent insertions (marked with INSERTED)

Decimal phases appear between their surrounding integers in numeric order.

- [x] **Phase 1: Browser Foundation** - CDP protocol, managed downloads, error handling, and @legal integration for browser operations (completed 2026-03-03)
- [x] **Phase 2: Browser Core Interaction** - Page interaction, structured extraction, and headless/headful mode switching (completed 2026-03-03)
- [x] **Phase 3: Browser Stealth & Network** - Anti-detection, network/WebSocket interception, and environment spoofing (completed 2026-03-03)
- [x] **Phase 4: Browser Sessions, Pools & Advanced** - Session persistence, browser pools, accessibility, auth, CAPTCHA, visual testing, trace/debug (completed 2026-03-03)
- [x] **Phase 5: Browser Codegen & Integration** - Compile browser operations to native binary, interpreter support, fetch/browser boundary (completed 2026-03-04)
- [x] **Phase 6: Agent Foundation** - Autonomy levels L1-L5, compile-time safety guarantees, trust/temporal types, constitutions
- [x] **Phase 7: Agent Memory & Reasoning** - Cognitive memory system (Brain struct), pluggable reasoning engine (completed 2026-03-04)
- [x] **Phase 8: Agent Replication & Communication** - Self-replication with permission boundaries, typed message channels, mesh communication (completed 2026-03-04)
- [x] **Phase 9: Agent Intelligence** - Emotional modeling, continual learning, LLM integration with tiered routing (completed 2026-03-04)
- [x] **Phase 10: Agent Production** - Observability, durability, checkpointing, graceful shutdown (completed 2026-03-04)

## Phase Details

### Phase 1: Browser Foundation
**Goal**: A Nixe program can launch a managed Chromium browser, connect via CDP, navigate pages, and observe lifecycle events — with @legal enforcement and Result<T> error handling on every operation
**Depends on**: Nothing (builds on existing compiler infrastructure)
**Requirements**: BROW-01, BROW-02, BROW-03, BROW-04, BROW-05, BROW-06, BRDL-01, BRDL-02, BRDL-03, BRDL-04, BRLE-01, BRLE-02, BRLE-03, BRLE-04, BRLE-05, BREH-01, BREH-02, BREH-03, BREH-04
**Success Criteria** (what must be TRUE):
  1. User can run `nixe browser install` and get a working Chromium binary downloaded to a managed location on Windows and Linux
  2. User can write a Nixe program that launches a browser, navigates to a URL, waits for page load, and exits — with the entire operation completing in under 200ms after browser launch
  3. User gets a compile error if a browser function lacks an @legal annotation, and `nixe audit` includes browser operations in its compliance report
  4. Every browser operation returns Result<T> (never panics), timeouts are configurable, and .with_retry() wraps any browser call
  5. Multiple browser contexts run simultaneously with isolated sessions
**Plans**: 3 plans

Plans:
- [ ] 01-01-PLAN.md — CDP protocol client, browser process management, page navigation, element auto-waiting, browser contexts
- [ ] 01-02-PLAN.md — Managed Chromium downloads (CfT), version management, CLI browser commands, cross-platform paths
- [ ] 01-03-PLAN.md — @legal integration for browser ops, robots.txt checking, rate limiting, .with_retry() wrapper

### Phase 2: Browser Core Interaction
**Goal**: Users can interact with web pages through clicks, typing, selectors, and extract structured data — all without raw JavaScript eval
**Depends on**: Phase 1
**Requirements**: BRPI-01, BRPI-02, BRPI-03, BRPI-04, BRPI-05, BRPI-06, BRPI-07, BRPI-08, BRPI-09, BREX-01, BREX-02, BREX-03, BREX-04, BREX-05, BREX-06, BRTD-01
**Success Criteria** (what must be TRUE):
  1. User can select elements by CSS or XPath, chain selectors for nested elements, and extract text/attributes/HTML from element handles
  2. User can click (left/right/double), type with keystroke delay, select dropdowns, upload files, use keyboard shortcuts, hover, drag-and-drop, and scroll — all with auto-waiting for element stability
  3. User can traverse iframes and access Shadow DOM elements
  4. User can switch between headless and headful modes
**Plans**: 3 plans

Plans:
- [ ] 02-01-PLAN.md — XPath queries, selector chaining, computed styles, headless/headful mode
- [ ] 02-02-PLAN.md — Click, type, select, file upload, keyboard shortcuts, scroll
- [ ] 02-03-PLAN.md — Hover, drag-and-drop, iframe traversal, Shadow DOM access

### Phase 3: Browser Stealth & Network
**Goal**: Browser automation is undetectable to anti-bot systems, and users can intercept/modify all network traffic including WebSockets
**Depends on**: Phase 2
**Requirements**: BRST-01, BRST-02, BRST-03, BRST-04, BRST-05, BRST-06, BRNI-01, BRNI-02, BRNI-03, BRNI-04, BRNI-05, BREN-01, BREN-02, BREN-03, BREN-04, BREN-05
**Success Criteria** (what must be TRUE):
  1. A Nixe-driven browser passes common bot detection checks (navigator.webdriver hidden, consistent fingerprint profiles, TLS JA3/JA4 matching real Chrome)
  2. User can annotate browser functions with @stealth and the compiler enforces stealth configuration
  3. User can intercept HTTP requests/responses (block, modify, mock), filter by URL/method/type, and record all traffic as HAR
  4. User can monitor and modify WebSocket messages
  5. User can spoof viewport, touch events, timezone, locale, geolocation, and User-Agent with consistent platform properties per context
**Plans**: 3 plans

Plans:
- [ ] 03-01-PLAN.md — StealthProfile, JS evasion injection, stealth launch flags, Bezier/gaussian timing, @stealth compiler pass
- [ ] 03-02-PLAN.md — HTTP request/response interception via Fetch domain, URL/method/type filtering, HAR 1.2 recording
- [ ] 03-03-PLAN.md — WebSocket monitoring via Network domain, environment spoofing (viewport, touch, timezone, locale, geo, UA)

### Phase 4: Browser Sessions, Pools & Advanced
**Goal**: Browser automation scales to production workloads with session persistence, managed browser pools, accessibility auditing, authentication helpers, CAPTCHA handling, visual testing, and trace debugging
**Depends on**: Phase 3
**Requirements**: BRSS-01, BRSS-02, BRSS-03, BRSS-04, BRPL-01, BRPL-02, BRPL-03, BRPL-04, BRPL-05, BRAC-01, BRAC-02, BRAC-03, BRAC-04, BRAC-05, BRAT-01, BRAT-02, BRAT-03, BRCA-01, BRCA-02, BRCA-03, BRVS-01, BRVS-02, BRVS-03, BRVS-04, BRVS-05, BRTD-02, BRTD-03
**Success Criteria** (what must be TRUE):
  1. User can save browser sessions (cookies, storage) to PQC-encrypted SQLite and restore them across program runs
  2. User can create a browser pool that auto-manages instances (create, recycle, replace crashed), shows pool status, and routes each instance through a different IPPool proxy
  3. User can run accessibility audits (WCAG compliance checks, full a11y tree), detect cookie consent banners, auto-accept if @legal permits, and reject tracking cookies
  4. User can persist login sessions, generate TOTP codes, and automate OAuth flows
  5. User can detect CAPTCHAs, call external solvers, or pause-and-notify for manual resolution
  6. User can take full-page and element screenshots, generate PDFs, compare screenshots with pixel diff, and manage visual baselines
  7. User can record trace sessions (actions, screenshots, network) and replay them in a built-in viewer
**Plans**: 5 plans

Plans:
- [x] 04-01-PLAN.md — Session persistence (cookies, storage, PQC-encrypted SQLite)
- [x] 04-02-PLAN.md — Browser pool management and IPPool proxy integration
- [x] 04-03-PLAN.md — Accessibility tree, WCAG auditing, and cookie consent automation
- [ ] 04-04-PLAN.md — Auth helpers (login persistence, TOTP, OAuth) and CAPTCHA handling
- [ ] 04-05-PLAN.md — Visual testing (screenshots, PDF, pixel diff, baselines) and trace recording/viewer

### Phase 5: Browser Codegen & Integration
**Goal**: All browser operations compile to native binaries via LLVM codegen, work in interpreter mode, and the fetch()/browser boundary is clean
**Depends on**: Phase 4
**Requirements**: BRCG-01, BRCG-02, BRCG-03
**Success Criteria** (what must be TRUE):
  1. A Nixe program using browser operations can be compiled with `nixe build` to a native binary that launches a browser, navigates, extracts data, and exits correctly
  2. The same program runs identically in interpreter mode with `nixe run`
  3. fetch() remains HTTP-only; browser.goto() is the explicit path for JS-rendered pages, and a user cannot accidentally use fetch() when they need browser rendering
**Plans**: 3 plans

Plans:
- [x] 05-01-PLAN.md — Browser operations in interpreter (tree-walking) mode with BrowserObject Value variant and tokio block_on bridging
- [x] 05-02-PLAN.md — Runtime shim staticlib with extern "C" browser/fetch wrappers, codegen LLVM IR emission, clang linking
- [x] 05-03-PLAN.md — fetch()/browser.goto() boundary enforcement, stdlib/browser.nx type stubs, integration tests

### Phase 6: Agent Foundation
**Goal**: Developers can declare agents at five autonomy levels with compile-time safety guarantees, trust/temporal types, and hierarchical constitutions
**Depends on**: Nothing (independent of browser track, builds on existing @agent_task)
**Requirements**: AGNT-01, AGNT-02, AGNT-03, AGNT-04, AGNT-05, AGSF-01, AGSF-02, AGSF-03, AGSF-04, AGSF-05, AGSF-06, AGSF-07, AGSF-08, AGTT-01, AGTT-02, AGTT-03, AGTT-04, AGCO-01, AGCO-02, AGCO-03, AGCO-04
**Success Criteria** (what must be TRUE):
  1. User can declare agents at levels L1 through L5, and the compiler restricts each level's capabilities (L1 can only call one function, L5 can set sub-goals within constitutional bounds)
  2. The compiler rejects code where a child agent escalates permissions, accesses another agent's memory, exceeds spawn bounds, or violates budget constraints
  3. Trusted<T>/Unverified<T> wrappers enforce compile-time trust provenance, Fresh<T, Duration> prevents stale data usage, and runtime trust scores adjust between agent pairs
  4. Hierarchical constitutions (global, project, agent-level) are enforced at compile time — a constitution violation is a compile error
  5. Dead man's switch auto-kills agents without heartbeat, human checkpoints pause at configured frequency, and resource budgets are tracked at runtime
**Plans**: 5 plans

Plans:
- [x] 06-01-PLAN.md -- Autonomy levels L1-L5 with AgentLevel enum, AgentSafetyPass, and capability validation
- [x] 06-02-PLAN.md -- Compile-time safety (permission non-escalation, memory isolation, spawn/budget bounds, info flow control)
- [x] 06-03-PLAN.md — Trust types (Trusted<T>, Unverified<T>, Fresh<T, Duration>) and runtime trust scores
- [x] 06-04-PLAN.md — Hierarchical constitutions (global, project, agent-level) and ConstitutionPass
- [x] 06-05-PLAN.md — Runtime safety (dead man's switch, human checkpoints, resource budgets) and interpreter integration

### Phase 7: Agent Memory & Reasoning
**Goal**: Agents have a cognitive memory system (Brain struct with named regions) and a pluggable reasoning engine that supports LLM, local model, and rule-based backends
**Depends on**: Phase 6
**Requirements**: AGMM-01, AGMM-02, AGMM-03, AGMM-04, AGMM-05, AGMM-06, AGRN-01, AGRN-02, AGRN-03, AGRN-04, AGRN-05
**Success Criteria** (what must be TRUE):
  1. User can create a Brain struct with working, episodic, semantic, and procedural memory regions, each with appropriate storage characteristics (working: bounded in-process, episodic: timestamped/queryable, semantic: graph-structured/persistent, procedural: versioned skills)
  2. Memory consolidation automatically transfers relevant working memory to long-term storage during agent idle periods
  3. User can swap reasoning backends (cloud LLM, local Ollama/llama.cpp, rule engine) via the reason() trait interface without changing agent logic
  4. Every reasoning step is logged in an auditable chain
**Plans**: 3 plans

Plans:
- [x] 07-01-PLAN.md -- Brain struct, 4 memory region types (working/episodic/semantic/procedural), SQLite schemas, BrainHandle
- [x] 07-02-PLAN.md -- Value::Brain interpreter integration, memory method dispatch, consolidation, integration tests
- [x] 07-03-PLAN.md -- Reasoning engine (cloud LLM, local Ollama, rule-based), chain logging, interpreter dispatch

### Phase 8: Agent Replication & Communication
**Goal**: Agents can spawn sub-agents recursively with compile-time permission boundaries, and communicate via typed channels with PQC encryption in a hybrid mesh topology
**Depends on**: Phase 7
**Requirements**: AGSR-01, AGSR-02, AGSR-03, AGSR-04, AGCM-01, AGCM-02, AGCM-03, AGCM-04
**Success Criteria** (what must be TRUE):
  1. An agent can spawn sub-agents with strictly reduced permissions, and the compiler rejects any spawn that would escalate capabilities
  2. Spawn depth limits are enforced at compile time and total resource budgets propagate correctly (parent's remaining budget shared among children)
  3. Child agent crashes do not crash the parent — isolation is complete
  4. Agents communicate via typed Chan<T> channels with PQC-encrypted messages, using peer-to-peer within trust groups and orchestrator-mediated between groups
**Plans**: 2 plans

Plans:
- [x] 08-01-PLAN.md — Self-replication: ResourceBudget splitting, spawn_agent builtin, catch_unwind crash isolation, depth/count enforcement
- [x] 08-02-PLAN.md — Typed Chan<T> channels: PQC-encrypted messages, trust group routing, E0900 cross-group enforcement, interpreter dispatch

### Phase 9: Agent Intelligence
**Goal**: Agents have emotional signals that affect behavior, accumulate skills through continual learning, and route LLM inference based on data sensitivity
**Depends on**: Phase 8
**Requirements**: AGEM-01, AGEM-02, AGEM-03, AGEM-04, AGLR-01, AGLR-02, AGLR-03, AGLR-04, AGLR-05, AGLI-01, AGLI-02, AGLI-03, AGLI-04, AGLI-05
**Success Criteria** (what must be TRUE):
  1. Agents have confidence, urgency, and uncertainty signals that observably affect decision thresholds, resource priority, and checkpoint triggers
  2. Agents accumulate skills in procedural memory, refine strategies from outcome history, and all signals are visible in telemetry
  3. Memory rollback reverts to previous snapshots, and quarantine flags suspect memories for human review
  4. Agents can create new functions at runtime but cannot modify types or the compiler (sandboxed extension)
  5. LLM inference routes automatically by type sensitivity (secret to local-only, private to local/TEE, public to any), and per-agent cost tracking reports tokens, USD cost, and budget remaining
**Plans**: 3 plans

Plans:
- [x] 09-01-PLAN.md -- Emotional modeling (EmotionalState struct, confidence/urgency/uncertainty signals, EMA updates, pre_step checkpoint, telemetry)
- [x] 09-02-PLAN.md -- Continual learning and sandboxed extension (memory snapshots/rollback, quarantine, skill accumulation, strategy refinement, runtime function creation)
- [x] 09-03-PLAN.md -- LLM tiered routing and cost tracking (LlmPolicy annotation, E0950 compile check, Anthropic API, token extraction, LlmCostTracker)

### Phase 10: Agent Production
**Goal**: Agents are production-ready with full observability, crash recovery, and graceful lifecycle management
**Depends on**: Phase 9
**Requirements**: AGOB-01, AGOB-02, AGOB-03, AGOB-04, AGDU-01, AGDU-02, AGDU-03, AGDU-04
**Success Criteria** (what must be TRUE):
  1. Every agent step generates OpenTelemetry spans, and LLM call metrics (tokens, latency, cost, cache hit rate) are collected automatically
  2. Agent health data (memory usage, request counts, uptime, goal completion rate) is accessible for dashboarding
  3. Every agent state transition is stored as an immutable event (event sourcing)
  4. Agents checkpoint to SQLite at configurable frequency, resume from last checkpoint after crash, use idempotency keys for external operations, and shut down gracefully with state persistence
**Plans**: 3 plans

Plans:
- [ ] 10-01-PLAN.md — OTel-compatible span generation, LLM call metrics, event sourcing (append-only SQLite)
- [ ] 10-02-PLAN.md — Agent health dashboard data, configurable checkpointing, crash recovery from checkpoint
- [ ] 10-03-PLAN.md — Idempotent external operations (SHA-256 keys), graceful shutdown with state persistence (ctrlc)

## Progress

**Execution Order:**
Phases execute in numeric order: 1 -> 2 -> 3 -> 4 -> 5 -> 6 -> 7 -> 8 -> 9 -> 10

Note: Phases 1-5 (Browser) and Phase 6 (Agent Foundation) are independent tracks. Phase 6 can begin in parallel with browser phases if desired.

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 1. Browser Foundation | 3/3 | Complete    | 2026-03-03 |
| 2. Browser Core Interaction | 3/3 | Complete    | 2026-03-03 |
| 3. Browser Stealth & Network | 3/3 | Complete    | 2026-03-03 |
| 4. Browser Sessions, Pools & Advanced | 4/5 | In Progress | - |
| 5. Browser Codegen & Integration | 3/3 | Complete    | 2026-03-04 |
| 6. Agent Foundation | 5/5 | Complete    | 2026-03-04 |
| 7. Agent Memory & Reasoning | 3/3 | Complete    | 2026-03-04 |
| 8. Agent Replication & Communication | 2/2 | Complete    | 2026-03-04 |
| 9. Agent Intelligence | 3/3 | Complete    | 2026-03-04 |
| 10. Agent Production | 3/3 | Complete    | 2026-03-04 |
