# Feature Landscape

**Domain:** Package manager + stdlib runtime for systems programming language
**Researched:** 2026-03-04
**Confidence:** MEDIUM (training data only -- no live web verification available)

---

## CATEGORY A: PACKAGE MANAGER

### Table Stakes

Features users expect from any package manager in 2026. Missing = broken toolchain.

| Feature | Why Expected | Complexity | Depends On | Notes |
|---------|--------------|------------|------------|-------|
| `tallow add <pkg>` | Every modern PM has one-command install (cargo add, uv add, pnpm add) | Low | tallow.toml parser, registry client | Modifies `[dependencies]` in tallow.toml, runs resolution |
| `tallow remove <pkg>` | Inverse of add, expected pair | Low | tallow.toml parser | Remove from toml + prune unused from lockfile |
| `tallow update` | Update deps to latest compatible versions | Med | Resolver, registry client | Must respect semver constraints in tallow.toml |
| `tallow install` | Install all deps from lockfile (CI/fresh clone) | Med | Lockfile parser, cache, linker | Equivalent to `cargo build --locked` / `pnpm install --frozen-lockfile` |
| Lockfile (`tallow.lock`) | Reproducible builds require pinned versions + hashes | Med | Resolver, hash computation | TOML or custom format. Must include integrity hashes (SHA-256) |
| Semver resolution | "0.3" means ">=0.3.0, <0.4.0" -- Cargo convention | Med | Version parser, SAT-like resolver | Cargo's approach (maximal compatible) is the gold standard |
| Global cache | Don't re-download packages across projects | Med | Content-addressed store, platform dirs | pnpm/uv pattern: `~/.local/share/tallow/cache/` or `%LOCALAPPDATA%\tallow\cache\` |
| Offline support | Must work without network if cache is populated | Low | Cache layer | `tallow install --offline` flag, lockfile already resolved |
| Registry client | Fetch package metadata + tarballs from registry | Med | HTTP client (ureq already in deps), JSON parsing | v0.3 ships local/file registry; hosted registry is v0.4 |
| Error messages on resolution failure | "Package X requires Y >=2.0 but Z requires Y <1.5" | Med | Resolver diagnostics | Cargo's error messages are the bar -- show the conflict chain |
| `tallow run` auto-installs | Running a project should fetch deps if missing | Low | Install command, dependency check | Like `cargo run` -- seamless |
| Platform-aware deps | `[target.'cfg(windows)'.dependencies]` | Med | Target triple parsing, conditional resolution | Essential for cross-platform (Windows primary dev, Linux primary target) |

### Differentiators

Features that set Tallow's package manager apart. Not expected, but high-value.

| Feature | Value Proposition | Complexity | Depends On | Notes |
|---------|-------------------|------------|------------|-------|
| Content-addressed global cache | Every unique package version stored exactly once by hash, hardlinked into projects. pnpm proved this saves 50-80% disk. uv adopted it. | High | SHA-256 hashing, filesystem hardlinks (NTFS + ext4), cache directory layout | THE key differentiator for performance. Store by `blake3(tarball)` not by name+version |
| Sub-second warm install | Target: <100ms warm install (lockfile exists, cache populated). uv achieves ~50ms. Rust + direct I/O can match. | Med | Content-addressed cache, parallel hardlink creation | Warm = no resolution, no download, just link from cache |
| Sub-2s cold install | Target: <2s cold install for medium project (50 deps). uv achieves ~1.5s. | High | Parallel HTTP downloads, streaming decompression, parallel resolution | Cold = fresh machine, nothing cached |
| Parallel resolution | Resolve dependency tree across multiple versions simultaneously | High | Concurrent resolver, async HTTP | Cargo resolves serially; uv parallelizes aggressively |
| `@legal` propagation through deps | If a dependency uses `@legal(basis: .consent)`, consuming code inherits that requirement | High | Legal pass integration, package metadata | UNIQUE to Tallow -- no other PM does legal compliance tracking through the dep tree |
| Privacy type checking across packages | `private` and `secret` types flow correctly through imported packages | Med | Type checker integration, package interface files | Must verify imported code respects privacy guarantees |
| Workspace support | Multiple packages in one repo with shared deps | High | Workspace resolver, path dependencies | `[workspace]` in root tallow.toml, shared lockfile. Cargo pattern |
| Integrity verification | Verify package contents against published hashes | Med | SHA-256/BLAKE3 hash comparison | npm/Cargo both do this. Essential for supply-chain security |
| Script runner | `tallow run --script fetch.tl` without a full project | Low | Single-file mode, inline dep declarations | uv's `uv run script.py` pattern. Inline deps in comments |
| Package audit | `tallow audit --deps` checks dependency legal annotations | Med | Legal pass, package metadata traversal | Extension of existing `tallow audit` command |

