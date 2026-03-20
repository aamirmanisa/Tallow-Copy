# Project Research Summary

**Project:** Tallow v0.3 -- Package Ecosystem + Stdlib Runtime
**Domain:** Programming language toolchain (package manager + standard library runtime)
**Researched:** 2026-03-04
**Confidence:** HIGH

## Executive Summary

Tallow v0.3 transforms the compiler from a language tool into a complete, self-contained toolchain. The milestone has two interlocked deliverables: a content-addressed package manager (targeting sub-2s cold install, sub-100ms warm install) and a working stdlib runtime (~15 modules executing real code, not stubs). These are not independent -- the package manager depends on working fs, json, crypto, and env modules, which means the stdlib runtime must ship first. The recommended approach is to build stdlib modules bottom-up, wire them through a new dispatch system that avoids bloating the 22,649-line interpreter, then layer the package manager on top.

The stack is well-understood: 27 new Rust crate dependencies are needed, all cross-platform (Windows + Linux + macOS), with no speculative choices. The most critical additions are `pubgrub` (dependency resolution), `blake3` (content-addressed hashing), `hyper` (HTTP server), and the RustCrypto suite (argon2, aes-gcm, ed25519-dalek, ml-dsa) to fulfill the spec's cryptography promises. Notably, io_uring is explicitly deferred -- Windows 11 is the primary dev platform, so the stdlib uses `std::fs` and `tokio::fs` for now. The existing dependency base (ureq, serde_json, chrono, rusqlite, ml-kem, tokio) covers roughly half the stdlib needs already.

The dominant risk is architectural: the interpreter monolith. Adding ~120 stdlib functions as match arms in `interp.rs` would push the file past 30K lines, tank compile times, and make the codebase unmaintainable. The research unanimously recommends extracting a `src/stdlib/` dispatch layer as the FIRST action -- before any stdlib function is implemented. Secondary risks include privacy type leakage through stdlib boundaries (fs.read_file returns unqualified String, bypassing privacy enforcement), content-addressed cache corruption from non-atomic writes (especially on Windows with file locking), and lockfile format decisions that can't accommodate future workspace support. All are preventable with upfront design.

## Key Findings

### Recommended Stack

27 new direct dependencies, increasing the total from 24 to 51. Estimated binary size impact: +1-2MB (from 7.8MB to ~9-10MB). All crates are cross-platform and version-verified against crates.io.

**Core technologies:**
- `pubgrub` 0.3.0: Dependency version resolution -- state-of-the-art SAT-based solver with human-readable conflict messages (used by Dart/pub, uv)
- `blake3` 1.8.3: Content-addressed hashing -- 14x faster than SHA-256, hardware-accelerated, dual-purpose (cache keys + `data.hash()` in Tallow code)
- `semver` 1.0.27: SemVer parsing and range matching -- Cargo's own semver flavor, de facto Rust standard
- `hyper` 1.8.1 + `hyper-util` + `http-body-util`: HTTP server for `tallow.http.Server` -- raw HTTP loop, Tallow runtime dispatches to Tallow-defined handlers (no framework abstraction)
- `toml` 1.0.3 + `toml_edit` 0.25.3: Manifest parsing (read with `toml`, format-preserving edits with `toml_edit` for `tallow add/remove`)
- `argon2` 0.5.3, `aes-gcm` 0.10.3, `chacha20poly1305` 0.10.1: Crypto primitives fulfilling the spec (stable releases, not RCs)
- `ed25519-dalek` 2.2.0, `x25519-dalek` 2.0.1, `ml-dsa` 0.0.4: Classical + PQC signing/key-exchange
- `tar` 0.4.44 + `zstd` 0.13.3: Package archive format (.tar.zst -- 3-5x faster decompression than .tar.gz)
- `petgraph` 0.8.3: Dependency graph traversal, topological sort, cycle detection
- `regex` 1.12.3: `tallow.regex` module -- linear-time matching, no ReDoS

