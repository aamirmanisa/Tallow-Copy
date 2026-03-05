# Roadmap: Nixe Programming Language

## Milestones

- **v0.2 Browser Automation + AI Cognitive Architecture** — Phases 1-10 (shipped 2026-03-04)
- **v0.3 Package Ecosystem + Stdlib Runtime** — Phases 11-17 (in progress)

## Phases

<details>
<summary>v0.2 Browser Automation + AI Cognitive Architecture (Phases 1-10) — SHIPPED 2026-03-04</summary>

- [x] Phase 1: Browser Foundation (3/3 plans) — completed 2026-03-03
- [x] Phase 2: Browser Core Interaction (3/3 plans) — completed 2026-03-03
- [x] Phase 3: Browser Stealth & Network (3/3 plans) — completed 2026-03-03
- [x] Phase 4: Browser Sessions, Pools & Advanced (5/5 plans) — completed 2026-03-03
- [x] Phase 5: Browser Codegen & Integration (3/3 plans) — completed 2026-03-04
- [x] Phase 6: Agent Foundation (5/5 plans) — completed 2026-03-04
- [x] Phase 7: Agent Memory & Reasoning (3/3 plans) — completed 2026-03-04
- [x] Phase 8: Agent Replication & Communication (2/2 plans) — completed 2026-03-04
- [x] Phase 9: Agent Intelligence (3/3 plans) — completed 2026-03-04
- [x] Phase 10: Agent Production (3/3 plans) — completed 2026-03-04

**Full details:** `.planning/milestones/v0.2-ROADMAP.md`

</details>

### v0.3 Package Ecosystem + Stdlib Runtime

**Milestone Goal:** Make Nixe a complete, self-contained toolchain with a real package manager, working stdlib runtime, and content-addressed caching -- faster than uv and pnpm.

- [x] **Phase 11: Stdlib Dispatch Infrastructure** - Extract module dispatch system from interpreter monolith (completed 2026-03-04)
- [x] **Phase 12: Core Stdlib Modules** - 8 modules using zero new dependencies (fs, json, time, env, math, rand, log, url) (completed 2026-03-05)
- [x] **Phase 13: Extended Stdlib Modules** - 5 modules requiring new crate dependencies (process, regex, crypto, compress, http) (completed 2026-03-05)
- [x] **Phase 14: Package Manager Core** - Manifest, resolver, lockfile, content-addressed cache, local registry (3/3 plans complete)
- [x] **Phase 15: Package Manager CLI** - User-facing commands (add, remove, update, install) and auto-install on run (2/2 plans complete)
- [x] **Phase 16: Codegen Stdlib** - FFI shim layer so compiled binaries can call stdlib functions (2/2 plans complete)
- [x] **Phase 17: Performance Optimization** - Hit performance targets, binary size audit, polish (2/2 plans complete)

## Phase Details

### Phase 11: Stdlib Dispatch Infrastructure
**Goal**: Stdlib module calls dispatch through a clean routing layer without bloating the interpreter
**Depends on**: Nothing (first phase of v0.3)
**Requirements**: INFRA-01, INFRA-02, INFRA-03, INFRA-04
**Success Criteria** (what must be TRUE):
  1. A Nixe program calling `fs.read_file("test.txt")` routes through `src/stdlib/` dispatch, not a match arm in interp.rs
  2. Each stdlib module has its own Rust file under `src/stdlib/` that compiles independently
  3. Existing programs using flat-namespace builtins (db.open, fetch, KeyPair.generate, browser.launch) still work identically
  4. Privacy pass catches attempts to leak private/secret types through module-qualified stdlib calls (e.g., `fs.write_file(path, secret_value)` is a compile error)
**Plans:** 2/2 plans complete
Plans:
- [x] 11-01-PLAN.md -- Create stdlib dispatch router and 14 skeleton module files
- [x] 11-02-PLAN.md -- Wire interpreter dispatch hook, extend typeck and privacy pass

### Phase 12: Core Stdlib Modules
**Goal**: Users can perform filesystem, JSON, time, environment, math, random, logging, and URL operations using real runtime implementations
**Depends on**: Phase 11
**Requirements**: FS-01, FS-02, FS-03, FS-04, FS-05, FS-06, FS-07, FS-08, FS-09, FS-10, FS-11, FS-12, JSON-01, JSON-02, JSON-03, TIME-01, TIME-02, TIME-03, TIME-04, ENV-01, ENV-02, ENV-03, ENV-04, ENV-05, ENV-06, MATH-01, MATH-02, RAND-01, RAND-02, RAND-03, RAND-04, LOG-01, LOG-02, URL-01, URL-02
**Success Criteria** (what must be TRUE):
  1. A Nixe program can read a file, modify its contents, and write it back -- including creating parent directories and handling Windows backslash paths
  2. A Nixe program can parse a JSON string, access nested fields and array elements, and serialize values back to JSON
  3. A Nixe program can get the current time, sleep for a duration, and format/parse ISO 8601 timestamps
  4. A Nixe program can read/set environment variables, get the working directory, home directory, and command-line arguments
  5. Math functions (sin, cos, sqrt, pow, abs, floor, ceil, round, min, max) and constants (PI, E) return correct values; rand generates cryptographically secure bytes, integers, UUIDs, and tokens; log outputs structured messages with automatic privacy redaction; URL parse/encode/decode work correctly
