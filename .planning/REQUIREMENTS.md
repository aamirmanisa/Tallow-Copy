# Requirements: Nixe v0.3 — Package Ecosystem + Stdlib Runtime

**Defined:** 2026-03-04
**Core Value:** Privacy, legal compliance, and AI safety enforced at compile time — not bolted on after.

## v0.3 Requirements

Requirements for v0.3 release. Each maps to roadmap phases.

### Infrastructure

- [x] **INFRA-01**: Stdlib dispatch system routes module-qualified calls (e.g., `fs.read_file`) to per-module Rust implementations without adding match arms to interp.rs
- [x] **INFRA-02**: Each stdlib module lives in a separate Rust file under `src/stdlib/` with independent compilation
- [x] **INFRA-03**: Existing flat-namespace builtins (db.*, fetch, KeyPair.*, browser.*) continue working through backwards-compatible dispatch
- [x] **INFRA-04**: Privacy pass validates stdlib I/O functions respect privacy type qualifiers (private/secret types cannot leak through fs/http calls)

### Filesystem (nixe.fs)

- [x] **FS-01**: `fs.read_file(path)` reads file contents and returns String
- [x] **FS-02**: `fs.write_file(path, content)` writes String to file, creating parent dirs
- [x] **FS-03**: `fs.exists(path)` returns bool for file/directory existence
- [x] **FS-04**: `fs.is_file(path)` and `fs.is_dir(path)` return correct type checks
- [x] **FS-05**: `fs.mkdir(path)` creates directory including parent directories
- [x] **FS-06**: `fs.list_dir(path)` returns array of entry names in directory
- [x] **FS-07**: `fs.copy(src, dst)` copies file from source to destination
- [x] **FS-08**: `fs.rename(src, dst)` moves/renames file or directory
- [x] **FS-09**: `fs.remove(path)` deletes file or directory (recursive)
- [x] **FS-10**: `fs.stat(path)` returns file metadata (size, modified_at, is_file, is_dir)
- [x] **FS-11**: `fs.temp_file()` creates temporary file and returns path
- [x] **FS-12**: All fs functions work correctly on Windows (backslash paths, case insensitivity, long paths)

### JSON (nixe.json)

- [x] **JSON-01**: `json.parse(str)` parses JSON string into dynamic JsonValue
- [x] **JSON-02**: `json.to_string(value)` serializes any value to JSON string
- [x] **JSON-03**: JsonValue supports field access (`.key`), array indexing (`[i]`), and type coercion

### Time (nixe.time)

- [x] **TIME-01**: `time.now()` returns current UTC timestamp as integer (epoch millis)
- [x] **TIME-02**: `time.sleep(duration)` pauses execution for specified duration
- [x] **TIME-03**: `time.parse(str)` parses ISO 8601 datetime string
- [x] **TIME-04**: `time.format(timestamp, pattern)` formats timestamp to string

### Environment (nixe.env)

- [x] **ENV-01**: `env.get(name)` reads environment variable, returns nil if not set
- [x] **ENV-02**: `env.set(name, value)` sets environment variable for current process
- [x] **ENV-03**: `env.all()` returns all environment variables as Map<String, String>
- [x] **ENV-04**: `env.cwd()` returns current working directory path
- [x] **ENV-05**: `env.home()` returns user home directory path
- [x] **ENV-06**: `env.args()` returns command-line arguments as array of strings

### Math (nixe.math)

- [x] **MATH-01**: Math functions available: sin, cos, tan, sqrt, pow, abs, floor, ceil, round, min, max, log, log2, log10
- [x] **MATH-02**: Math constants available: PI, E, TAU, INFINITY, NAN

### Random (nixe.rand)

- [x] **RAND-01**: `rand.bytes(n)` generates n cryptographically secure random bytes
- [x] **RAND-02**: `rand.u64()` and `rand.range(min, max)` generate random integers
- [x] **RAND-03**: `rand.uuid()` generates UUID v4 string
- [x] **RAND-04**: `rand.token(length)` generates URL-safe base64 token

### Logging (nixe.log)

