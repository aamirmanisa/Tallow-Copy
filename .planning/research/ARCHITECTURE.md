# Architecture Patterns: Package Management + Stdlib Runtime

**Domain:** Programming language toolchain (package manager + stdlib runtime integration)
**Researched:** 2026-03-04
**Confidence:** HIGH (based on existing codebase analysis + established patterns from Cargo, uv, pnpm, Go modules)

---

## Recommended Architecture

### High-Level Component Map

```
tallow.toml (manifest)
     |
     v
+------------------+     +------------------+     +------------------+
| Package Manager  |---->| Dependency Graph  |---->| Global Cache     |
| (src/pkg/)       |     | (resolver)        |     | (content-addr)   |
+------------------+     +------------------+     +------------------+
     |                                                    |
     v                                                    v
+------------------+     +------------------+     +------------------+
| Lockfile         |     | Import Resolver   |<----| Local Vendor     |
| (tallow.lock)      |     | (main.rs updated) |     | (tallow_modules/)  |
+------------------+     +------------------+     +------------------+
                               |
              +----------------+----------------+
              |                                 |
              v                                 v
+------------------+                   +------------------+
| Interpreter      |                   | Codegen          |
| (interp.rs)      |                   | (codegen.rs)     |
| stdlib dispatch  |                   | stdlib FFI link  |
+------------------+                   +------------------+
              |                                 |
              v                                 v
+------------------+                   +------------------+
| Stdlib Runtime   |                   | Runtime Shim     |
| (src/stdlib/)    |                   | (src/runtime/)   |
| Rust impls       |                   | extern "C" FFI   |
+------------------+                   +------------------+
```

### Component Boundaries

| Component | Responsibility | Communicates With | New/Modified |
|-----------|---------------|-------------------|--------------|
| `src/pkg/manifest.rs` | Parse `tallow.toml` `[dependencies]` section into typed structs | resolver, CLI | **NEW** |
| `src/pkg/resolver.rs` | SAT-based dependency resolution, version constraint solving | manifest, registry, cache | **NEW** |
| `src/pkg/lockfile.rs` | Read/write `tallow.lock` (deterministic, content-hashed) | resolver, cache | **NEW** |
| `src/pkg/registry.rs` | Registry client (HTTP + local filesystem registries) | resolver, cache | **NEW** |
| `src/pkg/cache.rs` | Content-addressed global cache (`~/.tallow/cache/`) | resolver, lockfile, vendor | **NEW** |
| `src/pkg/mod.rs` | Re-exports, `PackageManager` facade struct | main.rs CLI | **NEW** |
| `src/stdlib/` | Rust implementations of all stdlib module functions | interp.rs, runtime/ | **NEW** |
| `src/stdlib/fs.rs` | `tallow.fs` runtime: read_file, write_file, mkdir, stat, etc. | interp.rs | **NEW** |
| `src/stdlib/time.rs` | `tallow.time` runtime: now(), sleep(), Duration, Timestamp | interp.rs | **NEW** |
| `src/stdlib/env.rs` | `tallow.env` runtime: get, set, cwd, home, args | interp.rs | **NEW** |
| `src/stdlib/process.rs` | `tallow.process` runtime: exec, spawn, kill | interp.rs | **NEW** |
| `src/stdlib/json_rt.rs` | `tallow.json` runtime: parse, stringify, JsonValue | interp.rs | **NEW** |
| `src/stdlib/regex_rt.rs` | `tallow.regex` runtime: compile, match, replace | interp.rs | **NEW** |
| `src/stdlib/math_rt.rs` | `tallow.math` runtime: trig, exp, log, rounding | interp.rs | **NEW** |
| `src/stdlib/log_rt.rs` | `tallow.log` runtime: structured logging with privacy | interp.rs | **NEW** |
| `src/stdlib/url_rt.rs` | `tallow.url` runtime: parse, encode, decode | interp.rs | **NEW** |
| `src/stdlib/html_rt.rs` | `tallow.html` runtime: parse HTML, CSS selectors | interp.rs | **NEW** |
| `src/stdlib/compress_rt.rs` | `tallow.compress` runtime: gzip, zstd, brotli | interp.rs | **NEW** |
| `src/stdlib/crypto_rt.rs` | `tallow.crypto` runtime: hash, encrypt (extends existing) | interp.rs | **NEW** |
| `src/stdlib/mod.rs` | Dispatch table mapping module paths to implementations | interp.rs | **NEW** |
| `src/runtime/` | FFI shim layer for compiled binaries (extends existing) | codegen.rs, clang | **MODIFIED** |
| `src/interp.rs` | Stdlib dispatch via module-qualified names | stdlib/ | **MODIFIED** |
| `src/codegen.rs` | Emit FFI calls for stdlib functions | runtime/ | **MODIFIED** |
| `src/main.rs` | New CLI subcommands: add, remove, update, publish | pkg/ | **MODIFIED** |
| `src/main.rs` | Enhanced import resolution for packages | pkg/cache | **MODIFIED** |

