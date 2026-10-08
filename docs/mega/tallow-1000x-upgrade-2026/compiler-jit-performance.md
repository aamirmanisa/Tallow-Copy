# Tallow Compiler / Interpreter / JIT Performance Audit

**Scope:** `src/lexer.rs`, `src/parser.rs`, `src/ast.rs`, `src/typeck.rs`, `src/interp.rs`, `src/codegen.rs`, `src/jit.rs`, `src/codegen_cranelift.rs`, `src/main.rs`, `Cargo.toml`, `src/lib.rs`.
**Method:** read-only source audit. Every claim cites `file:line`. No code was modified, built, or committed.

---

## 1. Is the Cranelift JIT genuinely wired, or feature-gated / a stub?

**Verdict: real Cranelift compilation code exists, but it is triple-gated and never invoked from the running program. It is effectively dead code, not a functional JIT.**

### 1a. The compilation logic is real (not a fake stub)

`src/jit.rs` contains a genuine Cranelift backend:

- `CraneliftJIT::compile_block` (`jit.rs:501-593`) builds a real CLIF function: `Triple::host()` (`jit.rs:526`), `settings::builder()` with `opt_level = "speed"` (`jit.rs:528`), a signature `(state_ptr: i64) -> (i8, i128, f64, i32)` (`jit.rs:536-541`), and lowers each statement via `jit_expr`.
- `finish_block` (`jit.rs:688-721`) actually JIT-compiles: `JITModule::new` → `declare_function` → `define_function` → `finalize_definitions` → `get_finalized_function`, then `transmute` to a `fn(*mut InterpState) -> CompiledResult` (`jit.rs:705-707`).
- `jit_expr` (`jit.rs:606-684`) lowers integer/float/bool literals, block-local `Ident`s, and a subset of arithmetic/comparison/bitwise/boolean `Binary` and `Unary` ops to CLIF.

So the code is *not* a stub in the "TODO / returns dummy" sense. It compiles real machine code.

### 1b. But it is gated off at three independent layers

1. **Cargo feature-gated (default OFF).** The cranelift crates are `optional = true` (`Cargo.toml:178-182`). The `jit` feature (`Cargo.toml:231-237`) is **not** in `default = ["stealth-http"]` (`Cargo.toml:190`).
2. **`#[cfg(feature = "jit")]` module gates.** `src/lib.rs:10-11` gates `pub mod codegen_cranelift;` and `src/lib.rs:34-35` gates `pub mod jit;`. Without the feature, neither module even compiles in.
3. **Runtime env gate (default OFF).** `tallow_jit_try_compile` (`jit.rs:1206-1231`) immediately returns `false` unless `TALLOW_JIT == "1"` (`jit.rs:1211-1215`).

### 1c. Crucially: there is no call site — the JIT is never reached

A project-wide search for every JIT entry point (`tallow_jit_try_compile`, `try_compiled`, `check_hotness`, `TracingJIT`, `global_jit`, `jit::`) returns **matches only inside `src/jit.rs` itself** (its own `impl` blocks and `#[cfg(test)]` tests). Specifically:

- `src/interp.rs` contains **zero** references to `jit`, `JIT`, or `TALLOW_JIT`.
- `src/main.rs` references `tallow::codegen::CodeGen` (the LLVM backend) but never `jit`.

The doc comment at `jit.rs:1192-1195` even admits the intent: *"This is the single integration point that makes the tracing JIT reachable from the interpreter without touching interp.rs production logic."* In other words, the integration point was written but **never wired into `interp.rs`**. Even with the feature enabled *and* `TALLOW_JIT=1` exported, nothing ever calls `tallow_jit_try_compile`, so no block is ever hot-counted, compiled, or executed natively.

### 1d. Even if wired, the JIT could only accelerate a tiny subset

