# Phase 27: Language Evolution - Research

**Researched:** 2026-03-07
**Domain:** Language features (async, generics codegen, traits, testing, cross-compilation, WASM, macOS, self-hosting)
**Confidence:** MEDIUM

## Summary

Phase 27 is the most architecturally significant phase in v0.4. It spans 8 requirements across 5 major domains: async runtime, generics monomorphization in codegen, a trait system, a real testing framework, and multi-target compilation (cross-compile, WASM, macOS, self-hosting). Each of these is individually a large feature; together they represent a fundamental maturation of the language.

The Tallow compiler currently emits LLVM IR as text via `codegen.rs` (~12K lines) and invokes `clang` to produce native binaries. The target triple is hardcoded at Rust compile time via `cfg!(target_os)`. Generics exist in the AST (`type_params` on `FnDecl`, `StructDecl`, `EnumDecl`) and work in the interpreter (which is dynamically typed), but codegen treats them as untyped -- a `fn identity<T>(x: T) -> T` emits as a single function with `i64` default type. There is no monomorphization pass. There is no trait/interface system in the AST. `ImplBlock` exists but has no `trait_name` field. The `async` keyword and `Await` expression exist in the AST but are not wired in codegen. The test runner exists but is interpreter-only with basic `fn test_*()` discovery and `@property` support.

**Primary recommendation:** Split this phase into 5 plans: (1) async runtime with coroutine-based IR, (2) generics monomorphization + trait system in codegen, (3) enhanced testing framework, (4) cross-compilation + WASM + macOS targets, (5) self-hosting bootstrap. The self-hosting requirement (LANG-01) should be scoped as a proof-of-concept that compiles a Tallow subset, not the full compiler.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| LANG-01 | Self-hosting -- Tallow compiler written in Tallow | Self-hosting bootstrap section; requires generics + traits first |
| LANG-02 | Cross-compilation -- `tallow build --target arm64-linux` | Cross-compilation via clang `--target` flag + sysroot |
| LANG-03 | WebAssembly target -- `tallow build --target wasm` | WASM via clang `--target=wasm32-wasi` + wasi-sdk sysroot |
| LANG-04 | macOS support -- native ARM64 and x86-64 | macOS target triple already partially in codegen; needs dynamic selection |
| LANG-05 | Async runtime -- async/await with io_uring/IOCP | Coroutine-based IR or green thread runtime; AST already has is_async/Await |
| LANG-06 | Generics in codegen -- LLVM monomorphization | Monomorphization pass before IR emission; collect call sites, stamp out specialized functions |
| LANG-07 | Trait system -- interfaces with compile-time dispatch | AST additions (TraitDecl, impl Trait for Type), vtable-free static dispatch via monomorphization |
| LANG-08 | Testing framework -- tallow test with assertions, setup/teardown, coverage | Extend existing test runner; add before_each/after_each, coverage via IR instrumentation |
</phase_requirements>

## Standard Stack

### Core (Already in Project)
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| clang/LLVM | 18+ | Backend compiler for .ll -> binary | Already the Tallow backend; supports all target triples |
| tokio | 1.x | Async runtime (Rust side) | Already a dependency; needed for io_uring/IOCP backend |

### Supporting (New for This Phase)
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| wasi-sdk | 25+ | WASM sysroot for clang `--target=wasm32-wasi` | LANG-03: WASM compilation |
| wasmtime | 29+ | WASM runtime for testing WASM output | LANG-03: validating WASM binaries in CI |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| clang --target cross-compile | Separate cross-compilation toolchains | clang is already the backend; `--target` + sysroot is simpler |
| LLVM coroutines for async | Green threads (runtime library) | Coroutines are complex IR; green threads with a small runtime are more practical for a text-based IR emitter |
| Full self-hosting | Subset self-hosting | Full compiler is 46K+ lines of Rust; subset (lexer + basic expressions) is achievable |

## Architecture Patterns