- [x] **LOG-01**: `log.info(msg)`, `log.warn(msg)`, `log.error(msg)`, `log.debug(msg)` output structured log messages with timestamps
- [x] **LOG-02**: Private types in log format strings are automatically redacted (e.g., Email → "e***@***.com")

### URL (nixe.url)

- [x] **URL-01**: `url.parse(str)` parses URL into components (scheme, host, port, path, query, fragment)
- [x] **URL-02**: `url.encode(str)` / `url.decode(str)` handle percent-encoding

### Process (nixe.process)

- [x] **PROC-01**: `process.exec(cmd, args)` runs command synchronously, returns stdout/stderr/exit_code
- [x] **PROC-02**: `process.spawn(cmd, args)` starts background process, returns handle with .wait()/.kill()
- [x] **PROC-03**: `process.exit(code)` terminates with specified exit code
- [x] **PROC-04**: Agent permission checks enforce `can_execute` for process.exec/spawn calls

### Regex (nixe.regex)

- [x] **REGEX-01**: `regex.new(pattern)` compiles regex pattern (linear-time, no ReDoS)
- [x] **REGEX-02**: `regex.is_match(pattern, text)` tests if pattern matches text
- [x] **REGEX-03**: `regex.find(pattern, text)` returns first match with position
- [x] **REGEX-04**: `regex.replace(pattern, text, replacement)` replaces all matches

### Cryptography (nixe.crypto)

- [x] **CRYPTO-01**: `data.hash(algo: .blake3)` available as fast data integrity hash (default for `data.hash()`)
- [x] **CRYPTO-02**: `data.encrypt(algo: .aes_256_gcm)` / `.decrypt()` for AES-256-GCM symmetric encryption
- [x] **CRYPTO-03**: `data.encrypt(algo: .chacha20_poly)` / `.decrypt()` for ChaCha20-Poly1305 symmetric encryption
- [x] **CRYPTO-04**: `password.hash()` defaults to Argon2id; `password.verify(hash)` verifies constant-time
- [x] **CRYPTO-05**: `password.hash(algo: .bcrypt)` and `.hash(algo: .scrypt)` alternatives available
- [x] **CRYPTO-06**: `KeyPair.generate(algo: .ed25519)` generates Ed25519 signing keypair
- [x] **CRYPTO-07**: `keypair.sign(data)` / `keypair.verify(data, sig)` for digital signatures
- [x] **CRYPTO-08**: `KeyPair.generate(algo: .x25519)` for X25519 key exchange

### Compression (nixe.compress)

- [x] **COMP-01**: `compress.gzip(data)` / `compress.gunzip(data)` for gzip compression/decompression
- [x] **COMP-02**: `compress.zstd(data)` / `compress.unzstd(data)` for Zstandard compression/decompression
- [x] **COMP-03**: `compress.brotli(data)` / `compress.unbrotli(data)` for Brotli compression/decompression

### HTTP (nixe.http)

- [x] **HTTP-01**: `http.get(url)` / `http.post(url, body)` make HTTP requests returning response with status, body, headers
- [x] **HTTP-02**: HTTP client supports custom headers, timeout, and connection pooling
- [x] **HTTP-03**: `http.Server` can bind port, define route handlers, and serve HTTP responses
- [x] **HTTP-04**: HTTP server supports GET/POST/PUT/DELETE method routing

### Package Manager Core

- [x] **PKG-01**: `nixe.toml` manifest supports `[dependencies]` with semver constraints (caret ^, tilde ~, exact =, wildcard *)
- [x] **PKG-02**: PubGrub-based dependency resolver produces conflict-free version sets
- [x] **PKG-03**: `nixe.lock` lockfile has deterministic output, integrity hashes (BLAKE3), and lockfile-version field
- [x] **PKG-04**: Content-addressed global cache stores each unique package version exactly once by content hash
- [x] **PKG-05**: Cache uses symlinks (Unix) or junctions (Windows) to link packages into project `nixe_modules/`
- [x] **PKG-06**: File-based local registry supports package publishing, discovery, and download
- [x] **PKG-07**: Resolution failure produces human-readable conflict chain explaining why versions are incompatible
- [x] **PKG-08**: Import resolution extended: stdlib (highest) → local src/ → nixe_modules/ (lowest priority)
- [x] **PKG-09**: Package .tar.zst archive format with metadata (name, version, nixe.toml, source files)