- `try_compiled` returns `Some(Ok(Value::Int(result.int_value)))` (`jit.rs:972-973`) — it *always* returns an `Int`, discarding float/string/bool results, so any non-integer block would produce wrong semantics if ever executed.
- `jit_expr` deopts on everything except literals, block-local `Ident`s, and a small arithmetic subset: `_ => return None` (`jit.rs:668`), `_ => None` (`jit.rs:682`). Function calls, indexing, array/map/string construction, method calls, and any non-block-local variable all abort compilation.
- `tallow_jit_try_compile` passes an **empty** environment `&HashMap::new()` (`jit.rs:1226`), so the guard spec is empty and the compiled trace reads/writes **no program variables** — it can only operate on block-local `let` bindings created inside the same straight-line block.

**Net: the Cranelift JIT is real code, feature-gated off, env-gated off, and never called. It is unintegrated dead code that, if wired, could only JIT trivial straight-line integer arithmetic.**

---

## 2. Interpreter execution model and per-op overhead

`src/interp.rs` (53,235 lines) is a classic **recursive tree-walking interpreter**. The default execution path is always the interpreter: `Command::Run` constructs `Interpreter::new()` and calls `interp.run(&program)` (`main.rs:7979-7985`). There is no compiled execution path reachable from `tallow run`.

### 2a. Tree-walking core

- `Interpreter::eval_expr` (`interp.rs:1572`) is a single giant `match &expr.kind` that recursively evaluates subexpressions — each node is re-dispatched on every execution, with no bytecode/IR indirection removed.
- `eval_binop` (`interp.rs:2921`) is a second giant match over `(op, left_type, right_type)`.

### 2b. `Value` is a 30-variant fat enum with pervasive `Box` heap allocation

`enum Value` (`interp.rs:140-238`) has 30 variants including `Ok(Box<Value>)`, `Err(Box<Value>)`, `Private(Box<Value>)`, `Secret(Box<Value>)`, `Provenance(Box<Value>, …)`, `Consent{ inner: Box<Value>, …}`, `Erasable{ inner: Box<Value>, …}`, `Boxed(Box<Value>)`, `Return(Box<Value>)`. Consequences:

- Every wrapped value is a **heap allocation** on construction and a pointer-chase on access.
- The enum carries `Vec<String>`, `String`, `Vec<(String,Value)>`, etc., so a single `Value` is large — poor cache locality in hot loops and deep copies everywhere (e.g. `call_function` clones every positional arg at `interp.rs:3144`).

### 2c. `Env` is a `Vec<HashMap<String, Value>>` scope chain

`struct Env { scopes: Vec<HashMap<String, Value>> }` (`interp.rs:595-597`). Every lookup and mutation scans scopes back-to-front:

- `Env::get` (`interp.rs:620-627`) iterates `self.scopes.iter().rev()` doing one `HashMap::get` per scope.
- `Env::set` (`interp.rs:629-637`) does the same with `contains_key` + `insert(name.to_string(), …)` (allocates a fresh `String` on every assignment).

Deeply nested scopes multiply the per-access cost; every identifier read is at minimum a hash of the name plus a scope-chain walk.

### 2d. Identifier lookup pays a ~100-way string match before touching the env

`eval_expr`'s `ExprKind::Ident` arm (`interp.rs:1582`) begins with a `match name.as_str()` over **~100+ capitalized module-name string literals** (`"Ok"`, `"Err"`, `"true"`, `"false"`, then dozens of `"__module_X__"` sentinels like `Random`, `Chan`, `KeyPair`, `Browser`, `Tpm`, `Fido2`, `YaraRule`, `SigmaRule`, `OtelExporter`, …) spanning `interp.rs:1584-1692` and beyond, before finally falling through to the real `env.get(name)` at `interp.rs:1894`. **Every identifier read in the language pays ~100 string comparisons of overhead before the actual variable lookup happens.** There is a second `match name.as_str()` for method dispatch at `interp.rs:1910`.

### 2e. Maps and struct fields are linear-scan vectors

