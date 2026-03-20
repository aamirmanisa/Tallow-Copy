# Tallow Programming Language

## What This Is

Tallow is a privacy-first systems programming language where illegal operations don't compile and legal ones are fast by default. The compiler (Rust bootstrap) ships a working lexer, parser, type checker, interpreter, LLVM codegen, LSP, formatter, and all CLI commands. v0.2 added two major capabilities: a full browser automation module (`tallow.browser`) with CDP protocol, anti-detection, and production infrastructure; and a cognitive AI agent architecture with 5 autonomy levels, 8 compile-time safety guarantees, 4-region memory system, pluggable reasoning, emotional modeling, and production hardening (observability, crash recovery, graceful shutdown).

## Core Value

**Privacy, legal compliance, and AI safety enforced at compile time — not bolted on after.**

If browser automation works but leaks data, we failed. If agents are powerful but uncontrollable, we failed. Every feature must uphold compile-time safety guarantees.

## Requirements

### Validated

- ✓ Hand-written lexer with string interpolation — v0.1
- ✓ Recursive descent + Pratt parser with trailing closures + generics — v0.1
- ✓ Type checker with privacy type resolution — v0.1
- ✓ @legal annotation validation (E0100-E0108) — v0.1
- ✓ Privacy type flow analysis (E0200-E0204) — v0.1
- ✓ @agent_task permission verification (E0300-E0305) — v0.1
- ✓ Tree-walking interpreter (99%+ spec coverage) — v0.1
- ✓ LLVM IR codegen → clang → native binary (40/40 mega tests) — v0.1
- ✓ Code formatter, LSP server, all CLI commands — v0.1
- ✓ SQLite, ML-KEM-768, IPPool with proxy rotation — v0.1
- ✓ VS Code extension with LSP — v0.1
- ✓ Full CDP browser automation (launch, navigate, extract, interact) — v0.2
- ✓ Anti-detection (@stealth, fingerprinting, TLS mimicry, human timing) — v0.2
- ✓ Network/WebSocket interception with HAR recording — v0.2
- ✓ PQC-encrypted session persistence, browser pools, accessibility — v0.2
- ✓ Auth helpers (TOTP, OAuth), CAPTCHA handling, visual testing — v0.2
- ✓ Browser codegen (native binary + interpreter parity) — v0.2
- ✓ Agent L1-L5 autonomy with 8 compile-time safety guarantees — v0.2
- ✓ Trust types (Trusted<T>, Unverified<T>), Fresh<T, Duration> temporal types — v0.2
- ✓ Hierarchical constitutions (global/project/agent) — v0.2
- ✓ Brain struct with 4 memory regions + consolidation — v0.2
- ✓ Pluggable reasoning engine (CloudLLM/LocalLLM/RuleEngine) — v0.2
- ✓ Agent self-replication with PQC-encrypted typed channels — v0.2
- ✓ Emotional modeling, skill learning, memory rollback/quarantine — v0.2
- ✓ Tiered LLM routing (secret→local, private→TEE, public→any) — v0.2
- ✓ OTel observability, event sourcing, checkpoint/crash recovery — v0.2
- ✓ Idempotency keys, graceful shutdown with state persistence — v0.2
- ✓ 2,945 tests passing, 80,336 LOC Rust — v0.2
- ✓ 14 real stdlib modules (fs, json, time, env, math, rand, log, url, process, regex, crypto, compress, http, net) — v0.3
- ✓ Full crypto suite (BLAKE3, AES-256-GCM, ChaCha20, Argon2id, bcrypt, scrypt, Ed25519, X25519) — v0.3
- ✓ Package manager with PubGrub resolver, BLAKE3 cache, deterministic lockfile — v0.3
- ✓ Package CLI (add/remove/update/install) with auto-install on run — v0.3
- ✓ Codegen stdlib (compiled binaries call math/env/time/fs/json via C FFI) — v0.3
- ✓ 3,182 tests passing, 11.6MB release binary — v0.3

### Active

## Current Milestone: v0.4 Security Intelligence Platform

**Goal:** Make Tallow the definitive language for security research, intelligence gathering, and privacy-preserving computation — with every operation compiler-enforced for legality and privacy.

**Target features:**
- Binary hardening: CFI, shadow stacks, stack canaries, W^X enforcement
- OSINT type system: Target, IntelGraph, DomainIntel, IOC enrichment, intelligence reporting
- Advanced networking: QUIC/HTTP3, DNS-over-HTTPS, JA3 fingerprint control, Tor integration, WebSocket
- Privacy enhancement: differential privacy with epsilon tracking, consent types, data sovereignty, data minimization
- Supply chain security: SBOM generation, reproducible builds, dependency signing
- Security compiler passes: constant-time verification, contract programming (pre/post conditions)
- Network stealth: proxy chaining, censorship resistance, OPSEC profile compartmentalization
- Audit infrastructure: tamper-evident logging, data lineage tracking, privacy impact assessment

