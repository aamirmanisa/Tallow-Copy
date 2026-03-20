# Technology Stack Additions for v0.3

**Project:** Tallow v0.3 -- Package Ecosystem + Stdlib Runtime
**Researched:** 2026-03-04
**Scope:** NEW dependencies only. Existing stack (clap, ureq, sha2, hmac, base64, rand, tower-lsp, tokio, serde_json, serde, rusqlite, ml-kem, tokio-tungstenite, futures-util, zip, dirs, texting_robots, url, chrono, png, sha1, ctrlc) is validated and not re-evaluated.

---

## Recommended Stack Additions

### Package Management

| Technology | Version | Purpose | Why |
|------------|---------|---------|-----|
| `semver` | 1.0.27 | SemVer parsing, comparison, range matching | De facto Rust standard for version handling (65M+ downloads). Cargo's own semver flavor. Needed for dependency constraints, lockfile version pinning, and compatibility checks. |
| `pubgrub` | 0.3.0 | Dependency version resolution algorithm | PubGrub is the state of the art for version solving (used by Dart/pub, uv via fork). 0.3.0 shipped Feb 2025 with major API improvements. Produces human-readable conflict explanations. Alternative `astral-pubgrub` (0.3.3) is uv's fork -- use upstream since Tallow's registry is simpler than PyPI. |
| `blake3` | 1.8.3 | Content-addressed hashing for global cache | BLAKE3 is 14x faster than SHA-256, hardware-accelerated (AVX2/AVX-512/NEON/WASM SIMD). Content-addressed cache keys = `blake3(package_bytes)`. Already used by uv, Bun, turbo. The `sha2` crate (already in deps) is too slow for hashing thousands of package tarballs. |
| `toml` | 1.0.3 | Parse `tallow.toml` project manifests | Serde-based TOML parser. Tallow already uses serde, so this plugs in directly. Use `toml` (not `toml_edit`) for reading manifests -- simpler API. |
| `toml_edit` | 0.25.3 | Format-preserving TOML editing | Needed for `tallow add`/`tallow remove` -- must modify `tallow.toml` without destroying comments or formatting. `toml` crate cannot do format-preserving edits. Both crates can coexist (read with `toml`, edit with `toml_edit`). |
| `tar` | 0.4.44 | Package archive extraction | Standard Rust tar archive handling. Packages distributed as `.tar.zst` (zstd-compressed tarballs). Already battle-tested (41M downloads). Works with the `flate2`/`zstd` crates for decompression. |
| `tempfile` | 3.26.0 | Atomic file writes during install | Needed for crash-safe package installation: write to temp, rename into place. Also backs `tallow.fs.temp_file()` in stdlib. Handles cross-platform temp dir discovery. |
| `filetime` | 0.2.27 | Preserve file timestamps in cache | When extracting packages from cache, preserve original mtimes. Needed for correct incremental compilation detection. |
| `globset` | 0.4.18 | Workspace package discovery | Match glob patterns in `[workspace]` section of `tallow.toml` (e.g., `packages = ["crates/*"]`). BurntSushi's globset is the gold standard. |
| `petgraph` | 0.8.3 | Dependency graph traversal and cycle detection | Dependency trees need topological sort for build order, cycle detection for validation, and graph analysis for conflict resolution. petgraph is the canonical Rust graph library. |

### Stdlib Runtime -- Filesystem

| Technology | Version | Purpose | Why |
|------------|---------|---------|-----|
| `memmap2` | 0.9.10 | Memory-mapped file I/O | Needed for large file reads (package tarballs, source files). Zero-copy when possible. Used by ripgrep, BLAKE3. Cross-platform (Windows + Linux + macOS). |
| `walkdir` | 2.5.0 | Recursive directory traversal | Backs `tallow.fs.list_dir()` recursive mode and workspace discovery. Handles symlinks correctly, provides depth control. |

