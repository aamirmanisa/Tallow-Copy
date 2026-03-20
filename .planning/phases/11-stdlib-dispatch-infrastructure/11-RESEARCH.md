# Phase 11: Stdlib Dispatch Infrastructure - Research

**Researched:** 2026-03-04
**Domain:** Interpreter architecture refactoring -- module dispatch extraction from monolithic match statement
**Confidence:** HIGH

## Summary

Phase 11 is a pure architectural extraction. The interpreter (`src/interp.rs`, 22,649 lines) dispatches all built-in function calls through two massive functions: `call_function()` (lines 1720-3283, handling ~45 match arms including `print`, `read_file`, `write_file`, `fetch`, `db.*`, `IPPool.*`, `KeyPair.*`, `spawn_agent`, etc.) and `call_method()` (lines 3658-6231, dispatching by Value variant and string method name). Phase 12-13 will add ~120 new stdlib functions. Without extraction, these would push the file past 30K lines, degrade rust-analyzer performance, and make every stdlib change trigger full recompilation of the interpreter.

**CRITICAL DISCOVERY: The `__module_` Dispatch Mechanism.** The interpreter already has a module namespace system. When evaluating an identifier like `fs`, `time`, `env`, etc., if no local variable exists with that name, `eval_expr` (line 975-992) returns a sentinel string like `Value::String("__module_fs__")`. When a method call like `fs.read_file(args)` is then evaluated, the parser produces `MethodCall { object: Ident("fs"), method: "read_file" }`. The object evaluates to `"__module_fs__"`, and lines 1162-1170 detect the `__module_` prefix, reconstruct the dotted name `"fs.read_file"`, and forward to `call_function("fs.read_file", ...)`. This means ALL module-qualified calls already arrive at `call_function()` as dotted strings like `"fs.read_file"`, `"db.open"`, `"KeyPair.generate"`. The dispatch hook goes in `call_function()`, not `call_method()`.

The extraction follows the **module-scoped dispatch** pattern: create `src/stdlib/mod.rs` with a central router that maps module names to per-module `dispatch()` functions in separate files. The interpreter's existing `call_function()` gains a single early-exit check before the existing match block: split the name on the first dot, check if the module is a stdlib module, and route to `stdlib::dispatch()`. Existing flat-namespace builtins (`read_file`, `fetch`, `db.memory`, etc.) remain in `call_function()` as backward-compatible aliases -- they are NOT moved out. This is critical: 2,715 existing tests and all example code use flat names.

The second integration point is the compile-time passes. Currently, `typeck.rs` determines network-touching functions by pattern-matching on `fetch` and specific method names in `expr_touches_network()`. This must be extended to recognize module-qualified calls like `http.get()`, `http.post()`, and `process.exec()`. The privacy pass walks AST expressions checking for sensitive values in logging and serialization contexts -- it needs new "I/O sink" detection so that `fs.write_file(path, secret_value)` is a privacy violation just as `print(secret_value)` is. IMPORTANT: The privacy/legal/typeck passes operate on AST MethodCall nodes (the pre-`__module_` form), not the flattened dotted strings. So the passes must check `ExprKind::MethodCall { object: Ident("fs"), method: "write_file" }`, not `ExprKind::Call { callee: Ident("fs.write_file") }`.

**Primary recommendation:** Create the `src/stdlib/` directory with a central dispatch router and skeleton module files. Wire it into `call_function()` with a single dot-check before the existing match. Do NOT move any existing builtins out of interp.rs -- only new module-qualified functions route through stdlib dispatch. Extend `typeck.rs` network detection and `privacy_pass.rs` I/O detection to cover module-qualified MethodCall nodes.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| INFRA-01 | Stdlib dispatch system routes module-qualified calls (e.g., `fs.read_file`) to per-module Rust implementations without adding match arms to interp.rs | Core dispatch pattern (Pattern 1: Module-Scoped Dispatch). The `stdlib::dispatch()` router maps module name to module file, each file has its own `dispatch()` fn. Calls arrive at `call_function()` via the existing `__module_` mechanism as `"fs.read_file"`. |
| INFRA-02 | Each stdlib module lives in a separate Rust file under `src/stdlib/` with independent compilation | Architecture Pattern 2: one file per module, each <300 lines, exports `dispatch()` and optionally `dispatch_method()` |
| INFRA-03 | Existing flat-namespace builtins (db.\*, fetch, KeyPair.\*, browser.\*) continue working through backwards-compatible dispatch | Architecture Pattern 3: Backwards Compatibility Layer. Existing match arms stay in `call_function()` untouched. New stdlib dispatch fires ONLY for modules in the stdlib router (`fs`, `time`, `env`, etc.). Existing modules (`db`, `KeyPair`, `IPPool`, `config`, `sync`) are NOT in the router. |
| INFRA-04 | Privacy pass validates stdlib I/O functions respect privacy type qualifiers (private/secret types cannot leak through fs/http calls) | Architecture Pattern 4: Privacy Integration. Extend `expr_touches_network()` to handle MethodCall with module-like objects. Add `expr_touches_io()` for fs/db writes. Add "I/O sink" detection to privacy_pass via MethodCall pattern matching. |
</phase_requirements>

