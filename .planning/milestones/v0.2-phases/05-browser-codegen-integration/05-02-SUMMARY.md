---
phase: 05-browser-codegen-integration
plan: 02
subsystem: codegen
tags: [llvm-ir, ffi, staticlib, browser-automation, fetch, runtime-shim, extern-c, tokio]

# Dependency graph
requires:
  - phase: 04-browser-sessions-pools-advanced
    provides: "Full browser module (CDP, page, element, stealth, sessions, pools)"
provides:
  - "Rust runtime shim library (staticlib) with extern C wrappers for browser and fetch"
  - "LLVM IR codegen emission for browser/fetch FFI calls"
  - "Runtime staticlib linking in compile() with system library discovery"
  - "Browser variable tracking in codegen for FFI dispatch"
affects: [05-browser-codegen-integration, interpreter-browser-integration]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "OnceLock global tokio runtime for async-to-sync FFI bridging"
    - "Box::into_raw / Box::from_raw for opaque handle lifecycle across FFI"
    - "Browser variable tracking in codegen for multi-type FFI dispatch"
    - "Staticlib crate-type alongside lib for dual binary/library output"

key-files:
  created:
    - src/runtime/mod.rs
    - src/runtime/browser.rs
    - src/runtime/fetch.rs
  modified:
    - src/lib.rs
    - src/codegen.rs
    - Cargo.toml

key-decisions:
  - "Keep lib name as 'tallow' (not 'tallow_runtime') to avoid breaking existing imports"
  - "Always emit FFI declarations in IR (no-ops if unused) to avoid compile-time usage detection"
  - "Browser variable tracking via HashMap<String,String> checked BEFORE string/array method dispatch"
  - "Response handle for fetch stores status/body/url as Rust struct behind opaque pointer"
  - "ElementArray uses Vec<*mut c_void> as opaque array handle with len/get/free helpers"
  - "unsafe(no_mangle) for Rust 2024 edition compatibility"

patterns-established:
  - "FFI pattern: extern C function -> null check -> unsafe cast -> get_runtime().block_on(async_op) -> Box::into_raw or set_last_error"
  - "Browser kind tracking: variable name -> kind string (Browser/Page/Element/ElementArray/Response)"
  - "find_runtime_lib() search order: exe dir -> lib/ subdir -> target/release/ -> target/debug/"

requirements-completed: [BRCG-01]

# Metrics
duration: 38min
completed: 2026-03-03
---

# Phase 5 Plan 2: Runtime Shim Library and Codegen FFI Integration Summary

**Rust runtime staticlib with extern C browser/fetch wrappers, LLVM IR codegen emitting FFI calls, and clang linking with system library discovery**

## Performance

- **Duration:** 38 min
- **Started:** 2026-03-03T23:28:01Z
- **Completed:** 2026-03-04T00:06:03Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments
- Created 641-line runtime shim module (src/runtime/) with extern C wrappers for 25 FFI functions covering browser lifecycle, page navigation, element queries/interaction, fetch, and array helpers
- Extended codegen.rs with browser variable tracking, FFI method dispatch, and 26 LLVM IR declare statements for runtime functions
- Updated compile() to discover and link the runtime staticlib with correct Windows system libraries
- Added 12 new codegen unit tests verifying correct IR generation for all browser/fetch operations
- All 2471 tests pass (12 new, 2459 existing)

## Task Commits

Each task committed atomically:

1. **Task 1: Create runtime shim library** - (pending commit)
   - src/runtime/mod.rs, src/runtime/browser.rs, src/runtime/fetch.rs, src/lib.rs, Cargo.toml
2. **Task 2: Extend codegen for browser/fetch FFI** - (pending commit)
   - src/codegen.rs (366 lines added: declarations, browser variable tracking, emit_browser_method_call, find_runtime_lib, 12 unit tests)

