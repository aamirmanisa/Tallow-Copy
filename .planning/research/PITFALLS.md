# Domain Pitfalls

**Domain:** Package management + stdlib runtime for compiled language (Tallow v0.3)
**Researched:** 2026-03-04
**Confidence:** HIGH (core claims from well-documented Cargo/npm/pnpm failure modes + direct codebase analysis)

---

## Critical Pitfalls

Mistakes that cause rewrites, data loss, or ship-blocking bugs.

---

### Pitfall 1: Interpreter Monolith Collapse (interp.rs at 22,649 lines)

**What goes wrong:** Every stdlib runtime function gets wired into `call_method()` and `call_builtin()` as more match arms. The file crosses 30K lines, compile times spike to 60s+, IDE support degrades (rust-analyzer OOM), and any change to one stdlib module risks breaking unrelated tests because everything shares mutable state in a single file.

**Why it happens:** The current pattern works: `call_method` dispatches by string name, each method is a match arm. It's tempting to just keep adding arms for `fs.read_file()`, `http.get()`, `process.exec()`, etc. There are ~120 stdlib functions across 24 modules. Adding them all inline adds ~6,000-10,000 lines.

**Consequences:**
- Rust incremental compilation grinds (interp.rs touches everything)
- Stack overflow risk grows (RUST_MIN_STACK=8388608 already needed per MEMORY.md)
- Code review becomes impossible -- no one reads a 30K-line match statement
- Single function change triggers full recompile of entire interpreter

**Prevention:**
1. Extract a `StdlibDispatcher` trait/struct per module: `FsRuntime`, `HttpRuntime`, `ProcessRuntime`, etc.
2. Each lives in its own file under `src/stdlib_rt/` (e.g., `src/stdlib_rt/fs.rs`)
3. The interpreter holds a `HashMap<&str, Box<dyn StdlibModule>>` and dispatches by module prefix
4. Wire `call_method` to delegate: `"fs" => self.stdlib.get("fs").call(method, args)`
5. Existing interp.rs match arms for builtins (db, crypto, keypair) should migrate to this system first as a proof-of-concept before adding new modules

**Detection:** interp.rs exceeds 25K lines. `cargo build` time exceeds 45s. `call_method` function exceeds 1,500 lines.

**Phase:** Must be addressed BEFORE implementing any stdlib runtime functions. This is infrastructure.

---

### Pitfall 2: Dependency Resolution Without SAT Solver = Exponential Blowup

**What goes wrong:** A naive recursive dependency resolver (depth-first, pick latest version) hits version conflicts and either silently picks wrong versions, creates duplicate dependencies, or enters infinite loops. The `tallow add foo` command hangs for minutes on projects with 50+ transitive deps.

**Why it happens:** Dependency resolution is NP-complete (formally equivalent to SAT). npm v1-v3's flat/nested approaches caused `node_modules` hell. Cargo's resolver works but took years of iteration. Every new package manager rediscovers that "just pick the latest compatible version" fails when diamond dependencies have conflicting version requirements.

**Consequences:**
- Diamond dependency problem: A depends on C@1.x, B depends on C@2.x -- resolver must decide or fail
- Backtracking explosion: resolver tries version A@3.0, fails, tries A@2.9, fails, tries A@2.8... exponential
- Phantom success: resolver picks a combination that satisfies versions but produces runtime incompatibility

**Prevention:**
1. Use PubGrub algorithm (Dart/pub, Cargo is moving toward it, uv uses it). It's the state-of-the-art for version resolution with good error messages.
2. Implement in a separate crate (`tallow-resolve`) so it can be tested independently with thousands of synthetic version graphs.
3. Start with the `pubgrub` Rust crate (crates.io) rather than writing from scratch -- it's battle-tested.
4. Define version semantics precisely BEFORE writing the resolver: does Tallow use semver? Exact? Compatible operator (`^`, `~`)? Decide once.
5. Implement a `--dry-run` flag that shows resolution without writing, so users can debug conflicts.