## Standard Stack

### Core

This phase adds zero new external dependencies. It is purely an architectural refactoring of existing Rust code.

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| Rust std | 1.93.1 | Module system, HashMap, string matching | Already in use |
| crate::interp::Value | n/a | Value enum that all stdlib functions consume/produce | Already defined, all dispatch signatures use it |
| crate::ast | n/a | AST types (ExprKind::MethodCall, ExprKind::Ident) for compile-time pass integration | Already in use by all compiler passes |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| crate::typeck::TypeEnv | n/a | Holds `network_functions` list, extended for module-qualified detection | When wiring typeck to detect `http.get()`, `http.post()` as network-touching |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Match-based dispatch in `stdlib/mod.rs` | `HashMap<&str, fn dispatch>` | HashMap adds runtime allocation overhead and loses exhaustive matching. Match is simpler, faster, and the compiler catches missing modules |
| Per-module `dispatch()` fns | Trait-based `StdlibModule` | Trait objects require `Box<dyn>`, vtable overhead, and lose static type information. Free functions in known module files are simpler and match the existing codebase style |
| Moving existing builtins to stdlib | Keeping them in interp.rs | Moving breaks all existing tests. The backwards compat requirement (INFRA-03) mandates keeping them in place. New module-qualified calls are additive |

## Architecture Patterns

### Recommended Project Structure
```
src/
  interp.rs              # MODIFIED: Add stdlib dispatch hook (~15 lines in call_function)
  typeck.rs              # MODIFIED: Extend network/IO detection for MethodCall with module objects
  privacy_pass.rs        # MODIFIED: Add I/O sink detection for MethodCall with module objects
  legal_pass.rs          # NO CHANGE: Already uses typeck's network_functions list
  lib.rs                 # MODIFIED: Add `pub mod stdlib;`
  stdlib/
    mod.rs               # Central dispatch router + StdlibResult type alias
    fs.rs                # Skeleton: dispatch() returns "not yet implemented" for all fns
    json.rs              # Skeleton
    time.rs              # Skeleton
    env.rs               # Skeleton
    math.rs              # Skeleton
    rand.rs              # Skeleton
    log.rs               # Skeleton
    url.rs               # Skeleton
    process.rs           # Skeleton
    regex.rs             # Skeleton
    crypto.rs            # Skeleton
    compress.rs          # Skeleton
    http.rs              # Skeleton
    net.rs               # Skeleton
```

### CRITICAL: The `__module_` Dispatch Flow (Existing Architecture)

Before describing the new dispatch pattern, the planner MUST understand the existing mechanism that makes it work:

```
Tallow source:     fs.read_file("test.txt")
                  |
Parser output:   MethodCall { object: Ident("fs"), method: "read_file", args: [...] }
                  |
eval_expr (line 1088-1172):
  1. Sees ExprKind::MethodCall with object Ident("fs")
  2. "fs" is not in self.structs or self.enums
  3. Evaluates Ident("fs") -> falls through to fallback (line 975-992)
  4. Returns Value::String("__module_fs__")  (hardcoded in eval_expr)
  5. Evaluates args
  6. Line 1163: object is String starting with "__module_" -> extract module name "fs"
  7. Line 1167: reconstructs "fs.read_file", calls self.call_function("fs.read_file", args, env)
                  |
call_function("fs.read_file"):
  8. Currently: falls through match, reaches user-defined fn lookup, fails
  9. WITH PHASE 11: dot-check fires, splits into module="fs" function="read_file"
  10. Routes to crate::stdlib::dispatch("fs", "read_file", args)
```

The existing `__module_` sentinel values are ALREADY defined for lowercase modules: `fs`, `json`, `time`, `env`, `math`, `rand`, `log`, `url`, `process`, `regex`, `html`, `compress`, `mime`, `cli`, `config`, `db`, `sync`, `http` (lines 975-992). And for capitalized modules: `Random`, `KeyPair`, `SymKey`, `IPPool`, `TLSConn`, `Browser` (lines 951-956). This means `fs.read_file(x)` already reaches `call_function("fs.read_file", ...)` -- it just has no handler there yet.

### Pattern 1: Module-Scoped Dispatch

**What:** Each stdlib module has its own `dispatch()` function mapping function names to implementations. A central router in `mod.rs` maps module names to module dispatchers.

**When to use:** Every time a Tallow program calls a module-qualified function like `fs.read_file("test.txt")`.

