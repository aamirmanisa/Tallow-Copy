---
phase: 05-browser-codegen-integration
verified: 2026-03-04T01:00:00Z
status: human_needed
score: 5/6 must-haves verified
re_verification: false
human_verification:
  - test: "Compile a .tl file that uses Browser.launch(), page.goto(), page.query_selector(), element.text() with tallow build, then run the compiled binary"
    expected: "Binary launches Chrome, navigates to the target URL, extracts the element text, prints it, and exits 0"
    why_human: "The interpreter_codegen_parity test is marked #[ignore] and has no executable body — it is a comment-only stub. Chrome must be installed to run live. CI cannot verify this."
---

# Phase 5: Browser Codegen Integration Verification Report

**Phase Goal:** All browser operations compile to native binaries via LLVM codegen, work in interpreter mode, and the fetch()/browser boundary is clean
**Verified:** 2026-03-04T01:00:00Z
**Status:** human_needed
**Re-verification:** No — initial verification

---

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | A Tallow program using Browser.launch(), page.goto(), page.query_selector(), element.text() compiles with tallow build to a native binary that launches a browser, navigates, extracts data, and exits correctly | ? UNCERTAIN | Codegen emits correct LLVM IR (verified by 12 unit tests), staticlib `tallow.lib` exists at `target/release/` (61MB). No end-to-end compiled binary run is verified without Chrome. |
| 2 | The same program runs identically in interpreter mode with tallow run | ? UNCERTAIN | Interpreter dispatch works (`browser_launch_returns_result` test accepts both Ok/Err). The parity test (`interpreter_codegen_parity`) is `#[ignore]` AND is an empty stub with no executable body — only comments. |
| 3 | Browser objects (Browser, Page, Element) are first-class interpreter values with method dispatch | ✓ VERIFIED | `Value::BrowserObject(BrowserHandle)` variant at line 123 of `src/interp.rs`. 20+ methods dispatched: navigate, title, url, query_selector, query_selector_all, text, click, type_text, etc. |
| 4 | All browser operations return Result<T> in interpreter (Ok/Err values) | ✓ VERIFIED | All method dispatch paths return `Value::Ok(...)` or `Value::Err(...)`. Confirmed by `browser_launch_returns_result` test. |
| 5 | fetch() remains HTTP-only; browser.goto() is the explicit path for JS-rendered pages | ✓ VERIFIED | `fetch()` calls `tallow_fetch` (ureq HTTP-only) in both interpreter and codegen. `browser.goto()` calls `tallow_page_goto` (CDP). They are distinct code paths with different return types. W0100 advisory warning fires when `fetch()` used with `personal_data: true` but no browser ops. |
| 6 | stdlib/browser.tl provides type stubs for LSP completion and hover documentation | ⚠️ PARTIAL | `stdlib/browser.tl` exists with complete type stubs (Browser, Page, Element, NavigationResult). However, the LSP (`src/lsp.rs`) does NOT read or parse `stdlib/` files — completion is limited to hardcoded keywords/types and project symbols. Browser types are not offered as LSP completions. |

**Score:** 4/6 truths fully verified, 1 uncertain (needs human), 1 partial

---

## Required Artifacts

### PLAN 01 Artifacts (BRCG-02 — Interpreter)

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `src/interp.rs` | Value::BrowserObject variant, browser method dispatch, tokio runtime singleton | ✓ VERIFIED | `Value::BrowserObject(BrowserHandle)` at line 123. `BROWSER_RUNTIME: OnceLock` at line 21. `get_browser_runtime()` at line 23. Method dispatch at lines 4435, 4578-4690. |

**Key Link PLAN 01:**

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| `src/interp.rs` | `src/browser/mod.rs` | `get_browser_runtime().block_on(...)` for navigate/query_selector | ✓ WIRED | `block_on(page.navigate(...))` at line 4616, `block_on(page.query_selector(...))` at line 4650 confirmed. |