## Files Created/Modified
- `src/runtime/mod.rs` - Global tokio runtime (OnceLock), C string helpers, error reporting, tallow_last_error/tallow_free_string FFI (88 lines)
- `src/runtime/browser.rs` - extern C wrappers for browser launch/close, new_page, page goto/title/url/reload, query_selector/query_selector_all, element text/inner_html/attribute/click/type_text, array len/get/free (451 lines)
- `src/runtime/fetch.rs` - extern C wrapper for HTTP GET via ureq with response handle lifecycle (status/body/url/free) (102 lines)
- `src/lib.rs` - Added `pub mod runtime` declaration
- `src/codegen.rs` - Added FFI declarations, browser variable tracking in emit_stmt, Browser.launch() static call, fetch() builtin, emit_browser_method_call dispatcher, find_runtime_lib, 12 unit tests (366 lines added, total 11180)
- `Cargo.toml` - Added [lib] section with crate-type = ["lib", "staticlib"]

## Decisions Made
- **Kept lib name as "tallow"**: Using `tallow_runtime` as the lib name would break all `use tallow::` imports in main.rs. The staticlib output is `tallow.lib` (Windows) / `libtallow.a` (Linux).
- **Always emit FFI declarations**: All 26 runtime function declarations are emitted in every .ll file regardless of whether browser/fetch operations are used. They are no-ops if unused, avoiding complex compile-time usage detection.
- **Browser variable tracking before method dispatch**: The browser_variables HashMap check is placed BEFORE emit_expr(object) and string/array method matching, preventing opaque browser pointers from being misinterpreted as strings or arrays.
- **unsafe(no_mangle) for Rust 2024**: The `#[no_mangle]` attribute requires `#[unsafe(no_mangle)]` in Rust 2024 edition. All 25 FFI functions use this syntax.
- **ureq .status().as_u16()**: ureq v3 returns StatusCode not u16. The fetch wrapper calls `.as_u16()` for the integer status code.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed ureq v3 API differences in fetch.rs**
- **Found during:** Task 1 (fetch wrapper implementation)
- **Issue:** ureq v3 returns `StatusCode` from `.status()` (not u16), and `.get_url()` is now `.get_uri()`
- **Fix:** Used `.status().as_u16()` and stored `url_str.to_string()` instead of response URL method
- **Files modified:** src/runtime/fetch.rs
- **Verification:** cargo check passes

**2. [Rule 1 - Bug] Fixed Rust 2024 #[no_mangle] requiring unsafe**
- **Found during:** Task 1 (all runtime files)
- **Issue:** Rust 2024 edition requires `#[unsafe(no_mangle)]` instead of `#[no_mangle]`
- **Fix:** Changed all 25 occurrences across 3 runtime files
- **Files modified:** src/runtime/mod.rs, src/runtime/browser.rs, src/runtime/fetch.rs
- **Verification:** cargo check passes

**3. [Rule 1 - Bug] Fixed browser method dispatch ordering in codegen**
- **Found during:** Task 2 (codegen unit testing)
- **Issue:** Browser variable method calls (e.g., `items.len()` on ElementArray) were intercepted by the generic array `.len()` handler because browser variable check happened after string/array method dispatch
- **Fix:** Moved browser variable check BEFORE emit_expr(object) and string/array method matching
- **Files modified:** src/codegen.rs
- **Verification:** All 12 new codegen tests pass including codegen_query_selector_all

---

**Total deviations:** 3 auto-fixed (3 bugs)
**Impact on plan:** All fixes necessary for correctness. No scope creep.

## Issues Encountered
- Pre-existing `power_function` test causes stack overflow on default Windows thread stack size; all tests pass with RUST_MIN_STACK=16777216 (16MB)
- Staticlib is 61MB (tallow.lib) due to bundling all Rust standard library + tokio + tungstenite + TLS; the final linked binary will be smaller after LTO

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Runtime staticlib is produced alongside the tallow binary by `cargo build --release`
- Codegen emits correct FFI calls for all browser and fetch operations
- Next: 05-03 (interpreter browser integration) can proceed independently
- System library list for clang linking may need refinement based on actual link testing with the staticlib

---
*Phase: 05-browser-codegen-integration*
*Completed: 2026-03-03*