**Explicitly NOT adding:**
- `io-uring`/`tokio-uring`: Linux-only, Windows is primary dev platform. Deferred to v0.4+.
- `reqwest`: Duplicates existing `ureq`. Would add ~20 transitive deps.
- `axum`/`actix-web`: Tallow IS the web framework. These add unwanted abstraction.
- `simd-json`/`sonic-rs`: Platform-restrictive (AVX2). serde_json is fast enough.

### Expected Features

**Must have (table stakes) -- Package Manager:**
- `tallow add/remove/update/install` CLI commands
- Lockfile (`tallow.lock`) with integrity hashes, deterministic serialization
- Semver resolution with caret (`^`) and tilde (`~`) ranges
- Content-addressed global cache (one copy per unique version, shared across projects)
- Offline support (work without network if cache is populated)
- `tallow run` auto-installs missing dependencies
- Error messages showing full conflict chain on resolution failure

**Must have (table stakes) -- Stdlib Runtime:**
- fs: read_file, write_file, exists, is_file, is_dir, mkdir, list_dir, copy, rename, stat, temp_file
- json: parse, to_json, dynamic JsonValue
- time: now (UTC), sleep, parse_iso, format
- env: get, set, all, cwd, home, args
- process: exec, spawn, wait, kill, exit
- math: sin, cos, sqrt, pow, abs, floor, ceil, round, min, max
- rand: bytes, u64, range, uuid
- log: info, warn, error, debug (with automatic privacy redaction)
- url: parse, encode, decode
- http.Client: GET/POST with connection pooling
- regex: compile, is_match, find, replace