**Detection:** Resolution takes >1s for <100 deps. Error messages say "version conflict" without explaining which path caused it.

**Phase:** Core package manager infrastructure. Must be correct before any packages exist.

---

### Pitfall 3: Lockfile Format That Can't Evolve

**What goes wrong:** You ship a lockfile format (e.g., TOML-based), then realize it needs fields for integrity hashes, source URLs, platform-specific deps, or feature flags. But the format is baked into `tallow.lock`, users have committed them to git, and any format change breaks all existing projects.

**Why it happens:** Every package manager's lockfile has gone through painful migrations:
- npm: `package-lock.json` v1 -> v2 -> v3 (each broke tooling)
- Cargo: `Cargo.lock` v1 -> v2 -> v3 -> v4 (v4 added in 2024, still controversial)
- pnpm: `pnpm-lock.yaml` format changes broke CI pipelines
- Yarn: `yarn.lock` v1 (custom format) -> `yarn.lock` v2 (YAML) was a breaking ecosystem change

**Consequences:**
- CI pipelines break on lockfile format upgrade
- `tallow install` on old lockfile produces wrong results silently
- Two developers with different Tallow versions generate incompatible lockfiles, causing merge conflicts

**Prevention:**
1. Include a `version` field as the FIRST line: `lockfile-version = 2`
2. Design for the fields you'll need in 2 years: integrity hash (SHA-256), source URL, platform markers, feature flags, resolved version, dependency edges
3. Use a deterministic serialization (sorted keys, no trailing commas, consistent quoting) so lockfiles produce minimal git diffs
4. Ship a `tallow lock --check` command that verifies lockfile is up-to-date without modifying it (CI use case)
5. Use content-addressed storage keys (hash of name+version+features) not positional indexing

**Example lockfile structure that won't need v2 soon:**
```toml
lockfile-version = 1

[[package]]
name = "tallow-html"
version = "0.3.2"
source = "registry+https://pkg.tallow-lang.org"
integrity = "sha256-abc123..."
dependencies = ["tallow-http@0.2.1"]

[metadata]
tallow-version = "0.3.0"
resolved-at = "2026-03-04T12:00:00Z"
```

**Detection:** Lockfile has no version field. Format cannot represent platform-specific resolution. Lockfile changes on every `tallow add` even when deps didn't change.

**Phase:** Design the lockfile format during package manager architecture, before any `tallow add` implementation.

---

### Pitfall 4: Privacy Types Leak Through Stdlib Boundaries

**What goes wrong:** `fs.read_file(path)` returns a `String`. But what if the file contains personal data? The return type is unqualified, so the privacy pass doesn't flag it. A developer reads a CSV of emails into a `String`, processes them, and the privacy type system sees only `String` -- not `private String`. The core privacy guarantee is silently bypassed.

**Why it happens:** The stdlib API stubs (stdlib/fs.tl) define return types as plain `String`, `Bytes`, etc. The privacy pass operates on declared types in the source code. When a stdlib function returns raw data that the developer knows is private, there's no mechanism to propagate the privacy qualifier.

**Consequences:**
- Privacy type system becomes advisory rather than enforced -- developers learn to bypass it via `fs.read_file` + cast
- The `@legal` pass can't detect that a function handling personal data is doing I/O through the stdlib
- Audit logs miss operations that should be tracked
- The entire value proposition ("illegal operations don't compile") is undermined

**Prevention:**
1. Make `fs.read_file` generic: `fn read_file<T>(path: String) -> Result<T>` where `T` can be `String`, `private String`, etc. The caller declares intent.
2. Add `fs.read_private(path: String) -> Result<private String>` as a separate function that returns privacy-qualified data.
3. Alternatively, require `@legal` annotation on any function that calls `fs.read_file` when the function itself processes personal data -- the legal pass already has this machinery.
4. The privacy pass should track "taint sources" -- functions that return data from external sources (fs, http, db) should be flagged as potential privacy boundaries.
5. Add a `as private` cast that requires `@legal` context: `let emails = fs.read_file("emails.csv") as private String`

