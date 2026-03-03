# Nixe Programming Language — v0.2 Milestone

## What This Is

Nixe is a privacy-first systems programming language where illegal operations don't compile and legal ones are fast by default. The compiler (Rust bootstrap) already ships a working lexer, parser, type checker, interpreter, LLVM codegen, LSP, formatter, and all CLI commands. This milestone adds two major capabilities: a browser automation module (`nixe.browser`) and a cognitive AI agent architecture — making Nixe the first language where browser automation, privacy compliance, post-quantum crypto, and AI agent safety are all compile-time enforced.

## Core Value

**Privacy, legal compliance, and AI safety enforced at compile time — not bolted on after.**

If browser automation works but leaks data, we failed. If agents are powerful but uncontrollable, we failed. Every feature must uphold compile-time safety guarantees.

## Requirements

### Validated

- ✓ Hand-written lexer with string interpolation — existing
- ✓ Recursive descent + Pratt parser with trailing closures + generics — existing
- ✓ Type checker with privacy type resolution — existing
- ✓ @legal annotation validation (E0100-E0108) — existing
- ✓ Privacy type flow analysis (E0200-E0204) — existing
- ✓ @agent_task permission verification (E0300-E0305) — existing
- ✓ Tree-walking interpreter (~17600 lines, 99%+ spec coverage) — existing
- ✓ LLVM IR codegen → clang → native binary (40/40 mega tests) — existing
- ✓ Code formatter with generic type params — existing
- ✓ LSP server (diagnostics, go-to-def, hover, completion, symbols) — existing
- ✓ All CLI commands (build, run, check, audit, new, fmt, lint, doc, test, lsp, repl) — existing
- ✓ 23 stdlib .nx API stub files — existing
- ✓ SQLite integration (full CRUD) — existing
- ✓ ML-KEM-768 PQC key exchange — existing
- ✓ IPPool with proxy rotation — existing
- ✓ VS Code extension (syntax, language config, LSP client) — existing
- ✓ 2012 tests passing (0 warnings, 0 errors) — existing
- ✓ Release binary 4.9MB, distribution zip 2.3MB — existing

### Active

**Browser Automation (nixe.browser)**
- [ ] Chrome DevTools Protocol (CDP) integration as primary browser protocol
- [ ] Managed Chromium downloads (auto-download, version management)
- [ ] Full @stealth anti-detection (navigator.webdriver hiding, fingerprint randomization, TLS JA3/JA4 mimicry, human-like timing)
- [ ] Structured extraction only (CSS/XPath selectors, NO raw JS eval)
- [ ] Full network interception (block, modify, mock requests/responses, HAR recording)
- [ ] Full WebSocket interception (monitor, capture, modify WS messages)
- [ ] Full iframe + Shadow DOM traversal
- [ ] Complete environment spoofing (viewport, touch, UA, timezone, locale, geolocation, battery, connection)
- [ ] Smart cookie consent (detect banners, auto-accept if @legal permits, reject tracking, audit)
- [ ] Full accessibility tree access + WCAG compliance auditing
- [ ] Built-in auth helpers (OAuth flow macros, 2FA TOTP, session login persistence)
- [ ] Auto-managed browser pool (creates/destroys instances, recycles, handles crashes)
- [ ] Full visual testing (screenshot comparison, pixel diff, baseline management)
- [ ] Session persistence with PQC encryption (saved to SQLite, shareable via Redis)
- [ ] Both headless/headful modes + built-in trace viewer for replay debugging
- [ ] CAPTCHA handling (external solver service, pause+notify, local AI vision solver — all as options)
- [ ] Downloads: stream to memory by default, opt-in disk save with @legal annotation
- [ ] @legal integration per-function (same pattern as fetch())
- [ ] fetch() stays HTTP-only, explicit pipe to browser for JS rendering
- [ ] Browser support always included in compiled binaries
- [ ] Error recovery: Result<T> default + .with_retry(max: N, backoff: .exponential) wrapper
- [ ] IPPool integration (per-request IP rotation through browser proxies)

**AI Cognitive Agent Architecture**
- [ ] Agent autonomy levels L1-L5 (developer sets level per agent, like self-driving)
- [ ] Full self-replication (agents spawn sub-agents recursively with permission boundaries)
- [ ] Triple safety: resource budgets + human checkpoints + dead man's switch (auto-kill if no heartbeat)
- [ ] Full human-like memory: short-term (working), long-term (persistent), episodic (experiences), semantic (knowledge), procedural (skills)
- [ ] Emotional modeling: confidence, urgency, uncertainty signals that affect behavior
- [ ] Full continual learning: agents accumulate skills, refine strategies across sessions
- [ ] Memory rollback + forgetting + quarantine for bad learned behaviors
- [ ] Hybrid mesh communication: peer-to-peer within trust groups, orchestrator between groups
- [ ] Cognitive struct: Brain with named regions (brain.working, brain.episodic, brain.semantic)
- [ ] Pluggable reasoning engine: reason() as trait/interface (default LLM, swappable to local models/rule engines)
- [ ] Trust types: Trusted<T>/Unverified<T> compile-time + runtime trust scores per agent pair
- [ ] Fresh<T, Duration> temporal validity types — data expires, compiler prevents stale use
- [ ] All 8 compile-time safety guarantees: permission non-escalation, memory isolation, spawn bounds, deadlock detection, budget bounds, info flow control, temporal validity, trust provenance
- [ ] Hierarchical constitutions: global (language-level) + project + agent-level values
- [ ] Sandboxed extension: agents can create new functions but NOT modify types or compiler
- [ ] 15-year design horizon (2026-2041, accounts for AGI)