---

## Data Flow: Package Resolution

### 1. `tallow add some-package` Flow

```
User runs: tallow add some-package@^1.0

main.rs (CLI)
  |
  v
pkg/manifest.rs
  |- Read tallow.toml
  |- Parse [dependencies] section
  |- Add "some-package = \"^1.0\"" to [dependencies]
  |- Write updated tallow.toml
  |
  v
pkg/resolver.rs
  |- Read existing tallow.lock (if any)
  |- Query registry for some-package versions
  |- Resolve version constraints (SAT solver)
  |- Build full dependency graph
  |- Output: resolved set of (name, version, hash) tuples
  |
  v
pkg/lockfile.rs
  |- Write tallow.lock with exact versions + content hashes
  |
  v
pkg/cache.rs
  |- Check global cache ~/.tallow/cache/<hash>/
  |- If miss: download tarball from registry
  |- Extract to cache (content-addressed by SHA-256)
  |- Symlink/copy to local tallow_modules/<name>/
```

### 2. `tallow run main.tl` Flow (with dependencies)

```
main.rs
  |
  v
resolve_imports()
  |- For "import tallow.*": dispatch to stdlib (unchanged)
  |- For "import foo.bar":
  |   |- First check src/foo/bar.tl (local, unchanged)
  |   |- Then check tallow_modules/foo/src/bar.tl (package)
  |   |- Then check tallow_modules/foo/bar.tl (package flat)
  |
  v
Interpreter.run()
  |- For stdlib calls (e.g., "fs.read_file"):
  |   |- check imports list for "tallow.fs"
  |   |- dispatch to stdlib::fs::read_file() (Rust impl)
  |
  |- For package calls:
  |   |- Already merged into AST by resolve_imports()
  |   |- Execute as normal user-defined functions
```

### 3. `tallow build main.tl` Flow (with stdlib)

```
main.rs
  |
  v
codegen.rs
  |- Emit LLVM IR for user code
  |- For stdlib calls (e.g., fs.read_file):
  |   |- Emit: call ptr @tallow_fs_read_file(ptr %path)
  |
  v
Runtime shim (src/runtime/)
  |- runtime/fs.rs exports extern "C" fn tallow_fs_read_file()
  |- runtime/time.rs exports extern "C" fn tallow_time_now()
  |- etc.
  |
  v
clang links: user.ll + libtallow.a -> native binary
```

---

## Detailed Design: Package Manager (`src/pkg/`)

### Manifest Format (tallow.toml extensions)

The existing `tallow.toml` already has a `[dependencies]` section (empty). The format:

```toml
[dependencies]
tallow-html = "0.3"              # exact or semver
tallow-db   = "^0.2"             # caret range
some-lib  = { version = "1.0", git = "https://..." }  # git dep
local-lib = { path = "../my-lib" }                     # path dep

[dev-dependencies]
tallow-test-helpers = "0.1"
```

### `src/pkg/manifest.rs`

```rust
pub struct Manifest {
    pub package: PackageInfo,
    pub dependencies: IndexMap<String, Dependency>,
    pub dev_dependencies: IndexMap<String, Dependency>,
    pub legal: Option<LegalConfig>,
    pub build: Option<BuildConfig>,
    pub runtime: Option<RuntimeConfig>,
    pub constitution: Option<ConstitutionConfig>,
}

pub struct PackageInfo {
    pub name: String,
    pub version: semver::Version,
    pub author: String,
    pub license: String,
}

pub enum Dependency {
    Simple(String),                    // "^1.0"
    Detailed {
        version: Option<String>,
        git: Option<String>,
        branch: Option<String>,
        path: Option<String>,
    },
}

impl Manifest {
    pub fn load(path: &Path) -> Result<Manifest>;
    pub fn save(&self, path: &Path) -> Result<()>;
    pub fn add_dep(&mut self, name: &str, version: &str);
    pub fn remove_dep(&mut self, name: &str);
}
```

**Why IndexMap:** Preserves insertion order when serializing back to TOML, so the file doesn't get shuffled on every `tallow add`.

**TOML parsing approach:** Use hand-written parser (the constitution_pass already does basic TOML parsing). For v0.3, a simple hand-written TOML parser is sufficient since we only need `[dependencies]` key-value pairs. This avoids adding the `toml` crate as a dependency. If the hand-written approach becomes unwieldy for nested tables, add `toml` crate later.

### `src/pkg/resolver.rs`