### Current Codegen Architecture
```
src/codegen.rs (12,379 lines)
  CodeGen struct:
    - program: &Program (AST)
    - functions: HashMap<String, FnSig>
    - struct_layouts: BTreeMap<String, StructLayout>
    - variables: HashMap<String, (String, LLType)>
    - emit_module() -> String (LLVM IR text)
    - compile() invokes clang on .ll file

  Target triple: hardcoded via cfg!(target_os) at Rust compile time
  Generic handling: NONE -- type params ignored, defaults to i64/i8ptr
  Trait handling: NONE -- ImplBlock has no trait_name field
  Async handling: NONE -- is_async and Await exist in AST, not wired
```

### Pattern 1: Monomorphization Pass
**What:** Before IR emission, walk all call sites to collect concrete type instantiations of generic functions/structs. For each unique instantiation, stamp out a specialized copy with concrete types.
**When to use:** LANG-06
**How it works in Tallow's architecture:**
```
AST with generics
    |
    v
MonomorphizationPass::collect(program) -> HashMap<(fn_name, Vec<ConcreteType>), SpecializedFnDecl>
    |
    v
CodeGen emits each specialized version with mangled name:
  identity<i32>  -> @tallow.identity.i32
  identity<String> -> @tallow.identity.String
```

**Key insight:** The interpreter already handles generics dynamically (it's untyped). The codegen needs a pre-pass that:
1. Walks all function calls in the AST
2. Infers concrete type arguments from argument types
3. Creates specialized AST clones with type params replaced by concrete types
4. Emits each specialization as a separate LLVM function

### Pattern 2: Trait Static Dispatch
**What:** Trait bounds on generic params resolved at monomorphization time. No vtables needed -- each call site knows the concrete type.
**When to use:** LANG-07
**AST additions needed:**
```rust
// New AST node
pub struct TraitDecl {
    pub name: String,
    pub type_params: Vec<String>,
    pub methods: Vec<TraitMethod>,  // signatures only
    pub span: Span,
}

pub struct TraitMethod {
    pub name: String,
    pub params: Vec<Param>,
    pub return_type: Option<TypeExpr>,
    pub has_default: bool,
    pub body: Option<Block>,
    pub span: Span,
}

// Extend ImplBlock
pub struct ImplBlock {
    pub trait_name: Option<String>,  // NEW: None = inherent impl, Some = trait impl
    pub target: String,
    pub type_params: Vec<String>,   // NEW: for generic impls
    pub methods: Vec<FnDecl>,
    pub span: Span,
}

// New Item variant
pub enum Item {
    // ... existing
    Trait(TraitDecl),  // NEW
}
```

### Pattern 3: Cross-Compilation via Target Triple
**What:** The target triple and data layout are passed as parameters rather than selected at Rust compile time.
**When to use:** LANG-02, LANG-03, LANG-04
**Current problem:** `cfg!(target_os)` is evaluated when the Tallow compiler itself is compiled, not when the user runs `tallow build --target`.
**Fix:**
```rust
pub struct TargetConfig {
    pub triple: String,
    pub data_layout: String,
    pub is_wasm: bool,
    pub clang_extra_args: Vec<String>,
}

impl TargetConfig {
    pub fn from_target_str(target: &str) -> Result<Self, String> {
        match target {
            "x86_64-linux" | "x86-64-linux" => Ok(Self { triple: "x86_64-unknown-linux-gnu".into(), ... }),
            "arm64-linux" | "aarch64-linux" => Ok(Self { triple: "aarch64-unknown-linux-gnu".into(), ... }),
            "x86_64-macos" => Ok(Self { triple: "x86_64-apple-macosx14.0.0".into(), ... }),
            "arm64-macos" | "macos" => Ok(Self { triple: "arm64-apple-macosx14.0.0".into(), ... }),
            "wasm" | "wasm32-wasi" => Ok(Self { triple: "wasm32-wasi".into(), is_wasm: true, ... }),
            "x86_64-windows" | "windows" => Ok(Self { triple: "x86_64-pc-windows-msvc".into(), ... }),
            _ => Err(format!("unknown target: {target}"))
        }
    }
}
```

### Pattern 4: Async as Green Threads with Runtime Shim
**What:** Rather than LLVM coroutines (extremely complex IR), use a lightweight runtime that manages green threads. `async fn` compiles to a normal function that yields to the runtime. The runtime uses io_uring on Linux, IOCP on Windows.
**When to use:** LANG-05
**Key insight:** Since Tallow already links a Rust static library (`tallow_runtime` / `libtallow.a`), the async runtime can be implemented in Rust and exposed as C FFI functions that the LLVM IR calls.

```
async fn fetch_data(url: String) -> Result<String> { ... }

Compiles to:
  1. Normal function that calls runtime FFI: tallow_async_spawn(fn_ptr, args) -> future_handle
  2. await compiles to: tallow_async_await(future_handle) -> result
  3. Runtime (Rust) manages the event loop with tokio/io_uring
```

### Pattern 5: Testing Framework Enhancement
**What:** Extend existing `tallow test` with setup/teardown lifecycle, assertion library, and coverage.
**When to use:** LANG-08
**Current state:** `run_tests()` in main.rs discovers `fn test_*()` and `@property` functions, runs via interpreter. No setup/teardown, no coverage.
**Enhancement:**
```nx
// Convention-based lifecycle
fn before_each() { ... }  // called before each test
fn after_each() { ... }   // called after each test
fn before_all() { ... }   // called once before all tests in file
fn after_all() { ... }    // called once after all tests in file

// Assertion builtins (already partially exist in stdlib)
assert(condition)
assert_eq(a, b)
assert_ne(a, b)
assert_err(result)
assert_ok(result)
```

### Anti-Patterns to Avoid
- **Type erasure for generics:** Do NOT use runtime type info (boxed trait objects). Tallow's design is zero-overhead; monomorphization is the correct approach.
- **Full coroutine IR:** LLVM coroutines (`llvm.coro.*` intrinsics) are extremely complex to emit as text IR. Use a runtime-based approach.
- **Self-hosting the full compiler:** The Rust compiler is ~46K lines. Writing a full Tallow-in-Tallow compiler is a multi-month project. Scope to a meaningful subset.
- **Dynamic dispatch for traits:** Tallow's trait system should be compile-time only (like Rust), not runtime vtable dispatch.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| WASM compilation | Custom WASM emitter | clang `--target=wasm32-wasi` with wasi-sdk | clang already handles LLVM IR to WASM; wasi-sdk provides libc |
| Cross-compilation sysroots | Custom linker scripts | clang `--sysroot` with platform SDK | clang's cross-compilation is mature |
| Async event loop | Custom epoll/IOCP loop in LLVM IR | Rust runtime library with FFI | tokio already supports io_uring and Windows IOCP |
| Coverage instrumentation | Custom block counters | clang `-fprofile-instr-generate` on compiled .ll | LLVM has production-grade coverage |
| WASM runtime for tests | Custom WASM interpreter | wasmtime CLI | Standard WASM runtime |

## Common Pitfalls

### Pitfall 1: Monomorphization Explosion
**What goes wrong:** Generic functions called with many different type combinations create exponential code bloat.
**Why it happens:** Each unique type combination creates a new function copy.
**How to avoid:** Track instantiation count per generic function. Warn when a single generic exceeds 50 specializations. For Tallow's current usage patterns (simple generics like `first<T>`), this is unlikely but worth monitoring.
**Warning signs:** Binary size suddenly doubles.

### Pitfall 2: Target Triple vs Host Triple Confusion
**What goes wrong:** Cross-compiled binary links against host libraries instead of target libraries.
**Why it happens:** clang defaults to host sysroot unless explicitly told otherwise.
**How to avoid:** Always pass `--sysroot` for cross-compilation targets. Validate that the sysroot contains the expected platform headers/libraries before invoking clang.
**Warning signs:** Linker errors mentioning wrong architecture.

### Pitfall 3: WASM Limitations
**What goes wrong:** WASM binary tries to use filesystem, networking, or other OS-specific features.
**Why it happens:** WASI provides limited system call surface. Many stdlib functions won't work.
**How to avoid:** When target is WASM, disable stdlib modules that require OS features (fs, net, http, process). Emit compile warnings for unsupported operations.
**Warning signs:** WASM binary traps at runtime on unimplemented imports.

### Pitfall 4: Async + Codegen Integration
**What goes wrong:** Async functions need to suspend and resume, but LLVM IR functions are straight-line code.
**Why it happens:** Green thread suspension requires either coroutine transforms or OS-level context switching.
**How to avoid:** Use the Rust runtime approach: async Tallow functions compile to synchronous functions that call into the Rust runtime for I/O. The runtime handles multiplexing. This avoids needing coroutine IR entirely.
**Warning signs:** Attempting to emit `llvm.coro.*` intrinsics from text IR.

### Pitfall 5: Self-Hosting Scope Creep
**What goes wrong:** Attempting to rewrite the full 46K-line Rust compiler in Tallow.
**Why it happens:** "Self-hosting" sounds like it means "complete replacement."
**How to avoid:** Define a clear subset: lexer + parser + basic expression evaluation + simple codegen for arithmetic. Demonstrate the bootstrap chain: Rust compiler compiles Tallow subset compiler, Tallow subset compiler compiles itself.
**Warning signs:** Requirements expanding beyond core language features.

### Pitfall 6: Trait Method Resolution Ambiguity
**What goes wrong:** Multiple trait impls provide the same method name for a type.
**Why it happens:** Without proper resolution rules, the compiler can't determine which impl to use.
**How to avoid:** Use Rust-like resolution: inherent methods take priority over trait methods. Require explicit disambiguation (`Trait::method(value)`) for ambiguous cases. Implement this in the type checker.
**Warning signs:** Tests where method calls resolve to unexpected implementations.

## Code Examples

### Monomorphization Name Mangling
```rust
// In codegen.rs - mangling for specialized generic functions
fn mangle_generic_name(base: &str, type_args: &[String]) -> String {
    if type_args.is_empty() {
        mangle_name(base)
    } else {
        let suffix = type_args.join("_");
        mangle_name(&format!("{base}.{suffix}"))
    }
}
// identity<i32> -> @tallow.identity.i32
// first<String> -> @tallow.identity.String
```

### Target Configuration for Cross-Compilation
```rust
// In codegen.rs - replace cfg!(target_os) with runtime config
fn target_ir_header(target: &TargetConfig) -> String {
    format!(
        "target datalayout = \"{}\"\ntarget triple = \"{}\"\n",
        target.data_layout, target.triple
    )
}
```

### Async FFI Bridge Pattern
```c
// Runtime C API (implemented in Rust, exposed as C FFI)
typedef void* tallow_future_t;
typedef void* (*tallow_async_fn_t)(void* args);

tallow_future_t tallow_async_spawn(tallow_async_fn_t fn, void* args);
void* tallow_async_await(tallow_future_t future);
void tallow_async_runtime_init(void);
void tallow_async_runtime_shutdown(void);
```

### Trait Declaration Syntax (Tallow)
```nx
trait Display {
    fn to_string(self) -> String
}

trait Hash {
    fn hash(self) -> u64
}

impl Display for Point {
    fn to_string(self) -> String {
        "({self.x}, {self.y})"
    }
}

// Generic with trait bound
fn print_all<T: Display>(items: []T) {
    for item in items {
        print(item.to_string())
    }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `cfg!(target_os)` compile-time target | Runtime `--target` flag with TargetConfig | This phase | Enables cross-compilation |
| Generics ignored in codegen (default i64) | Monomorphization pre-pass | This phase | Type-safe compiled generics |
| No traits in AST | TraitDecl + trait impl blocks | This phase | Polymorphism support |
| Interpreter-only test runner | Enhanced with lifecycle + coverage | This phase | Production testing |

## Open Questions

1. **io_uring availability on older Linux kernels**
   - What we know: io_uring requires Linux 5.1+. Some distros (RHEL 8) don't have it.
   - What's unclear: Whether to require io_uring or fall back to epoll.
   - Recommendation: Implement epoll fallback. Runtime detection: try io_uring, fall back to epoll.

2. **WASM stdlib surface**
   - What we know: WASI provides fs, env, args, clock. No networking.
   - What's unclear: Which Tallow stdlib modules should be available in WASM mode.
   - Recommendation: Enable math, json, crypto (pure computation). Disable fs/net/http/process. Compile error on import of disabled modules when target is WASM.

3. **Self-hosting scope**
   - What we know: Full compiler is ~46K lines Rust. Parser alone is 4.4K lines.
   - What's unclear: What subset is meaningful for "self-hosting" proof of concept.
   - Recommendation: Tallow subset compiler that can lex, parse, and codegen arithmetic expressions + function calls + if/else + while loops. Demonstrate: the subset compiler compiles itself.

4. **Coverage mechanism**
   - What we know: clang supports `-fprofile-instr-generate` for LLVM-level coverage. But Tallow test runner uses the interpreter.
   - What's unclear: Should coverage work for interpreted tests, compiled tests, or both?
   - Recommendation: Interpreter-level coverage first (count function/block entries during interpretation). Compiled coverage via clang instrumentation as a follow-up.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust `#[test]` + `cargo test` |
| Config file | Cargo.toml |
| Quick run command | `cargo test --lib lang_evolution -- --test-threads=1` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test` |

### Phase Requirements -> Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| LANG-01 | Self-hosting subset compiles itself | integration | `cargo test self_hosting_bootstrap` | Wave 0 |
| LANG-02 | Cross-compile arm64-linux | integration | `cargo test cross_compile_arm64` | Wave 0 |
| LANG-03 | WASM target output | integration | `cargo test wasm_target` | Wave 0 |
| LANG-04 | macOS target triple | unit | `cargo test macos_target_triple` | Wave 0 |
| LANG-05 | async/await codegen | unit | `cargo test async_codegen` | Wave 0 |
| LANG-06 | Generic monomorphization | unit | `cargo test monomorphization` | Wave 0 |
| LANG-07 | Trait dispatch codegen | unit | `cargo test trait_dispatch` | Wave 0 |
| LANG-08 | Test runner setup/teardown/coverage | integration | `cargo test test_framework_enhanced` | Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test --lib -q`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] All test functions listed above -- none exist yet
- [ ] Cross-compilation tests may need to skip if target sysroot not installed
- [ ] WASM tests may need to skip if wasi-sdk not installed