**NOT adding `io-uring` (0.7.11) or `tokio-uring` (0.5.0):**
io_uring is Linux-only and Tallow's primary dev platform is Windows 11. The spec mentions io_uring as a target backend, but for v0.3 the stdlib `fs` module should use `std::fs` (sync, already working in interpreter) and `tokio::fs` (async). io_uring optimization is a v0.4+ concern when Linux becomes primary target. The interpreter already implements `read_file`, `write_file`, `mkdir`, `list_dir`, `copy`, `remove` via `std::fs` -- extend, don't replace.

**NOT adding `notify` (8.2.0):**
Filesystem watching (`fs.watch()`) is not in the v0.3 stdlib spec. Defer to v0.4 if needed for dev server hot-reload.

### Stdlib Runtime -- HTTP Client/Server

| Technology | Version | Purpose | Why |
|------------|---------|---------|-----|
| `hyper` | 1.8.1 | HTTP/1.1 + HTTP/2 server runtime | Tallow spec defines `http.Server` with route handlers. hyper 1.x is the foundational Rust HTTP library (537M downloads). Using hyper directly (not axum/warp) because Tallow routes are declared in Tallow syntax -- we need low-level control, not a Rust framework's routing. |
| `hyper-util` | 0.1.20 | hyper convenience utilities | Required companion to hyper 1.x for connection handling, server auto-configuration, graceful shutdown. Split from hyper core in 1.0. |
| `http-body-util` | 0.1.3 | HTTP body type utilities | Required for hyper 1.x body handling. Provides `Full<Bytes>`, `Empty<Bytes>`, and body collection utilities. |
| `tokio-rustls` | 0.26.4 | TLS for HTTP server | Needed for HTTPS server mode. Uses rustls (pure Rust TLS) -- no OpenSSL dependency. Supports TLS 1.3. Integrates with tokio (already in deps). |

**NOT adding `reqwest` (0.13.2):**
Already have `ureq` 3.x for HTTP client with socks-proxy and JSON support. ureq is sync-first (matches interpreter execution model), lighter weight, and already battle-tested in Tallow's `fetch()` implementation. Adding reqwest would duplicate functionality and add ~20 transitive deps. For the `tallow.http.Client` stdlib, ureq is sufficient. If async HTTP client is needed later, add reqwest then.

**NOT adding `axum` or `actix-web`:**
These are Rust web frameworks with their own routing, middleware, and handler systems. Tallow's `http.Server` defines routes in Tallow syntax (`server.get("/") { req -> ... }`) -- the Tallow interpreter/codegen IS the framework. hyper provides the raw HTTP server loop; Tallow's runtime dispatches to Tallow-defined handlers.

### Stdlib Runtime -- Cryptography

