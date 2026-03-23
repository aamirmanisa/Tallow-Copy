---
gsd_state_version: 1.0
milestone: v0.4
milestone_name: Security Intelligence Platform
status: in-progress
stopped_at: Completed 49-06-PLAN.md
last_updated: "2026-03-23T15:17:08.601Z"
last_activity: 2026-03-23 -- Phase 49 Plan 06 complete (Transfer Overlay + Conflict Diff Panel)
progress:
  total_phases: 32
  completed_phases: 14
  total_plans: 107
  completed_plans: 58
  percent: 61
---

# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-03-05)

**Core value:** Privacy, legal compliance, and AI safety enforced at compile time -- not bolted on after.
**Current focus:** Phase 26 Stdlib Package Evolution -- workspace, registry, legal propagation, interfaces complete

## Current Position

Milestone: v0.4 Security Intelligence Platform
Phase: 49 of 49 (Full TallowSync UI Redesign)
Plan: 6 of 10 complete
Status: in-progress
Last activity: 2026-03-23 -- Phase 49 Plan 06 complete (Transfer Overlay + Conflict Diff Panel)

Progress: [██████░░░░] 61%

## Performance Metrics

**Velocity (v0.3 baseline):**
- Total plans completed: 19
- Total tasks: 38
- Timeline: 1 day (2026-03-05)
- Tests: 3,237 passing
- Binary: 11.6MB release

## Accumulated Context

### Decisions

v0.3 decisions archived in MILESTONES.md.

v0.4 roadmap decisions:
- 29 phases (18-46), 325 requirements across 37 domains, 101 plans
- Wave 1 (18-21): Hardening, networking, OSINT types, privacy -- foundational
- Wave 2 (22-25): Intelligence, stealth, supply chain, security passes -- builds on Wave 1
- Wave 3 (26-28): Stdlib/pkg evolution, language features, research security -- advanced
- Wave 4 (29-31): Full cryptographic suite (PQC, signatures, protocols, privacy crypto)
- Wave 5 (32-35): Forensics, incident response, malware analysis, threat hunting
- Wave 6 (36-39): SAST/taint, container/cloud, DevSecOps, observability
- Wave 7 (40-43): AI/ML security, hardware security, safety-critical, quantum-safe
- Wave 8 (44-46): Regulatory compliance, data governance, legal tech, AI ethics

Phase 18 decisions:
- Hardening is unconditional: all compiled Tallow binaries get stack canaries and CET
- LLVM attribute group #0 pattern extensible for future hardening attributes
- Binary-level tests use llvm-readobj/llvm-objdump for PE header and disassembly inspection
- Tests gracefully skip if LLVM tools unavailable, and log notes when optimizer elides protections

Phase 19 decisions:
- packet-capture feature defaults to OFF (Npcap SDK required on Windows for linking)
- block_on_async uses thread::spawn for Send + 'static safety
- WebSocket methods use take-and-return pattern to avoid MutexGuard across await
- http crate renamed to http_types to avoid collision with stdlib::http module
- Parser extended to support positional annotation args (@dns_policy(.doh) syntax)
- DoH uses Cloudflare endpoint via hickory-resolver AsyncResolver
- Fingerprint profiles are data-driven match table for easy extension

Phase 20 decisions:
- OSINT Target types use Value::Struct with provenance arrays for audit trails
- Email targets auto-wrapped in Value::Private (PII protection at type level)
- CT log enumeration uses crt.sh JSON API; failure is non-fatal (falls back to DNS brute)
- DNS brute-force uses ~200 embedded wordlist with std::net::ToSocketAddrs (no extra deps)
- TechStack fingerprinting uses multi-signal confidence scoring (headers + HTML + meta)
- [Phase 20]: Replaced whois-rust with raw TCP WHOIS (simpler, no servers.json)
- [Phase 20]: DNS TXT via Cloudflare DoH JSON API, HIBP k-anonymity count-only, document PII auto-Private wrapping

