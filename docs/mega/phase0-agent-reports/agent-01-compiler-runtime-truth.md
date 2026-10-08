# Agent 01 — Compiler/Runtime Truth

## Summary

Root Tallow has substantial compiler/runtime source code, but the current Linux root crate does **not compile** in the checked environment, so no compiler/runtime test can currently be treated as passing runtime evidence. Source evidence supports a broad lexer/parser/AST/typechecker/interpreter/codegen/runtime surface, but operational status should be classified as **partial / blocked** until the root build failures are fixed.

Most important truth updates:

- `cargo` and `rustc` are available here (`1.96.0`). This differs from the Windows blocker-register baseline that reported missing toolchain/PATH.
- Targeted `cargo test --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture` fails before running the test because the `tallow` library does not compile.
- Current compile blockers include unresolved `libc` references in browser stealth/DPI code and an xattr iterator error in Unix stdlib platform code.
- Native codegen/runtime FFI is source-present but **partial**: codegen emits runtime FFI calls, but `http.post()` is explicitly a compiled-mode body-dropping stub path and `http.put/delete/patch/head` emit `tallow_fetch_method`, while no `tallow_fetch_method` definition was found in `src/runtime/`.
- Browser/codegen parity remains **unverified**: `tests/browser_codegen_integration.rs` has IR tests, but the full interpreter/codegen parity test is `#[ignore]` and the crate currently fails to compile.

## Evidence inspected

Source files inspected:

- `AGENTS.md` — root project scope/rules, root Tallow compiler/runtime identified as `src/`, `tests/`, `examples/`, `stdlib/`, `crates/`.
- `Cargo.toml` — root package `tallow`, library at `src/lib.rs`, default feature set empty, `libc` dependency is optional and only enabled by `io-uring-backend`.
- `src/lib.rs` — exports compiler/runtime modules including `ast`, `lexer`, `parser`, `typeck`, `interp`, `codegen`, `runtime`, `stdlib`, and many policy passes.
- `src/lexer.rs` — token model and lexer implementation. Evidence: `TokenKind` covers functions, structs, enums, impls, traits, async/await, privacy qualifiers, strings/interpolation, operators, punctuation; `Lexer::tokenize` returns tokens plus recoverable errors; inline lexer tests exist.
- `src/parser.rs` — parser implementation. Evidence: `Parser::parse`, `Parser::parse_recovering`, top-level parse for `fn`, `struct`, `enum`, `impl`, `trait`, `const`, `type`, `import`; many `parse_*` functions and inline parser tests.
- `src/ast.rs` — AST definitions. Evidence: `Program`, `Item::{Fn, Struct, Enum, Impl, Trait, Const, TypeAlias, Import}`, `StmtKind`, `ExprKind`, `Select`, `Spawn`, `Closure`, `Interpolation`, `TypeQualifier`, etc.
- `src/typeck.rs` — type representation and checker. Evidence: privacy/trust/consent/erasable wrappers, `TypeEnv`, function/type/struct/enum/impl/trait registration, `network_functions`, `browser_nav_functions`; also `Type::Unknown` and comment `Infer the type of an expression (simplified — handles common patterns)`.
- `src/interp.rs` — tree-walking interpreter. Evidence: `Value` runtime enum, `Interpreter`, stdlib import priority, module-qualified stdlib dispatch, inline builtins, browser object handles, fetch handling. Also contains explicit stubs/TODOs such as synchronous `await` passthrough and Tor/browser sentinel stubs.
- `src/stdlib/mod.rs` — stdlib router. Evidence: dispatch for modules including `fs`, `html`, `http`, `json`, `crypto`, `net`, `process`, etc.; `dispatch_method` comments that json/time/url methods are still inline in `interp.rs`; no `browser` module facade in the router.
- `src/stdlib/http.rs` — interpreted stdlib HTTP source. Evidence: `http.get`, `http.post`, `put`, `delete`, listener dispatch, ureq agent with timeouts/proxy detection.
- `src/codegen.rs` — LLVM-text codegen. Evidence: target configs, `CodeGen::compile`, `emit_module`, FFI declarations, stdlib module codegen, generic compiled-mode stdlib stubs, browser/fetch IR emission, async stub source.
- `src/runtime/mod.rs` — compiled runtime shim exports and global tokio runtime.
- `src/runtime/fetch.rs` — compiled fetch FFI only defines `tallow_fetch`, response accessors, and free.
- `src/runtime/browser.rs` — compiled browser FFI functions for browser launch/close/new page, page navigation/querying, element operations, etc.
- `src/runtime/{crypto_ffi.rs, enterprise_ffi.rs, transfer_ffi.rs, io_uring_runtime.rs, kernel_tune.rs}` — present runtime FFI modules found under `src/runtime/`.
- `src/main.rs` — CLI source inspected for command surface and compiler/runtime imports. Evidence: commands include `Doctor`, `Build`, `Run`, `Targets`, `Check`, `Audit`, `Sast`, `Test`, etc.; uses `CodeGen`, `Interpreter`, `TypeChecker`, and policy passes.
- `tests/compiler_bench.rs` — benchmark tests for lexer, parser, interpreter, crypto, and full pipeline. Not run because the root library currently does not compile.
- `tests/browser_codegen_integration.rs` — IR/codegen/browser boundary integration tests. Source has non-Chrome IR tests and one ignored live parity test.
- `tests/stdlib_dispatch.rs` — stdlib dispatch, privacy, and legal/typeck integration tests. Not run because the root library currently does not compile.