- `Value::Map(Vec<(Value, Value)>)` (`interp.rs:147`) — maps are **vectors of pairs**, not hash maps.
- Map index is a linear scan with an allocating `as_string()` on every key comparison: `.iter().find(|(k, _)| k.as_string() == key_str)` (`interp.rs:2375-2384`). O(n) per lookup, and `as_string()` allocates per comparison.
- Struct field access repeatedly uses `.find(|(k, _)| k == name)` over `Vec<(String, Value)>` fields (e.g. `interp.rs:2604`, `2837`, `3084`, `5061`, `5109`, `5145`). O(n) per field access.
- String indexing is `s.chars().nth(i)` (`interp.rs:2349-2352`) — O(n) per character, not O(1) byte indexing; it allocates a new `String` per character.

### 2f. Function call overhead

`call_function` (`interp.rs:3137`) begins by **cloning every argument**: `let positional: Vec<Value> = args.iter().map(|(_, v)| v.clone()).collect();` (`interp.rs:3144`) and again for named args (`interp.rs:3145`). It then runs a giant builtin `match name` (`interp.rs:3162+`) over hundreds of builtin function names before dispatching user functions. Stdlib-qualified calls first do a string-split + `crate::stdlib::dispatch` probe (`interp.rs:3149-3158`).

---

## 3. Where the "1000x" opportunity actually is

### 3a. It is NOT in the JIT as currently written

The JIT cannot deliver a speedup today: it is gated off, never invoked, and even when compiled it only handles straight-line integer arithmetic over block-local variables (`jit.rs:606-684`, `jit.rs:972-973`). The heavy, hot operations of a real Tallow program — function calls, string manipulation, map/array access, and (above all) network/browser I/O — all fall through the `_ => None` deopt arms.

### 3b. It is NOT primarily in compiled-vs-interpreted micro-optimization either

The interpreter is written in compiled Rust, so for pure compute a realistic AOT/JIT speedup is ~10-100x on tight numeric loops — not 1000x. The existing LLVM AOT off-ramp (`src/codegen.rs`, which emits `.ll` text and shells out to `clang`, `codegen.rs:1-26`) is a genuine whole-program compiler, but it is only reachable via `tallow build` (`main.rs:7907-7913`), never via the default `run` path (`main.rs:7979-7985`). Wiring an AOT path into execution — or fixing and integrating the JIT — is a real but bounded (10-100x) win for CPU-bound kernels, not a 1000x win.

### 3c. The real 1000x is I/O-shaped: HTTP-first over browser, and parallelism

Tallow is a **stealth browser-automation compiler**. Its dominant runtime cost is not interpreter CPU cycles but **browser/CDP round-trips** (page loads, render, JS execution, network waterfall — milliseconds-to-seconds per step). The interpreter overhead in the same step is microseconds. Therefore:

1. **HTTP-first over browser (the dominant lever).** For any automation step where a raw HTTP request (`stdlib/http.rs`, `stdlib/stealth_http.rs`) can replace a full browser page load + CDP interaction, the speedup is 10x-1000x: an HTTP request is ~10-50 ms vs. a browser navigation at ~100 ms-1 s, and eliminates the render/JS/waterfall entirely. Routing the common "fetch/extract" workload through the HTTP path before ever opening a browser is where the order-of-magnitude win lives.
2. **Parallelism for independent I/O.** Independent scrape/fetch tasks are embarrassingly parallel. The existing `go`/spawn mechanism already runs on OS threads, but pays a heavy per-spawn tax: every goroutine **serializes all arguments to bytes** (`interp.rs:2730-2741` via `value_to_channel_bytes`) and **clones the entire function + method tables** into a fresh `Interpreter` (`interp.rs:2760-2765`). For N small tasks this is O(N × program-size) serialization + clone overhead that can dominate. Fixing that (shared immutable code tables, cheaper value transfer, or an async I/O model) turns N-way parallelism into a near-N× throughput win — the other half of a "1000x" story for 1000-target scrapes.
3. **Compiled execution of compute kernels.** The narrow-but-real remaining lever: actually wire the AOT/JIT path for CPU-bound loops (string processing, crypto, parsing). Bounded to ~10-100x, and only worth it after 1 and 2.