```rust
pub struct ResolvedPackage {
    pub name: String,
    pub version: semver::Version,
    pub content_hash: String,       // SHA-256 of tarball
    pub dependencies: Vec<String>,  // resolved dep names
    pub source: PackageSource,
}

pub enum PackageSource {
    Registry { url: String },
    Git { url: String, rev: String },
    Path { path: PathBuf },
}

pub struct Resolver {
    registry: Box<dyn RegistryClient>,
    cache: Cache,
}

impl Resolver {
    pub fn resolve(
        &self,
        manifest: &Manifest,
        lockfile: Option<&Lockfile>,
    ) -> Result<Vec<ResolvedPackage>>;
}
```

**Resolution algorithm:** Use a greedy resolution strategy (not full SAT) for v0.3. Tallow's package ecosystem starts fresh, so complex version conflicts are unlikely initially. Walk the dependency tree depth-first, pick the highest compatible version, fail on conflict. This matches Go modules' MVS (Minimum Version Selection) philosophy. Upgrade to SAT (like pubgrub) if/when the ecosystem requires it.

### `src/pkg/lockfile.rs`

```rust
pub struct Lockfile {
    pub version: u32,               // lockfile format version
    pub packages: Vec<LockedPackage>,
}

pub struct LockedPackage {
    pub name: String,
    pub version: String,
    pub source: String,
    pub checksum: String,           // "sha256:<hex>"
    pub dependencies: Vec<String>,
}

impl Lockfile {
    pub fn load(path: &Path) -> Result<Option<Lockfile>>;
    pub fn save(&self, path: &Path) -> Result<()>;
}
```

**Lockfile format:** Plain text, deterministic ordering (sorted by name). Human-readable, diffable. Format:

```
# This file is auto-generated by tallow. Do not edit.
# tallow.lock v1

[[package]]
name = "tallow-html"
version = "0.3.1"
source = "registry+https://pkg.tallow-lang.org"
checksum = "sha256:abc123..."
dependencies = ["tallow-http"]

[[package]]
name = "tallow-http"
version = "0.2.0"
source = "registry+https://pkg.tallow-lang.org"
checksum = "sha256:def456..."
```

### `src/pkg/cache.rs`

```rust
pub struct Cache {
    root: PathBuf,  // ~/.tallow/cache/
}

impl Cache {
    pub fn new() -> Result<Cache>;           // uses dirs::cache_dir()
    pub fn has(&self, hash: &str) -> bool;
    pub fn get_path(&self, hash: &str) -> PathBuf;
    pub fn store(&self, hash: &str, tarball: &[u8]) -> Result<PathBuf>;
    pub fn link_to_project(&self, hash: &str, project_modules: &Path, name: &str) -> Result<()>;
    pub fn gc(&self, keep: &HashSet<String>) -> Result<u64>;  // returns bytes freed
}
```

**Cache layout:**

```
~/.tallow/
  cache/
    sha256-abc123.../           # content-addressed
      tallow-html-0.3.1/
        tallow.toml
        src/
          mod.tl
          parser.tl
    sha256-def456.../
      tallow-http-0.2.0/
        ...
  registries/
    pkg.tallow-lang.org/
      index.json                # cached registry index
```

**Why content-addressed:** Same package content = same hash = shared across all projects on the machine. Exactly like pnpm's approach. Eliminates duplication. `link_to_project` creates a symlink (Unix) or junction (Windows) from `tallow_modules/` to the cache entry.

### `src/pkg/registry.rs`

```rust
pub trait RegistryClient {
    fn query(&self, name: &str) -> Result<Vec<PackageVersion>>;
    fn download(&self, name: &str, version: &str) -> Result<Vec<u8>>;
}

pub struct HttpRegistry {
    base_url: String,
    // uses existing ureq dependency
}

pub struct LocalRegistry {
    path: PathBuf,
}

pub struct PackageVersion {
    pub version: semver::Version,
    pub checksum: String,
    pub dependencies: IndexMap<String, String>,
    pub yanked: bool,
}
```

**v0.3 scope:** Ship with `LocalRegistry` (filesystem-based, for testing) + `HttpRegistry` client. The hosted registry server (`pkg.tallow-lang.org`) is explicitly out of scope per PROJECT.md. The HTTP registry client is ready for when the server ships in v0.4.

---

## Detailed Design: Stdlib Runtime (`src/stdlib/`)

### Dispatch Architecture

The interpreter currently dispatches builtins via a massive match statement in `call_function()` (lines ~1700-3283 of interp.rs). Stdlib functions like `read_file`, `write_file`, `fetch` are matched by raw string name.

**Problem:** This approach doesn't scale. Adding 100+ stdlib functions to the existing match arms would make the ~22K-line interp.rs even more unwieldy.

**Solution:** Extract stdlib dispatch into a separate module tree. The interpreter checks imports, then delegates qualified calls to the appropriate stdlib module.

### `src/stdlib/mod.rs` (Dispatch Table)