Docs inspected:

- `docs/mega/tallow-1000x-capability-matrix.md`
- `docs/mega/tallow-1000x-system-map.md` (task named `system-map.md`; actual file found under this name)
- `docs/mega/tallow-1000x-blocker-register.md` (task named `blocker-register.md`; actual file found under this name)

Search evidence:

- `src/runtime/` contains 8 Rust files.
- Search for `tallow_fetch_method` found only `src/codegen.rs` references; no definition under `src/runtime/`.
- Search for `TODO|Stub|placeholder|not implemented` found concrete stubs/TODOs in `src/interp.rs` and `src/codegen.rs`.
- Search in `tests/` found `tests/browser_codegen_integration.rs` parity test marked `#[ignore]` and `tests/stdlib_dispatch.rs` tests for stdlib/legal/privacy behavior.

## Capability classifications

- Root crate compile/test status: **Blocked / partial**
  - Evidence: `cargo test --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture` exits `101` before tests run.
  - Blocking diagnostics include unresolved `libc` in `src/browser/dpi_bypass.rs` and `src/browser/network_stealth.rs`; first full cargo attempt also reported `src/stdlib/platform/unix/xattr.rs:21` `&XAttrs` iterator error.
  - Interpretation: source may exist, but current runtime truth is “not buildable in this environment.”

- Lexer: **Implemented source, currently unverified by tests**
  - Evidence: `src/lexer.rs` has a full `TokenKind`, `Lexer::tokenize`, interpolation handling, recovery behavior, and inline tests.
  - Risk: no lexer test could be run because the root library compile fails.

- Parser: **Implemented source, currently unverified by tests**
  - Evidence: `src/parser.rs` has `Parser::parse`, recovery mode, top-level item parsing, statements, expressions, match, closures, spawn/select, type parsing, and many inline tests.
  - Risk: no parser test could be run because the root library compile fails.

- AST/language model: **Implemented source**
  - Evidence: `src/ast.rs` models functions, structs, enums, impls, traits, imports, annotations, statements, expressions, patterns, closures, async/await, spawn/select, privacy qualifiers.
  - Risk: source model breadth does not prove each construct has full typecheck/interpreter/codegen parity.

