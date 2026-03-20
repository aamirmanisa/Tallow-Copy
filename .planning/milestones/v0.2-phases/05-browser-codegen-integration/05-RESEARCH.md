# Phase 5: Browser Codegen & Integration - Research

**Researched:** 2026-03-03
**Domain:** LLVM codegen FFI, Rust runtime linking, async-to-sync bridging, interpreter browser integration
**Confidence:** HIGH

## Summary

Phase 5 bridges the 16,000-line Rust browser module (CDP over WebSocket, async tokio) with two execution modes: the tree-walking interpreter (`interp.rs`, 18K lines) and the LLVM IR text codegen (`codegen.rs`, 10.7K lines). The core challenge is that all browser operations are `async fn` methods on Rust types (`Page`, `CdpClient`, `ElementHandle`) that require a tokio runtime, while the codegen emits pure LLVM IR text compiled by clang with no Rust runtime linked.

The recommended architecture is a **Rust runtime shim library** compiled as a `staticlib` (.lib on Windows, .a on Linux) that exposes `extern "C" #[no_mangle]` functions wrapping every browser operation. The codegen emits `declare` + `call` instructions targeting these C-ABI functions. Clang links the generated `.ll` file against the prebuilt static library. For the interpreter, the same browser operations are called directly from Rust code in `interp.rs` using `tokio::runtime::Runtime::block_on()`. The fetch()/browser.goto() boundary is enforced at the type system level -- the type checker already tracks browser navigation methods separately from fetch, and this should be formalized into distinct return types.

**Primary recommendation:** Build a `tallow-runtime` static library crate with `extern "C"` wrappers around browser operations, each using a global `tokio::runtime::Runtime` initialized on first call. Codegen emits `declare` statements for these functions and clang links against the .lib/.a. Interpreter calls the same Rust browser functions directly via `block_on()`.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| BRCG-01 | Browser operations compile to native binary via LLVM codegen | Runtime shim library (staticlib) with extern "C" functions; codegen emits declare+call; clang links .ll + .lib/.a |
| BRCG-02 | Browser operations work in interpreter (tree-walking) mode | Interpreter calls browser module directly via tokio block_on(); new match arms in interp.rs builtin dispatch |
| BRCG-03 | fetch() stays HTTP-only; explicit browser.goto() for JS rendering | Type checker already distinguishes browser methods; formalize with distinct Value types and compile-time error if fetch() used on JS-rendered content |
</phase_requirements>

## Standard Stack

### Core (Already in Project)
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| tokio | 1 (full) | Async runtime for CDP WebSocket | Already used for browser module |
| tokio-tungstenite | 0.26 | WebSocket CDP transport | Already used for browser module |
| ureq | 3 | Synchronous HTTP client (fetch) | Already used for interpreter fetch() |
| serde_json | 1 | CDP JSON serialization | Already used throughout |
| clang (LLVM 18) | 18.1.8 | Compiles .ll to native binary | Already used for codegen |

### No New Dependencies Required
The entire approach uses existing dependencies. The runtime shim is a **separate crate in a workspace** or a **build-time compiled library** from the same crate, not a new external dependency. The key additions are:
- A new `src/runtime/` module (or `runtime/` workspace crate) with `extern "C"` wrappers
- Build-time compilation of the staticlib via `cargo build --crate-type=staticlib`

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| staticlib (recommended) | cdylib (dynamic) | Staticlib bundles everything into one binary matching Tallow's single-binary philosophy; cdylib requires distributing .dll/.so alongside |
| Global tokio runtime | Per-call runtime | Per-call is 10-50ms overhead each call; global singleton is near-zero after first init |
| Runtime shim in same crate | Workspace crate | Same crate is simpler; workspace crate enables parallel compilation but adds build complexity |

## Architecture Patterns

### Recommended Project Structure
```
src/
  runtime/
    mod.rs           # extern "C" wrappers (browser_launch, page_goto, etc.)
    fetch.rs         # extern "C" fetch wrapper (HTTP-only)
    browser.rs       # extern "C" browser operation wrappers
    globals.rs       # Global tokio runtime, state management
  browser/           # (existing) Full browser module
  codegen.rs         # (modified) Emit declares + calls to runtime functions
  interp.rs          # (modified) New match arms for browser builtins
```