### Developer Experience

- [x] **DX-01**: `nixe add <pkg>` adds dependency to nixe.toml [dependencies] and resolves
- [x] **DX-02**: `nixe remove <pkg>` removes dependency and prunes lockfile
- [x] **DX-03**: `nixe update` updates all dependencies to latest compatible versions
- [x] **DX-04**: `nixe install` installs all dependencies from lockfile (CI-friendly)
- [x] **DX-05**: `nixe run` auto-installs missing dependencies before execution
- [x] **DX-06**: `nixe install --offline` works without network if global cache is populated

### Codegen Stdlib

- [x] **CODEGEN-01**: Core stdlib functions (math, env, time, fs, json) callable from compiled binaries via FFI shim
- [x] **CODEGEN-02**: Unified FFI dispatch pattern (macro-generated or single dispatch function) prevents per-function boilerplate
- [x] **CODEGEN-03**: Compiled binaries produce identical output to interpreter for all supported stdlib calls

### Performance

- [x] **PERF-01**: Cold install (50 deps, empty cache) completes in <2 seconds
- [x] **PERF-02**: Warm install (50 deps, populated cache) completes in <100ms (Linux symlinks) / <500ms (Windows junctions)
- [x] **PERF-03**: Script startup with stdlib imports remains <1ms
- [x] **PERF-04**: Release binary stays under 12MB with all new dependencies

## v0.4 Requirements (Deferred)

### Package Manager Extended

- **PKG-EXT-01**: Workspace support with shared lockfile and inter-package dependencies
- **PKG-EXT-02**: Hosted package registry server (pkg.nixe-lang.org)
- **PKG-EXT-03**: `@legal` propagation through transitive dependency tree
- **PKG-EXT-04**: Package interface files (.nxi) for cross-package type checking
- **PKG-EXT-05**: Script runner with inline dependency declarations (`nixe run --script`)

### Stdlib Extended

- **STDLIB-EXT-01**: `fs.watch(path)` for filesystem change notification
- **STDLIB-EXT-02**: io_uring backend for async filesystem I/O (Linux)
- **STDLIB-EXT-03**: `html.parse(str)` with CSS selector queries
- **STDLIB-EXT-04**: ML-DSA post-quantum signature generation/verification
- **STDLIB-EXT-05**: `net.listen()` raw TCP/UDP socket server

## Out of Scope

| Feature | Reason |
|---------|--------|
| io_uring/DPDK I/O backends | Linux-only; Windows 11 is primary dev platform. std::fs sufficient for v0.3 |
| Hosted registry server | Ship file-based local registry first; hosted registry is v0.4 infrastructure |
| Workspace support | Requires mature resolver; design nixe.toml format for it but don't implement |
| reqwest HTTP client | Duplicates existing ureq; would add ~20 transitive dependencies |
| axum/actix web framework | Nixe IS the framework; raw hyper gives needed control |
| simd-json/sonic-rs | Platform-restrictive (AVX2); serde_json performance is sufficient |
| Global package installs | Anti-pattern; project-local only |
| Postinstall scripts | Security risk; packages cannot execute arbitrary code on install |
| node_modules-style flat install | Anti-pattern; content-addressed cache is superior |
| Self-hosted compiler | Phase 2 of original roadmap (2028+) |
| GPU/TPU stdlib | Phase 3 of original roadmap (years 2-5) |
| Mobile compilation targets | Phase 3 of original roadmap |

## Traceability

Which phases cover which requirements. Updated during roadmap creation.

