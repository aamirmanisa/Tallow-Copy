# Requirements: Nixe v0.2 — Browser Automation + AI Cognitive Architecture

**Defined:** 2026-03-03
**Core Value:** Privacy, legal compliance, and AI safety enforced at compile time — not bolted on after.

## v1 Requirements

Requirements for v0.2 release. Each maps to roadmap phases.

### Browser — CDP Protocol

- [x] **BROW-01**: Compiler can establish CDP connection to Chromium browser process
- [x] **BROW-02**: CDP commands (navigate, click, type, select) execute with <100ms latency
- [x] **BROW-03**: Auto-waiting for elements (Playwright-style locator stability) before interaction
- [x] **BROW-04**: Page lifecycle events (load, domcontentloaded, networkidle) are observable
- [x] **BROW-05**: Multiple browser contexts (isolated sessions) can run simultaneously
- [x] **BROW-06**: Browser process lifecycle management (launch, connect, close, crash recovery)

### Browser — Managed Downloads

- [x] **BRDL-01**: `nixe browser install` downloads compatible Chromium binary automatically
- [x] **BRDL-02**: Browser version management (install, list, remove specific versions)
- [x] **BRDL-03**: Hybrid embedding — minimal browser (~30-50MB) included in binary, full Chromium downloadable
- [x] **BRDL-04**: Cross-platform browser paths (Windows, Linux, macOS)

### Browser — Structured Extraction

- [x] **BREX-01**: CSS selector queries return typed element handles
- [x] **BREX-02**: XPath selector queries return typed element handles
- [x] **BREX-03**: Element text content, attributes, and inner HTML extractable without JS eval
- [x] **BREX-04**: Selector chaining (nested selectors within element scope)
- [x] **BREX-05**: `select_all` returns typed array of element handles
- [x] **BREX-06**: Element visibility, bounding box, and computed styles accessible

### Browser — Stealth & Anti-Detection

- [x] **BRST-01**: navigator.webdriver property hidden from page JavaScript
- [x] **BRST-02**: Canvas/WebGL fingerprint randomization per browser context
- [x] **BRST-03**: TLS JA3/JA4 fingerprint mimicry (match real Chrome signatures)
- [x] **BRST-04**: Human-like timing injection (mouse movement curves, keystroke delays)
- [x] **BRST-05**: User-Agent rotation with consistent fingerprint profiles
- [x] **BRST-06**: @stealth annotation on browser functions (compiler enforces stealth config)

### Browser — Network Interception

- [x] **BRNI-01**: HTTP request interception (block, modify headers/body, mock responses)
- [x] **BRNI-02**: HTTP response interception (modify headers/body before delivery to page)
- [x] **BRNI-03**: HAR recording of all network traffic per browser context
- [x] **BRNI-04**: WebSocket message interception (monitor, capture, modify)
- [x] **BRNI-05**: Request filtering by URL pattern, method, resource type

### Browser — Environment Spoofing

- [x] **BREN-01**: Viewport size and device scale factor configurable per context
- [x] **BREN-02**: Touch event emulation for mobile device profiles
- [x] **BREN-03**: Timezone and locale override per context
- [x] **BREN-04**: Geolocation spoofing per context
- [x] **BREN-05**: User-Agent override with consistent platform properties

### Browser — Session & Storage

- [x] **BRSS-01**: Cookie import/export per browser context
- [x] **BRSS-02**: Session persistence to SQLite with PQC encryption
- [x] **BRSS-03**: Session restore from encrypted storage
- [x] **BRSS-04**: localStorage and sessionStorage accessible per context

### Browser — Page Interaction

- [x] **BRPI-01**: Click (left, right, double) with coordinate and selector targeting
- [x] **BRPI-02**: Type text with configurable keystroke delay
- [x] **BRPI-03**: Select dropdown options by value, label, or index
- [x] **BRPI-04**: File upload via input element
- [x] **BRPI-05**: Keyboard shortcuts and key combinations
- [x] **BRPI-06**: Mouse hover, drag-and-drop
- [x] **BRPI-07**: Scroll (to element, by pixels, to bottom)
- [x] **BRPI-08**: Full iframe traversal (enter iframe, interact, exit)
- [x] **BRPI-09**: Shadow DOM element access