### Anti-Features

Features to explicitly NOT build in the package manager.

| Anti-Feature | Why Avoid | What to Do Instead |
|--------------|-----------|-------------------|
| node_modules-style flat install | Phantom dependencies, version conflicts, massive disk usage | Use content-addressed cache with hardlinks (pnpm model) |
| Auto-update without lockfile | Breaks reproducibility, "works on my machine" | Always require explicit `tallow update`, lockfile is source of truth |
| Multiple registry sources per package | Complexity explosion, security risk (dependency confusion attacks) | Single authoritative registry per project, override only in tallow.toml |
| Lock file merging | Git merge conflicts in lockfiles are a notorious pain point. Don't make them worse | Lockfile format should be deterministic and diff-friendly (sorted, one entry per line) |
| Postinstall scripts | Security nightmare (npm's biggest attack surface). Arbitrary code execution on install | Build scripts are explicit in tallow.toml `[build]` section, not implicit. Never auto-run untrusted code |
| Global package installs (`tallow install -g`) | Pollutes system PATH, version conflicts across projects | Use `tallow run` with inline deps or project-local installs only |
| Peer dependencies | npm's peer deps are universally hated, cause resolution failures | Use Cargo's model: each package declares exactly what it needs, resolver unifies |

---

## CATEGORY B: STDLIB RUNTIME

### Table Stakes

Stdlib functions users expect to actually execute, not just be API stubs.

| Feature | Why Expected | Complexity | Depends On (Rust crate) | Notes |
|---------|--------------|------------|-------------------------|-------|
| **fs.read_file / write_file** | Already implemented as builtins! But need full fs module | Low | std::fs (already used) | `read_file` and `write_file` exist. Need: read_bytes, append, mkdir, list_dir, copy, rename, stat, temp_file |
| **fs.exists / is_file / is_dir** | Basic filesystem queries every language provides | Low | std::fs, std::path | Trivial wrappers around Rust std |
| **fs.list_dir** | Directory listing is fundamental | Low | std::fs::read_dir | Return array of strings |
| **fs.mkdir / remove_dir** | Creating/removing directories | Low | std::fs::create_dir_all, remove_dir_all | Already have `create_dir_all` pattern in `tallow new` |
| **fs.copy / rename** | File manipulation basics | Low | std::fs::copy, std::fs::rename | Direct std wrappers |
| **fs.stat (FileInfo)** | File metadata (size, timestamps, type) | Low | std::fs::metadata | Map to FileInfo struct |
| **json.parse / to_json** | JSON is the lingua franca of data exchange | Low | serde_json (already in deps) | Already have serde_json. Wire to interpreter builtins |
| **json.parse_value (dynamic)** | Not everything can be statically typed | Med | serde_json::Value mapping | Map serde_json::Value to Tallow's JsonValue enum |
| **time.now / monotonic** | Timestamps are table stakes | Low | std::time, chrono (already in deps) | chrono already in Cargo.toml |
| **time.sleep** | Blocking delay for scripts | Low | std::thread::sleep | Already have Duration struct spec'd |
| **time.parse_iso / format** | Parse and format ISO 8601 timestamps | Low | chrono | chrono handles all of this |
| **env.get / set / all** | Environment variable access | Low | std::env | Already partially implemented ("env" builtin exists) |
| **env.cwd / home / args** | Process environment queries | Low | std::env, dirs (already in deps) | dirs crate already in Cargo.toml |
| **process.exec** | Run shell commands | Med | std::process::Command | Security consideration: respect agent `can_execute` permission |
| **process.spawn / wait / kill** | Background process management | Med | std::process::Child | Need PID tracking, stdin/stdout capture |
| **process.exit** | Already implemented as builtin | Low | std::process::exit | Done |
| **math.sin/cos/sqrt/pow/...** | Math functions | Low | f64 intrinsics (libm) | All map to Rust's f64 methods or libm |
| **rand.bytes / u64 / range / uuid** | Random number generation | Low | rand (already in deps) | rand 0.9 already in Cargo.toml. Wire through |
| **log.info/warn/error/debug** | Structured logging | Low | Print to stderr with level prefix | Privacy-aware: auto-redact private types in format strings |
| **regex.compile / is_match / find** | Regular expressions | Med | regex crate (NEW dependency) | Need to add `regex` crate. ~200KB added to binary |
| **url.parse / encode / decode** | URL manipulation | Low | url (already in deps) | url crate already in Cargo.toml |
| **http.Client (GET/POST)** | HTTP requests beyond raw fetch() | Med | ureq (already in deps) | Already have fetch(). Client wraps it with config |

### Differentiators

Stdlib features that set Tallow apart from other language runtimes.

| Feature | Value Proposition | Complexity | Depends On | Notes |
|---------|-------------------|------------|------------|-------|
| **http.Server (embedded)** | Run HTTP servers without external deps. Go and Deno proved this is killer DX | High | tiny-http or hyper (NEW dep), or hand-rolled on std::net | Go's `net/http` changed how people think about HTTP servers. Tallow should match |
| **fs.sync()** | Explicit fsync -- flush to disk guarantee. Critical for data integrity | Low | std::fs::File::sync_all | Most languages hide this. Making it explicit = correctness-first |
| **fs.watch** | File system watcher for dev tools, live reload | High | notify crate (NEW dep) | Nice-to-have, not table stakes for v0.3 |
| **crypto.encrypt / decrypt (real PQC)** | ML-KEM-768 already works in interpreter! Make it first-class | Med | ml-kem (already in deps) | Already have KeyPair.generate() with real FIPS 203. Expose as methods on String/Bytes |
| **crypto.hash (BLAKE3)** | Fastest hash function, used for content-addressing | Med | blake3 crate (NEW dep, small) | BLAKE3 is 5-10x faster than SHA-256 for large inputs. Use for package integrity AND as user-facing API |
| **crypto.sign / verify (ML-DSA)** | Post-quantum digital signatures | High | ml-dsa crate (NEW dep) | NIST FIPS 204. Not yet implemented. Could defer to v0.4 |
| **html.parse with CSS selectors** | Tallow targets scraping/data-extraction. HTML parsing is core value prop | High | lol_html or scraper crate (NEW dep) | scraper crate uses html5ever + selectors. ~1MB added |
| **compress.gzip / zstd / brotli** | Compression for network and storage | Med | flate2 + zstd + brotli crates (NEW deps) | flate2 for gzip, zstd for fast compression, brotli for web |
| **config.load (TOML auto-detect)** | Config file parsing with format detection | Med | toml crate (NEW dep) | Already parse tallow.toml internally. Expose to user code |
| **db.sqlite (already working!)** | SQLite already works in interpreter. Polish the API | Low | rusqlite (already in deps) | Already have db.memory(), db.open(), .execute(), .query(). Just needs cleanup |
| **Privacy-aware logging** | `log.info("user {email}")` auto-redacts private types | Med | Privacy pass integration | Compiler inserts .redact() calls in string interpolation when private types detected in log context |
| **net.dns_resolve** | DNS resolution as first-class function | Low | std::net::ToSocketAddrs or trust-dns | Basic resolution is in std. Async/custom DNS needs trust-dns |

### Anti-Features (Stdlib)

Features to explicitly NOT build in the stdlib runtime for v0.3.

| Anti-Feature | Why Avoid | What to Do Instead |
|--------------|-----------|-------------------|
| Async runtime in interpreter | Adds massive complexity, interpreter is reference impl not production | Keep interpreter synchronous. Async goes in compiled binary via io_uring (v0.4+) |
| ORM / query builder | Over-abstraction, hides SQL, every ORM is eventually hated | Raw SQL with parameterized queries (already working). Users can build ORMs as packages |
| Template engine | Not a web framework | Users import template packages. Tallow's string interpolation handles simple cases |
| Full WebSocket server | HTTP server is enough for v0.3 | WebSocket client exists via browser module. Server can be a package |
| Image processing | Out of scope for a systems language stdlib | Use packages (imagemagick bindings, etc.) |
| Email sending | Not core to the language | Package: `tallow-email` or use process.exec with sendmail |
| YAML parsing | TOML + JSON cover 99% of config needs, YAML is ambiguous | Only TOML and JSON in stdlib. YAML via package if needed |

---

## Feature Dependencies

```
Package Manager:
  tallow.toml parser ─────────────────────┐
       │                                │
       v                                v
  Semver resolution ──────> Lockfile generation
       │                         │
       v                         v
  Registry client ──────> Content-addressed cache
       │                         │
       v                         v
  `tallow add/remove` ────> `tallow install`
       │                         │
       v                         v
  `tallow update` ────────> `tallow run` (auto-install)
       │
       v
  Workspace support (depends on ALL above)

Stdlib Runtime:
  fs module (read/write/stat)   ───> config.load (reads files)
       │                                  │
       v                                  v
  json module (parse/serialize) ───> Package manifest parsing
       │
       v
  http.Client (uses json for .json() method)
       │
       v
  http.Server (depends on http module types: Request, Response)

  crypto module (hash/encrypt)  ───> Package integrity (BLAKE3 hashes)
       │
       v
  Content-addressed cache (uses crypto.hash for store keys)

  time module ──────> log module (timestamps in log entries)
  env module ──────> Package manager (reads TALLOW_HOME, cache dirs)
  process module ──> Build scripts (if tallow.toml has [build] section)
  regex module ────> html.parse (CSS selector engine)
```

---

## MVP Recommendation

### Phase 1: Stdlib Core (build first, package manager needs these)

Prioritize in this order because the package manager itself depends on working fs, json, crypto:

1. **fs module (full)** -- Everything in fs.tl stub. Trivial Rust std wrappers. Package manager needs read_file, write_file, mkdir, exists.
2. **json module** -- Parse/serialize using serde_json. Package manager needs this for registry API responses.
3. **time module** -- now(), sleep(), format(). Logging timestamps, cache expiry.
4. **env module** -- Full environment access. Package manager needs TALLOW_HOME, platform cache dirs.
5. **math module** -- Pure functions, no deps. Quick win.
6. **rand module** -- Wire through existing rand crate. Quick win.
7. **log module** -- Structured logging with privacy redaction. Every module uses this.
8. **url module** -- Wire through existing url crate. Registry client needs this.

### Phase 2: Package Manager Core

9. **tallow.toml parser** -- Parse `[dependencies]` section with semver ranges.
10. **Semver resolver** -- Version range matching, conflict detection.
11. **Content-addressed cache** -- BLAKE3-keyed global store with hardlinks.
12. **Lockfile format** -- Deterministic, sorted, with integrity hashes.
13. **`tallow add / remove / update / install`** -- CLI commands wired to resolver + cache.
14. **Registry client** -- File-based for v0.3, HTTP for v0.4.

### Phase 3: Stdlib Extended

15. **process module** -- exec, spawn, wait, kill.
16. **regex module** -- Compile, match, find, replace. (Needs new dep: `regex`)
17. **crypto module (extended)** -- BLAKE3 hash, full encrypt/decrypt flow.
18. **http.Server** -- Embedded HTTP server.
19. **html.parse** -- CSS selector-based extraction.
20. **compress module** -- gzip, zstd, brotli.
21. **config module** -- TOML/JSON loading.

### Defer to v0.4+

- **Workspace support** -- Needs mature resolver first.
- **crypto.sign (ML-DSA)** -- Post-quantum signatures can wait.
- **fs.watch** -- File watching is nice-to-have.
- **@legal propagation through deps** -- Needs registry metadata schema first.
- **Async I/O (io_uring)** -- Compiled binary only, needs Linux-specific code.

---

## Complexity Budget

Total estimated implementation effort for v0.3 features:

| Category | Feature Count | Estimated LOC (Rust) | New Deps | Risk |
|----------|---------------|----------------------|----------|------|
| Stdlib Core (fs, json, time, env, math, rand, log, url) | 8 modules | ~2,000 | 0 (all deps exist) | Low |
| Package Manager Core | 6 components | ~4,000-6,000 | blake3 | Medium |
| Stdlib Extended (process, regex, crypto, http.Server) | 4 modules | ~2,000-3,000 | regex, tiny-http or hyper | Medium |
| Stdlib Nice-to-have (html, compress, config) | 3 modules | ~1,500 | scraper, flate2, zstd, toml | Low |
| **Total** | **~21 features** | **~10,000-12,000** | **~5 new crates** | **Medium** |

This is comparable to the v0.2 effort (browser + agent, ~15,000 LOC in 2 days).

---

## Existing Assets to Leverage

These are already built and should be reused, not rebuilt:

| Asset | Where | How to Leverage |
|-------|-------|-----------------|
| `fetch()` builtin | interp.rs:1841 | HTTP client for registry. Add method/body/headers support |
| `read_file()` / `write_file()` builtins | interp.rs:1826-1840 | Foundation for full fs module |
| `now()` builtin | interp.rs:2381 | Foundation for time module |
| `env()` builtin | interp.rs:2396 | Foundation for env module |
| `exit()` builtin | interp.rs:1770 | Already done for process module |
| `assert*()` builtins | interp.rs:1793-1825 | Already done for test module |
| serde_json dependency | Cargo.toml | JSON parse/serialize ready to wire |
| rusqlite dependency | Cargo.toml | SQLite already working (db.memory, db.open, etc.) |
| ml-kem dependency | Cargo.toml | PQC key exchange already working |
| ureq dependency | Cargo.toml | HTTP client with proxy/SOCKS5 support |
| url crate dependency | Cargo.toml | URL parsing ready to wire |
| chrono dependency | Cargo.toml | Time formatting/parsing ready to wire |
| dirs dependency | Cargo.toml | Platform-specific directories (cache, home) |
| sha2 dependency | Cargo.toml | SHA-256 hashing ready to wire |
| base64 dependency | Cargo.toml | Base64 encode/decode ready to wire |
| tallow.toml template | main.rs:779-792 | Already generates basic tallow.toml in `tallow new` |
| Module name resolution | interp.rs:982 | `import tallow.env` already resolves to `__module_env__` sentinel |

---

## User Expectations by Command

### `tallow add <pkg>`
User types: `tallow add tallow-html`
Expects:
1. Package exists in registry (error if not found, suggest similar names)
2. Latest compatible version resolved
3. `tallow.toml` updated: `tallow-html = "0.3"` added to `[dependencies]`
4. `tallow.lock` updated with exact version + hash
5. Package downloaded to global cache (if not already there)
6. Confirmation: "added tallow-html v0.3.2"
7. Total time: <1s (warm cache) / <3s (cold)

### `tallow remove <pkg>`
User types: `tallow remove tallow-html`
Expects:
1. Package removed from `tallow.toml`
2. `tallow.lock` updated (prune if no other dep needs it)
3. Confirmation: "removed tallow-html"
4. Does NOT delete from global cache (other projects may use it)

### `tallow update`
User types: `tallow update` or `tallow update tallow-html`
Expects:
1. Check registry for newer versions within semver range
2. Update `tallow.lock` with new versions
3. Download any new versions to global cache
4. Report: "updated tallow-html 0.3.2 -> 0.3.5, tallow-db 0.2.0 -> 0.2.1"

### `tallow install` (or just `tallow build` / `tallow run` with missing deps)
User types: `tallow install` in cloned project
Expects:
1. Read `tallow.lock` for exact versions
2. Check global cache for each package
3. Download missing packages to cache
4. Link packages into project (hardlink from cache or project-local dir)
5. Total time: <100ms (everything cached) / <2s (cold)

### `tallow run` with dependencies
User types: `tallow run src/main.tl` in project with deps
Expects:
1. Auto-detect tallow.toml, resolve/install deps if needed
2. Make imported packages available to interpreter
3. Run the program
4. No manual install step required

### `fs.read_file(path)` / `fs.write_file(path, content)`
User types: `let data = fs.read_file("config.toml")?`
Expects:
1. Returns `Result<String>` -- Ok with contents or Err with OS error message
2. Path is relative to CWD or absolute
3. UTF-8 decoding (error on invalid UTF-8 for read_file, use read_bytes for binary)
4. write_file creates parent dirs? NO -- explicit mkdir first (Go/Rust convention)

### `http.Server`
User types:
```nx
let server = http.Server { port: 8080 }
server.get("/") { req -> http.Response.ok("hello") }
server.listen()
```
Expects:
1. Blocks on listen(), handles requests
2. Route matching (exact path, not regex for v0.3)
3. Request gives: method, path, headers, body, query params
4. Response gives: status, headers, body
5. Graceful shutdown on Ctrl+C (ctrlc crate already in deps)

### `crypto.encrypt(data)` / `crypto.hash(data)`
User types: `let sealed = data.encrypt(key: keypair.public)`
Expects:
1. Default PQC (ML-KEM-768) -- already working
2. Returns encrypted bytes
3. Decrypt with private key returns original
4. hash() returns hex string or Bytes

---

## Sources

All findings based on training data knowledge of:
- Cargo (Rust package manager) -- architecture, resolver, registry protocol, lockfile format
- uv (Astral, Python) -- content-addressed cache, performance benchmarks, cold/warm install times
- pnpm (Node.js) -- content-addressable store, hardlink strategy, node_modules structure
- Go modules -- go.sum, GOPROXY, version selection algorithm (MVS)
- Deno -- built-in HTTP server, URL imports, no node_modules

**Confidence note:** All package manager architecture details are from training data (pre-May 2025). Core concepts (content-addressing, semver resolution, lockfiles) are stable and unlikely to have changed. Performance benchmarks (uv <2s cold install) may have improved but the targets remain valid.