```rust
use crate::interp::Value;

pub mod fs;
pub mod time;
pub mod env;
pub mod process;
pub mod json;
pub mod regex;
pub mod math;
pub mod log;
pub mod url;
pub mod html;
pub mod compress;
pub mod crypto;
pub mod config;
pub mod mime;
pub mod rand;

pub type StdlibResult = Result<Value, String>;

/// Dispatch a stdlib function call.
/// Returns None if the function is not a stdlib function.
pub fn dispatch(
    module: &str,       // "fs", "time", "env", etc.
    function: &str,     // "read_file", "now", "get", etc.
    args: Vec<Value>,
) -> Option<StdlibResult> {
    match module {
        "fs"       => fs::dispatch(function, args),
        "time"     => time::dispatch(function, args),
        "env"      => env::dispatch(function, args),
        "process"  => process::dispatch(function, args),
        "json"     => json::dispatch(function, args),
        "regex"    => regex::dispatch(function, args),
        "math"     => math::dispatch(function, args),
        "log"      => log::dispatch(function, args),
        "url"      => url::dispatch(function, args),
        "html"     => html::dispatch(function, args),
        "compress" => compress::dispatch(function, args),
        "crypto"   => crypto::dispatch(function, args),
        "config"   => config::dispatch(function, args),
        "mime"     => mime::dispatch(function, args),
        "rand"     => rand::dispatch(function, args),
        _          => None,
    }
}

/// Dispatch a method call on a stdlib object (e.g., doc.select(...)).
/// Returns None if not handled.
pub fn dispatch_method(
    object: &Value,
    method: &str,
    args: Vec<Value>,
) -> Option<StdlibResult> {
    // Match on Value variant to determine which module handles it
    match object {
        Value::Struct { name, .. } => match name.as_str() {
            "Document" | "Element" => html::dispatch_method(object, method, args),
            "Regex"    => regex::dispatch_method(object, method, args),
            "URL"      => url::dispatch_method(object, method, args),
            "Timestamp" | "Duration" => time::dispatch_method(object, method, args),
            "Process"  => process::dispatch_method(object, method, args),
            "FileInfo" => fs::dispatch_method(object, method, args),
            "JsonValue" => json::dispatch_method(object, method, args),
            _          => None,
        },
        _ => None,
    }
}
```

### Example Module: `src/stdlib/fs.rs`

```rust
use crate::interp::Value;
use super::StdlibResult;

pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    Some(match function {
        "read_file" => read_file(args),
        "read_bytes" => read_bytes(args),
        "write_file" => write_file(args),
        "write_bytes" => write_bytes(args),
        "append_file" => append_file(args),
        "exists" => exists(args),
        "is_file" => is_file(args),
        "is_dir" => is_dir(args),
        "mkdir" => mkdir(args),
        "remove_dir" => remove_dir(args),
        "remove_dir_all" => remove_dir_all(args),
        "list_dir" => list_dir(args),
        "copy" => copy(args),
        "rename" => rename(args),
        "file_size" => file_size(args),
        "stat" => stat(args),
        "read_lines" => read_lines(args),
        "delete_file" => delete_file(args),
        "create_file" => create_file(args),
        "temp_file" => temp_file(args),
        "temp_dir" => temp_dir(args),
        _ => return None,
    })
}

fn read_file(args: Vec<Value>) -> StdlibResult {
    let path = args.first().map(|v| v.as_string()).unwrap_or_default();
    match std::fs::read_to_string(&path) {
        Ok(contents) => Ok(Value::Ok(Box::new(Value::String(contents)))),
        Err(e) => Ok(Value::Err(Box::new(Value::String(e.to_string())))),
    }
}

fn write_file(args: Vec<Value>) -> StdlibResult {
    let path = args.first().map(|v| v.as_string()).unwrap_or_default();
    let content = args.get(1).map(|v| v.as_string()).unwrap_or_default();
    match std::fs::write(&path, &content) {
        Ok(()) => Ok(Value::Ok(Box::new(Value::Nil))),
        Err(e) => Ok(Value::Err(Box::new(Value::String(e.to_string())))),
    }
}

fn exists(args: Vec<Value>) -> StdlibResult {
    let path = args.first().map(|v| v.as_string()).unwrap_or_default();
    Ok(Value::Bool(std::path::Path::new(&path).exists()))
}

fn is_file(args: Vec<Value>) -> StdlibResult {
    let path = args.first().map(|v| v.as_string()).unwrap_or_default();
    Ok(Value::Bool(std::path::Path::new(&path).is_file()))
}

fn is_dir(args: Vec<Value>) -> StdlibResult {
    let path = args.first().map(|v| v.as_string()).unwrap_or_default();
    Ok(Value::Bool(std::path::Path::new(&path).is_dir()))
}

fn mkdir(args: Vec<Value>) -> StdlibResult {
    let path = args.first().map(|v| v.as_string()).unwrap_or_default();
    match std::fs::create_dir_all(&path) {
        Ok(()) => Ok(Value::Ok(Box::new(Value::Nil))),
        Err(e) => Ok(Value::Err(Box::new(Value::String(e.to_string())))),
    }
}

fn list_dir(args: Vec<Value>) -> StdlibResult {
    let path = args.first().map(|v| v.as_string()).unwrap_or_default();
    match std::fs::read_dir(&path) {
        Ok(entries) => {
            let names: Vec<Value> = entries
                .filter_map(|e| e.ok())
                .map(|e| Value::String(e.file_name().to_string_lossy().to_string()))
                .collect();
            Ok(Value::Ok(Box::new(Value::Array(names))))
        }
        Err(e) => Ok(Value::Err(Box::new(Value::String(e.to_string())))),
    }
}

fn stat(args: Vec<Value>) -> StdlibResult {
    let path = args.first().map(|v| v.as_string()).unwrap_or_default();
    match std::fs::metadata(&path) {
        Ok(meta) => {
            let modified = meta.modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let created = meta.created()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            Ok(Value::Struct {
                name: "FileInfo".to_string(),
                fields: vec![
                    ("path".to_string(), Value::String(path)),
                    ("size".to_string(), Value::Int(meta.len() as i128)),
                    ("is_file".to_string(), Value::Bool(meta.is_file())),
                    ("is_dir".to_string(), Value::Bool(meta.is_dir())),
                    ("modified".to_string(), Value::Int(modified as i128)),
                    ("created".to_string(), Value::Int(created as i128)),
                ],
            })
        }
        Err(e) => Ok(Value::Err(Box::new(Value::String(e.to_string())))),
    }
}

// ... remaining functions follow same pattern
```