### Browser — Screenshots & Visual

- [x] **BRVS-01**: Full-page screenshot capture
- [x] **BRVS-02**: Element-level screenshot capture
- [x] **BRVS-03**: PDF generation from page
- [x] **BRVS-04**: Screenshot comparison with pixel diff and threshold
- [x] **BRVS-05**: Baseline management for visual regression testing

### Browser — Pool Management

- [x] **BRPL-01**: Browser pool auto-creates instances up to configurable max
- [x] **BRPL-02**: Browser pool recycles instances (clear cookies/storage between tasks)
- [x] **BRPL-03**: Crash detection and automatic instance replacement
- [x] **BRPL-04**: Pool status (active, idle, crashed counts) observable
- [x] **BRPL-05**: IPPool integration — each browser instance routes through different proxy

### Browser — Accessibility & Consent

- [x] **BRAC-01**: Full accessibility tree accessible per page
- [x] **BRAC-02**: WCAG compliance checking (a11y audit) per page
- [x] **BRAC-03**: Cookie consent banner detection
- [x] **BRAC-04**: Auto-accept consent if @legal annotation permits
- [x] **BRAC-05**: Reject tracking cookies while accepting functional cookies

### Browser — Auth Helpers

- [x] **BRAT-01**: Session login persistence (save/restore authenticated state)
- [x] **BRAT-02**: 2FA TOTP code generation from secret key
- [x] **BRAT-03**: OAuth flow automation helpers (redirect handling, token capture)

### Browser — CAPTCHA

- [x] **BRCA-01**: CAPTCHA detection (reCAPTCHA, hCaptcha, Cloudflare Turnstile)
- [x] **BRCA-02**: External solver service integration (2Captcha, Anti-Captcha API)
- [x] **BRCA-03**: Pause-and-notify mode (alert user, wait for manual solve)

### Browser — Trace & Debug

- [x] **BRTD-01**: Headless mode (default) and headful mode switching
- [x] **BRTD-02**: Trace recording (actions, screenshots, network) for replay
- [x] **BRTD-03**: Built-in trace viewer for debugging recorded sessions

### Browser — @legal Integration

- [x] **BRLE-01**: @legal annotation required on all browser automation functions
- [x] **BRLE-02**: Browser audit log entries (URL visited, data extracted, timestamps) auto-generated
- [x] **BRLE-03**: robots.txt checking before navigation (configurable: respect/ignore_if_legal)
- [x] **BRLE-04**: Rate limiting enforcement per domain from @legal annotation
- [x] **BRLE-05**: Download operations require @legal with retain_for when saving to disk

### Browser — Error Handling

- [x] **BREH-01**: All browser operations return Result<T> (never panic)
- [x] **BREH-02**: .with_retry(max: N, backoff: .exponential) wrapper on browser operations
- [x] **BREH-03**: Timeout configurable per operation (default 30s)
- [x] **BREH-04**: Navigation errors (DNS failure, SSL error, timeout) as typed error variants

### Browser — Codegen

- [x] **BRCG-01**: Browser operations compile to native binary via LLVM codegen
- [x] **BRCG-02**: Browser operations work in interpreter (tree-walking) mode
- [x] **BRCG-03**: fetch() stays HTTP-only; explicit browser.goto() for JS rendering

### Agent — Autonomy Levels

- [x] **AGNT-01**: L1 (Tool) — agent executes single function call, returns immediately
- [x] **AGNT-02**: L2 (Script) — agent follows fixed sequence of steps
- [x] **AGNT-03**: L3 (Reactive) — agent chooses between predefined actions based on input
- [x] **AGNT-04**: L4 (Autonomous) — agent plans, executes, and adapts with bounded resources
- [x] **AGNT-05**: L5 (Self-directed) — agent sets own sub-goals within constitutional bounds