| Technology | Version | Purpose | Why |
|------------|---------|---------|-----|
| `blake3` | 1.8.3 | Data integrity hashing (`.hash()` default) | Tallow spec: BLAKE3 is default for data integrity. Already listed for package management. Dual-purpose: content-addressed cache + `data.hash()` in Tallow code. |
| `argon2` | 0.5.3 (stable) | Password hashing (`.hash()` for Password type) | Tallow spec: Argon2id is default for passwords. Use latest stable (0.5.3), NOT the 0.6.0-rc.7 release candidate. RustCrypto ecosystem, compatible with existing `sha2`/`hmac` deps. |
| `aes-gcm` | 0.10.3 (stable) | AES-256-GCM symmetric encryption | Tallow spec: `data.encrypt(algo: .aes_256_gcm)` classical encryption. Use stable 0.10.3, NOT 0.11.0-rc.3. RustCrypto ecosystem. |
| `chacha20poly1305` | 0.10.1 (stable) | ChaCha20-Poly1305 encryption | Tallow spec: `data.encrypt(algo: .chacha20_poly)`. Alternative classical cipher. Use stable 0.10.1. RustCrypto. |
| `ed25519-dalek` | 2.2.0 (stable) | Ed25519 signing | Tallow spec: `KeyPair.generate(algo: .ed25519)` classical signing. Use stable 2.2.0. Well-audited. |
| `x25519-dalek` | 2.0.1 (stable) | X25519 key exchange | Tallow spec: `KeyPair.generate(algo: .x25519)` classical KE. Hybrid mode (X25519 + ML-KEM). Use stable 2.0.1. |
| `ml-dsa` | 0.0.4 (stable) | ML-DSA post-quantum signatures | Tallow spec: `keypair.sign(data)` with ML-DSA default. FIPS 204. Use stable 0.0.4 -- the 0.1.0-rc.7 is not yet released. RustCrypto. |
| `sha3` | 0.10.8 (stable) | SHA-3 hashing | Tallow spec: `data.hash(algo: .sha3_256)`. Use stable 0.10.8. RustCrypto, compatible with existing digest ecosystem. |
| `bcrypt` | 0.19.0 | bcrypt password hashing | Tallow spec: `password.hash(algo: .bcrypt)` legacy compat. Latest stable. |
| `scrypt` | 0.11.0 (stable) | scrypt password hashing | Tallow spec: `password.hash(algo: .scrypt)` memory-hard alt. Use stable 0.11.0. |
| `uuid` | 1.21.0 | UUID generation | Tallow spec: `Random.uuid()` returns UUIDv4. uuid crate with `v4` + `fast-rng` features. |

**NOT adding separate CSPRNG crate:**
`rand` 0.9 (already in deps) provides `OsRng` which is CSPRNG. `Random.bytes(32)` is just `rand::Rng::fill()`. No additional crate needed.

### Stdlib Runtime -- JSON

**NOT adding `simd-json` (0.17.0) or `sonic-rs` (0.5.7):**
`serde_json` 1.x is already a dependency and is the universal Rust JSON crate. For the Tallow stdlib `json.parse()` and `json.to_json()`, serde_json is more than fast enough. simd-json requires Rust 1.88+ and AVX2, adding platform restrictions. sonic-rs has similar SIMD requirements. The interpreter already uses serde_json for `to_json`/`from_json`/`parse_json` -- extending these to the full stdlib API is straightforward. If JSON parsing becomes a bottleneck in compiled Tallow programs (unlikely -- network I/O dominates), SIMD JSON can be added as an optional backend later.

### Stdlib Runtime -- Compression

| Technology | Version | Purpose | Why |
|------------|---------|---------|-----|
| `flate2` | 1.1.9 | gzip/deflate compression | Backs `tallow.compress.gzip()`/`gunzip()`. Standard Rust gzip. Also needed for HTTP gzip content-encoding in server. Uses miniz_oxide (pure Rust) by default. |
| `zstd` | 0.13.3 | Zstandard compression | Backs `tallow.compress.zstd()`. Also used for package archive format (`.tar.zst`). Zstd chosen over gzip for packages because 3-5x faster decompression at similar ratios. |
| `brotli` | 8.0.2 | Brotli compression | Backs `tallow.compress.brotli()`. Also useful for HTTP content-encoding. Pure Rust, no external C deps. |

### Stdlib Runtime -- Regular Expressions

| Technology | Version | Purpose | Why |
|------------|---------|---------|-----|
| `regex` | 1.12.3 | Regular expression engine | Backs `tallow.regex.compile()` and all `Regex` methods. BurntSushi's regex crate is the gold standard -- guaranteed linear-time matching (no ReDoS). Already transitive dep via other crates but not directly used. |

### Stdlib Runtime -- Process Management

**NOT adding new crates.** Process management (`tallow.process.exec()`, `spawn()`, `kill()`) uses `std::process::Command` and `std::process::Child` which are in Rust's stdlib. The interpreter already has basic process module detection. Full implementation is pure Rust std usage:
- `exec()` -> `Command::new(cmd).args(args).output()`
- `spawn()` -> `Command::new(cmd).args(args).spawn()`
- `kill()` -> `child.kill()`
- `pid()` -> `std::process::id()`
- `exit()` -> `std::process::exit(code)`