### Integration Point: Interpreter Modification

The key change to `interp.rs` is adding stdlib dispatch **before** user-defined function lookup in `call_function()`.

**Current flow** (interp.rs ~line 1700):
```
match name {
    "print" => ...
    "read_file" => ...    // flat namespace
    "write_file" => ...
    "fetch" => ...
    "db.memory" => ...
    // ... 100+ match arms
    _ => {} // fall through to user functions
}
```

**New flow:**
```rust
// In call_function(), after existing builtins like "print", "assert", etc.
// but BEFORE user-defined function lookup:

// Check for module-qualified stdlib calls (e.g., "fs.read_file")
if let Some(dot_pos) = name.find('.') {
    let module = &name[..dot_pos];
    let function = &name[dot_pos + 1..];

    // Check if this module was imported
    let module_imported = self.imports.iter().any(|i| {
        i == &format!("tallow.{module}") || i.starts_with(&format!("tallow.{module}."))
    });

    if module_imported {
        if let Some(result) = crate::stdlib::dispatch(module, function, positional.clone()) {
            return result.map_err(|e| RuntimeError::Error(e));
        }
    }
}

// Backwards compat: keep existing flat builtins (read_file, write_file, fetch, db.*)
// These work without import statements, matching v0.1/v0.2 behavior
match name {
    "read_file" => { /* existing code, delegates to stdlib::fs internally */ }
    // ...
}
```

**Backwards compatibility:** The existing flat-namespace builtins (`read_file`, `write_file`, `fetch`, `db.memory`, etc.) MUST continue working without import statements. This is critical because all existing tests and user code rely on them. The module-qualified dispatch is *additive*.

### Integration Point: Method Dispatch

For stdlib objects (Document, Regex, URL, etc.), methods are dispatched via `call_method()`:

```rust
// In call_method(), add early check before existing struct dispatch:
if let Some(result) = crate::stdlib::dispatch_method(&object, method, args.clone()) {
    return result.map_err(|e| RuntimeError::Error(e));
}
```

### Integration Point: Codegen (LLVM IR)

For compiled binaries, stdlib functions need FFI wrappers in `src/runtime/`:

```
src/runtime/
  mod.rs          (existing — add new module declarations)
  browser.rs      (existing)
  fetch.rs        (existing)
  fs.rs           (NEW — extern "C" fn tallow_fs_read_file, etc.)
  time.rs         (NEW — extern "C" fn tallow_time_now, etc.)
  env.rs          (NEW — extern "C" fn tallow_env_get, etc.)
  process.rs      (NEW — extern "C" fn tallow_process_exec, etc.)
  json.rs         (NEW — extern "C" fn tallow_json_parse, etc.)
  regex.rs        (NEW — extern "C" fn tallow_regex_compile, etc.)
  math.rs         (NEW — extern "C" fn tallow_math_sin, etc.)
```

In `codegen.rs`, add FFI declarations:

```rust
// In emit_preamble(), extend FFI declarations:
ir.push_str("declare ptr @tallow_fs_read_file(ptr)\n");
ir.push_str("declare i32 @tallow_fs_write_file(ptr, ptr)\n");
ir.push_str("declare i1 @tallow_fs_exists(ptr)\n");
ir.push_str("declare i64 @tallow_time_now()\n");
ir.push_str("declare void @tallow_time_sleep(i64)\n");
ir.push_str("declare ptr @tallow_env_get(ptr)\n");
// ... etc.
```

In call emission:

```rust
// In emit_call(), when we encounter a module-qualified stdlib call:
"fs.read_file" | "fs::read_file" => {
    let path = self.emit_expr(&args[0].value)?;
    let path_str = self.coerce_to_string(&path)?;
    let result = self.fresh_reg();
    self.emit_line(&format!("{result} = call ptr @tallow_fs_read_file(ptr {path_str})"));
    return Ok(LLValue::new(result, LLType::I8Ptr));
}
```

---

## Integration Point: Import Resolution Enhancement

The existing `resolve_imports()` in `main.rs` (line 460-577) handles:
1. `import tallow.*` -- skipped (stdlib builtins)
2. `import foo.bar` -- resolves to `src/foo/bar.tl`

Must be extended to also check:
3. `import foo.bar` -- resolves to `tallow_modules/foo/src/bar.tl` (package dependency)

```rust
// In resolve_imports_recursive(), after "Skip stdlib imports (tallow.*)"
// and after checking src/ candidates, add package resolution:

// Check tallow_modules/ (package dependencies)
let pkg_candidates = [
    project_root.join("tallow_modules").join(&import.path[0]).join("src").join(&rel_path.strip_prefix(&import.path[0]).unwrap_or(&rel_path)).with_extension("nx"),
    project_root.join("tallow_modules").join(&import.path.iter().collect::<PathBuf>()).with_extension("nx"),
    project_root.join("tallow_modules").join(&import.path[0]).join("src/mod.tl"),
];
```

---

## Integration Point: CLI Extensions

New subcommands in `main.rs`:

```rust
#[derive(Subcommand)]
enum Command {
    // ... existing commands ...

    /// Add a dependency
    Add {
        #[arg()]
        package: String,            // "package-name" or "package-name@^1.0"
        #[arg(long)]
        dev: bool,                  // --dev flag for dev dependencies
    },

    /// Remove a dependency
    Remove {
        #[arg()]
        package: String,
    },

    /// Update dependencies
    Update {
        #[arg()]
        package: Option<String>,    // specific package or all
    },

    /// Install dependencies from lockfile
    Install,

    /// Publish package to registry
    Publish {
        #[arg(long)]
        registry: Option<String>,
    },
}
```

---

## Patterns to Follow

### Pattern 1: Module-Scoped Dispatch (Stdlib)

**What:** Each stdlib module has its own `dispatch()` function that maps function names to implementations. A central dispatcher routes by module name.

**When:** Any time a Tallow program calls a function from `tallow.*` module.

**Why:** Keeps the interpreter's match statement manageable. Each module is independently testable. Adding new stdlib functions doesn't require touching the central dispatcher.

```rust
// src/stdlib/time.rs
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    Some(match function {
        "now" => now(args),
        "sleep" => sleep(args),
        "monotonic" => monotonic(args),
        "parse_iso" => parse_iso(args),
        _ => return None,
    })
}

fn now(_args: Vec<Value>) -> StdlibResult {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    Ok(Value::Struct {
        name: "Timestamp".to_string(),
        fields: vec![("nanos".to_string(), Value::Int(nanos as i128))],
    })
}
```

### Pattern 2: Content-Addressed Cache with Symlinks

**What:** Store package tarballs/sources in a global cache keyed by content hash. Project-local `tallow_modules/` contains symlinks to cache entries.

**When:** Package installation and dependency resolution.

**Why:** Eliminates duplicate storage across projects. Matches pnpm's proven approach. Fast installs (no copy, just link). Warm installs become O(number of new deps), not O(total deps).

```rust
// Cache entry creation
fn store_package(&self, tarball: &[u8], name: &str, version: &str) -> Result<PathBuf> {
    let hash = sha256_hex(tarball);
    let cache_dir = self.root.join(format!("sha256-{hash}"));
    if !cache_dir.exists() {
        std::fs::create_dir_all(&cache_dir)?;
        extract_tarball(tarball, &cache_dir)?;
    }
    Ok(cache_dir)
}

// Project linking (Windows: junction, Unix: symlink)
fn link_to_project(&self, cache_path: &Path, modules_dir: &Path, name: &str) -> Result<()> {
    let link_path = modules_dir.join(name);
    #[cfg(unix)]
    std::os::unix::fs::symlink(cache_path, &link_path)?;
    #[cfg(windows)]
    junction::create(cache_path, &link_path)?;
    Ok(())
}
```