**Detection:** Write a test: `fn no_legal() { let data = fs.read_file("users.csv"); print(data) }` -- this should at minimum warn. If it compiles silently, the privacy system has a hole.

**Phase:** Must be designed before stdlib fs/http are implemented. This is architectural -- retrofitting privacy onto already-shipped stdlib APIs is much harder.

---

### Pitfall 5: Cross-Platform Path Handling Destroys Windows Support

**What goes wrong:** The stdlib `fs` module works perfectly on Linux (primary target) but breaks on Windows (primary dev platform) because path separators, case sensitivity, reserved names, symlinks, and max path lengths all differ. Since the developer works on Windows 11, this means the developer's own machine can't run the stdlib they're building.

**Why it happens:** Path handling differences between Windows and Unix are deep and numerous:
- Separator: `\` vs `/` (Windows accepts both, but `canonicalize()` returns `\\?\` UNC paths)
- Case sensitivity: Windows NTFS is case-insensitive by default, Linux ext4 is case-sensitive
- Reserved names: `CON`, `PRN`, `AUX`, `NUL`, `COM1`-`COM9`, `LPT1`-`LPT9` are invalid filenames on Windows
- Max path: Windows default 260 chars (can be extended with `\\?\` prefix), Linux 4096
- Symlinks: Windows requires admin privileges (or Developer Mode) to create symlinks
- File locking: Windows locks open files (can't delete/rename while open), Linux doesn't
- Line endings: `\r\n` vs `\n` -- `fs.read_file` must handle both
- Temp dirs: `%TEMP%` vs `/tmp` -- different cleanup semantics

**Consequences:**
- `fs.read_file("src/main.tl")` works on Linux but `fs.read_file("src\\main.tl")` is needed on Windows
- Package paths with reserved names (`con.tl`, `aux.tl`) silently fail on Windows
- Tests pass on Linux CI but fail on Windows dev machine (or vice versa)
- Users writing cross-platform Tallow code get different behavior depending on OS

**Prevention:**
1. All internal path handling uses `std::path::Path`/`PathBuf` in Rust -- never raw string concatenation
2. Tallow stdlib paths should always use `/` as separator -- the runtime normalizes to OS-native at the boundary
3. Test matrix: every fs test runs on both Windows and Linux (at minimum via cross-compilation check)
4. The `fs.tl` stdlib should expose `fs.separator()` and `fs.join(parts...)` so users never concatenate paths manually
5. Add a `fs.normalize(path)` that handles `\\?\`, `./`, `../`, trailing slashes
6. File locking: on Windows, use `FILE_SHARE_READ | FILE_SHARE_WRITE` flags by default, and expose explicit `fs.lock(path)` for when you need exclusive access

**Detection:** Run `tallow test` on Windows with paths containing `/`, `\`, `..`, spaces, Unicode, and reserved names. If any test that passes on Linux fails on Windows (or silently produces different results), the path handling is broken.

**Phase:** Baked into the fs stdlib implementation from day one. Cannot be retrofitted.

---

### Pitfall 6: FFI Boundary Explosion for Codegen Stdlib

**What goes wrong:** The codegen (11,232 lines) must emit LLVM IR that calls into stdlib runtime functions. Each stdlib function needs an `extern "C"` FFI wrapper (like `runtime/fetch.rs`), a C-string marshaling layer, opaque handle management, and error bridging. With ~120 stdlib functions, this is ~120 FFI functions, each needing: parameter marshaling, error handling, memory ownership rules, and null checks. The codegen grows by 5,000+ lines of boilerplate.

**Why it happens:** The current pattern (runtime/fetch.rs, runtime/browser.rs) works for a few functions but doesn't scale. Each FFI function requires:
1. `extern "C" fn tallow_fs_read_file(path: *const c_char) -> *mut c_char` (C signature)
2. Null check + CStr conversion (3-5 lines)
3. Actual Rust implementation call (1-3 lines)
4. Error handling via `set_last_error()` (3-5 lines)
5. Return value marshaling (string -> CString, struct -> opaque ptr) (3-5 lines)
6. Corresponding LLVM IR `declare` in codegen.rs (1 line)
7. Corresponding LLVM IR `call` emission in codegen.rs (5-15 lines)
8. Memory cleanup function (`tallow_fs_free_result`) (5 lines)

That's ~30-40 lines per FFI function. For 120 functions: ~4,000 lines of pure boilerplate.

**Consequences:**
- Every new stdlib function requires touching 3 files (runtime/mod.rs, runtime/new.rs, codegen.rs)
- Memory leaks from forgotten `tallow_free_*` calls
- ABI breaks when struct layouts change
- Null pointer bugs from missed error checks in LLVM IR emission

**Prevention:**
1. Build a macro-based FFI generation system: `#[tallow_ffi] fn read_file(path: &str) -> Result<String>` auto-generates the extern "C" wrapper, CString marshaling, error handling, and free function.
2. Or: emit a single `tallow_stdlib_call(module_id: i32, fn_id: i32, args: *const TallowValue, argc: i32) -> TallowValue` dispatch function. The codegen only needs to emit one call pattern. The runtime dispatches internally.
3. Define a `TallowValue` FFI struct that covers all return types: `{ tag: i32, i64_val: i64, f64_val: f64, ptr_val: *mut c_char }` -- one marshaling type for everything.
4. Generate LLVM IR `declare` statements from a manifest file, not hand-written in codegen.rs.