**Bottom line:** the "1000x" is throughput, not latency, and it is dominated by (a) HTTP-first routing to avoid the browser and (b) cheap parallel execution of independent I/O — not by the (currently dead) JIT, and not by tree-walker micro-optimization.

---

## 4. Concrete bottlenecks (file:line index)

| # | Bottleneck | Evidence |
|---|---|---|
| B1 | JIT feature-gated off by default | `Cargo.toml:178-182` (optional deps), `Cargo.toml:190` (`default = ["stealth-http"]`), `Cargo.toml:231-237` (`jit` feature) |
| B2 | JIT module `#[cfg(feature="jit")]` gated | `lib.rs:10-11`, `lib.rs:34-35` |
| B3 | JIT env-gated off | `jit.rs:1211-1215` (`TALLOW_JIT == "1"`) |
| B4 | **JIT has no call site — dead code** | zero refs in `interp.rs`/`main.rs`; integration doc admits it never touches interp.rs: `jit.rs:1192-1195` |
| B5 | JIT only returns `Int` results | `jit.rs:972-973` |
| B6 | JIT deopts on all non-scalar ops | `jit.rs:668`, `jit.rs:682` |
| B7 | JIT compiled with empty env | `jit.rs:1226` (`&HashMap::new()`) |
| B8 | Default execution always interpreter | `main.rs:7979-7985` |
| B9 | AOT LLVM path only via `build`, not `run` | `main.rs:7907-7913` vs `main.rs:7940-7985` |
| B10 | Fat 30-variant `Value` enum, pervasive `Box` | `interp.rs:140-238` |
| B11 | `Env` scope chain, per-scope hash + alloc on set | `interp.rs:595-597`, `620-637` |
| B12 | ~100-way string match per identifier read | `interp.rs:1582-1692` (…`env.get` at `1894`) |
| B13 | Map is `Vec<(Value,Value)>`, linear-scan lookup w/ alloc | `interp.rs:147`, `2375-2384` |
| B14 | Struct field access linear scan | `interp.rs:2604`, `2837`, `3084`, `5061`, `5109`, `5145` |
| B15 | String index O(n) `chars().nth()` + alloc per char | `interp.rs:2349-2352` |
| B16 | `call_function` clones all args up front | `interp.rs:3144-3145` |
| B17 | Goroutine spawn serializes args to bytes + clones all fn/method tables | `interp.rs:2730-2741`, `2760-2765` |
| B18 | `eval_binop` pre-checks Encrypted + unwraps Provenance every op | `interp.rs:2924-2963` |

---

## 5. Recommendations (ranked)

1. **Route browser-bound work through HTTP-first paths** before ever opening a browser (`stdlib/http.rs` / `stdlib/stealth_http.rs`). Highest leverage; this is the real "1000x" for the intended workload.
2. **Fix goroutine spawn cost** (`interp.rs:2730-2765`): share immutable code tables across threads instead of cloning, and replace `value_to_channel_bytes` serialization for the common case. Unlocks cheap N-way parallelism.
3. **Either wire the JIT into `interp.rs`** (add a real call to `tallow_jit_try_compile`/`try_compiled` in the loop-evaluation path) **or delete it** — leaving unintegrated, feature-gated code is a maintenance liability. Note it must also be extended beyond integer scalars (`jit.rs:606-684`) and the `Int`-only return (`jit.rs:973`) to be useful.
4. **Only after 1-3:** micro-optimize the tree-walker (replace `Map`/struct-field linear scans with hash maps, collapse the ~100-way identifier match into a set lookup, avoid per-arg clones). Bounded ~2-10x on compute.