Phase 21 decisions:
- Parser extended with positional numeric/string/bool annotation arg support (non-breaking)
- DPBudgetPass uses two-phase approach: collect annotations then validate call graph
- Noise primitives use type-based arg detection since interpreter loses named arg info
- Gaussian noise uses Box-Muller with delta=1e-6 for (epsilon,delta)-DP
- Consent and jurisdiction enforcement combined in single ConsentPass
- TypeAlias annotations field added to AST for @jurisdiction support
- EU adequacy table: 17 countries + US conditional (Data Privacy Framework)
- Consent method dispatch priority: before stdlib dispatch in interpreter
- @erasable uses TypeAlias annotation mechanism (consistent with @jurisdiction)
- ErasurePass uses pattern-based detection for IO sinks and purge handlers
- PIA report is testable struct separate from output formatting

Phase 22 decisions:
- Admiralty-to-STIX confidence uses NATO formula: base(A=100..F=0) * multiplier(1=1.0..6=0.0)
- IntelGraph uses immutable update pattern (returns new graph on each mutation)
- uuid crate added for STIX-compliant type--UUID ID generation
- OpsecPass follows two-phase collect+validate pattern; unrestricted callers exempt from checks
- E09xx error code range for opsec violations (E0900=cross-profile call)
- E0950 for Scanner.scan without ScanScope: requires check_expr on let/var values in typeck
- IntelReport confidence = average of all graph node Admiralty scores
- PDF export deferred; Markdown implemented as practical substitute
- CIDR host enumeration capped at /16 to prevent runaway scans
- [Phase 22]: Mock-based API testing pattern: construct Value::Struct results directly, no live API calls in CI

Phase 23 decisions:
- Simulated approach for Tor/WireGuard: avoids arti-client/boringtun dependency trees; ureq SOCKS5 proxy for Tor, state-machine simulation for WireGuard
- ProxyChain routes through last hop only (ureq single-proxy limitation)
- Feature flags tor/wireguard added as empty features, ready for real deps
- [Phase 23]: E10xx error code range for identity pass (E1000=invalid format, E1001=empty trust domain, E1002=missing path)
- [Phase 23]: gRPC simulated via HTTP POST with application/grpc+json; GrpcServer/GrpcClient use global LazyLock registries
- [Phase 23]: TrafficShape padding uses null-byte fill to nearest boundary; Transport obfs4/meek/snowflake simulated without external deps
- [Phase 23]: Snowflake default broker is Tor Project URL; Transport lifecycle: create -> connect -> send/receive -> close with bytes tracking

Phase 24 decisions:
- Provenance uses transparent wrapper pattern: Value::Provenance unwraps for all operations except .provenance()
- Merkle tree is append-only with BLAKE3 hash chain linking (no delete/update for audit integrity)
- Provenance only wraps external-source values (fetch, read_file) to avoid performance overhead
- LineagePass uses best-effort static pattern matching for provenance context detection (W1200)
- AuditLog stores entry hashes separately for efficient Merkle tree recomputation
- [Phase 24]: Ed25519 via rand_core 0.6 OsRng; SLSA in-toto v1; E11xx for sandbox; 34 Linux syscalls validated at compile time

Phase 25 decisions:
- E12xx error code range for constant-time violations (E1200-E1203, W1200)
- Taint analysis tracks secret-typed params through let/var assignments
- Allowlisted crypto methods (verify, hash, encrypt, etc.) treated as constant-time safe
- [Phase 25]: k-anonymity uses greedy generalization with full string suppression; AI Act pass follows sandbox_pass annotation validation pattern
- [Phase 25]: Parser extended for expression annotation args via operator lookahead backtrack
- [Phase 25]: E13xx error codes for contract pass; property test runner with 100 random trials + shrinking