**Plans:** 5/5 plans complete
Plans:
- [ ] 12-01-PLAN.md -- Implement math stubs (tan, round, log2, log10, tau, infinity, nan) and env stubs (set, all)
- [ ] 12-02-PLAN.md -- Implement rand module (bytes, u64, range, uuid, token) and verify url completeness
- [ ] 12-03-PLAN.md -- Implement time stubs (sleep, parse, format), upgrade time.now to millis, structured log output
- [ ] 12-04-PLAN.md -- Implement json.to_string, verify JSON typed access (field access, array indexing)
- [ ] 12-05-PLAN.md -- Implement fs stubs (read_file, write_file, rename, stat, temp_file), Windows path handling

### Phase 13: Extended Stdlib Modules
**Goal**: Users can run shell commands, use regex, perform real cryptographic operations, compress/decompress data, and serve HTTP
**Depends on**: Phase 12
**Requirements**: PROC-01, PROC-02, PROC-03, PROC-04, REGEX-01, REGEX-02, REGEX-03, REGEX-04, CRYPTO-01, CRYPTO-02, CRYPTO-03, CRYPTO-04, CRYPTO-05, CRYPTO-06, CRYPTO-07, CRYPTO-08, COMP-01, COMP-02, COMP-03, HTTP-01, HTTP-02, HTTP-03, HTTP-04
**Success Criteria** (what must be TRUE):
  1. A Nixe program can run a shell command synchronously (getting stdout/stderr/exit_code) and spawn a background process (with .wait()/.kill()), and agent_task functions without `can_execute` permission are blocked at compile time
  2. A Nixe program can compile a regex, test matches, find first match with position, and replace all matches -- with linear-time guarantees (no ReDoS)
  3. A Nixe program can hash data with BLAKE3, encrypt/decrypt with AES-256-GCM and ChaCha20-Poly1305, hash passwords with Argon2id/bcrypt/scrypt, and generate Ed25519/X25519 keypairs for signing and key exchange
  4. A Nixe program can compress and decompress data using gzip, zstd, and brotli
  5. A Nixe program can make HTTP GET/POST requests with custom headers and timeouts, and can start an HTTP server that routes GET/POST/PUT/DELETE to handler functions
**Plans:** 3/3 plans complete
Plans:
- [x] 13-01-PLAN.md -- Implement process module (exec/spawn/exit) and regex module with real regex crate, add agent can_execute check
- [x] 13-02-PLAN.md -- Implement crypto module (BLAKE3, AES-GCM, ChaCha20, Argon2id, bcrypt, scrypt, Ed25519, X25519)
- [x] 13-03-PLAN.md -- Implement compress module (gzip, zstd, brotli) and HTTP client/server

### Phase 14: Package Manager Core
**Goal**: Nixe has a working dependency resolver, content-addressed cache, and lockfile system
**Depends on**: Phase 13 (needs fs, json, crypto/blake3, compress/zstd)
**Requirements**: PKG-01, PKG-02, PKG-03, PKG-04, PKG-05, PKG-06, PKG-07, PKG-08, PKG-09
**Success Criteria** (what must be TRUE):
  1. A `nixe.toml` with `[dependencies]` using semver constraints (^1.2, ~1.2, =1.2.3, *) is parsed correctly and fed to the resolver
  2. The PubGrub-based resolver produces a conflict-free version set, and when versions are incompatible it prints a human-readable conflict chain explaining why
  3. `nixe.lock` is deterministic (same input = byte-identical output), contains BLAKE3 integrity hashes, and has a lockfile-version field
  4. Each unique package version is stored exactly once in the global cache by content hash, and linked into the project via symlinks (Unix) or junctions (Windows)
  5. Import resolution follows the priority chain: stdlib (highest) -> local src/ -> nixe_modules/ (lowest)
**Plans:** 3/3 plans complete
Plans:
- [x] 14-01-PLAN.md -- Manifest parsing, semver constraints, PubGrub resolver with conflict errors
- [x] 14-02-PLAN.md -- Archive format (.tar.zst), deterministic lockfile, content-addressed cache
- [x] 14-03-PLAN.md -- File-based local registry, import resolution (stdlib > src/ > nixe_modules/)