### Pattern 1: Runtime Shim Library (staticlib)

**What:** A set of `extern "C"` functions that wrap async Rust browser operations, compiled to a static library that clang links with the generated LLVM IR.

**When to use:** For BRCG-01 (compiled native binary mode).

**How it works:**

```rust
// src/runtime/mod.rs

use std::sync::OnceLock;
use tokio::runtime::Runtime;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

fn get_runtime() -> &'static Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("failed to create tokio runtime")
    })
}

/// Launch a browser process. Returns an opaque handle (pointer).
/// Returns null on error, sets error string via last_error.
#[no_mangle]
pub extern "C" fn tallow_browser_launch(headless: i32) -> *mut std::ffi::c_void {
    let rt = get_runtime();
    let config = BrowserConfig {
        headless: headless != 0,
        ..Default::default()
    };
    match rt.block_on(async {
        let process = BrowserProcess::launch(config)?;
        let ws_url = process.ws_url().to_string();
        let client = CdpClient::connect(&ws_url).await?;
        Ok::<_, BrowserError>((process, client))
    }) {
        Ok((process, client)) => {
            let handle = Box::new((process, client));
            Box::into_raw(handle) as *mut std::ffi::c_void
        }
        Err(e) => {
            set_last_error(e.to_string());
            std::ptr::null_mut()
        }
    }
}

/// Navigate a page to a URL. Returns 0 on success, -1 on error.
#[no_mangle]
pub extern "C" fn tallow_page_goto(
    page_handle: *mut std::ffi::c_void,
    url: *const std::ffi::c_char,
) -> i32 {
    // ... safety checks, CStr conversion, block_on(page.navigate()) ...
}
```

**Codegen emits:**
```llvm
; External runtime declarations
declare ptr @tallow_browser_launch(i32)
declare i32 @tallow_page_goto(ptr, ptr)
declare ptr @tallow_page_query_selector(ptr, ptr)
declare ptr @tallow_element_text(ptr)
declare void @tallow_browser_close(ptr)
declare ptr @tallow_last_error()

; In user function:
%browser = call ptr @tallow_browser_launch(i32 1)
%url = ... ; string pointer
%rc = call i32 @tallow_page_goto(ptr %browser, ptr %url)
```

**Linking:**
```bash
# Step 1: Build runtime staticlib
cargo build --release --lib  # produces target/release/tallow_runtime.lib

# Step 2: Compile user code
clang user.ll -o user.exe -O2 -L target/release -ltallow_runtime \
    -lws2_32 -lbcrypt -luserenv -lntdll  # Windows system libs for tokio
```

### Pattern 2: Interpreter Browser Integration

**What:** New match arms in `interp.rs` for browser builtins, calling the Rust browser module directly.

**When to use:** For BRCG-02 (interpreter mode via `tallow run`).

**How it works:**

Browser operations in Tallow source are regular method calls (`page.goto(url)`, `browser.new_page()`, etc.) parsed as `ExprKind::MethodCall`. The interpreter needs to:

1. Recognize browser-typed values (new `Value::Browser`, `Value::Page`, `Value::Element` variants)
2. Dispatch method calls on those types to actual browser module functions
3. Use `tokio::runtime::Runtime::block_on()` to execute async browser operations synchronously

```rust
// In interp.rs, new Value variants:
enum Value {
    // ... existing variants ...
    Browser(Arc<BrowserHandle>),   // wraps (BrowserProcess, CdpClient)
    Page(Arc<PageHandle>),         // wraps browser::Page
    Element(Arc<ElementHandle>),   // wraps browser::ElementHandle
}

// In the method call dispatch:
"goto" | "navigate" => {
    if let Value::Page(page_handle) = &object {
        let url = args[0].as_string();
        let rt = self.get_or_create_runtime();
        match rt.block_on(page_handle.page.navigate(&url, WaitUntil::Load)) {
            Ok(nav) => Ok(Value::Struct {
                name: "NavigationResult".to_string(),
                fields: vec![
                    ("url".to_string(), Value::String(nav.url)),
                    ("frame_id".to_string(), Value::String(nav.frame_id)),
                    ("status_code".to_string(), Value::Int(nav.status_code.unwrap_or(0) as i128)),
                ],
            }),
            Err(e) => Ok(Value::Err(Box::new(Value::String(e.to_string())))),
        }
    } else {
        Err(RuntimeError::TypeError("goto() requires a Page object".into()))
    }
}
```