- Typechecker: **Partial**
  - Evidence: `src/typeck.rs` registers functions/type aliases/traits/structs/enums/impl methods, validates some traits/recursive enums, tracks network/browser functions, and has inline tests.
  - Evidence for partial status: `Type::Unknown` is common, `infer_expr_type` is explicitly described as “simplified,” and tests could not be executed because the crate does not compile.

- Policy pass integration into compiler/runtime: **Partial**
  - Evidence: `src/main.rs` imports many passes (`LegalPass`, `PrivacyPass`, `SafetyPass`, `AiActPass`, etc.); `tests/stdlib_dispatch.rs` exercises privacy/legal cases; docs classify policy passes as partial.
  - Risk: production run gates and scraper manifests are documented as incomplete in `tallow-1000x-blocker-register.md` BLK-015.

- Interpreter core: **Implemented source, partial operational status**
  - Evidence: `src/interp.rs` implements `Interpreter`, runtime `Value`, `run`, function calls, stdlib dispatch fall-through, inline builtins, browser object handles, and fetch.
  - Evidence for partial status: large risk-heavy file; explicit TODO for real interpreter async scheduler; explicit stubs for TorPool methods and fallback browser sentinels; tests could not be run.

- Stdlib router/dispatch: **Partial**
  - Evidence: `src/stdlib/mod.rs` routes many modules; `tests/stdlib_dispatch.rs` exists for stdlib routing, backward compatibility, privacy, and legal/typeck behavior.
  - Evidence for partial status: comments state json/time/url object methods remain inline in `interp.rs`; browser has no `src/stdlib/browser.rs` facade; docs BLK-010/BLK-011 say stdlib/runtime/browser contract drift remains open.

- Interpreted HTTP stdlib: **Partial**
  - Evidence: `src/stdlib/http.rs` implements `get`, `post`, `put`, `delete`, `listen/server`, timeout/proxy-aware ureq agent, and response structs.
  - Risk: production scraper-grade controls (typed request/response contract, redirects/compression/body limits/error taxonomy) are not proven; docs matrix already marks HTTP as partial.

- Native codegen: **Partial**
  - Evidence: `src/codegen.rs` has `CodeGen::compile`, target configs, LLVM IR emission, stdlib codegen, browser/fetch FFI declarations, and many inline IR tests.
  - Evidence for partial/stubbed paths: `emit_stdlib_stub` emits compiled-mode warnings for unsupported stdlib methods; async support uses generated C “stub” runtime; `http.post()` explicitly does not forward body in compiled mode; `http.put/delete/patch/head` emit `tallow_fetch_method`.
  - Risk: no codegen test ran because root crate compile fails.

- Native runtime FFI: **Partial**
  - Evidence: `src/runtime/mod.rs`, `fetch.rs`, `browser.rs`, `crypto_ffi.rs`, `transfer_ffi.rs`, and `enterprise_ffi.rs` expose many `extern "C"` functions.
  - Evidence for missing/partial: `src/runtime/fetch.rs` only defines GET-style `tallow_fetch` and response accessors; no `tallow_fetch_method` definition was found though codegen emits calls to it.
  - Risk: compiled binaries requiring unsupported FFI calls may fail at IR compile/link/runtime.

- Browser compiled/interpreted parity: **Unknown / unverified**
  - Evidence: `tests/browser_codegen_integration.rs` has codegen IR tests and browser value tests; `interpreter_codegen_parity` is `#[ignore]` and requires Chrome.
  - Current truth: no parity evidence from this run because the crate fails to compile before test execution.

- Compiler/runtime benchmarks: **Documented/test-source present, current results unknown**
  - Evidence: `tests/compiler_bench.rs` contains lexer/parser/interpreter/crypto/full-pipeline benchmark tests.
  - Current truth: no benchmark numbers should be claimed from this audit; tests were not run due root compile failure.