**NOT adding `nix` (0.31.2) or `signal-hook` (0.4.3):**
These are Unix-specific. Tallow's primary dev platform is Windows 11. `ctrlc` (already in deps) handles graceful shutdown signals cross-platform. Unix-specific process control (signals, ptrace) is deferred to v0.4 when Linux-first features land.

### Stdlib Runtime -- Environment and Time

**NOT adding new crates.** Both modules use Rust stdlib:
- `tallow.env.*` -> `std::env::var()`, `std::env::set_var()`, `std::env::vars()`, `std::env::current_dir()`, `std::env::args()`
- `tallow.time.*` -> `std::time::SystemTime`, `std::time::Instant`, `std::time::Duration`
- `chrono` (already in deps) handles ISO 8601 formatting, timezone conversion, and `now()` -> `Utc::now()`
- `dirs` (already in deps) handles `env.home()`, `env.temp_dir()`

### Stdlib Runtime -- Networking

**NOT adding new crates for v0.3.** The existing stack covers networking:
- `ureq` 3.x -> HTTP client (`fetch()`, `http.Client`)
- `tokio` 1.x -> async runtime, TCP/UDP sockets (`net.TcpConn`, `net.UdpSocket`)
- `tokio-tungstenite` -> WebSocket (`net.WebSocket`)
- `tokio-rustls` (NEW, listed above) -> TLS connections (`net.TLSConn`)
- `url` 2.x -> URL parsing (`tallow.url.*`)

DNS resolution uses `tokio::net::lookup_host()` or `std::net::ToSocketAddrs`. No separate DNS crate needed.

---

## Complete New Dependencies Summary

### Core (required for all features)

```toml
[dependencies]
# Package Management
semver = "1.0"
pubgrub = "0.3"
blake3 = "1.8"
toml = "1.0"
toml_edit = "0.25"
tar = "0.4"
tempfile = "3"
filetime = "0.2"
globset = "0.4"
petgraph = "0.8"

# Stdlib - Filesystem
memmap2 = "0.9"
walkdir = "2.5"

# Stdlib - HTTP Server
hyper = { version = "1", features = ["http1", "http2", "server"] }
hyper-util = { version = "0.1", features = ["tokio", "server-auto", "server-graceful"] }
http-body-util = "0.1"
tokio-rustls = "0.26"

# Stdlib - Compression
flate2 = "1"
zstd = "0.13"
brotli = "8"

# Stdlib - Crypto (extensions)
argon2 = "0.5"
aes-gcm = "0.10"
chacha20poly1305 = "0.10"
ed25519-dalek = "2"
x25519-dalek = "2"
ml-dsa = "0.0.4"
sha3 = "0.10"
bcrypt = "0.19"
scrypt = "0.11"
uuid = { version = "1", features = ["v4", "fast-rng"] }

# Stdlib - Regex
regex = "1"
```

**Total: 27 new direct dependencies.**

### Dev Dependencies (no changes)

```toml
[dev-dependencies]
insta = "1"  # already present
```

---

## Alternatives Considered