### Pattern 3: fetch() vs browser.goto() Boundary

**What:** Type-system enforcement that fetch() is HTTP-only and browser.goto() is for JS-rendered pages.

**When to use:** For BRCG-03 (clean boundary).

**How it works:**

The type checker already distinguishes browser methods from fetch:
- `fetch()` is a builtin function call (ExprKind::Call with "fetch")
- `browser.goto()` / `page.navigate()` are method calls detected by `browser_network_methods` list in typeck.rs

The boundary enforcement should be:
1. **fetch() returns `Response`** (HTTP-only struct with status, body, headers)
2. **browser.goto() returns `Result<NavigationResult>`** (browser-specific with frame_id, etc.)
3. **No implicit fallback** -- calling fetch() on a URL that requires JS rendering just returns the raw HTML without JS execution. This is already the natural behavior.
4. **Compile-time guidance** -- if a function has `@legal(...)` with `personal_data: true` and uses `fetch()`, emit a warning suggesting browser.goto() if JS rendering may be needed (optional, not blocking)

The key is that these are **already different code paths** -- fetch() uses ureq (sync HTTP), while browser.goto() launches Chrome and uses CDP. No additional type system machinery is needed beyond documenting this cleanly and ensuring the codegen handles both paths correctly.

### Anti-Patterns to Avoid
- **DO NOT embed tokio in the LLVM IR** -- the generated code should call simple C-ABI functions, not manage async runtimes
- **DO NOT create a new tokio runtime per browser call** -- use a global OnceLock<Runtime> singleton, ~0 overhead after first init
- **DO NOT make browser operations blocking in codegen by spinning** -- use block_on() in the runtime shim, which is the correct bridge
- **DO NOT try to make fetch() and browser.goto() interchangeable** -- they are fundamentally different operations with different prerequisites and return types
- **DO NOT hand-roll WebSocket in LLVM IR** -- delegate all CDP communication to the Rust runtime shim

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Async-to-sync bridge | Custom event loop in LLVM IR | tokio Runtime::block_on() in Rust shim | Tokio handles all edge cases (IO polling, timers, DNS) |
| WebSocket CDP | Raw TCP + WebSocket framing in IR | Existing CdpClient via extern C wrapper | CDP is complex (session multiplexing, event correlation) |
| Browser process management | Process spawn from LLVM IR | Existing BrowserProcess via wrapper | Chrome launch flags, stderr URL parsing, cleanup |
| HTTP fetch in codegen | Custom HTTP in LLVM IR | ureq via extern C wrapper | TLS, redirects, proxy support, error handling |
| Opaque handle lifecycle | Manual ref counting in IR | Box::into_raw / Box::from_raw in Rust | Rust's ownership model handles cleanup correctly |

**Key insight:** The entire browser module (16K lines) is already written and tested in Rust. The codegen's job is to emit thin FFI calls into that module, NOT to reimplement any browser logic in LLVM IR.

## Common Pitfalls

### Pitfall 1: Dangling Opaque Handles
**What goes wrong:** Codegen emits browser handle as a pointer, user code doesn't call close, browser process leaks.
**Why it happens:** LLVM IR has no destructors -- unlike Rust's Drop trait, there's no automatic cleanup.
**How to avoid:**
1. Every `tallow_browser_launch()` must have a corresponding `tallow_browser_close()` call
2. The codegen should emit cleanup calls in a defer-like pattern (emit at end of main or scope)
3. The runtime shim can register an `atexit()` handler as a safety net
**Warning signs:** Chrome processes lingering after compiled binary exits.