- CLI command surface: **Implemented source, unverified runtime**
  - Evidence: `src/main.rs` defines build/run/check/audit/test/doctor-style command surface and wires compiler/runtime imports.
  - Current truth: no CLI binary was built or executed because the library does not compile.

## Blockers / risks

- **P0: Root crate does not compile in this Linux environment.** Targeted cargo test fails with unresolved `libc` references in browser stealth/DPI code. First full cargo run also surfaced an xattr iteration compile error. Until fixed, source-level capability cannot be promoted to runtime-verified capability.
- **P0/P1: `libc` is optional in `Cargo.toml` but used by default-compiled source.** `Cargo.toml` has `libc = { version = "0.2", optional = true }` and `io-uring-backend = ["dep:io-uring", "dep:libc"]`; current default compile still reaches `libc::...` references in `src/browser/dpi_bypass.rs` and `src/browser/network_stealth.rs`.
- **P1: Native HTTP compiled path has FFI mismatch.** `src/codegen.rs` emits `tallow_fetch_method` for `http.put/delete/patch/head`; no `src/runtime/` definition was found. Also `http.post()` compiled mode warns that body is not forwarded and only URL is used.
- **P1: Codegen has explicit compiled-mode stubs.** `emit_stdlib_stub` returns warning/error-string behavior for unsupported stdlib methods; async uses an `async_stub_source` rather than a proven real async runtime in this audit.
- **P1: Interpreter async is not a real scheduler.** `src/interp.rs` documents `ExprKind::Await` as synchronous passthrough and TODOs a future poll loop once the interpreter has a task scheduler.
- **P1: Browser/std­lib contract drift remains real.** Docs BLK-010/BLK-011 match source: stdlib router has no browser facade, while browser behavior is split across `stdlib/browser.tl`, `src/browser`, and `src/interp.rs` sentinels/inline behavior.
- **P1: Browser parity not proven.** The browser parity integration test is ignored and this run could not compile tests.
- **P2: Existing docs partially stale for this environment.** Blocker register BLK-002 says Cargo/Rust missing on PATH; here `cargo`/`rustc` are present. The blocker should be updated or scoped as Windows-specific, while Linux compile blockers should be added.

## Recommended matrix updates

- Change `Compiler lexer/parser/typechecker` from `Implemented` to **Partial (source implemented; current root compile/test blocked)** unless the matrix status explicitly separates source implementation from current verification. Evidence: source files exist, but targeted cargo test cannot compile root crate.
- Change `Interpreter and stdlib dispatch` from `Implemented` to **Partial**. Evidence: `src/interp.rs` and `src/stdlib/mod.rs` are source-present, but tests cannot run; interpreter contains async/Tor/browser stubs and stdlib dispatch comments document inline/fall-through drift.
- Keep `Native codegen and runtime FFI` as **Partial**, but strengthen evidence with:
  - `src/codegen.rs:14347-14360` `http.post()` body not forwarded in compiled mode.
  - `src/codegen.rs:14366-14389` emits `tallow_fetch_method`.
  - No `tallow_fetch_method` found in `src/runtime/`.
  - Targeted codegen integration test failed at compile before running.
- Add or update a blocker for **Linux root compile failure**:
  - unresolved optional `libc` usage in `src/browser/dpi_bypass.rs` and `src/browser/network_stealth.rs` under default features.
  - `src/stdlib/platform/unix/xattr.rs` `&XAttrs` iterator issue from the first full cargo run.
- Update `Toolchain and binary startup reliability` / blocker-register to distinguish:
  - Windows PATH/runtime blocker remains documented in existing docs.
  - Linux toolchain is available here (`cargo 1.96.0`, `rustc 1.96.0`) but root crate compile is blocked by code/dependency errors.
- Do not claim benchmark performance from `tests/compiler_bench.rs` until root `cargo test`/benchmark commands run successfully.
- Keep `Browser/codegen parity` as **Unknown/unverified** until the ignored parity test or an equivalent deterministic mock parity test runs successfully.