| Category | Recommended | Alternative | Why Not |
|----------|-------------|-------------|---------|
| Version solving | `pubgrub` 0.3.0 | `astral-pubgrub` 0.3.3 | uv's fork adds PyPI-specific features (yanked versions, markers) that Tallow doesn't need. Upstream is cleaner. |
| Content hashing | `blake3` | `sha2` (already have) | SHA-256 is 14x slower. For hashing thousands of package tarballs during resolution, BLAKE3's speed matters. |
| TOML parsing | `toml` + `toml_edit` | `toml` alone | Cannot do format-preserving edits with `toml` alone. Need both. |
| HTTP server | `hyper` | `axum` | axum's routing/middleware is wasted -- Tallow defines routes in Tallow syntax. hyper gives raw control. |
| HTTP client | `ureq` (existing) | `reqwest` | Already have ureq working. reqwest adds ~20 transitive deps for marginal benefit. |
| JSON | `serde_json` (existing) | `simd-json` / `sonic-rs` | SIMD JSON requires AVX2, restricts platforms. serde_json is fast enough and already integrated. |
| Password hashing | `argon2` | `argon2` 0.6.0-rc | RC not stable. Use 0.5.3 stable, upgrade when 0.6.0 releases. |
| File I/O | `std::fs` + `tokio::fs` | `io-uring` | Linux-only. Windows 11 is primary dev platform. Defer to v0.4. |
| Process mgmt | `std::process` | `nix` crate | Unix-only. Windows is primary dev. |
| Package format | `.tar.zst` | `.tar.gz` | Zstd is 3-5x faster to decompress. Modern standard (used by Arch, kernel, uv). |
| Graph lib | `petgraph` | Hand-rolled | petgraph is battle-tested, has topological sort, cycle detection. Don't reinvent. |

---

## Integration Points with Existing Dependencies

| Existing Dep | Integration with New | Notes |
|--------------|---------------------|-------|
| `serde` + `serde_json` | `toml` uses serde for deserialization | Same derive macros, same patterns |
| `sha2` | `blake3` supplements for different use case | sha2 = crypto integrity, blake3 = speed (cache keys) |
| `tokio` | `hyper`, `tokio-rustls`, `hyper-util` all build on tokio | Already have `tokio = { features = ["full"] }` |
| `ureq` | HTTP client remains ureq; hyper is server-only | No conflict -- different roles |
| `zip` | `tar` + `zstd` for packages (zip stays for browser downloads) | zip format for browser binaries, tar.zst for packages |
| `chrono` | Time formatting for `tallow.time` stdlib | Already integrated |
| `dirs` | Package cache location (`dirs::cache_dir()`) | Already used, provides `~/.cache/tallow/` |
| `url` | Registry URL handling in package manager | Already integrated |
| `ml-kem` | `ml-dsa` and `x25519-dalek` extend PQC crypto | Same RustCrypto ecosystem, compatible traits |
| `rand` 0.9 | `uuid` uses `fast-rng` feature; crypto crates use `OsRng` | rand_core compatibility already solved |

---

## What NOT to Add (and Why)

| Crate | Why Not |
|-------|---------|
| `reqwest` | Duplicates `ureq`. Would add ~20 transitive deps. |
| `axum` / `actix-web` / `warp` | Tallow IS the web framework. These add unwanted abstraction. |
| `io-uring` / `tokio-uring` | Linux-only. Windows primary. v0.4+ optimization. |
| `simd-json` / `sonic-rs` | Platform-restrictive (AVX2). serde_json sufficient. |
| `nix` (unix APIs) | Unix-only. Windows primary dev. |
| `signal-hook` | `ctrlc` already handles cross-platform signals. |
| `notify` | Filesystem watching not in v0.3 scope. |
| `ring` | OpenSSL-like complexity. RustCrypto crates are simpler, pure Rust. |
| `openssl` / `native-tls` | rustls (via tokio-rustls) is pure Rust, no system deps. |
| `sled` / `rocksdb` | Package cache is file-based (content-addressed), not a database. SQLite (rusqlite) already available if DB needed. |
| `dashmap` | Concurrent hashmap. `std::sync::RwLock<HashMap>` or tokio's sync primitives suffice for package resolution. |
| `rayon` | Parallel iteration. tokio's `JoinSet` handles parallelism for downloads. blake3 has optional rayon feature but single-threaded hashing is fast enough. |
| `clap_complete` | Shell completions for CLI. Nice-to-have, defer to v0.4. |