### Pitfall 2: Tokio Runtime Panics from Nested block_on
**What goes wrong:** If the runtime shim's block_on() is called from inside an already-running tokio context, it panics with "cannot start a runtime from within a runtime."
**Why it happens:** The interpreter already uses tokio for the LSP server; if a test harness or REPL runs inside tokio, nested block_on fails.
**How to avoid:**
1. Use `tokio::runtime::Builder::new_current_thread()` for the runtime shim (separate from any existing runtime)
2. For interpreter mode, check `tokio::runtime::Handle::try_current()` -- if inside a runtime, use `handle.block_on()` instead of creating a new runtime
3. Alternatively, always create the browser runtime in a separate OS thread
**Warning signs:** Panic with "Cannot start a runtime from within a runtime."

### Pitfall 3: Windows System Library Dependencies
**What goes wrong:** Clang fails to link the staticlib because it can't find Windows system libraries (ws2_32, bcrypt, userenv, ntdll) that tokio/tungstenite require.
**Why it happens:** Rust's staticlib bundles Rust code but NOT system library dependencies. The linker must be told about them explicitly.
**How to avoid:**
1. Use `rustc --print=native-static-libs` to discover all required system libraries
2. Embed the library list in codegen so the clang invocation includes all `-l` flags
3. Test on a clean system (no Rust toolchain installed) to verify all deps are found
**Warning signs:** Unresolved external symbol errors during clang linking.

### Pitfall 4: String Encoding Mismatch at FFI Boundary
**What goes wrong:** Tallow strings are C-style null-terminated in LLVM IR, but Rust expects UTF-8 `&str`. Non-ASCII URLs or content cause crashes.
**Why it happens:** The runtime shim receives `*const c_char` but must convert to `&str` for Rust string operations.
**How to avoid:**
1. Always use `CStr::from_ptr()` + `.to_str()` with proper error handling
2. Never assume the pointer is valid -- null-check first
3. Return strings from Rust as `malloc`'d C strings that the caller must `free()`
**Warning signs:** Segfaults on non-ASCII input, memory leaks on returned strings.

### Pitfall 5: Interpreter Value Enum Explosion
**What goes wrong:** Adding `Value::Browser`, `Value::Page`, `Value::Element` to the interpreter's Value enum triggers massive match arm additions across all of interp.rs.
**Why it happens:** The Value enum is matched in dozens of places (display, clone, comparison, serialization).
**How to avoid:**
1. Use a single `Value::BrowserObject { kind: String, handle: Arc<dyn Any> }` variant instead of per-type variants
2. Method dispatch on browser objects uses the `kind` string to determine available methods
3. This keeps the Value enum change to a single new variant
**Warning signs:** Hundreds of lines of new match arms, each doing nothing for browser types.

### Pitfall 6: Static Library Size Bloat
**What goes wrong:** The staticlib includes ALL of Rust's standard library plus tokio plus tungstenite plus TLS, resulting in a 50-100MB .lib file.
**Why it happens:** staticlib bundles everything to be self-contained.
**How to avoid:**
1. Use `opt-level = 'z'` + `lto = true` + `strip = true` for the runtime lib build
2. Consider using `cdylib` instead if single-binary is not a hard requirement for v0.2
3. The final binary will be larger than current (~5MB) but should stay under 15-20MB with LTO
**Warning signs:** Compiled binaries exceeding 50MB.

## Code Examples

### Example 1: Codegen External Declarations for Browser Runtime