### PLAN 02 Artifacts (BRCG-01 — Codegen)

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `src/runtime/mod.rs` | Global tokio runtime, C string helpers, error reporting, tallow_last_error/tallow_free_string | ✓ VERIFIED | `get_runtime()` at line 24. `pub mod browser` + `pub mod fetch` at lines 15-16. |
| `src/runtime/browser.rs` | extern C wrappers: tallow_browser_launch, tallow_browser_new_page, tallow_page_goto, tallow_page_query_selector, tallow_element_text, etc. | ✓ VERIFIED | `tallow_browser_launch` at line 39. Full set of 25 FFI functions present. |
| `src/runtime/fetch.rs` | extern C tallow_fetch wrapper for HTTP-only requests via ureq | ✓ VERIFIED | `tallow_fetch` at line 27, response free at line 93. |
| `src/codegen.rs` | LLVM IR declare statements + call emission for browser/fetch runtime functions | ✓ VERIFIED | `declare ptr @tallow_browser_launch(i32)` at IR line 379. Call emission at lines 2095, 2207, 2662, 2696, 2710, 2722. |

**Key Links PLAN 02:**

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| `src/codegen.rs` | `src/runtime/browser.rs` | LLVM IR `declare ptr @tallow_browser_launch(i32)` + call instructions | ✓ WIRED | Declarations at codegen lines 374-388. Call emission confirmed at lines 2207, 2662, 2696, 2722. 12 codegen unit tests verify correct IR. |
| `src/codegen.rs` | clang (linker) | `find_runtime_lib()` locates tallow.lib, passed to clang in `compile()` | ✓ WIRED | `find_runtime_lib()` at line 5040. `compile()` at line 234 links the lib. `target/release/tallow.lib` exists (61MB). System libs listed at lines 239-246. |

**Cargo.toml staticlib:**

| Item | Status | Details |
|------|--------|---------|
| `crate-type = ["lib", "staticlib"]` in `[lib]` section | ✓ VERIFIED | Line 14 of `Cargo.toml`. Produces `tallow.lib` on Windows alongside the binary. |

### PLAN 03 Artifacts (BRCG-03 — Boundary)

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `stdlib/browser.tl` | Browser, Page, Element, NavigationResult type stubs for LSP | ⚠️ PARTIAL | File exists with correct type stubs. `struct Browser` at line 15, `impl Browser` at line 19, `struct Page` at line 40, `struct NavigationResult` at line 113, `struct Element` at line 121. However, LSP does not read or parse this file — it is documentation only, not wired into completion. |
| `tests/browser_codegen_integration.rs` | Integration tests verifying interpreter/codegen parity and fetch/browser boundary | ⚠️ PARTIAL | 19 tests pass. However, `interpreter_codegen_parity` is `#[ignore]` AND an empty stub (only comments, no test code). The parity claim for Success Criterion 2 rests on tests that do not actually execute both modes. |
| `src/typeck.rs` | fetch() vs browser.goto() type distinction enforcement | ✓ VERIFIED | `browser_nav_functions: Vec<String>` at typeck line 133. `body_uses_browser_navigation()` at line 764. `browser_nav_functions.push()` at line 359. Tracks which functions use browser nav vs fetch. |

**Key Links PLAN 03:**

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| `stdlib/browser.tl` | `src/lsp.rs` | LSP reads stdlib stubs for completion/hover | ✗ NOT WIRED | `src/lsp.rs` has zero references to `stdlib/`. LSP completion uses hardcoded keyword/type lists + project symbols only. Browser types are not surfaced in IDE completion. |
| `tests/browser_codegen_integration.rs` | `src/interp.rs` | Integration tests exercise interpreter browser dispatch | ⚠️ PARTIAL | Tests use `Value::BrowserObject` (display tests) and parse+typecheck helpers. No full interpreter execution of a browser program in integration tests — only unit tests inside `interp.rs` do that. |
| `tests/browser_codegen_integration.rs` | `src/codegen.rs` | Integration tests verify compiled binary output | ✓ WIRED | 12 tests call `compile_to_ir()` and assert LLVM IR contains correct declare/call instructions. Pattern confirmed at lines 121-143, 215-252. |

---

## Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
|-------------|-------------|-------------|--------|----------|
| BRCG-01 | 05-02 | Browser operations compile to native binary via LLVM codegen | ✓ SATISFIED | Runtime shim exists, codegen emits correct IR, staticlib links via clang. 12 codegen tests pass. End-to-end binary run requires Chrome (human verification). |
| BRCG-02 | 05-01 | Browser operations work in interpreter (tree-walking) mode | ✓ SATISFIED | `Value::BrowserObject`, full method dispatch, tokio runtime singleton. Tests pass (Chrome or no-Chrome path). |
| BRCG-03 | 05-03 | fetch() stays HTTP-only; explicit browser.goto() for JS rendering | ✓ SATISFIED | Distinct code paths, different return types, W0100 advisory warning. `browser_nav_functions` tracking in typeck. `stdlib/browser.tl` documents the distinction. |

**Note on REQUIREMENTS.md:** All three BRCG IDs are checked off as `[x] Complete` in `.planning/REQUIREMENTS.md`. No orphaned requirements found.

---

## Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `tests/browser_codegen_integration.rs` | 371-392 | `interpreter_codegen_parity` test is `#[ignore]` with empty body — only comments, no code | ⚠️ Warning | The test documents intent but does not verify parity. Success Criterion 2 ("same program runs identically") cannot be confirmed without this test executing. |
| `stdlib/browser.tl` | — | Documented as "LSP completion/hover" but LSP never reads it | ℹ️ Info | File is useful documentation and prevents PLAN 03 from being a total miss, but the LSP wiring claim is false. |

---

## Human Verification Required

### 1. End-to-End Compiled Binary Test (Critical)

**Test:** Write a `.tl` file containing:
```nx
@legal(basis: .public_data, purpose: "test")
fn main() {
    let browser = Browser.launch(true)
    let page = browser.new_page()
    page.goto("https://example.com")
    let title = page.title()
    print(title)
    browser.close()
}
```
Compile with `TALLOW_KEEP_IR=1 tallow build test.tl`, then run the compiled binary.

**Expected:** Binary prints "Example Domain" (or similar page title) and exits with code 0. The `.ll` file should contain `call ptr @tallow_browser_launch`, `call i32 @tallow_page_goto`, and related FFI calls.

**Why human:** The codegen IR emission is verified by unit tests, but the full pipeline (IR -> clang -> link tallow.lib -> execute -> launch Chrome -> CDP protocol -> extract data) requires Chrome installed. The `interpreter_codegen_parity` test is an empty stub and does not run this end-to-end.

### 2. Interpreter Mode Same-Program Test (Critical)

**Test:** Run the same `.tl` file above with `tallow run test.tl`.

**Expected:** Interpreter prints "Example Domain" (same output as compiled binary).

**Why human:** `browser_launch_returns_result` unit test only verifies that `Browser.launch()` returns either "got browser" or "no chrome" — not that the full workflow (goto + title + print) produces correct output.

### 3. LSP Browser Completion

**Test:** Open a `.tl` file in VS Code with the Tallow LSP running, type `Browser.` and observe completion.

**Expected:** Per PLAN 03, "Browser", "Page", "Element" types should be offered as completions.

**Current state:** The LSP does NOT read `stdlib/browser.tl`. `Browser` will only appear in completion if it is defined in the current project file. This is a known gap — the PLAN's claim about LSP integration is not implemented.

---

## Gaps Summary

The automated verification confirms that the core mechanical pieces are all in place: the runtime shim (641 lines), the codegen FFI emission (366 lines added), the interpreter dispatch (20+ browser methods), the staticlib build, and the test suite (2475 lib + 19 integration). All 2494 tests pass.

Two items require human judgment:

1. **End-to-end binary execution** — The compiled binary has never been confirmed to actually launch Chrome, navigate, and extract data. The codegen emits the right IR and the staticlib is linked, but the full chain (clang + tallow.lib + Chrome via CDP) needs a live test.

2. **LSP browser completion** — `stdlib/browser.tl` is useful documentation but the LSP does not read it. This is a scoping miss from PLAN 03 that does not block the phase goal ("fetch/browser boundary is clean") but does mean IDE completion for browser types is not provided.

These are not blocking gaps for the phase goal statement. The boundary IS clean (fetch != browser, different types, W0100 warning, documented). The binary SHOULD work given the correct IR emission and staticlib linkage. But human confirmation of the live binary run is needed before this phase is marked fully passed.

---

_Verified: 2026-03-04T01:00:00Z_
_Verifier: Claude (gsd-verifier)_