---

## Dependency Count Impact

| Metric | Before (v0.2) | After (v0.3) | Delta |
|--------|---------------|--------------|-------|
| Direct deps | 24 | 51 | +27 |
| Estimated transitive | ~180 | ~240 | +60 |
| Binary size impact | 7.8MB | ~9-10MB (est.) | +1-2MB |

The 27 new deps are conservative for the scope of features added. For comparison, uv has 200+ direct deps. pnpm's Rust rewrite (oxc) has 100+. The increase is justified because these are genuinely new capabilities, not alternative implementations of existing features.

---

## Platform Compatibility

All 27 new dependencies are cross-platform (Windows + Linux + macOS) with these notes:

| Crate | Windows | Linux | macOS | Notes |
|-------|---------|-------|-------|-------|
| `blake3` | AVX2/SSE4.1 | AVX2/SSE4.1/AVX-512 | NEON (ARM) | Auto-detects SIMD at runtime, falls back to portable |
| `hyper` + `tokio-rustls` | IOCP | epoll | kqueue | Via tokio's platform abstraction |
| `zstd` | MSVC | GCC/clang | clang | Links zstd C library (bundled) |
| `brotli` | Pure Rust | Pure Rust | Pure Rust | No C deps |
| `io-uring` | N/A | Only | N/A | **NOT INCLUDED** -- this is why |
| All others | Native | Native | Native | Pure Rust, no platform issues |

---

## Installation Command

```bash
cargo add semver@1.0 pubgrub@0.3 blake3@1.8 toml@1.0 toml_edit@0.25 \
  tar@0.4 tempfile@3 filetime@0.2 globset@0.4 petgraph@0.8 \
  memmap2@0.9 walkdir@2.5 \
  hyper@1 --features http1,http2,server \
  hyper-util@0.1 --features tokio,server-auto,server-graceful \
  http-body-util@0.1 tokio-rustls@0.26 \
  flate2@1 zstd@0.13 brotli@8 \
  argon2@0.5 aes-gcm@0.10 chacha20poly1305@0.10 \
  ed25519-dalek@2 x25519-dalek@2 ml-dsa@0.0.4 sha3@0.10 \
  bcrypt@0.19 scrypt@0.11 \
  uuid@1 --features v4,fast-rng \
  regex@1
```

---

## Sources

- crates.io API (verified 2026-03-04): All version numbers confirmed via `https://crates.io/api/v1/crates/{name}`
- `cargo search` (verified 2026-03-04): pubgrub 0.3.0, blake3 1.8.3, simd-json 0.17.0, hyper-util 0.1.20
- Existing `Cargo.toml` at `E:/Tallow/Cargo.toml`: 24 current deps analyzed for overlap
- Existing interpreter at `E:/Tallow/src/interp.rs`: stdlib runtime capabilities audited (22,649 lines)
- Tallow spec at `E:/Tallow/CLAUDE.md`: Feature requirements for all stdlib modules
- Stdlib stubs at `E:/Tallow/stdlib/*.tl`: 23 API stub files reviewed for required implementations

### Confidence Levels

| Area | Confidence | Reasoning |
|------|------------|-----------|
| Package management crates | HIGH | All versions verified via crates.io API. pubgrub/semver/blake3 are well-established. |
| HTTP server stack | HIGH | hyper 1.x is the canonical Rust HTTP library. Version and API verified. |
| Crypto crates | HIGH | All from RustCrypto ecosystem, versions verified. Stable releases chosen over RCs. |
| Compression crates | HIGH | flate2/zstd/brotli are standard, versions verified. |
| "What NOT to add" | MEDIUM | Based on architecture analysis and platform constraints. io_uring exclusion is a deliberate tradeoff -- valid for v0.3 but needs revisiting for v0.4. |
| Binary size impact | LOW | Estimated based on crate sizes, not measured. Actual impact requires building. |