Phase 26 decisions:
- E0112/E0113/E0114 for legal propagation errors (E0109 was taken by browser save ops)
- Legal composition uses union semantics: bases collected, personal_data propagates, shortest retention wins
- .nxi interface files use semicolon-terminated fn signatures (not full Tallow syntax)
- Script runner uses hash-based temp dir naming for caching across runs
- [Phase 26]: ml-dsa 0.0.4 stable (not 0.3 planned); scraper 0.22; lazy HTML re-parse pattern; io_uring sync fallback; TCP/UDP global registry pattern
- [Phase 27]: Coverage tracking uses HashMap<String, u64> in Interpreter (function-level, not line-level)
- [Phase 27]: Lifecycle hooks use name-convention discovery (before_all/after_all/before_each/after_each)
- [Phase 27]: FFI runtime bridge for async instead of LLVM coroutine intrinsics
- [Phase 27]: Stub async runtime (synchronous spawn/await) enables incremental async support
- [Phase 27]: TargetConfig::host() preserves backward compat, 7 target triples with aliases, WASM disables CET hardening
- [Phase 27]: Monomorphization infers concrete types from call-site arguments; dot-separated name mangling (identity.i64)
- [Phase 27]: E04xx error codes for trait validation: E0400=unknown trait, E0401=missing method, E0402=param mismatch
- [Phase 27]: Trait dispatch: inherent methods prioritized over trait methods (Rust-like resolution)
- [Phase 47]: Enum data variants use same pattern as TallowResult: { i64 disc, i64 payload... } via malloc
- [Phase 47]: Map key type tracked at let-binding time from MapLit first entry; strcmp for string keys, icmp for int keys
- [Phase 47]: Stdlib tier 2 stubs print informative messages; crypto.hash uses strlen placeholder; regex.matches uses strstr; parity test is deterministic (no rand/time)
- [Phase 47]: Import system uses single-unit compilation: merged_items Vec<Item> prepends imported ASTs before main program items
- [Phase 47]: Stdlib tier 1 codegen: rand/log/process/url via C FFI (rand/srand, printf, system/_getpid, strstr/memcpy)
- [Phase 47]: 8 array methods (zip/flatten/flat_map/unique/chunk/enumerate/insert/remove) use ptrtoint for nested arrays, O(n^2) unique, realloc+memmove for insert/remove
- [Phase 47]: POSIX regex via regcomp/regexec with 128-byte regex_t buffer; regmatch_t i32 fields for MinGW compat
- [Phase 47]: zlib compress2 level 6 for deflate; uncompress for inflate with caller-specified original length
- [Phase 47]: Return type coercion via current_fn_ret; runtime lib renamed tallow_runtime.lib; Windows MSVC linking needs legacy_stdio_definitions; /Brepro skipped due to MSYS path conversion
- [Phase 28]: ZkPass two-phase pattern: collect @zk annotations then validate bodies; E15xx error codes (E1500-E1503, W1500)
- [Phase 28]: Simulated ZK proofs use BLAKE3 hash of concatenated inputs; ZkCircuit dispatches via __module_ sentinel pattern
- [Phase 28]: Pure builtins (len, math.*) allowlisted in @zk purity checks; ZkProof struct has 6 fields
- [Phase 28]: DhtValue wrapper for Send+Sync-safe global mesh storage; MeshNode registered as module namespace sentinel
- [Phase 28]: Enclave platforms limited to sgx/tdx/sev; capability type via Named prefix matching; E16xx/E17xx error ranges
- [Phase 28]: Encrypted<T> uses Struct wrapper with inner/scheme/key_id; homomorphic arithmetic simulated via extract-compute-rewrap
- [Phase 28]: MpcPass uses E18xx codes; MpcSession immutable-update contribute pattern; threshold/parties validation at compile time
- [Phase 29]: SLH-DSA/FALCON use tag-based verification; FrodoKEM/McEliece use XOR-masked shared secret hint; hybrid KE domain prefix tallow-hybrid-ke-v1
- [Phase 29]: AES-GCM-SIV real via aes-gcm-siv 0.11; XChaCha20-Poly1305 real via existing chacha20poly1305 (24-byte nonce)
- [Phase 29]: AEGIS simulated via AES-GCM (correct API shape); SipHash real via std::hash::SipHasher; Poly1305/KMAC/TupleHash/ParallelHash simulated via domain-separated BLAKE3
- [Phase 29]: HKDF real via hkdf 0.12; AES-KW real via aes-kw 0.2 with KEK-size dispatch (16/24/32 bytes); HSM/Cert/PASETO simulated via BLAKE3
- [Phase 30]: CRA pass follows AiActPass pattern; SPDX namespace uses blake3 hash; static RustSec vuln table for offline PURL matching; CRA class priority (critical>class_ii>class_i>default); dual SBOM format (CycloneDX CRA + SPDX 2.3)
- [Phase 30]: NIS2 BSI TR-02102 table (33 algorithms); triple_des not 3des (DotIdent can't start with digit); W2002 only on encrypt/generate (not decrypt); collect_crypto_inventory static method for audit independence
- [Phase 30]: DORA RTS severity cascading priority (critical>high>medium>low); DoraCitIncident immutable-update set_field (MpcSession pattern); program_mentions_identifier AST walker for Art.19 detection; notification timeline is informational only
- [Phase 31]: @ai_system uses named arg (risk: .high) vs @ai_risk_level positional (.high); W1402 for migration; Art.9 sub-fields independent of HIGH_RISK_REQUIRED_FIELDS
- [Phase 48]: Path dependency (tallow = { path = '../../../' }) instead of Cargo workspace; manual file creation for full control; frameless window; dark-only zinc theme
- [Phase 48]: Mock data fallback in FilePanel via dynamic import try/catch for Tauri bindings
- [Phase 48]: Pinned specta to rc.22 (required by tauri-specta rc.21); manual bindings.ts fallback since specta export only triggers at runtime
- [Phase 48]: TanStack Query hooks wrap bindings.ts for cache invalidation; transfer store separate from app store
- [Phase 48]: StatusBar optional props for backward compat with plan 04 TransferQueue; Zustand persist for settings localStorage; show_menu_on_left_click replaces deprecated API
- [Phase 49]: Section type defined inline in store.ts (plan 01 not yet executed)
- [Phase 49]: Pre-compute OKLCH accent shades via JS instead of var() in OKLCH channels for cross-browser safety
- [Phase 49]: Warm dark violet surfaces (hue 270) not neutral zinc; 24 commands in 3 layers with 7 eliminated (absorbed into behavior)
- [Phase 49]: Native decorations: true replaces frameless window; TransferQueue removed from layout for floating overlay
- [Phase 49]: PointerSensor 8px activation distance prevents DnD from stealing clicks; 4 surface commands (Copy/Sync/Send/Chat) in FilePanel toolbar
- [Phase 49]: Installed motion (framer-motion successor) for spring animation and AnimatePresence in floating overlay

### Roadmap Evolution

- Phase 47 added: Codegen Parity — close 32% gap to 90%+ (loops, methods, imports, stdlib FFI)
- Phase 48 added: Build TallowSync Tauri v2 desktop app
- Phase 49 added: Full TallowSync UI redesign — Ive 2026 philosophy, destinations-not-modes, OKLCH cyan teal, Arc personality, all 24 commands

### Pending Todos

None.

### Blockers/Concerns

- LLVM 18 must be available on build machine for codegen
- Raw socket access (port scanning) may require elevated privileges on Windows
- Tor integration depends on Arti crate maturity
- Some OSINT API integrations require paid API keys (Shodan, VirusTotal)
- Self-hosting (LANG-01) is the most complex single feature in v0.4

Phase 26 decisions:
- Workspace-only roots use synthetic workspace-root/0.0.0 identity for PubGrub resolution
- Path deps without explicit version get wildcard (*) constraint
- HostedRegistry simulates REST API contract without actual HTTP server
- Workspace members get symlinks in tallow_modules/ (not cache-based linking)

Phase 24 decisions:
- BTreeMap for struct_layouts in codegen (deterministic IR emission order)
- CycloneDX 1.6 JSON for SBOM format (industry standard)
- Centralized reproducible clang flags in build_deterministic_clang_args()
- Custom tallow.lock parser in sbom.rs (decoupled from pkg::lockfile)

## Session Continuity

Last session: 2026-03-23T15:16:20.439Z
Stopped at: Completed 49-04-PLAN.md
Resume file: None