## Commands run and exact outputs

### `cargo --version && rustc --version`

Exit code: `0`

```text
cargo 1.96.0 (30a34c682 2026-05-25)
rustc 1.96.0 (ac68faa20 2026-05-25)
```

### `cargo test --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture`

Exit code: `101`

Note: this first full invocation downloaded/compiled dependencies and produced very long output. It ended before test execution with the same root library compile failures shown in the repeat command below. The first run also surfaced this exact diagnostic among the errors:

```text
error[E0277]: `&XAttrs` is not an iterator
  --> src/stdlib/platform/unix/xattr.rs:21:17
   |
21 |     for attr in &attrs {
   |                 ^^^^^^ `&XAttrs` is not an iterator
```

### `set -o pipefail; cargo test --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture 2>&1 | tail -n 120`

Exit code: `101`

```text
warning: unused variable: `path`
   --> src/browser/dpi_bypass.rs:508:42
    |
508 |             ProtocolMimicry::WebSocket { path } => vec![
    |                                          ^^^^ help: try ignoring the field: `path: _`

warning: unused variable: `service`
   --> src/browser/dpi_bypass.rs:514:37
    |
514 |             ProtocolMimicry::Grpc { service } => vec![
    |                                     ^^^^^^^ help: try ignoring the field: `service: _`

warning: unused variable: `headless`
   --> src/browser/process.rs:708:34
    |
708 | pub fn find_chrome_path_for_mode(headless: bool) -> PathBuf {
    |                                  ^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_headless`

warning: unused variable: `domain`
   --> src/browser/proxy_intelligence.rs:609:9
    |
609 |         domain: Option<&str>,
    |         ^^^^^^ help: if this is intentional, prefix it with an underscore: `_domain`

warning: unused variable: `proxy`
    --> src/browser/proxy_intelligence.rs:1156:17
     |
1156 |         for (i, proxy) in pool.proxies.iter().enumerate() {
     |                 ^^^^^ help: if this is intentional, prefix it with an underscore: `_proxy`

warning: unused variable: `compliance`
    --> src/browser/scheduler.rs:1462:9
     |
1462 |     let compliance = resolve_compliance_policy(job);
     |         ^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_compliance`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:86:51
   |
86 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                                   ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
   --> src/browser/dpi_bypass.rs:232:63
    |
232 |                         libc::send(fd, buf.as_ptr() as *const libc::c_void, 1, libc::MSG_OOB)
    |                                                               ^^^^ use of unresolved module or unlinked crate `libc`
    |
    = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:86:33
   |
86 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                 ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:70:18
   |
70 |         let ttl: libc::c_int = profile.ttl() as libc::c_int;
   |                  ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:70:49
   |
70 |         let ttl: libc::c_int = profile.ttl() as libc::c_int;
   |                                                 ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:85:40
   |
85 |             &tfo as *const _ as *const libc::c_void,
   |                                        ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:76:51
   |
76 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                                   ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:80:18
   |
80 |         let tfo: libc::c_int = 1;
   |                  ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:75:40
   |
75 |             &ttl as *const _ as *const libc::c_void,
   |                                        ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:76:33
   |
76 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                 ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

Some errors have detailed explanations: E0277, E0433.
For more information about an error, try `rustc --explain E0277`.
warning: `tallow` (lib) generated 20 warnings
error: could not compile `tallow` (lib) due to 18 previous errors; 20 warnings emitted
```

### `git status --short -- docs/mega/phase0-agent-reports/agent-01-compiler-runtime-truth.md`

Exit code: `0`

```text
?? docs/mega/phase0-agent-reports/agent-01-compiler-runtime-truth.md
```

## Files changed

- Created `/mnt/Personal/Nixe/docs/mega/phase0-agent-reports/agent-01-compiler-runtime-truth.md`.