**LLM Integration**
- [ ] Tiered inference routing by type sensitivity: secret→local only, private→local/TEE, public→any LLM
- [ ] Both embedded (llama.cpp-style for edge/privacy) + external (API for heavy reasoning) inference
- [ ] Developer configures inference backend per sensitivity level via language primitives

### Out of Scope

- WebDriver BiDi protocol — deferred to v0.3 (CDP is sufficient for v0.2, BiDi still maturing)
- Raw JavaScript eval in browser — security/privacy risk, structured extraction covers all use cases
- GPU/TPU offload stdlib — Phase 3 (years 2-5) per original roadmap
- Formal verification in Lean 4 — Phase 2 (2028-2032), research-phase item
- Mechanistic interpretability — Phase 3 (2032-2038), too speculative for v0.2
- Mobile compilation targets — Phase 3 per original roadmap
- Browser runtime — Phase 3 per original roadmap
- Self-hosted compiler (Nixe in Nixe) — Phase 2 per original roadmap
- Package registry — Phase 2 per original roadmap
- DPDK kernel bypass for IPPool — Phase 2, needs dedicated hardware testing

## Context

**Technical Environment:**
- Rust 2024 edition bootstrap compiler, ~17600-line interpreter, ~10600-line codegen
- LLVM 18.1.8 backend via clang, Windows 11 primary development
- 2012 tests passing in ~0.4s, 4.9MB release binary
- SQLite, ML-KEM-768, IPPool with proxy rotation already integrated
- 23 stdlib stub files, VS Code extension with LSP

**Research Completed (6 parallel agents):**
1. Playwright internals (auto-waiting, CDP, selectors, test runner architecture)
2. Competitive landscape (13+ browser automation tools — ALL lack privacy/compliance)
3. Browser protocols & anti-detection (CDP 5-20ms/cmd, WebDriver BiDi, fingerprinting, TLS mimicry)
4. Current AI agent architectures (ReAct, ToT, MCP, multi-agent orchestration, memory systems)
5. AI deployment models (local LLMs, edge inference, TEEs, observability)
6. Formal verification & AI alignment (what's provable vs intractable, 4-phase alignment roadmap)

**Key Research Findings:**
- CDP is the right primary protocol (5-20ms per command, full browser control, Playwright uses it)
- Playwright's auto-waiting pattern is the gold standard for selector reliability
- ALL 13+ browser automation competitors lack privacy/legal compliance — clear market gap
- Neural network behavior cannot be formally verified — but resource bounds, info flow, and permissions CAN be
- Constitutional AI and RLHF are behavioral steering, not capability control — language-level enforcement is complementary
- Hybrid mesh (peer-to-peer + orchestrator) is optimal for multi-agent communication
- Cognitive architectures (ACT-R, SOAR, CLARION) provide proven memory/reasoning patterns

**Prior Decisions from Questioning:**
- Structured extraction only (no raw JS eval) for maximum privacy
- Browser support always compiled in (no feature flags)
- fetch() stays HTTP-only — browser is separate, explicit path
- Agent autonomy as a spectrum (L1-L5) not binary
- 15-year design horizon for agent architecture
- Agents can create functions but NOT modify types or compiler (sandboxed extension)

## Constraints

- **Tech Stack**: Rust 2024 edition for compiler, LLVM 18 backend — non-negotiable
- **Platform**: Windows 11 primary dev, Linux x86-64 primary target — must work on both
- **Binary Size**: Hybrid browser embedding (~30-50MB minimal, full Chromium download for advanced) — balance size vs functionality
- **Privacy**: Every feature must respect privacy type system — no data leaks from browser or agents
- **Legal**: All browser operations require @legal annotation — same pattern as fetch()
- **Performance**: Browser operations target <100ms per command, agent operations target sub-second
- **Safety**: All 8 agent safety guarantees must be compile-time enforced, not runtime-only
- **Backwards Compat**: Cannot break existing 2012 tests or interpreter behavior
- **Dependencies**: Minimize new Rust crate dependencies — prefer embedding over external services

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| CDP as primary browser protocol | 5-20ms/cmd, full control, Playwright validates approach | — Pending |
| Structured extraction only (no JS eval) | Maximum privacy/security, CSS/XPath covers all real use cases | — Pending |
| Browser always included in binary | No feature flags = simpler build, consistent behavior | — Pending |
| Agent autonomy levels L1-L5 | Spectrum better than binary, maps to self-driving levels | — Pending |
| Full self-replication with permission boundaries | Enables recursive agent spawning while maintaining safety | — Pending |
| Cognitive struct (Brain) for memory | Named regions (working, episodic, semantic) more intuitive than raw maps | — Pending |
| Pluggable reasoning engine | reason() as trait/interface allows swapping LLM backends | — Pending |
| Fresh<T, Duration> temporal types | Compiler prevents stale data usage, critical for agent reliability | — Pending |
| Hierarchical constitutions | Global + project + agent level values, like legal systems | — Pending |
| Sandboxed extension | Agents can create functions but NOT modify types/compiler | — Pending |
| Tiered inference routing | secret→local, private→local/TEE, public→any — matches privacy type system | — Pending |
| Hybrid browser embedding | ~30-50MB minimal embedded, full Chromium download for advanced features | — Pending |
| 15-year design horizon | Accounts for AGI possibility, builds alignment infrastructure early | — Pending |
| Smart cookie consent | Auto-detect banners, auto-accept if @legal permits, reject tracking | — Pending |
| fetch() + browser fallback pattern | HTTP stays fast, browser only when JS rendering needed | — Pending |

---
*Last updated: 2026-03-03 after initialization*