### Phase 15: Package Manager CLI
**Goal**: Users can manage dependencies through familiar CLI commands and `nixe run` auto-fetches missing deps
**Depends on**: Phase 14
**Requirements**: DX-01, DX-02, DX-03, DX-04, DX-05, DX-06
**Success Criteria** (what must be TRUE):
  1. `nixe add <pkg>` adds a dependency to nixe.toml, resolves the full dependency graph, and updates nixe.lock
  2. `nixe remove <pkg>` removes the dependency from nixe.toml and prunes the lockfile
  3. `nixe update` resolves all dependencies to their latest compatible versions and updates nixe.lock
  4. `nixe install` reproduces the exact dependency tree from nixe.lock (CI-friendly), and `nixe install --offline` works without network when the global cache is populated
  5. `nixe run` automatically installs any missing dependencies before executing the program
**Plans:** 2/2 plans complete
Plans:
- [x] 15-01-PLAN.md -- Core CLI commands: add, remove, update, install with toml_edit formatting preservation
- [x] 15-02-PLAN.md -- Auto-install on nixe run + offline install mode validation

### Phase 16: Codegen Stdlib
**Goal**: Compiled native binaries can call stdlib functions with identical output to the interpreter
**Depends on**: Phase 13 (stdlib API must be stable before designing FFI)
**Requirements**: CODEGEN-01, CODEGEN-02, CODEGEN-03
**Success Criteria** (what must be TRUE):
  1. A compiled binary calling core stdlib functions (math.sin, env.get, time.now, fs.read_file, json.parse) produces the same output as running the same program through the interpreter
  2. The FFI dispatch uses a unified pattern (macro-generated or single dispatch function) -- not per-function boilerplate
  3. All supported stdlib functions in compiled binaries match interpreter output for the same inputs
**Plans:** 2/2 plans complete
Plans:
- [x] 16-01-PLAN.md -- Unified stdlib codegen dispatch + math/env/time C library calls
- [x] 16-02-PLAN.md -- fs module codegen via C stdio + interpreter parity test

### Phase 17: Performance Optimization
**Goal**: Nixe package manager beats uv/pnpm benchmarks and binary stays lean
**Depends on**: Phase 15, Phase 16
**Requirements**: PERF-01, PERF-02, PERF-03, PERF-04
**Success Criteria** (what must be TRUE):
  1. Cold install of 50 dependencies with empty cache completes in under 2 seconds
  2. Warm install of 50 dependencies with populated cache completes in under 100ms
  3. Script startup with stdlib imports (e.g., `import nixe.fs; import nixe.json; import nixe.time`) takes less than 1ms
  4. Release binary with all new dependencies stays under 12MB
**Plans:** 2/2 plans complete
Plans:
- [x] 17-01-PLAN.md -- Binary size audit + startup time benchmark
- [x] 17-02-PLAN.md -- Install benchmark (cold + warm) + hot path optimization

## Progress

| Phase | Milestone | Plans Complete | Status | Completed |
|-------|-----------|----------------|--------|-----------|
| 1. Browser Foundation | v0.2 | 3/3 | Complete | 2026-03-03 |
| 2. Browser Core Interaction | v0.2 | 3/3 | Complete | 2026-03-03 |
| 3. Browser Stealth & Network | v0.2 | 3/3 | Complete | 2026-03-03 |
| 4. Browser Sessions, Pools & Advanced | v0.2 | 5/5 | Complete | 2026-03-03 |
| 5. Browser Codegen & Integration | v0.2 | 3/3 | Complete | 2026-03-04 |
| 6. Agent Foundation | v0.2 | 5/5 | Complete | 2026-03-04 |
| 7. Agent Memory & Reasoning | v0.2 | 3/3 | Complete | 2026-03-04 |
| 8. Agent Replication & Communication | v0.2 | 2/2 | Complete | 2026-03-04 |
| 9. Agent Intelligence | v0.2 | 3/3 | Complete | 2026-03-04 |
| 10. Agent Production | v0.2 | 3/3 | Complete | 2026-03-04 |
| 11. Stdlib Dispatch Infrastructure | v0.3 | 2/2 | Complete | 2026-03-05 |
| 12. Core Stdlib Modules | 5/5 | Complete    | 2026-03-05 | - |
| 13. Extended Stdlib Modules | v0.3 | Complete    | 2026-03-05 | 2026-03-05 |
| 14. Package Manager Core | v0.3 | Complete    | 2026-03-05 | 2026-03-05 |
| 15. Package Manager CLI | v0.3 | Complete    | 2026-03-05 | 2026-03-05 |
| 16. Codegen Stdlib | v0.3 | Complete    | 2026-03-05 | 2026-03-05 |
| 17. Performance Optimization | v0.3 | Complete    | 2026-03-05 | 2026-03-05 |