### Out of Scope

- WebDriver BiDi protocol — deferred to v0.3 (CDP sufficient, BiDi still maturing)
- Raw JavaScript eval in browser — security/privacy risk, structured extraction covers all use cases
- GPU/TPU offload stdlib — Phase 3 (years 2-5) per original roadmap
- Formal verification in Lean 4 — Phase 2 (2028-2032), research-phase item
- Mechanistic interpretability — Phase 3 (2032-2038), too speculative
- Mobile compilation targets — Phase 3 per original roadmap
- Browser runtime — Phase 3 per original roadmap
- Self-hosted compiler (Tallow in Tallow) — Phase 2 per original roadmap
- Package registry server (self-hosted) — deferred to v0.5
- DPDK kernel bypass for IPPool — Phase 2, needs dedicated hardware testing
- Embedded local LLM inference (llama.cpp bundled) — deferred to codegen phase (Ollama HTTP is current approach)

## Context

**Current State (post v0.2, shipped 2026-03-04):**
- Rust 2024 edition bootstrap compiler, ~80,336 LOC across 20+ source files
- ~19,000-line interpreter, ~11,200-line codegen, ~1,300-line agent observability
- LLVM 18.1.8 backend via clang, Windows 11 primary development
- 2,945 tests passing in ~3s, 7.8MB release binary (v0.2.0)
- 24 stdlib stub files (including browser.tl, agent.tl), VS Code extension with LSP
- 143 requirements delivered across 10 phases in 2 days
- stdlib modules are API stubs only — no runtime implementations yet

**Architecture (20 major modules):**
- Core: lexer, parser, ast, typeck, interp, codegen, fmt, lsp, main
- Compiler passes: legal_pass, privacy_pass, agent_pass, agent_safety_pass, constitution_pass
- Agent runtime: agent_runtime, agent_memory, agent_reasoning, agent_observability, agent_comm

## Constraints

- **Tech Stack**: Rust 2024 edition for compiler, LLVM 18 backend — non-negotiable
- **Platform**: Windows 11 primary dev, Linux x86-64 primary target — must work on both
- **Privacy**: Every feature must respect privacy type system — no data leaks from browser or agents
- **Legal**: All browser/network operations require @legal annotation
- **Safety**: All 8 agent safety guarantees must be compile-time enforced
- **Backwards Compat**: Cannot break existing tests or interpreter behavior
- **Dependencies**: Minimize new Rust crate dependencies — prefer embedding over external services

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| CDP as primary browser protocol | 5-20ms/cmd, full control, Playwright validates approach | ✓ Good — 64+ browser tests pass |
| Structured extraction only (no JS eval) | Maximum privacy/security, CSS/XPath covers all use cases | ✓ Good — no privacy leaks |
| Browser always included in binary | No feature flags = simpler build, consistent behavior | ✓ Good — runtime shim FFI works |
| Agent autonomy levels L1-L5 | Spectrum better than binary, maps to self-driving levels | ✓ Good — natural capability gating |
| Cognitive struct (Brain) for memory | Named regions more intuitive than raw maps | ✓ Good — 42+ memory tests pass |
| Pluggable reasoning engine | reason() as trait allows swapping LLM backends | ✓ Good — 3 backends work |
| Fresh<T, Duration> temporal types | Compiler prevents stale data, critical for agent reliability | ✓ Good — compile-time enforcement |
| Hierarchical constitutions | Global + project + agent level, like legal systems | ✓ Good — E08xx compile errors |
| Sandboxed extension | Agents create functions but NOT types/compiler | ✓ Good — learn_function isolated |
| Tiered inference routing | secret→local, private→TEE, public→any — matches privacy types | ✓ Good — E0950 + runtime check |
| Table-copy snapshots for memory rollback | CREATE TABLE AS SELECT — simple, atomic, no WAL complexity | ✓ Good — reliable rollback |
| SHA-256 CTR encryption for channels/sessions | Avoids aes-gcm crate, uses existing sha2 dependency | ✓ Good — constant-time MAC |
| EMA (alpha=0.15) for emotional signals | Responsive but stable, no oscillation | ✓ Good — smooth convergence |
| OTLP/JSON spans without opentelemetry crate | Zero new deps, serde_json sufficient | ✓ Good — standard format |
| ctrlc crate for graceful shutdown | Only new dep in Phase 10, minimal footprint | ✓ Good — ordered shutdown |

---
*Last updated: 2026-03-05 after v0.4 milestone started*