| Requirement | Phase | Status |
|-------------|-------|--------|
| INFRA-01 | Phase 11 | Complete |
| INFRA-02 | Phase 11 | Complete |
| INFRA-03 | Phase 11 | Complete |
| INFRA-04 | Phase 11 | Complete |
| FS-01 | Phase 12 | Complete |
| FS-02 | Phase 12 | Complete |
| FS-03 | Phase 12 | Complete |
| FS-04 | Phase 12 | Complete |
| FS-05 | Phase 12 | Complete |
| FS-06 | Phase 12 | Complete |
| FS-07 | Phase 12 | Complete |
| FS-08 | Phase 12 | Complete |
| FS-09 | Phase 12 | Complete |
| FS-10 | Phase 12 | Complete |
| FS-11 | Phase 12 | Complete |
| FS-12 | Phase 12 | Complete |
| JSON-01 | Phase 12 | Complete |
| JSON-02 | Phase 12 | Complete |
| JSON-03 | Phase 12 | Complete |
| TIME-01 | Phase 12 | Complete |
| TIME-02 | Phase 12 | Complete |
| TIME-03 | Phase 12 | Complete |
| TIME-04 | Phase 12 | Complete |
| ENV-01 | Phase 12 | Complete |
| ENV-02 | Phase 12 | Complete |
| ENV-03 | Phase 12 | Complete |
| ENV-04 | Phase 12 | Complete |
| ENV-05 | Phase 12 | Complete |
| ENV-06 | Phase 12 | Complete |
| MATH-01 | Phase 12 | Complete |
| MATH-02 | Phase 12 | Complete |
| RAND-01 | Phase 12 | Complete |
| RAND-02 | Phase 12 | Complete |
| RAND-03 | Phase 12 | Complete |
| RAND-04 | Phase 12 | Complete |
| LOG-01 | Phase 12 | Complete |
| LOG-02 | Phase 12 | Complete |
| URL-01 | Phase 12 | Complete |
| URL-02 | Phase 12 | Complete |
| PROC-01 | Phase 13 | Complete |
| PROC-02 | Phase 13 | Complete |
| PROC-03 | Phase 13 | Complete |
| PROC-04 | Phase 13 | Complete |
| REGEX-01 | Phase 13 | Complete |
| REGEX-02 | Phase 13 | Complete |
| REGEX-03 | Phase 13 | Complete |
| REGEX-04 | Phase 13 | Complete |
| CRYPTO-01 | Phase 13 | Complete |
| CRYPTO-02 | Phase 13 | Complete |
| CRYPTO-03 | Phase 13 | Complete |
| CRYPTO-04 | Phase 13 | Complete |
| CRYPTO-05 | Phase 13 | Complete |
| CRYPTO-06 | Phase 13 | Complete |
| CRYPTO-07 | Phase 13 | Complete |
| CRYPTO-08 | Phase 13 | Complete |
| COMP-01 | Phase 13 | Complete |
| COMP-02 | Phase 13 | Complete |
| COMP-03 | Phase 13 | Complete |
| HTTP-01 | Phase 13 | Complete |
| HTTP-02 | Phase 13 | Complete |
| HTTP-03 | Phase 13 | Complete |
| HTTP-04 | Phase 13 | Complete |
| PKG-01 | Phase 14 | Complete |
| PKG-02 | Phase 14 | Complete |
| PKG-03 | Phase 14 | Complete |
| PKG-04 | Phase 14 | Complete |
| PKG-05 | Phase 14 | Complete |
| PKG-06 | Phase 14 | Complete |
| PKG-07 | Phase 14 | Complete |
| PKG-08 | Phase 14 | Complete |
| PKG-09 | Phase 14 | Complete |
| DX-01 | Phase 15 | Complete |
| DX-02 | Phase 15 | Complete |
| DX-03 | Phase 15 | Complete |
| DX-04 | Phase 15 | Complete |
| DX-05 | Phase 15 | Complete |
| DX-06 | Phase 15 | Complete |
| CODEGEN-01 | Phase 16 | Complete |
| CODEGEN-02 | Phase 16 | Complete |
| CODEGEN-03 | Phase 16 | Complete |
| PERF-01 | Phase 17 | Complete |
| PERF-02 | Phase 17 | Complete |
| PERF-03 | Phase 17 | Complete |
| PERF-04 | Phase 17 | Complete |

**Coverage:**
- v0.3 requirements: 84 total
- Mapped to phases: 84
- Unmapped: 0

---
*Requirements defined: 2026-03-04*
*Last updated: 2026-03-04 — traceability complete, all 84 requirements mapped*