```llvm
; Browser runtime FFI declarations (emitted by codegen.rs)
declare ptr  @tallow_browser_launch(i32)                     ; headless flag -> browser handle
declare void @tallow_browser_close(ptr)                      ; browser handle -> void
declare ptr  @tallow_browser_new_page(ptr)                   ; browser handle -> page handle
declare i32  @tallow_page_goto(ptr, ptr)                     ; page, url -> status (0=ok, -1=err)
declare ptr  @tallow_page_query_selector(ptr, ptr)           ; page, selector -> element handle
declare ptr  @tallow_page_query_selector_all(ptr, ptr)       ; page, selector -> element array
declare ptr  @tallow_element_text(ptr)                       ; element -> string
declare ptr  @tallow_element_attribute(ptr, ptr)             ; element, attr_name -> string
declare void @tallow_element_click(ptr)                      ; element -> void
declare i32  @tallow_element_type_text(ptr, ptr, i32)        ; element, text, delay_ms -> status
declare ptr  @tallow_page_title(ptr)                         ; page -> string
declare ptr  @tallow_page_url(ptr)                           ; page -> string
declare ptr  @tallow_fetch(ptr)                              ; url -> response handle (HTTP-only)
declare i32  @tallow_response_status(ptr)                    ; response -> status code
declare ptr  @tallow_response_body(ptr)                      ; response -> body string
declare ptr  @tallow_last_error()                            ; -> last error string (or null)
declare void @tallow_free_string(ptr)                        ; free a string returned by runtime
```

### Example 2: Codegen Emit for browser.goto() Method Call

```rust
// In codegen.rs emit_method_call(), detecting browser method calls:

// When the method is "goto" or "navigate" and object is a page handle:
"goto" | "navigate" => {
    // Emit URL argument
    let url_val = self.emit_expr(&args[0].value)?;
    let url_str = self.coerce_to_string(&url_val)?;

    // Call runtime function
    let status = self.fresh_reg();
    self.emit_line(&format!(
        "{status} = call i32 @tallow_page_goto(ptr {}, ptr {url_str})",
        obj.reg
    ));

    // Check for error
    let is_err = self.fresh_reg();
    self.emit_line(&format!("{is_err} = icmp eq i32 {status}, -1"));
    // ... emit error check, branch to error handling ...

    Ok(LLValue::new(status_str, LLType::I64))
}
```

### Example 3: Interpreter Browser Dispatch

```rust
// In interp.rs, within the method call handler:

// New Value variant (minimal, one variant for all browser objects):
Value::BrowserObject { kind, handle } => {
    match (kind.as_str(), method.as_str()) {
        ("Browser", "new_page") => {
            let rt = self.get_or_create_runtime();
            let browser = handle.downcast_ref::<BrowserState>().unwrap();
            match rt.block_on(browser.create_page()) {
                Ok(page) => Ok(Value::BrowserObject {
                    kind: "Page".to_string(),
                    handle: Arc::new(page),
                }),
                Err(e) => Ok(Value::Err(Box::new(Value::String(e.to_string())))),
            }
        }
        ("Page", "goto") | ("Page", "navigate") => {
            let url = args[0].as_string();
            let rt = self.get_or_create_runtime();
            let page = handle.downcast_ref::<Page>().unwrap();
            match rt.block_on(page.navigate(&url, WaitUntil::Load)) {
                Ok(nav) => Ok(Value::Struct { /* ... */ }),
                Err(e) => Ok(Value::Err(Box::new(Value::String(e.to_string())))),
            }
        }
        // ... more browser methods ...
    }
}
```

### Example 4: Clang Link Command (Windows)

```rust
// In codegen.rs compile() function, after emitting .ll:

let mut cmd = std::process::Command::new(&clang);
cmd.args([&ll_str, "-o", &output_str, "-O2"]);

// Check if the program uses browser operations
if self.uses_browser_operations {
    // Link against the tallow runtime static library
    let runtime_lib = find_runtime_lib();  // target/release/tallow_runtime.lib
    cmd.arg(&runtime_lib);

    // Windows system libraries required by tokio + tungstenite
    if cfg!(target_os = "windows") {
        cmd.args(["-lws2_32", "-lbcrypt", "-luserenv", "-lntdll",
                  "-ladvapi32", "-lcrypt32", "-lsecur32"]);
    }
} else if !cfg!(target_os = "windows") {
    cmd.arg("-lm");
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Embed interpreter in binary | Compile to native + link runtime lib | Standard for language compilers | Tallow gets real native speed while keeping runtime features |
| Link LLVM C API (inkwell) | Emit LLVM IR as text + invoke clang | Tallow v0.1 design decision | Much simpler build, no LLVM dev headers needed |
| Per-call tokio runtime | OnceLock global runtime | tokio 1.x best practice | Near-zero overhead after first call |
| Separate workspace crate | Single crate, conditional compilation | Simpler for single-developer project | Less build complexity |

**Current state of the project:**
- Codegen handles: arithmetic, strings, structs, enums, arrays, HOFs, closures, match, Result<T>, for-in, while, if-let, recursion
- Codegen does NOT handle: fetch(), any I/O, any browser operations, any async
- Interpreter handles: fetch() via ureq, IPPool.pool_map(), crypto, logging, file I/O
- Interpreter does NOT handle: any browser operations (no integration yet)
- Browser module: 16K lines, fully tested in isolation, all async via tokio

## Open Questions

1. **Should the runtime lib be a separate workspace crate or part of the same binary?**
   - What we know: Same binary is simpler; workspace crate enables independent compilation
   - What's unclear: Whether cargo can build both a binary and a staticlib from the same crate simultaneously
   - Recommendation: Start with same crate, conditional `#[cfg]` feature flag. If build complexity is too high, extract to workspace.