**Detection:** Adding a single new stdlib function requires changes to more than 2 files. Any FFI function lacks a corresponding free/cleanup function.

**Phase:** Design the FFI dispatch pattern before implementing any new stdlib runtime functions in codegen. The interpreter can ship stdlib first (it's simpler), then codegen follows with the unified FFI.

---

### Pitfall 7: Content-Addressed Cache Corruption Without Atomic Writes

**What goes wrong:** Two `tallow install` processes run simultaneously (common in CI with parallel jobs), both try to write to the same global cache directory. One writes a partial package tarball, the other reads it mid-write. The cache now contains a corrupted entry keyed by its content hash. Every future install that needs this package gets the corrupted version. The only fix is clearing the entire global cache.

**Why it happens:** Content-addressed storage seems safe ("if the hash matches, the content is correct") but the hash is computed AFTER the write completes. During the write, the file exists but is incomplete. On Windows, this is even worse because NTFS doesn't have atomic rename-into-place (you need `MoveFileEx` with `MOVEFILE_REPLACE_EXISTING`).

**Consequences:**
- Corrupted cache entries persist indefinitely (hash lookup succeeds, content is garbage)
- Users report "works on clean install, fails on second install" -- nearly impossible to diagnose
- CI flakiness from parallel cache writes
- On Windows: file locking prevents cleanup without process restart

**Prevention:**
1. **Write-to-temp-then-rename:** Write to `~/.tallow/cache/.tmp-{random}`, verify integrity hash, then `rename()` to final `~/.tallow/cache/{hash}`. On Unix, `rename()` is atomic. On Windows, use `std::fs::rename()` which uses `MoveFileExW`.
2. **File locking:** Use `fs2` crate or manual `flock()`/`LockFileEx()` on a `.lock` file in the cache directory.
3. **Verify after write:** After rename, re-hash the file at its final path to confirm no corruption.
4. **Immutable entries:** Once a cache entry exists, never overwrite it. If the hash exists, skip the write entirely (content-addressed = idempotent).
5. **Cache garbage collection:** `tallow cache clean` command that removes entries not referenced by any lockfile.

**Detection:** Run `tallow install` in two terminals simultaneously. If either fails or produces silent corruption, the cache write path is broken.

**Phase:** Core package manager infrastructure. Must be correct before the cache stores anything.

---

## Moderate Pitfalls

Mistakes that cause significant rework or user-facing bugs, but are recoverable.

---

### Pitfall 8: Registry Protocol That Can't Handle Yanked/Deprecated Packages

**What goes wrong:** You ship the package registry with just name + version + tarball URL. Six months later, a package author discovers a security vulnerability and needs to yank version 1.2.3. But the registry protocol has no concept of yanking, and existing lockfiles point to the vulnerable version with no way to signal the issue.

**Prevention:**
1. Include `yanked: bool` and `deprecated: Option<String>` fields in the registry index from day one
2. The resolver should refuse to select yanked versions unless they're already in the lockfile (Cargo's behavior -- pragmatic)
3. `tallow audit` should check for yanked dependencies
4. Include a `security-advisory` field for CVE references