**Should have (differentiators):**
- Content-addressed global cache with hardlinks/symlinks (pnpm model, 50-80% disk savings)
- Sub-2s cold install, sub-100ms warm install (beat uv and pnpm)
- http.Server (embedded HTTP server -- Go's `net/http` proved this is killer DX)
- crypto: BLAKE3 hash, AES-256-GCM/ChaCha20 encrypt/decrypt, Argon2id password hashing
- compress: gzip, zstd, brotli
- Privacy-aware logging (auto-redact private types in format strings)
- `@legal` propagation awareness through dependency tree

**Defer to v0.4+:**
- Workspace support (needs mature resolver; but design tallow.toml format to not block it)
- ML-DSA post-quantum signatures (signing can wait, encryption is higher priority)
- fs.watch (file watching, not core to v0.3)
- io_uring async I/O (Linux-specific optimization)
- HTML parsing with CSS selectors (complex, can be a package)
- Hosted registry server (pkg.tallow-lang.org) -- ship file-based + HTTP client only

### Architecture Approach

The architecture introduces two new module trees: `src/pkg/` (package manager) and `src/stdlib/` (stdlib runtime implementations). The stdlib uses a module-scoped dispatch pattern where each module (fs, time, json, etc.) has its own `dispatch()` function, and a central router in `src/stdlib/mod.rs` maps module names to handlers. This keeps the interpreter's existing match statement untouched while enabling ~120 new stdlib functions across ~15 modules. For compiled binaries, each stdlib function gets a corresponding `extern "C"` FFI wrapper in `src/runtime/`, called via LLVM IR. Import resolution gains a third tier: stdlib (highest priority) -> local src/ -> tallow_modules/ (package dependencies).

**Major components:**
1. `src/stdlib/mod.rs` + per-module files -- Dispatch table routing module-qualified calls (e.g., `fs.read_file`) to Rust implementations. Each module is <300 lines, independently testable.
2. `src/pkg/resolver.rs` -- Dependency resolution using PubGrub algorithm. Accepts root manifest + optional lockfile, outputs resolved set of (name, version, hash) tuples.
3. `src/pkg/cache.rs` -- Content-addressed global cache at `dirs::cache_dir()/tallow/`. Stores packages by SHA-256 hash, creates symlinks (Unix) or junctions (Windows) into project `tallow_modules/`.
4. `src/pkg/manifest.rs` -- Parse/edit `tallow.toml` [dependencies] section. Uses `toml` for reading, `toml_edit` for format-preserving writes.
5. `src/pkg/lockfile.rs` -- Deterministic lockfile with version field, integrity hashes, sorted entries for minimal git diffs.
6. `src/runtime/` extensions -- FFI shim layer for compiled binaries, using either macro-generated wrappers or a unified `tallow_stdlib_call()` dispatch function.

### Critical Pitfalls

1. **Interpreter monolith collapse** -- The 22,649-line interp.rs cannot absorb ~120 stdlib functions as match arms. Extract `src/stdlib/` dispatch layer BEFORE implementing any stdlib functions. This is infrastructure, not optional.

2. **Privacy types leaking through stdlib boundaries** -- `fs.read_file()` returns unqualified `String`, silently bypassing privacy enforcement. Design the privacy boundary (e.g., `fs.read_private()`, or require `@legal` on callers processing personal data) before implementing stdlib I/O functions.

3. **Content-addressed cache corruption** -- Parallel `tallow install` processes can write partial tarballs. Use write-to-temp-then-rename pattern. On Windows, use `MoveFileExW` for atomic rename. Verify integrity hash after write.

4. **Cross-platform path handling** -- Windows primary dev platform means every fs function must handle `\` vs `/`, case insensitivity, reserved names (CON, PRN, AUX), file locking, and 260-char path limits. Use `std::path::Path` everywhere, never raw string concatenation.

5. **FFI boundary explosion** -- ~120 stdlib functions each needing ~30-40 lines of FFI boilerplate (extern "C" wrapper + CString marshaling + error handling + LLVM IR declare + call emission). Build a macro-based generation system or unified `tallow_stdlib_call()` dispatch before implementing individual FFI wrappers.

6. **Lockfile format that can't evolve** -- Include `lockfile-version` field from day one. Over-design fields: integrity hash, source URL, platform markers, feature flags. Design for workspace support even if not implementing it yet.

7. **Agent permission bypass via stdlib** -- `process.exec()` called through stdlib dispatch may not trigger agent_pass permission checks. Map every stdlib function to its required agent permissions and verify at both compile-time and runtime.

## Implications for Roadmap

Based on research, the milestone should be structured in 7 phases with strict dependency ordering. The package manager CANNOT be built until core stdlib modules exist (fs, json, env are prerequisites). The stdlib dispatcher MUST be extracted before any stdlib implementation begins.

### Phase 1: Stdlib Dispatch Infrastructure
**Rationale:** Every subsequent phase depends on the ability to add stdlib functions without bloating interp.rs. This is the foundation -- 1-2 days of architectural work that prevents the #1 critical pitfall.
**Delivers:** `src/stdlib/mod.rs` dispatch table, module skeleton for all 15 stdlib modules, integration hook in interp.rs (`call_function` and `call_method`), backwards compatibility with existing flat-namespace builtins (read_file, write_file, fetch, db.*).
**Addresses:** Pitfall #1 (interpreter monolith), Architecture Pattern #1 (module-scoped dispatch)
**Avoids:** Interpreter growing past 25K lines

### Phase 2: Core Stdlib Modules (Zero New Dependencies)
**Rationale:** These modules use only existing Rust std or already-present crate dependencies. Quick wins that exercise the dispatch system and provide foundations the package manager needs.
**Delivers:** 8 working stdlib modules: math, env, time, fs, json, url, log, rand
**Addresses:** All "table stakes" stdlib features that use existing deps. fs/json/env are direct prerequisites for the package manager.
**Uses:** `std::fs`, `std::env`, `std::time`, `std::process`, `chrono`, `serde_json`, `url`, `rand`, `dirs`, `sha2`, `base64`
**Avoids:** Pitfall #5 (cross-platform paths -- test on Windows from day one), Pitfall #17 (timezone -- use UTC), Pitfall #15 (JSON double-parsing -- use serde_json::Value)

### Phase 3: Extended Stdlib Modules (New Dependencies Required)
**Rationale:** These modules need new crate dependencies. Separate from Phase 2 to keep the dependency addition deliberate and measurable.
**Delivers:** 5 additional modules: process, regex, crypto (extended), compress, http.Server
**Uses:** `regex`, `argon2`, `aes-gcm`, `chacha20poly1305`, `ed25519-dalek`, `x25519-dalek`, `ml-dsa`, `sha3`, `bcrypt`, `scrypt`, `uuid`, `flate2`, `zstd`, `brotli`, `hyper`, `hyper-util`, `http-body-util`, `tokio-rustls`
**Addresses:** Differentiator features (embedded HTTP server, full crypto suite, compression)
**Avoids:** Pitfall #11 (process exec security -- wire agent permissions), Pitfall #12 (HTTP without connection pooling -- use ureq::Agent), Pitfall #10 (binary size -- audit with cargo bloat)

### Phase 4: Package Manager Core
**Rationale:** With stdlib modules working (especially fs, json, env, crypto for hashing), the package manager can be built using them. The resolver and cache are the two hardest components and should be built together since they're tightly coupled.
**Delivers:** tallow.toml manifest parsing, PubGrub-based dependency resolution, content-addressed global cache, lockfile read/write, local filesystem registry
**Uses:** `semver`, `pubgrub`, `blake3`, `toml`, `toml_edit`, `tar`, `zstd`, `tempfile`, `filetime`, `petgraph`, `globset`
**Addresses:** All package manager table stakes features
**Avoids:** Pitfall #2 (exponential resolution -- use PubGrub), Pitfall #3 (lockfile evolution -- version field + over-design), Pitfall #7 (cache corruption -- atomic writes), Pitfall #13 (cache paths -- use dirs crate), Pitfall #14 (workspace support -- design tallow.toml format for it)

### Phase 5: Package Manager CLI Integration
**Rationale:** Wire the package manager internals to user-facing CLI commands. Separate from Phase 4 because the core logic should be independently testable before CLI integration.
**Delivers:** `tallow add`, `tallow remove`, `tallow update`, `tallow install` commands. Enhanced import resolution for `tallow_modules/`. `tallow run` auto-installs missing deps.
**Addresses:** User-facing package manager commands, `tallow run` auto-dependency fetch
**Avoids:** Pitfall #18 (add without version constraint -- default to caret semantics)

### Phase 6: Codegen Stdlib (Compiled Binaries)
**Rationale:** The interpreter ships stdlib first (simpler, no FFI). Codegen follows with FFI wrappers once the API is stable. This avoids designing FFI signatures that later change.
**Delivers:** FFI wrappers in `src/runtime/` for core stdlib modules (fs, time, env, json, math), LLVM IR declarations and call emission in codegen.rs, compiled binaries that use stdlib functions
**Addresses:** Dual-path stdlib (interpreter + codegen), Architecture Pattern #4
**Avoids:** Pitfall #6 (FFI explosion -- use unified dispatch or macro generation)

### Phase 7: Performance Optimization + Polish
**Rationale:** Once everything works, optimize for the performance targets. Measure before optimizing.
**Delivers:** Sub-2s cold install, sub-100ms warm install, <1ms script startup verification. Binary size audit. Connection pooling verification. Cache GC command.
**Addresses:** Performance differentiators (beat uv cold install, beat pnpm warm install)

### Phase Ordering Rationale

- **Phase 1 before everything:** The dispatcher is load-bearing infrastructure. Every other phase depends on being able to add stdlib functions cleanly. Skipping this guarantees Pitfall #1.
- **Phase 2 before Phase 3:** Zero-new-dep modules first validates the dispatch system without complicating the build. fs/json/env from Phase 2 are direct prerequisites for the package manager in Phase 4.
- **Phase 3 before Phase 4:** The package manager uses crypto hashing (BLAKE3 from Phase 3) and compression (zstd from Phase 3) for content-addressed storage and .tar.zst extraction.
- **Phase 4 before Phase 5:** Core package manager logic must be independently testable before wiring to CLI. Unit tests with fixture packages validate resolution without needing CLI integration.
- **Phase 6 after Phases 2-3:** FFI signatures should be designed after the stdlib API stabilizes in the interpreter. Designing FFI first risks rework when APIs change during interpreter development.
- **Phase 7 last:** Premature optimization wastes effort. Measure actual performance after everything works, then optimize the bottlenecks.

### Research Flags

Phases likely needing deeper research during planning:
- **Phase 4 (Package Manager Core):** PubGrub integration API has changed significantly in 0.3.0. Need to verify exact trait implementations required for Tallow's package model. The lockfile format design needs careful specification before implementation.
- **Phase 6 (Codegen Stdlib):** The FFI dispatch pattern (macro-based vs unified function) needs prototyping. The current runtime/ pattern (fetch.rs, browser.rs) is a reference but may not scale. Research the macro approach before committing.

Phases with standard patterns (skip deep research):
- **Phase 1 (Dispatch Infrastructure):** Straightforward Rust module extraction. The architecture doc provides complete code patterns.
- **Phase 2 (Core Stdlib):** All implementations are thin wrappers around Rust std or existing crates. Well-documented APIs.
- **Phase 5 (CLI Integration):** clap subcommand addition is routine. Import resolution extension follows established patterns.
- **Phase 7 (Performance):** Benchmarking and profiling are standard practice. No novel techniques needed.

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | HIGH | All 27 crate versions verified against crates.io. Explicit stable vs RC choices. Integration points with existing deps mapped. |
| Features | MEDIUM | Feature taxonomy is solid (table stakes vs differentiators well-separated). Performance targets (sub-2s cold, sub-100ms warm) are based on training-data benchmarks of uv/pnpm -- actual Tallow performance will depend on implementation quality. |
| Architecture | HIGH | Based on direct analysis of the existing 63,715-LOC codebase. Dispatch pattern, cache layout, import resolution, and CLI extensions all have concrete code-level designs. |
| Pitfalls | HIGH | 18 pitfalls identified, 7 critical. Cross-referenced with actual codebase hotspots (interp.rs line counts, codegen.rs FFI patterns). Integration risk matrix identifies compound risks. |

**Overall confidence:** HIGH

### Gaps to Address

- **Registry protocol specification:** The research covers the client side but does not define the registry API schema (endpoints, response format, authentication). For v0.3 with file-based registry this is fine, but the HTTP registry client needs a protocol spec before v0.4.
- **Privacy boundary for stdlib I/O:** Pitfall #4 identifies the problem but the three proposed solutions (generic return type, separate `read_private()`, require `@legal` on callers) need a design decision. This should be resolved in Phase 2 planning before implementing fs/http modules.
- **Windows junction permissions:** Content-addressed cache uses symlinks (Unix) or junctions (Windows). Windows junctions work without admin privileges for directories, but the `junction` crate may need to be added as a dependency. Verify during Phase 4 implementation.
- **Package import semantics:** How do imported package functions interact with the type checker, privacy pass, and legal pass? The architecture describes file-level import resolution but doesn't specify how type information flows from packages. This needs resolution during Phase 4-5 planning.
- **Binary size budget:** Estimated +1-2MB from new deps but not measured. Set a hard limit (suggest 12MB) and track per-phase. First measurement should happen after Phase 3 when all new crates are added.

## Sources

### Primary (HIGH confidence)
- Tallow codebase analysis: 22 source files, 63,715 LOC (interp.rs 22,649 lines, codegen.rs 11,232 lines, main.rs 1,996 lines)
- crates.io API (verified 2026-03-04): All 27 new dependency versions confirmed
- Existing Cargo.toml: 24 current deps analyzed for overlap and compatibility
- Stdlib stubs (stdlib/*.tl): 23 API stub files reviewed for required implementations

### Secondary (MEDIUM confidence)
- Cargo architecture: content-addressed registry, lockfile format v1-v4, workspace support
- pnpm architecture: content-addressed store with hardlinks, disk savings data (50-80%)
- uv architecture: Rust-based package manager, PubGrub resolver, parallel resolution, cold/warm install benchmarks
- Go modules: Minimum Version Selection algorithm, go.sum format

### Tertiary (LOW confidence)
- Performance targets: Sub-2s cold install, sub-100ms warm install -- based on uv/pnpm benchmarks from training data. Actual Tallow performance untested.
- Binary size impact: Estimated +1-2MB, not measured. Requires actual build to validate.

---
*Research completed: 2026-03-04*
*Ready for roadmap: yes*