**Why this pattern:** It is the dominant pattern in language runtimes. Deno uses "ops" with per-module registration (Source: [Deno Internals - Registration of Ops](https://choubey.gitbook.io/internals-of-deno/import-and-ops/5.6-registration-of-ops)). CPython uses per-module `PyMethodDef` tables registered via `PyModule_Create` (Source: [CPython source guide](https://github.com/python/cpython/blob/main/Modules/Setup.stdlib.in)). Lua has `luaL_Reg` arrays per library module. The pattern scales linearly: adding a new function to a module touches only that module's file.

**Example:**
```rust
// src/stdlib/mod.rs
use crate::interp::Value;

pub mod fs;
pub mod json;
pub mod time;
pub mod env;
pub mod math;
pub mod rand;
pub mod log;
pub mod url;
pub mod process;
pub mod regex;
pub mod crypto;
pub mod compress;
pub mod http;
pub mod net;

/// Result type for all stdlib functions.
pub type StdlibResult = Result<Value, String>;

/// Dispatch a module-qualified stdlib function call.
/// Called from interp.rs call_function() when name is "module.function".
/// Returns None if the module or function is not recognized.
pub fn dispatch(
    module: &str,
    function: &str,
    args: Vec<Value>,
) -> Option<StdlibResult> {
    match module {
        "fs"       => fs::dispatch(function, args),
        "json"     => json::dispatch(function, args),
        "time"     => time::dispatch(function, args),
        "env"      => env::dispatch(function, args),
        "math"     => math::dispatch(function, args),
        "rand"     => rand::dispatch(function, args),
        "log"      => log::dispatch(function, args),
        "url"      => url::dispatch(function, args),
        "process"  => process::dispatch(function, args),
        "regex"    => regex::dispatch(function, args),
        "crypto"   => crypto::dispatch(function, args),
        "compress" => compress::dispatch(function, args),
        "http"     => http::dispatch(function, args),
        "net"      => net::dispatch(function, args),
        _          => None,
    }
}

/// Dispatch a method call on a stdlib-produced object.
/// Called from interp.rs call_method() for Value::Struct with stdlib type names.
/// Returns None if not handled by any stdlib module.
pub fn dispatch_method(
    object: &Value,
    method: &str,
    args: Vec<Value>,
) -> Option<StdlibResult> {
    match object {
        Value::Struct { name, .. } => match name.as_str() {
            "FileInfo"   => fs::dispatch_method(object, method, args),
            "JsonValue"  => json::dispatch_method(object, method, args),
            "Timestamp"  => time::dispatch_method(object, method, args),
            "Duration"   => time::dispatch_method(object, method, args),
            "UrlParts"   => url::dispatch_method(object, method, args),
            "Regex"      => regex::dispatch_method(object, method, args),
            "HttpClient" => http::dispatch_method(object, method, args),
            "Process"    => process::dispatch_method(object, method, args),
            _ => None,
        },
        _ => None,
    }
}
```

### Pattern 2: Skeleton Module (Phase 11 deliverable)

**What:** Each module file in Phase 11 is a skeleton that declares the dispatch function and returns a "not yet implemented" error for every recognized function name. Phase 12-13 fill in the implementations.

**When to use:** Phase 11 creates these. Phase 12-13 replace `not_yet()` returns with real implementations.

**Why this pattern:** It validates the dispatch routing without requiring any stdlib implementation. Tests can verify that `fs.read_file` routes correctly even before the function is implemented (it returns a descriptive error). Each module compiles independently. The skeleton pattern lets us verify compilation and test infrastructure before adding any functional code.

**Example:**
```rust
// src/stdlib/fs.rs
use crate::interp::Value;
use super::StdlibResult;

/// Dispatch a function call in the `fs` module.
/// Returns None if the function name is not recognized.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args; // suppress unused warning in skeleton
    Some(match function {
        "read_file"  => not_yet("fs.read_file"),
        "write_file" => not_yet("fs.write_file"),
        "exists"     => not_yet("fs.exists"),
        "is_file"    => not_yet("fs.is_file"),
        "is_dir"     => not_yet("fs.is_dir"),
        "mkdir"      => not_yet("fs.mkdir"),
        "list_dir"   => not_yet("fs.list_dir"),
        "copy"       => not_yet("fs.copy"),
        "rename"     => not_yet("fs.rename"),
        "remove"     => not_yet("fs.remove"),
        "stat"       => not_yet("fs.stat"),
        "temp_file"  => not_yet("fs.temp_file"),
        _ => return None,
    })
}

/// Dispatch a method call on a stdlib object from the `fs` module.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None // No object methods in Phase 11
}

fn not_yet(name: &str) -> StdlibResult {
    Err(format!("{name} is not yet implemented (coming in Phase 12)"))
}
```

### Pattern 3: Backwards Compatibility Layer (Interpreter Integration)

**What:** The existing flat-namespace builtins stay exactly where they are in `call_function()`. A new early-exit check is added BEFORE the existing match for stdlib module-qualified calls only.

**When to use:** Applied once during Phase 11 to wire the dispatch into the interpreter.

**Why this pattern:** INFRA-03 requires that all existing tests pass unchanged. The existing `match name { "read_file" => ..., "db.open" => ... }` block handles flat-namespace AND existing dotted-name calls. Adding a stdlib dispatch check BEFORE it means `"fs.read_file"` routes to the new stdlib dispatch while `"db.open"`, `"KeyPair.generate"`, `"read_file"`, `"fetch"` all still hit the existing match arms. Zero existing behavior changes.

**Example (interp.rs modification in `call_function()`):**
```rust
// In call_function(), BEFORE the existing `match name { ... }` block (line 1731):

// Module-qualified stdlib dispatch (e.g., "fs.read_file", "time.now")
// These arrive here via the __module_ mechanism in eval_expr (line 1162-1170)
if let Some(dot_pos) = name.find('.') {
    let module = &name[..dot_pos];
    let function = &name[dot_pos + 1..];

    // Only dispatch to stdlib router for known stdlib modules.
    // This prevents intercepting existing builtins like "db.open", "KeyPair.generate",
    // "IPPool.from_list", "config.parse_toml", "sync.channel" which are handled
    // by the existing match arms below.
    if let Some(result) = crate::stdlib::dispatch(module, function, positional.clone()) {
        return result.map_err(|e| RuntimeError::Error(e));
    }
}

// Existing match block stays EXACTLY as-is below:
match name {
    "print" => { /* ... existing code ... */ }
    "read_file" => { /* ... existing code ... */ }
    "db.open" | "db_open" => { /* ... existing code ... */ }
    // ...
}
```

**WHY THIS IS SAFE (backward compatibility guarantee):**

The stdlib dispatch router (`stdlib/mod.rs`) only matches these modules: `fs`, `json`, `time`, `env`, `math`, `rand`, `log`, `url`, `process`, `regex`, `crypto`, `compress`, `http`, `net`. These are all NEW -- none of them have existing match arms in `call_function()`.

The existing dotted builtins use these modules: `db`, `config`, `sync`, `KeyPair`, `IPPool`, `SymKey`, `TLSConn`, `Browser`. These are NOT in the stdlib dispatch router. When the dot-check fires for `"db.open"`, `stdlib::dispatch("db", "open", ...)` returns `None`, so execution falls through to the existing match block where `"db.open"` is handled.

No import check is needed because the `__module_` mechanism already handles that -- if `"fs"` is not in the fallback module list or not an active user variable, `eval_expr` would have errored earlier. The `__module_` sentinels are always available (lines 975-992) without needing `import tallow.fs`.

**HOWEVER:** For the Phase 12+ requirement that `import tallow.fs` is needed before `fs.read_file()` works, the import check can be added INSIDE `stdlib::dispatch()` or as a wrapper. For Phase 11 skeletons, all functions return "not yet implemented" errors anyway, so the import requirement is deferred to Phase 12.

### Pattern 4: Privacy Integration for Stdlib I/O

**What:** Extend the type checker and privacy pass to detect module-qualified calls that touch I/O or network, so the legal pass and privacy pass can enforce their rules on stdlib calls.

**When to use:** INFRA-04 requires that `fs.write_file(path, secret_value)` is a compile error.

**Why this pattern:** The existing `expr_touches_network()` in `typeck.rs` only checks for `fetch`, `pool.map`, browser methods, etc. It does not know about `http.get()` or `http.post()`. Similarly, the privacy pass checks `print` and `log` as "logging functions" but does not check `fs.write_file` as an "I/O sink". Both must be extended.

**IMPORTANT: AST form matters.** The compile-time passes (typeck, privacy_pass, legal_pass) operate on the raw AST, BEFORE the `__module_` transformation happens at runtime. So they see `MethodCall { object: Ident("fs"), method: "write_file" }`, NOT `Call { callee: Ident("fs.write_file") }`. The checks must match on `ExprKind::MethodCall` where the object is a known module identifier.

**Example (typeck.rs extension -- in `expr_touches_network`):**
```rust
ExprKind::MethodCall { object, method, args, .. } => {
    // ... existing checks for pool.map, browser methods, etc. ...

    // NEW: module-qualified network calls
    if let ExprKind::Ident(obj_name) = &object.kind {
        if (obj_name == "http" && matches!(method.as_str(),
                "get" | "post" | "put" | "delete" | "request"))
            || (obj_name == "net" && matches!(method.as_str(),
                "connect" | "listen"))
        {
            return true;
        }
    }

    // ... existing recursion ...
}
```

**Example (privacy_pass.rs extension -- in `check_expr_privacy`):**
```rust
ExprKind::MethodCall { object, method, args, .. } => {
    // NEW: I/O sink check -- secret/private cannot be written to fs/http
    if let ExprKind::Ident(obj_name) = &object.kind {
        if is_module_io_sink(obj_name, method) {
            // Check all args (the data being written) for privacy violations
            for arg in args {
                self.check_not_sensitive_raw(&arg.value, locals);
            }
        }
        // Module-qualified logging check
        if is_module_logging(obj_name, method) {
            for arg in args {
                self.check_not_sensitive_raw(&arg.value, locals);
            }
        }
    }

    // Existing: recurse into object and args
    self.check_expr_privacy(object, locals);
    for arg in args {
        self.check_expr_privacy(&arg.value, locals);
    }
}

/// Module-qualified functions that write data to external sinks.
fn is_module_io_sink(module: &str, method: &str) -> bool {
    matches!((module, method),
        ("fs", "write_file") | ("fs", "append_file")
        | ("http", "post") | ("http", "put")
    )
}

/// Module-qualified logging functions.
fn is_module_logging(module: &str, method: &str) -> bool {
    matches!((module, method),
        ("log", "info") | ("log", "warn") | ("log", "error")
        | ("log", "debug") | ("log", "fatal")
    )
}
```

### Anti-Patterns to Avoid

- **Moving existing builtins to stdlib:** DO NOT move `read_file`, `write_file`, `fetch`, `db.*`, `KeyPair.*`, etc. out of `call_function()`. This breaks 2,715 tests and all example code. The module-qualified dispatch is ADDITIVE only.

- **Trait objects for dispatch:** DO NOT use `Box<dyn StdlibModule>` or trait objects. The existing codebase uses zero trait objects for dispatch. Free functions with match arms are simpler, faster (no vtable), and match the project style.

- **HashMap-based dispatch:** DO NOT use `HashMap<&str, fn(...)>`. It adds initialization cost, loses exhaustive matching, and makes dead-code analysis harder. Simple match statements are optimal here.

- **Removing `__module_` sentinels:** DO NOT change the existing `__module_` mechanism. It works, it handles the parser's MethodCall -> call_function flattening, and all module-qualified calls already flow through it. The stdlib dispatch hooks INTO this flow, it doesn't replace it.

- **Circular dependency between stdlib and interp:** The stdlib modules must depend on `crate::interp::Value` but MUST NOT depend on `Interpreter`. This means stdlib functions cannot call `self.eval_expr()` or access interpreter state. They are pure transformations: `Vec<Value> -> StdlibResult`.

- **Adding `db`, `config`, `sync` to stdlib router:** These modules have existing match arms in `call_function()` with special semantics (e.g., `db.open` creates `Value::DbConnection`). They MUST NOT be in the stdlib dispatch router. Only modules with NO existing match arms go in the router.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Module dispatch routing | Custom registry/plugin system | Simple match in `stdlib/mod.rs` | Match is exhaustive, zero-overhead, IDE-navigable. A registry adds complexity for no benefit at 15 modules |
| Function name to handler mapping | String-keyed HashMap | Match in each module's `dispatch()` | Same reason: matches are faster, exhaustive, and the compiler catches missing arms |
| Module namespace resolution | New namespace system | Existing `__module_` sentinel mechanism (lines 951-992) | Already works, already handles lowercase and capitalized modules, already does the MethodCall-to-call_function flattening |
| Import tracking | New import system | Existing `self.imports: Vec<String>` | Already works, already populated by `register()` when processing `Item::Import` |
| Network function detection | Separate analysis pass | Extend existing `typeck::expr_touches_network()` | The infrastructure already exists. Just add MethodCall pattern matching for module-qualified calls |
| I/O sink detection | Separate analysis pass | Extend existing `privacy_pass::check_expr_privacy()` | Same reasoning: add MethodCall cases to existing visitor, don't create a parallel pass |

**Key insight:** Phase 11 is infrastructure extraction, not feature development. The `__module_` dispatch mechanism already exists. The stdlib dispatch hooks into an established flow. Every tool we need is already in the codebase. The work is creating the module files and wiring the dispatch to them.

## Common Pitfalls

### Pitfall 1: Intercepting Existing Dotted Builtins

**What goes wrong:** The new stdlib dispatch intercepts calls like `db.open()`, `KeyPair.generate()`, `IPPool.from_list()` because they arrive at `call_function()` as dotted strings.
**Why it happens:** The dot-check in the new dispatch fires before the existing match block, and `"db"` accidentally matches a stdlib module.
**How to avoid:** The stdlib router (`stdlib/mod.rs`) ONLY matches: `fs`, `json`, `time`, `env`, `math`, `rand`, `log`, `url`, `process`, `regex`, `crypto`, `compress`, `http`, `net`. It does NOT match: `db`, `config`, `sync`, `KeyPair`, `IPPool`, `SymKey`, `TLSConn`, `Browser`. When `stdlib::dispatch("db", ...)` is called, it returns `None`, and execution falls through to the existing match arms.
**Warning signs:** Any of the 2,715 existing tests fail. Any test using `db.memory()`, `fetch()`, `KeyPair.generate()`, `IPPool.from_list()` fails.
**Verification:** Run `cargo test` after wiring the dispatch hook. All 2,715 tests must pass. Zero exceptions.

### Pitfall 2: Circular Dependency stdlib <-> interp

**What goes wrong:** A stdlib module function needs to evaluate a Tallow expression (e.g., a callback argument) and imports `Interpreter`, creating a circular dependency.
**Why it happens:** Some builtins in `call_function()` use `self.eval_expr()` or `self.exec_block()` (e.g., `spawn_agent` evaluates a child function). It's tempting to give stdlib modules the same capability.
**How to avoid:** Stdlib functions MUST be pure value transformations: `Vec<Value> -> StdlibResult`. They take `Value` arguments and return `Value` results. They NEVER need access to the `Interpreter` struct. Callbacks, closures, and expression evaluation stay in `call_function()`/`call_method()` in `interp.rs`.
**Warning signs:** A stdlib module file has `use crate::interp::Interpreter`. This is the red flag.

### Pitfall 3: Forgot to Add Module to lib.rs

**What goes wrong:** `src/stdlib/mod.rs` and its sub-modules compile fine in isolation but `cargo build` fails because `lib.rs` doesn't declare `pub mod stdlib`.
**Why it happens:** Easy to forget when creating a new module tree.
**How to avoid:** The very first action must add `pub mod stdlib;` to `lib.rs`.
**Warning signs:** `cargo build` says "module not found" despite the file existing.

### Pitfall 4: Privacy Pass Checking Wrong AST Form

**What goes wrong:** The privacy pass looks for `ExprKind::Call { callee: Ident("fs.write_file") }` but that form never exists in the AST. The actual form is `ExprKind::MethodCall { object: Ident("fs"), method: "write_file" }`.
**Why it happens:** The `__module_` flattening (MethodCall -> dotted-string call_function) happens at RUNTIME in the interpreter. The compile-time passes see the pre-flattening AST.
**How to avoid:** All compile-time pass extensions must check `ExprKind::MethodCall` with `object: Ident("fs")` and `method: "write_file"`, not `ExprKind::Call` with dotted identifiers. See Pattern 4 code examples.
**Warning signs:** Privacy tests pass but `fs.write_file(path, secret_val)` is not caught. The test uses the wrong AST form.

### Pitfall 5: Privacy Pass Doesn't Recognize Module-Qualified Calls

**What goes wrong:** `fs.write_file(path, secret_value)` compiles without error because the privacy pass only checks `print` and `log` as sensitive sinks, not `fs.write_file`.
**Why it happens:** The privacy pass walks the AST and calls `is_logging_function(name)` on Call nodes, which only matches `"print"`. It doesn't check MethodCall nodes for I/O sink patterns.
**How to avoid:** Add `is_module_io_sink(module, method)` check in the MethodCall arm of `check_expr_privacy()`. Check both logging sinks and I/O sinks.
**Warning signs:** `@legal(...) fn leak(pw: Password) { fs.write_file("log.txt", pw) }` compiles without error. This must produce E0201 or similar.

### Pitfall 6: Naming Collision with Rust Standard Library

**What goes wrong:** Creating `src/stdlib/process.rs` with `pub mod process;` in `mod.rs` causes confusion with `std::process` in import statements.
**Why it happens:** Rust module names in `crate::stdlib::process` vs `std::process` are different namespaces, but local `use` statements can create ambiguity if using glob imports.
**How to avoid:** Always use fully qualified paths when referencing Rust's std in stdlib modules: `std::process::Command`, not `use std::process::*`. For common ones, use module aliases: `use std::process as std_process`.
**Warning signs:** Compilation errors about ambiguous imports or unexpected types.

### Pitfall 7: Suppressing Unused Parameter Warnings in Skeletons

**What goes wrong:** 15 skeleton module files each take `args: Vec<Value>` but don't use it, generating 15 compiler warnings per file.
**Why it happens:** Skeleton functions immediately return "not yet implemented" without touching args.
**How to avoid:** Add `let _ = args;` at the top of each dispatch function, or use `_args` parameter name. Keep the parameter in the signature (Phase 12 will need it) but suppress the warning.
**Warning signs:** `cargo build` prints dozens of "unused variable" warnings from stdlib modules.

## Code Examples

Verified patterns from the existing codebase:

### Current: The `__module_` Mechanism (interp.rs lines 951-992, 1162-1170)
```rust
// Source: E:/Tallow/src/interp.rs line 951 (capitalized modules)
"Random" => Ok(Value::String("__module_Random__".to_string())),
"KeyPair" => Ok(Value::String("__module_KeyPair__".to_string())),
"IPPool" => Ok(Value::String("__module_IPPool__".to_string())),

// Source: E:/Tallow/src/interp.rs line 975 (lowercase modules -- fallback)
"log" => Ok(Value::String("__module_log__".to_string())),
"http" => Ok(Value::String("__module_http__".to_string())),
"json" => Ok(Value::String("__module_json__".to_string())),
"fs" => Ok(Value::String("__module_fs__".to_string())),
// ... all 18 lowercase modules listed ...

// Source: E:/Tallow/src/interp.rs line 1162 (MethodCall flattening)
// Handle module namespace calls like Random.uuid(), KeyPair.generate()
if let Value::String(ref s) = obj {
    if s.starts_with("__module_") {
        let module = &s[9..s.len()-2]; // extract module name
        let full_name = format!("{module}.{method}");
        let named_args: Vec<(Option<String>, Value)> =
            evaluated_args.into_iter().map(|v| (None, v)).collect();
        return self.call_function(&full_name, named_args, env);
    }
}
```

### Current: How call_function dispatches (interp.rs line 1720-3283)
```rust
// Source: E:/Tallow/src/interp.rs line 1720
fn call_function(
    &mut self,
    name: &str,
    args: Vec<(Option<String>, Value)>,
    env: &mut Env,
) -> Result<Value, RuntimeError> {
    let positional: Vec<Value> = args.iter().map(|(_, v)| v.clone()).collect();
    match name {
        "print" => { /* ... */ }
        "read_file" => { /* ... */ }
        "write_file" => { /* ... */ }
        "fetch" => { /* ... 80+ lines with agent runtime ... */ }
        "KeyPair.generate" | "KeyPair.generate_pqc" => { /* ... */ }
        "db.open" | "db_open" => { /* ... */ }
        "db.memory" => { /* ... */ }
        "config.parse_toml" => { /* ... */ }
        "config.parse_json" => { /* ... */ }
        "sync.channel" => { /* ... */ }
        "sync.mutex" => { /* ... */ }
        _ => {}
    }
    // User-defined functions lookup follows at line 3285
    if let Some(func) = self.functions.get(name).cloned() { /* ... */ }
}
```

### Current: How typeck detects network functions (typeck.rs line 896)
```rust
// Source: E:/Tallow/src/typeck.rs line 896-947
fn expr_touches_network(&self, expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Call { callee, args, .. } => {
            if let ExprKind::Ident(name) = &callee.kind {
                if name == "fetch" { return true; }
            }
            // ... recurse into callee and args ...
        }
        ExprKind::MethodCall { object, method, args, .. } => {
            // pool.map_ratelimited(), conn.send(), conn.connect()
            if method == "map_ratelimited" || method == "send" || method == "connect" {
                return true;
            }
            // pool.map() on pool-like receivers
            if method == "map" {
                if let ExprKind::Ident(name) = &object.kind {
                    if name.contains("pool") { return true; }
                }
            }
            // Browser network methods
            let browser_network_methods = [
                "goto", "navigate", "new_page", "new_context",
                "reload", "go_back", "go_forward", "launch",
            ];
            if browser_network_methods.contains(&method.as_str()) { return true; }
            // ... recurse ...
        }
        // ...
    }
}
```

### Target: Complete dispatch flow for `fs.read_file("test.txt")`
```
Tallow source:
  import tallow.fs
  let data = fs.read_file("test.txt")

Parser produces:
  MethodCall { object: Ident("fs"), method: "read_file", args: [StringLit("test.txt")] }

eval_expr (runtime, interp.rs):
  1. ExprKind::MethodCall branch (line 1088)
  2. "fs" is NOT a struct or enum -> skip static method + enum variant checks
  3. Evaluate object: Ident("fs") -> no local var -> fallback line 983 -> Value::String("__module_fs__")
  4. Evaluate args: [Value::String("test.txt")]
  5. Line 1163: obj starts with "__module_" -> module = "fs", method = "read_file"
  6. Line 1167: call_function("fs.read_file", [(None, "test.txt")], env)

call_function("fs.read_file"):
  7. NEW dot-check: dot at pos 2, module="fs", function="read_file"
  8. crate::stdlib::dispatch("fs", "read_file", ["test.txt"])
  9. -> stdlib::fs::dispatch("read_file", args)
  10. Phase 11: returns Err("fs.read_file is not yet implemented")
  11. Phase 12: returns Ok(Value::Ok(Box::new(Value::String(contents))))

Privacy pass (compile-time, BEFORE runtime):
  If the call were fs.write_file("out.txt", secret_val):
  1. check_expr_privacy sees MethodCall { object: Ident("fs"), method: "write_file", args }
  2. is_module_io_sink("fs", "write_file") => true
  3. check_not_sensitive_raw(secret_val) => E0201 error (cannot write secret to I/O)
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| All builtins as match arms in one function | Module-scoped dispatch with per-module files | This phase (Phase 11) | Interpreter stays maintainable as stdlib grows from ~20 to ~140+ functions |
| `fetch` as only network function in typeck | Module-qualified network detection via MethodCall patterns (`http.get`, etc.) | This phase (Phase 11) | Legal pass correctly requires `@legal` on module-qualified network calls |
| Privacy pass only checks `print`/`log` as Call nodes | Privacy pass checks MethodCall nodes for I/O sinks (`fs.write_file`, `http.post`) | This phase (Phase 11) | Secret/private types cannot leak through stdlib I/O |

**Not changing:**
- The `Value` enum -- no new variants needed for Phase 11
- The `__module_` sentinel mechanism -- we hook INTO it, not replace it
- The `call_method()` function -- method dispatch on stdlib objects is deferred to Phase 12 when objects like `FileInfo` and `JsonValue` actually exist
- The `runtime/` FFI layer -- that's Phase 16's concern
- The `codegen.rs` -- no changes needed for interpreter-only dispatch

## Open Questions

1. **Should `import tallow.fs` be required for `fs.read_file()` to work?**
   - What we know: The `__module_` mechanism makes `fs` available as a sentinel WITHOUT any import statement. Existing capitalized modules (`KeyPair.generate()`, `Browser.launch()`) work without imports.
   - What's unclear: Should Phase 11 enforce import requirements for stdlib modules, or should that be deferred to Phase 12?
   - Recommendation: Defer import enforcement to Phase 12. In Phase 11, all stdlib functions return "not yet implemented" anyway. The import requirement can be added as a guard inside `stdlib::dispatch()` or the central router when functions become real. For now, keep it simple.

2. **Should `log.info("msg with {email}")` auto-redact at runtime or compile-time?**
   - What we know: INFRA-04 says privacy pass validates at compile time. LOG-02 says "automatically redacted" at runtime.
   - What's unclear: Does Phase 11 need to prepare for both? Or is compile-time detection sufficient?
   - Recommendation: Phase 11 adds compile-time detection (privacy pass flags `log.info(email)` via MethodCall pattern). Phase 12 implements runtime auto-redaction in the `log` module itself. Both are needed but at different layers.

## Sources

### Primary (HIGH confidence)
- Tallow codebase direct analysis (read during this research session):
  - `src/interp.rs` (22,649 lines) -- `__module_` mechanism lines 951-992 + 1162-1170, call_function lines 1720-3283, call_method lines 3658-6231, eval_expr MethodCall handling lines 1088-1173
  - `src/parser.rs` -- parse_postfix lines 1148-1287, confirms MethodCall AST production for dotted calls
  - `src/typeck.rs` -- `expr_touches_network()` at line 896, `network_functions` at line 199
  - `src/privacy_pass.rs` -- `check_expr_privacy()` at line 156, MethodCall handling at line 174
  - `src/legal_pass.rs` -- `is_network_fn` check at line 147
  - `src/lib.rs` -- 23 modules declared, no `stdlib` yet
  - `src/runtime/mod.rs` -- FFI pattern (set_last_error, cstr_to_str, string_to_cstr)
  - `.planning/research/ARCHITECTURE.md` -- dispatch table design with code examples
  - `.planning/research/PITFALLS.md` -- Pitfall #1 (interpreter monolith), #4 (privacy leak), #9 (legal pass gap)
  - `.planning/REQUIREMENTS.md` -- INFRA-01 through INFRA-04 definitions
  - `.planning/STATE.md` -- Current decisions and blockers

### Secondary (MEDIUM confidence)
- [Deno Internals: Registration of Ops](https://choubey.gitbook.io/internals-of-deno/import-and-ops/5.6-registration-of-ops) -- Per-module op registration pattern with `#[op2]` macro
- [Deno Internals: OPs](https://choubey.gitbook.io/internals-of-deno/architecture/ops) -- Dispatch architecture (JS -> Rust bridge via ops)
- [CPython Modules/Setup.stdlib.in](https://github.com/python/cpython/blob/main/Modules/Setup.stdlib.in) -- Per-module stdlib configuration
- [Rust Design Patterns: Visitor](https://rust-unofficial.github.io/patterns/patterns/behavioural/visitor.html) -- Visitor pattern in Rust (we chose match over visitor)
- [Refactoring to Improve Modularity](https://doc.rust-lang.org/book/ch12-03-improving-error-handling-and-modularity.html) -- Rust book on module extraction

### Tertiary (LOW confidence)
- General knowledge of Lua's `luaL_Reg` per-library registration pattern (from training data, not verified against current Lua sources)

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- No new dependencies, pure Rust module extraction using existing patterns
- Architecture: HIGH -- Dispatch pattern directly verified against existing codebase. The `__module_` mechanism discovery (parser produces MethodCall, eval_expr flattens to dotted string, call_function dispatches) was empirically confirmed by reading interp.rs lines 943-992, 1088-1173, and parser.rs lines 1148-1287.
- Pitfalls: HIGH -- All 7 pitfalls derived from direct analysis of existing code patterns. Pitfall 4 (wrong AST form) is the most critical -- compiler passes see MethodCall, not dotted Call.
- Open Questions: HIGH -- Question 1 (import enforcement) is a policy decision, not a technical unknown. Both options work.

**Research date:** 2026-03-04
**Valid until:** 2026-04-04 (stable -- this is internal architecture, not external dependency)