**Phase:** Registry index format design, before any packages are published.

---

### Pitfall 9: `@legal` Annotations Not Required on Stdlib Calls

**What goes wrong:** The existing `@legal` pass checks that user-defined functions touching the network have `@legal` annotations. But when stdlib functions like `http.get()` or `fetch()` are called, the pass might not recognize them as "network-touching" because they're dispatched through the stdlib runtime, not through user-defined AST nodes.

**Why it happens:** The legal pass walks the AST looking for function calls to known network functions. But stdlib calls may be dispatched differently than user function calls -- they might appear as `MethodCall` on a module namespace rather than a direct `FnCall`. If the legal pass's pattern matching doesn't cover this dispatch path, network operations silently bypass legal requirements.

**Prevention:**
1. Maintain a list of "network-touching" stdlib functions: `fetch`, `http.get`, `http.post`, `http.Client.get`, `net.*`, `db.open` (network DBs)
2. The legal pass should check these against the same rules as user-defined network functions
3. Test: write a function that calls `fetch()` without `@legal` -- it MUST produce E0100
4. Test: write a function that calls `http.Client.get()` without `@legal` -- it MUST produce E0100
5. The stdlib module definitions should declare which functions are "network-touching" so the legal pass doesn't need a hardcoded list

**Detection:** `fn no_legal() { let r = fetch("https://example.com") }` compiles without error. This is a privacy system bypass.

**Phase:** Must be verified when wiring stdlib runtime into the interpreter. Add regression tests immediately.

---

### Pitfall 10: Binary Size Explosion from New Dependencies

**What goes wrong:** The release binary is 7.8MB (v0.2.0). Adding stdlib runtime implementations pulls in new Rust crates for each domain: HTTP (already have ureq), filesystem (std), process (std), crypto (already have ml-kem/sha2), JSON (serde_json), time (chrono), regex (regex crate), compression (flate2/zstd), MIME (already have handling). Each new crate adds 200KB-2MB after LTO. The binary crosses 15MB.

**Why it happens:**
- `regex` crate: ~1MB (Unicode tables)
- `zstd` crate: ~500KB (C library)
- `flate2` crate: ~300KB
- Package manager needs: `semver`, `toml` (already parsing tallow.toml?), `tar`, `http` (if custom registry)
- Each crate brings transitive dependencies

**Prevention:**
1. Audit every new dependency for size impact: `cargo bloat --release --crates`
2. Use `std::fs`, `std::process`, `std::env`, `std::time` for stdlib implementations where possible -- these add zero binary size
3. For regex: consider a lightweight regex engine like `regex-lite` (~100KB vs ~1MB) unless full Unicode support is needed
4. For compression: `miniz_oxide` (pure Rust, smaller) vs `flate2` (C binding, faster)
5. Bundle size budget: set a hard limit (e.g., 12MB) and track per-PR
6. Use Cargo features aggressively to make optional deps opt-in

**Detection:** Track binary size in CI. Any PR that increases binary by >500KB needs justification.

**Phase:** Ongoing concern. Set the size budget before adding new deps.

---

### Pitfall 11: Process Spawning Security Hole

**What goes wrong:** `process.exec(cmd)` takes a string and passes it to the system shell. A Tallow program with `@agent_task(can_execute: false)` calls `process.exec()` through the stdlib and the agent permission check doesn't fire because the check is in the agent_pass (compile-time) but the stdlib dispatch path isn't wired through the same permission system.