## Sources

### Primary (HIGH confidence)
- Tallow source code: `src/codegen.rs`, `src/ast.rs`, `src/interp.rs`, `src/main.rs` -- direct inspection
- Tallow CLAUDE.md -- language design spec (syntax, semantics, goals)
- LLVM Language Reference -- target triple format, data layouts
- Clang cross-compilation documentation -- `--target`, `--sysroot` flags

### Secondary (MEDIUM confidence)
- LLVM coroutine intrinsics documentation -- complexity assessment for async
- wasi-sdk project -- WASM compilation via clang
- Rust monomorphization approach -- pattern for generic specialization

### Tertiary (LOW confidence)
- io_uring kernel version requirements -- needs verification per distro
- IOCP async model for Windows -- Rust tokio handles this, but Tallow runtime integration untested

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - using existing clang backend, well-understood
- Architecture (monomorphization): MEDIUM - pattern is well-known but integration with Tallow's text-IR emitter needs care
- Architecture (async): MEDIUM - runtime-based approach is sound but FFI bridge is new territory for Tallow
- Architecture (traits): MEDIUM - AST changes are clear, type-checker integration is the complex part
- Cross-compilation: HIGH - clang `--target` is mature
- Self-hosting: LOW - scope is unclear, highly dependent on what subset is "enough"
- Pitfalls: HIGH - well-known issues from compiler development

**Research date:** 2026-03-07
**Valid until:** 2026-04-07 (stable domain, 30 days)