2. **How to detect that a Tallow program uses browser operations at compile time?**
   - What we know: The type checker already tracks `browser_nav_functions` and `browser_network_methods`
   - What's unclear: Whether to always link the runtime lib (simpler) or conditionally (smaller binaries for non-browser programs)
   - Recommendation: Always link the runtime lib for v0.2 simplicity. Optimize later with conditional linking.

3. **How large will compiled browser-using binaries be?**
   - What we know: Current non-browser binaries are ~5MB with LTO. Adding tokio+tungstenite+TLS adds significant weight.
   - What's unclear: Exact size after LTO and stripping
   - Recommendation: Measure during implementation. Target <20MB. If larger, consider cdylib as alternative.

4. **Should there be a `browser.tl` stdlib stub file?**
   - What we know: There are 23 stdlib stubs but no browser one. The browser module exists only as Rust code.
   - What's unclear: Whether user-facing API docs should be in a stub or just in examples
   - Recommendation: Create `stdlib/browser.tl` with type stubs for IDE support (LSP completion, hover docs).

## Sources

### Primary (HIGH confidence)
- **Existing codebase**: `src/codegen.rs` (10,668 lines), `src/interp.rs` (18,147 lines), `src/browser/` (15,980 lines) -- direct inspection of all relevant source code
- **Existing typeck.rs**: Browser method detection via `browser_network_methods` list and `browser_nav_functions` tracking
- **Tokio bridging guide**: https://tokio.rs/tokio/topics/bridging -- canonical pattern for block_on in sync contexts

### Secondary (MEDIUM confidence)
- **Rust linkage reference**: https://doc.rust-lang.org/reference/linkage.html -- staticlib crate-type documentation
- **Rust Embedded FFI guide**: https://docs.rust-embedded.org/book/interoperability/rust-with-c.html -- extern "C" + no_mangle patterns
- **Linker-plugin-based LTO**: https://doc.rust-lang.org/rustc/linker-plugin-lto.html -- clang + Rust cross-language optimization
- **Rust forum: staticlib on Windows**: https://users.rust-lang.org/t/creating-a-static-library-from-rust-code-windows-x64/45626

### Tertiary (LOW confidence)
- **Exact Windows system library requirements**: The specific set of `-l` flags needed for tokio + tungstenite + native-tls on Windows MSVC will need to be discovered via `rustc --print=native-static-libs` during implementation
- **Final binary size estimate**: The <20MB target is an educated guess based on similar Rust staticlib projects; actual measurement needed

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all libraries already in project, no new dependencies needed
- Architecture (runtime shim): HIGH -- well-established pattern (tokio bridging docs, Rust FFI reference), directly verified against existing codegen structure
- Architecture (interpreter integration): HIGH -- interp.rs pattern is clear from existing builtin dispatch code
- Pitfalls: HIGH -- derived from direct inspection of codegen.rs (Windows linking, string handling) and tokio docs (nested runtime panic)
- Binary size: LOW -- needs measurement during implementation

**Research date:** 2026-03-03
**Valid until:** 2026-04-03 (stable domain, no fast-moving dependencies)