**Why it happens:** The agent_pass checks permissions at compile-time against the AST. But if `process.exec()` is dispatched as a stdlib method call, the agent_pass might not recognize it as requiring `can_execute: true`. The compile-time pass and the runtime dispatch need to agree on which stdlib functions require which permissions.

**Prevention:**
1. Map every stdlib function to its required agent permissions:
   - `fs.*` (write operations) -> `can_write: true`
   - `fs.*` (read operations) -> `can_read: true`
   - `process.exec`, `process.spawn` -> `can_execute: true`
   - `db.*` (write operations) -> `can_store: true`
   - `db.*` (read operations) -> `can_query: true`
   - `http.*`, `fetch`, `net.*` -> `can_network: true`
2. The agent_pass MUST check stdlib calls against this permission map at compile time
3. The runtime MUST also check permissions (defense in depth) -- a stdlib call in an agent context should verify the agent's permission set
4. Test: `@agent_task(can_execute: false) fn t() { process.exec("rm -rf /") }` MUST produce E0304

**Detection:** Any stdlib function that accesses external resources (fs, network, process) works inside an `@agent_task` without the corresponding permission flag.

**Phase:** Must be designed before implementing stdlib runtime. The permission map is prerequisite.

---

### Pitfall 12: HTTP Stdlib Without Connection Pooling = Unusable Performance

**What goes wrong:** Each `http.get()` call creates a new TCP connection, does a TLS handshake, sends the request, reads the response, and tears down the connection. For a scraping workload hitting the same domain 1,000 times, this means 1,000 TLS handshakes (~100ms each) = 100 seconds of overhead. Python's `requests.Session` handles this transparently with connection pooling.

**Prevention:**
1. The `http.Client` struct MUST maintain a connection pool internally
2. ureq (already a dependency) supports keep-alive by default through its `Agent` type -- use `ureq::Agent` rather than `ureq::get()` directly
3. The interpreter should maintain a per-`http.Client` instance `ureq::Agent` and reuse it across calls
4. For the codegen/FFI path: the runtime must maintain a static or thread-local Agent
5. `fetch()` (global function) should use a module-level default Agent

**Detection:** Benchmark: `for i in 0..100 { http.get("https://same-domain.com") }` takes >10x longer than with connection reuse.

**Phase:** HTTP stdlib implementation. Use ureq's Agent from day one.

---

### Pitfall 13: Package Cache Path Differs on Windows vs Linux