### Agent — Cognitive Memory

- [x] **AGMM-01**: Working memory (short-term, in-process, bounded capacity)
- [x] **AGMM-02**: Episodic memory (experiences, timestamped, queryable by similarity)
- [x] **AGMM-03**: Semantic memory (facts/knowledge, persistent, graph-structured)
- [x] **AGMM-04**: Procedural memory (learned skills/functions, versioned)
- [x] **AGMM-05**: Memory consolidation (working → long-term transfer during idle)
- [x] **AGMM-06**: Brain struct with named regions (brain.working, brain.episodic, brain.semantic, brain.procedural)

### Agent — Reasoning Engine

- [x] **AGRN-01**: reason() as trait/interface — pluggable backends
- [x] **AGRN-02**: Default LLM reasoning backend (cloud API)
- [x] **AGRN-03**: Local LLM reasoning backend (Ollama/llama.cpp)
- [x] **AGRN-04**: Rule-based reasoning backend (for deterministic logic)
- [x] **AGRN-05**: Reasoning chain logging (every step recorded for audit)

### Agent — Self-Replication

- [x] **AGSR-01**: Agents can spawn sub-agents with reduced permissions (never escalate)
- [x] **AGSR-02**: Spawn depth limit enforced at compile time
- [x] **AGSR-03**: Total resource budget propagates to children (parent's remaining budget shared)
- [x] **AGSR-04**: Child agent crash does not crash parent (isolation)

### Agent — Safety

- [x] **AGSF-01**: Permission non-escalation -- child never exceeds parent permissions (compile-time)
- [x] **AGSF-02**: Memory isolation -- agents cannot access each other's memory (compile-time)
- [x] **AGSF-03**: Spawn bounds -- max spawn depth and total agents enforced (compile-time)
- [x] **AGSF-04**: Budget bounds -- token/cost/time budgets enforced (compile-time + runtime)
- [x] **AGSF-05**: Info flow control -- private/secret types cannot leak across agent boundaries without explicit declaration
- [x] **AGSF-06**: Dead man's switch — auto-kill if no heartbeat within configurable interval
- [x] **AGSF-07**: Human checkpoint — @agent_task(checkpoint_frequency: N) pauses for supervisor
- [x] **AGSF-08**: Resource budget — max_memory, max_requests, max_runtime enforced with runtime counters

### Agent — Communication

- [x] **AGCM-01**: Typed message channels between agents (Chan<T> extended for agent-to-agent)
- [x] **AGCM-02**: Peer-to-peer messaging within trust groups
- [x] **AGCM-03**: Orchestrator-mediated messaging between trust groups
- [x] **AGCM-04**: Message encryption (PQC) for cross-agent communication

### Agent — Trust & Temporal Types

- [x] **AGTT-01**: Trusted<T> and Unverified<T> type wrappers (compile-time enforcement)
- [x] **AGTT-02**: .verify() method converts Unverified<T> → Trusted<T> (requires explicit check)
- [x] **AGTT-03**: Fresh<T, Duration> — value expires after duration, compiler prevents stale use
- [x] **AGTT-04**: Runtime trust scores between agent pairs (adjustable based on behavior)

### Agent — Constitution

- [x] **AGCO-01**: Global constitution (language-level values — cannot be overridden)
- [x] **AGCO-02**: Project constitution (nixe.toml values — override project defaults)
- [x] **AGCO-03**: Agent-level constitution (per-agent values within project bounds)
- [x] **AGCO-04**: Constitution violation is a compile error

### Agent — Emotional Modeling

- [x] **AGEM-01**: Confidence signal (0.0-1.0) affects decision thresholds
- [x] **AGEM-02**: Urgency signal affects resource allocation priority
- [x] **AGEM-03**: Uncertainty signal triggers checkpoint/human review
- [x] **AGEM-04**: Signals are observable in agent telemetry

### Agent — Learning

- [x] **AGLR-01**: Skill accumulation — agents save learned functions to procedural memory
- [x] **AGLR-02**: Strategy refinement — agents adjust approach based on outcome history
- [x] **AGLR-03**: Memory rollback — revert to previous memory snapshot
- [x] **AGLR-04**: Memory quarantine — flag suspect memories for human review
- [x] **AGLR-05**: Sandboxed extension — agents can create new functions but NOT modify types

### Agent — LLM Integration

- [x] **AGLI-01**: Tiered inference routing — secret→local only, private→local/TEE, public→any
- [x] **AGLI-02**: Embedded local inference (llama.cpp-style, bundled with binary)
- [x] **AGLI-03**: External API inference (Anthropic, OpenAI, etc.)
- [x] **AGLI-04**: llm_policy annotation on @agent_task (local_only, redact_private, tee_required, allow_cloud)
- [x] **AGLI-05**: Cost tracking per agent (token counts, USD cost, budget remaining)

### Agent — Observability

- [x] **AGOB-01**: OpenTelemetry span generation per agent step
- [x] **AGOB-02**: LLM call metrics (tokens, latency, cost, cache hit rate)
- [x] **AGOB-03**: Agent health dashboard data (memory, requests, uptime, goal completion rate)
- [x] **AGOB-04**: Event sourcing — every agent state transition stored as immutable event

### Agent — Durability

- [x] **AGDU-01**: Checkpoint to SQLite at configurable frequency
- [x] **AGDU-02**: Resume from last checkpoint after crash
- [x] **AGDU-03**: Idempotent external operations (idempotency key per operation)
- [x] **AGDU-04**: Graceful shutdown with state persistence

## v2 Requirements

Deferred to future releases. Tracked but not in current roadmap.

### Browser — Advanced

- **BRAV-01**: WebDriver BiDi protocol support (W3C standard)
- **BRAV-02**: AI vision-based CAPTCHA solver (local model)
- **BRAV-03**: Battery and connection type emulation
- **BRAV-04**: Browser extension loading support
- **BRAV-05**: Multi-window management

### Agent — Advanced

- **AGAV-01**: Deadlock detection across agent communication channels
- **AGAV-02**: Temporal validity proofs (compile-time proof of freshness guarantees)
- **AGAV-03**: Trust provenance tracking (full chain of custody for data)
- **AGAV-04**: Formal verification export (Lean 4 theorem generation)
- **AGAV-05**: Mechanistic interpretability hooks (circuit passport system)
- **AGAV-06**: Federated learning primitives for multi-agent training
- **AGAV-07**: Zero-knowledge proof generation for agent outputs

### Privacy — Advanced

- **PRAV-01**: Epsilon budget tracking on private types (DP budget management)
- **PRAV-02**: Data residency enforcement (@legal data_residency: [.eu])
- **PRAV-03**: TEE attestation verification for cloud endpoints
- **PRAV-04**: Information flow labels (classification: .financial, .medical, .hr)

## Out of Scope

| Feature | Reason |
|---------|--------|
| Raw JavaScript eval in browser | Security/privacy risk — structured extraction covers all use cases |
| GPU/TPU offload stdlib | Phase 3 (years 2-5), requires hardware-specific work |
| Self-hosted compiler (Nixe in Nixe) | Phase 2 per original roadmap |
| Package registry (pkg.nixe-lang.org) | Phase 2, needs ecosystem first |
| DPDK kernel bypass for IPPool | Needs dedicated Linux hardware testing |
| Mobile compilation (iOS/Android) | Phase 3 per original roadmap |
| Browser runtime (Nixe in browser) | Phase 3, requires WASM maturity |
| Formal verification in Lean 4 | Research phase (2028-2032) |
| Mechanistic interpretability | Research phase (2032-2038) |
| Full DP text for LLM prompts | Academically unsolved for coherent reasoning |
| Homomorphic encryption for LLM inference | Impractical (hours per inference in 2026) |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| BROW-01 | Phase 1 | Complete |
| BROW-02 | Phase 1 | Complete |
| BROW-03 | Phase 1 | Complete |
| BROW-04 | Phase 1 | Complete |
| BROW-05 | Phase 1 | Complete |
| BROW-06 | Phase 1 | Complete |
| BRDL-01 | Phase 1 | Complete |
| BRDL-02 | Phase 1 | Complete |
| BRDL-03 | Phase 1 | Complete |
| BRDL-04 | Phase 1 | Complete |
| BRLE-01 | Phase 1 | Complete |
| BRLE-02 | Phase 1 | Complete |
| BRLE-03 | Phase 1 | Complete |
| BRLE-04 | Phase 1 | Complete |
| BRLE-05 | Phase 1 | Complete |
| BREH-01 | Phase 1 | Complete |
| BREH-02 | Phase 1 | Complete |
| BREH-03 | Phase 1 | Complete |
| BREH-04 | Phase 1 | Complete |
| BRPI-01 | Phase 2 | Complete |
| BRPI-02 | Phase 2 | Complete |
| BRPI-03 | Phase 2 | Complete |
| BRPI-04 | Phase 2 | Complete |
| BRPI-05 | Phase 2 | Complete |
| BRPI-06 | Phase 2 | Complete |
| BRPI-07 | Phase 2 | Complete |
| BRPI-08 | Phase 2 | Complete |
| BRPI-09 | Phase 2 | Complete |
| BREX-01 | Phase 1 | Complete |
| BREX-02 | Phase 2 | Complete |
| BREX-03 | Phase 2 | Complete |
| BREX-04 | Phase 2 | Complete |
| BREX-05 | Phase 2 | Complete |
| BREX-06 | Phase 2 | Complete |
| BRTD-01 | Phase 2 | Complete |
| BRST-01 | Phase 3 | Complete |
| BRST-02 | Phase 3 | Complete |
| BRST-03 | Phase 3 | Complete |
| BRST-04 | Phase 3 | Complete |
| BRST-05 | Phase 3 | Complete |
| BRST-06 | Phase 3 | Complete |
| BRNI-01 | Phase 3 | Complete |
| BRNI-02 | Phase 3 | Complete |
| BRNI-03 | Phase 3 | Complete |
| BRNI-04 | Phase 3 | Complete |
| BRNI-05 | Phase 3 | Complete |
| BREN-01 | Phase 3 | Complete |
| BREN-02 | Phase 3 | Complete |
| BREN-03 | Phase 3 | Complete |
| BREN-04 | Phase 3 | Complete |
| BREN-05 | Phase 3 | Complete |
| BRSS-01 | Phase 4 | Complete |
| BRSS-02 | Phase 4 | Complete |
| BRSS-03 | Phase 4 | Complete |
| BRSS-04 | Phase 4 | Complete |
| BRPL-01 | Phase 4 | Complete |
| BRPL-02 | Phase 4 | Complete |
| BRPL-03 | Phase 4 | Complete |
| BRPL-04 | Phase 4 | Complete |
| BRPL-05 | Phase 4 | Complete |
| BRAC-01 | Phase 4 | Complete |
| BRAC-02 | Phase 4 | Complete |
| BRAC-03 | Phase 4 | Complete |
| BRAC-04 | Phase 4 | Complete |
| BRAC-05 | Phase 4 | Complete |
| BRAT-01 | Phase 4 | Complete |
| BRAT-02 | Phase 4 | Complete |
| BRAT-03 | Phase 4 | Complete |
| BRCA-01 | Phase 4 | Complete |
| BRCA-02 | Phase 4 | Complete |
| BRCA-03 | Phase 4 | Complete |
| BRVS-01 | Phase 4 | Complete |
| BRVS-02 | Phase 4 | Complete |
| BRVS-03 | Phase 4 | Complete |
| BRVS-04 | Phase 4 | Complete |
| BRVS-05 | Phase 4 | Complete |
| BRTD-02 | Phase 4 | Complete |
| BRTD-03 | Phase 4 | Complete |
| BRCG-01 | Phase 5 | Complete |
| BRCG-02 | Phase 5 | Complete |
| BRCG-03 | Phase 5 | Complete |
| AGNT-01 | Phase 6 | Complete |
| AGNT-02 | Phase 6 | Complete |
| AGNT-03 | Phase 6 | Complete |
| AGNT-04 | Phase 6 | Complete |
| AGNT-05 | Phase 6 | Complete |
| AGSF-01 | Phase 6 | Complete |
| AGSF-02 | Phase 6 | Complete |
| AGSF-03 | Phase 6 | Complete |
| AGSF-04 | Phase 6 | Complete |
| AGSF-05 | Phase 6 | Complete |
| AGSF-06 | Phase 6 Plan 5 | Complete |
| AGSF-07 | Phase 6 Plan 5 | Complete |
| AGSF-08 | Phase 6 Plan 5 | Complete |
| AGTT-01 | Phase 6 Plan 3 | Complete |
| AGTT-02 | Phase 6 Plan 3 | Complete |
| AGTT-03 | Phase 6 Plan 3 | Complete |
| AGTT-04 | Phase 6 Plan 3 | Complete |
| AGCO-01 | Phase 6 | Complete |
| AGCO-02 | Phase 6 | Complete |
| AGCO-03 | Phase 6 | Complete |
| AGCO-04 | Phase 6 | Complete |
| AGMM-01 | Phase 7 | Complete |
| AGMM-02 | Phase 7 | Complete |
| AGMM-03 | Phase 7 | Complete |
| AGMM-04 | Phase 7 | Complete |
| AGMM-05 | Phase 7 | Complete |
| AGMM-06 | Phase 7 | Complete |
| AGRN-01 | Phase 7 | Complete |
| AGRN-02 | Phase 7 | Complete |
| AGRN-03 | Phase 7 | Complete |
| AGRN-04 | Phase 7 | Complete |
| AGRN-05 | Phase 7 | Complete |
| AGSR-01 | Phase 8 | Complete |
| AGSR-02 | Phase 8 | Complete |
| AGSR-03 | Phase 8 | Complete |
| AGSR-04 | Phase 8 | Complete |
| AGCM-01 | Phase 8 | Complete |
| AGCM-02 | Phase 8 | Complete |
| AGCM-03 | Phase 8 | Complete |
| AGCM-04 | Phase 8 | Complete |
| AGEM-01 | Phase 9 | Complete |
| AGEM-02 | Phase 9 | Complete |
| AGEM-03 | Phase 9 | Complete |
| AGEM-04 | Phase 9 | Complete |
| AGLR-01 | Phase 9 | Complete |
| AGLR-02 | Phase 9 | Complete |
| AGLR-03 | Phase 9 | Complete |
| AGLR-04 | Phase 9 | Complete |
| AGLR-05 | Phase 9 | Complete |
| AGLI-01 | Phase 9 | Complete |
| AGLI-02 | Phase 9 | Complete |
| AGLI-03 | Phase 9 | Complete |
| AGLI-04 | Phase 9 | Complete |
| AGLI-05 | Phase 9 | Complete |
| AGOB-01 | Phase 10 | Complete |
| AGOB-02 | Phase 10 | Complete |
| AGOB-03 | Phase 10 | Complete |
| AGOB-04 | Phase 10 | Complete |
| AGDU-01 | Phase 10 | Complete |
| AGDU-02 | Phase 10 | Complete |
| AGDU-03 | Phase 10 | Complete |
| AGDU-04 | Phase 10 | Complete |

**Coverage:**
- v1 requirements: 143 total
- Mapped to phases: 143
- Unmapped: 0

---
*Requirements defined: 2026-03-03*
*Last updated: 2026-03-03 after roadmap creation*