### Pattern 3: Layered Import Resolution

**What:** Import statements resolve through a priority chain: stdlib -> local src/ -> tallow_modules/ packages.

**When:** Every `import` statement at compile time.

**Why:** Stdlib always wins (can't be shadowed by packages). Local code takes priority over packages (allows overriding). Packages are fallback.

```
Resolution order:
1. import tallow.fs     -> built-in stdlib dispatch (highest priority)
2. import utils.math  -> src/utils/math.tl (local project)
3. import html_parser -> tallow_modules/html_parser/src/mod.tl (package)
```

### Pattern 4: Dual-Path Stdlib (Interpreter + Codegen)

**What:** Every stdlib function has two implementations: one in `src/stdlib/` (Rust, used by interpreter) and one in `src/runtime/` (extern "C" FFI, used by compiled binaries).

**When:** All stdlib functions that need to work in both `tallow run` and `tallow build`.

**Why:** The interpreter calls Rust functions directly (fast, no FFI overhead). Compiled binaries call through C FFI (links via clang). This matches the existing pattern used for `fetch()` and browser operations.

```
tallow.fs.read_file()
  |
  +--> Interpreter: crate::stdlib::fs::read_file()  [direct Rust call]
  |
  +--> Codegen:     @tallow_fs_read_file()             [LLVM IR -> FFI]
              |
              +--> runtime::fs::tallow_fs_read_file()  [extern "C"]
```

---

## Anti-Patterns to Avoid

### Anti-Pattern 1: Monolithic Interpreter Extension

**What:** Adding all stdlib functions as new match arms in the existing `call_function()` match statement in interp.rs.

**Why bad:** The file is already 22,649 lines. Adding 100+ stdlib functions inline would push it past 25K lines, making it unmaintainable and causing compile-time increases. The match statement already has ~80 arms.

**Instead:** Use the dispatch table pattern. The interpreter calls `stdlib::dispatch()` which routes to individual module files. Each module is <300 lines.

### Anti-Pattern 2: Node-Modules Style Copy

**What:** Copying full package contents to every project's `tallow_modules/` directory.

**Why bad:** Duplicates storage across projects. 100 projects using `tallow-html@0.3.1` = 100 copies. Slow installs (I/O bound on copy).

**Instead:** Content-addressed global cache with symlinks. One copy per unique version, shared by all projects.

### Anti-Pattern 3: Lazy Registry Queries at Runtime

**What:** Resolving or downloading packages during `tallow run` or `tallow build`.

**Why bad:** Makes builds non-deterministic and slow. Network failures break builds. Can't work offline.

**Instead:** All resolution happens in `tallow add` / `tallow install`. Build and run only use what's already in `tallow_modules/`. Lockfile ensures reproducibility.

### Anti-Pattern 4: Breaking Flat-Namespace Builtins

**What:** Requiring `import tallow.fs` before `read_file()` works.

**Why bad:** Breaks 2,945 existing tests and all example code. The existing builtins (`read_file`, `write_file`, `fetch`, `db.memory`) work without imports.

**Instead:** Keep flat-namespace builtins as aliases. `read_file()` works with or without `import tallow.fs`. Module-qualified `fs.read_file()` requires the import.

---

## New Rust Dependencies

| Crate | Purpose | Why This One | Already Present? |
|-------|---------|--------------|------------------|
| `semver` | Version parsing and comparison | Standard, used by Cargo itself | No, **ADD** |
| `flate2` | gzip for tarball extraction | Light, well-maintained | No, **ADD** |
| `tar` | Tarball extraction for packages | Standard approach | No, **ADD** |
| `regex` | `tallow.regex` runtime | The Rust regex crate, battle-tested | No, **ADD** |
| `sha2` | Content hashing for cache | Already present | **YES** |
| `ureq` | Registry HTTP client | Already present | **YES** |
| `dirs` | Global cache directory (`~/.tallow/`) | Already present | **YES** |
| `serde_json` | JSON runtime + registry index | Already present | **YES** |
| `chrono` | Time stdlib (formatting, parsing) | Already present | **YES** |
| `base64` | Already present | Already present | **YES** |

**Optional additions for later phases:**

| Crate | Purpose | When |
|-------|---------|------|
| `zstd` | `tallow.compress` zstd support | When compress stdlib ships |
| `brotli` | `tallow.compress` brotli support | When compress stdlib ships |
| `toml` | Full TOML parsing (if hand-written gets unwieldy) | If needed |
| `scraper` or `ego-tree` | HTML DOM parsing for `tallow.html` | When HTML stdlib ships |
| `junction` (Windows) | Windows NTFS junctions for cache links | Package manager Windows support |

---

## Build Order (Dependency-Aware)

The following build order respects dependencies between components. Each phase can be independently tested before moving to the next.

### Phase 1: Foundation Layer (no external dependencies within v0.3)

```
1.1  src/pkg/mod.rs          — module declaration
1.2  src/pkg/manifest.rs     — tallow.toml parsing
1.3  src/stdlib/mod.rs       — dispatch table skeleton
1.4  src/lib.rs              — add `pub mod pkg; pub mod stdlib;`
```

**Testing:** Parse existing tallow.toml files, verify round-trip.

### Phase 2: Core Stdlib (interpreter-only, no codegen)

Build in order of increasing complexity. Each module is independently testable.

```
2.1  src/stdlib/math_rt.rs   — pure functions, no I/O, easiest
2.2  src/stdlib/env.rs       — env vars (thin wrappers)
2.3  src/stdlib/time.rs      — timestamps, sleep, Duration
2.4  src/stdlib/fs.rs        — file operations (extend existing read_file/write_file)
2.5  src/stdlib/json.rs      — JSON parse/stringify (uses serde_json)
2.6  src/stdlib/url_rt.rs    — URL parse/encode (uses url crate, already present)
2.7  src/stdlib/log_rt.rs    — structured logging
2.8  src/stdlib/rand.rs      — CSPRNG (uses rand crate, already present)
2.9  src/stdlib/process.rs   — exec, spawn (std::process)
2.10 src/stdlib/regex_rt.rs  — regex (add regex crate)
```

**Testing:** Unit tests per module + integration tests via interpreter.

### Phase 3: Interpreter Integration

```
3.1  Modify interp.rs        — add stdlib dispatch hook in call_function()
3.2  Modify interp.rs        — add stdlib method dispatch in call_method()
3.3  Migration                — move existing read_file/write_file to stdlib::fs, keep aliases
3.4  Integration tests        — verify all stdlib modules work via tallow run
```

**Testing:** Existing 2,945 tests MUST still pass. Add new tests for module-qualified calls.

### Phase 4: Package Manager Core

```
4.1  src/pkg/cache.rs        — content-addressed global cache
4.2  src/pkg/lockfile.rs     — lockfile read/write
4.3  src/pkg/registry.rs     — local filesystem registry + HTTP client
4.4  src/pkg/resolver.rs     — dependency resolution (greedy MVS)
```

**Testing:** Unit tests with fixture packages. Test resolution with diamond dependencies.

### Phase 5: CLI Integration

```
5.1  Modify main.rs          — add add/remove/update/install subcommands
5.2  Modify main.rs          — enhance resolve_imports() for tallow_modules/
5.3  End-to-end tests        — tallow new -> tallow add -> tallow run with dependency
```

### Phase 6: Codegen Stdlib (compiled binaries)

```
6.1  src/runtime/fs.rs       — extern "C" wrappers for fs functions
6.2  src/runtime/time.rs     — extern "C" wrappers for time
6.3  src/runtime/env.rs      — extern "C" wrappers for env
6.4  src/runtime/json.rs     — extern "C" wrappers for json
6.5  Modify codegen.rs       — emit FFI declarations + call sites
6.6  Integration tests       — verify tallow build produces working binaries with stdlib
```

### Phase 7: Advanced Stdlib Modules

```
7.1  src/stdlib/html_rt.rs   — HTML parsing (requires DOM library or hand-written)
7.2  src/stdlib/compress_rt.rs — compression (add zstd/brotli crates)
7.3  src/stdlib/crypto_rt.rs — extend existing crypto with more algorithms
7.4  src/stdlib/config.rs    — TOML/YAML/JSON config file parsing
```

---

## Scalability Considerations

| Concern | At 10 packages | At 100 packages | At 1000+ packages |
|---------|----------------|-----------------|-------------------|
| Resolution speed | Instant (<10ms) | Fast (<100ms) with greedy | May need SAT solver (pubgrub) |
| Cache size | ~1MB | ~50MB | ~500MB, need GC command |
| Install speed | <100ms | <1s (symlink) | <2s (symlink, parallel extract) |
| Import resolution | Linear scan OK | Index the modules dir | Pre-build import map from lockfile |
| Lockfile size | Trivial | Readable | Still text, may need binary format |

---

## Sources

- Existing codebase analysis (HIGH confidence): lexer.rs, parser.rs, ast.rs, interp.rs, codegen.rs, main.rs, runtime/
- Cargo architecture (HIGH confidence): content-addressed registry, lockfile format, workspace support
- pnpm architecture (HIGH confidence): content-addressed store with symlinks, avoiding duplication
- Go modules MVS algorithm (HIGH confidence): Minimum Version Selection for simpler resolution
- uv architecture (MEDIUM confidence): Rust-based package manager, parallel resolution, global cache -- based on training data, not verified against latest docs
- Existing tallow.toml format and constitution_pass.rs TOML parsing patterns (HIGH confidence)