**What goes wrong:** The global package cache defaults to `~/.tallow/cache/` on Linux and `%LOCALAPPDATA%\tallow\cache\` on Windows (per the existing install.ps1 pattern). But the package manager hardcodes Linux paths, packages installed on Windows have different cache paths than expected, and `tallow clean` misses cached packages.

**Prevention:**
1. Use the `dirs` crate (already a dependency!) for platform-appropriate paths:
   - Cache: `dirs::cache_dir()` -> `~/.cache/tallow/` (Linux) / `%LOCALAPPDATA%\tallow\cache\` (Windows)
   - Config: `dirs::config_dir()` -> `~/.config/tallow/` (Linux) / `%APPDATA%\tallow\config\` (Windows)
   - Data: `dirs::data_dir()` -> `~/.local/share/tallow/` (Linux) / `%APPDATA%\tallow\data\` (Windows)
2. Support `TALLOW_CACHE_DIR` env var override for CI environments
3. Always use `PathBuf` never `format!("~/.tallow/cache/{}", name)`
4. Test: check that `tallow cache dir` returns a valid, writable path on both platforms

**Detection:** Run `tallow install` on Windows. Check whether cache is written to the correct Windows path or a Linux-style path.

**Phase:** Package manager infrastructure, before first cache write.

---

### Pitfall 14: Workspace Support Missing from Day One

**What goes wrong:** You ship `tallow add`, `tallow install`, `tallow.toml` for single-package projects. Then users want monorepos (common in enterprise). Adding workspace support (multiple `tallow.toml` files, shared lockfile, inter-package references) requires restructuring the project manifest format, the resolver, the lockfile format, and the CLI commands. This is a near-rewrite of the package manager.

**Why it happens:** Cargo, npm, pnpm all struggled with this. Cargo workspaces were a v1.x addition. npm workspaces came in v7 (6 years after npm). pnpm had workspaces from early on (easier architecture). Adding workspaces later always causes format breaks.

**Prevention:**
1. Design `tallow.toml` to support workspaces from day one, even if the implementation is deferred:
   ```toml
   [workspace]
   members = ["packages/*"]
   ```
2. The lockfile format should support multi-package resolution (one lockfile, multiple root packages)
3. The resolver should accept a list of root packages, not assume a single root
4. Don't implement workspaces yet -- but don't make design decisions that prevent them

**Detection:** Review `tallow.toml` format. If adding a `[workspace]` section would require a breaking format change, the format is wrong.

**Phase:** tallow.toml format design, before v0.3 ships.

---

## Minor Pitfalls

Issues that cause developer friction or minor bugs, easily fixable.

---

### Pitfall 15: JSON Stdlib Double-Parsing

**What goes wrong:** `json.parse(text)` returns a Tallow value (map/array/string). But the interpreter already uses `serde_json` internally. If the JSON stdlib re-parses with its own implementation, there will be subtle differences in number handling (i128 vs f64), Unicode escaping, and error messages between the "internal" JSON and the "stdlib" JSON.

**Prevention:**
1. Use `serde_json::Value` as the canonical JSON representation
2. Map directly to Tallow values: Object -> Map, Array -> Array, Number -> Int or Float, String -> String, Bool -> Bool, Null -> nil
3. Don't write a custom JSON parser

**Phase:** JSON stdlib implementation.

---

### Pitfall 16: Temp Files Not Cleaned Up in Tests

**What goes wrong:** `fs.temp_file()` and `fs.temp_dir()` create temporary resources. In the interpreter, "auto-deletes on scope exit" is hard to implement (no RAII in a tree-walking interpreter). Test suite runs create thousands of temp files that are never cleaned up.

**Prevention:**
1. Track temp paths in the interpreter state
2. Clean up all tracked temp paths when the interpreter is dropped (Rust `Drop` trait on `Interpreter`)
3. For tests: wrap each test in a scope that cleans up temps
4. For production: use OS temp dir (`std::env::temp_dir()`) and accept that OS handles eventual cleanup

**Phase:** fs stdlib implementation.

---

### Pitfall 17: Time Stdlib Timezone Assumptions

**What goes wrong:** `time.now()` returns a timestamp. But in what timezone? UTC? Local? The stdlib documentation says "unix timestamp" but the implementation uses `chrono::Local::now()` on the developer's machine. Tests that compare timestamps break when run in different timezones or CI environments.

**Prevention:**
1. `time.now()` returns UTC always. Document this prominently.
2. `time.now_local()` returns local time explicitly
3. All timestamp comparisons in tests use UTC
4. Use `chrono::Utc::now()` not `chrono::Local::now()` as default

**Phase:** Time stdlib implementation.

---

### Pitfall 18: `tallow add` Without Version Constraint = Future Breakage

**What goes wrong:** `tallow add tallow-html` adds the dependency without a version constraint (or with `"*"`). The lockfile pins the exact version, but on the next `tallow update`, the latest version (possibly with breaking API changes) is pulled in.

**Prevention:**
1. `tallow add tallow-html` should resolve the latest version and add `tallow-html = "^0.3"` (compatible range)
2. `tallow add tallow-html@0.3.2` adds exact version
3. Default to caret (`^`) semantics: `^0.3.2` means `>=0.3.2, <0.4.0`
4. Warn if adding a 0.x dependency (pre-1.0 = any minor bump can break)

**Phase:** `tallow add` command implementation.

---

## Phase-Specific Warnings

| Phase Topic | Likely Pitfall | Mitigation |
|-------------|---------------|------------|
| Interpreter stdlib dispatch | Monolith collapse (#1) | Extract StdlibDispatcher before adding any stdlib |
| Dependency resolver | Exponential blowup (#2) | Use PubGrub crate, not hand-rolled |
| Lockfile format | Can't evolve (#3) | Version field, over-design fields |
| Privacy + fs/http stdlib | Privacy leak (#4) | Design privacy boundary for stdlib I/O |
| fs module | Windows paths (#5) | Use std::path, test on Windows |
| Codegen stdlib | FFI explosion (#6) | Unified dispatch function pattern |
| Global cache | Corruption (#7) | Atomic write-then-rename |
| Legal pass | Missing stdlib checks (#9) | Permission map for all stdlib functions |
| Binary size | Dependency bloat (#10) | Size budget, audit per-dep |
| Agent permissions | Stdlib bypass (#11) | Compile-time + runtime permission checks |
| HTTP stdlib | No connection pooling (#12) | Use ureq::Agent from day one |
| Cache paths | Platform divergence (#13) | Use dirs crate consistently |
| Project format | No workspace support (#14) | Design tallow.toml for future workspace |

## Integration Risk Matrix

These pitfalls interact with each other. The highest-risk combinations:

| Pitfall A | Pitfall B | Combined Risk |
|-----------|-----------|---------------|
| Privacy leak (#4) | Legal pass gap (#9) | **SEVERE** -- Both bypass the core value proposition simultaneously. A function reads personal data via `fs.read_file` without `@legal` and without privacy typing. |
| Agent bypass (#11) | Process exec security | **SEVERE** -- An agent escapes its sandbox via stdlib dispatch. |
| Interpreter monolith (#1) | FFI explosion (#6) | **HIGH** -- Both the interpreter and codegen become unmaintainable. Fix #1 first, then #6 follows the same pattern. |
| Lockfile format (#3) | Workspace support (#14) | **HIGH** -- A lockfile format that can't represent workspaces blocks the most common enterprise use case. |
| Cache corruption (#7) | Windows file locking (#5) | **HIGH** -- Windows file semantics make atomic cache writes harder. The rename pattern needs `MoveFileExW`, not just `std::fs::rename`. |

## Existing Code Hotspots

Areas of the current codebase most likely to cause problems when adding package management + stdlib:

| File | Lines | Risk | Why |
|------|-------|------|-----|
| `interp.rs` | 22,649 | **CRITICAL** | Every stdlib function adds match arms here. Must extract dispatcher first. |
| `codegen.rs` | 11,232 | **HIGH** | Every FFI function adds declare + call emission. Needs unified dispatch. |
| `main.rs` | 1,996 | **MODERATE** | New CLI subcommands (add, remove, update, install, cache) add ~500 lines. Consider extracting CLI into submodules. |
| `typeck.rs` | 2,328 | **MODERATE** | Must recognize stdlib types (Response, FileInfo, Output) and their privacy qualifiers. |
| `legal_pass.rs` | 1,191 | **MODERATE** | Must detect network-touching stdlib calls. |
| `privacy_pass.rs` | 964 | **MODERATE** | Must handle privacy qualifiers on stdlib return types. |
| `agent_pass.rs` | 1,318 | **MODERATE** | Must check agent permissions against stdlib function calls. |

## Sources

- Direct codebase analysis of Tallow v0.2.0 (22 source files, 63,715 LOC)
- Cargo lockfile v4 format migration (Rust 2024)
- npm package-lock.json v1/v2/v3 migration history
- PubGrub algorithm (Natalie Weizenbaum, Dart team, 2018)
- pnpm content-addressed storage architecture
- uv resolver design (Astral, 2024-2025, PubGrub-based)
- Confidence: HIGH for codebase-specific pitfalls (direct analysis), MEDIUM for package manager design patterns (training data, well-documented domain)
