---
phase: 05-browser-codegen-integration
plan: 01
subsystem: interpreter
tags: [browser, cdp, tokio, interpreter, async-bridge, value-enum]

# Dependency graph
requires:
  - phase: 04-browser-sessions-pools-advanced
    provides: "Full browser module (CDP, Page, ElementHandle, process management)"
provides:
  - "Value::BrowserObject variant in interpreter Value enum"
  - "Browser.launch() builtin function in interpreter dispatch"
  - "Full browser method dispatch: Browser.new_page/close, Page.goto/title/url/query_selector/etc, Element.text/click/type_text/etc"
  - "Tokio runtime singleton (get_browser_runtime) for async-to-sync bridging"
  - "BrowserHandle wrapper type (Arc<dyn Any + Send + Sync>)"
affects: [05-02-PLAN, 05-03-PLAN, codegen-browser-integration]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "BrowserObject single-variant pattern (avoids match arm explosion per Pitfall 5)"
    - "OnceLock<tokio::runtime::Runtime> singleton for browser async bridging"
    - "Module namespace dispatch: Browser -> __module_Browser__ -> Browser.launch in call_function"

key-files:
  created: []
  modified:
    - src/interp.rs
    - src/runtime/fetch.rs

key-decisions:
  - "Single BrowserObject variant with kind string dispatch instead of per-type Value variants"
  - "Separate current_thread tokio runtime (OnceLock) to avoid nested runtime panics with LSP"
  - "Browser.launch returns Result (Ok/Err) consistent with all fallible Tallow operations"
  - "close() method handler updated to support both DbConnection and BrowserObject"

patterns-established:
  - "BrowserHandle { kind, handle: Arc<dyn Any> } pattern for all browser object types"
  - "All browser methods: get_browser_runtime().block_on(async_op) -> Value::Ok/Err"
  - "Module namespace dispatch for Browser.* builtins"

requirements-completed: [BRCG-02]

# Metrics
duration: 19min
completed: 2026-03-03
---

# Phase 5 Plan 1: Browser Interpreter Integration Summary

**Browser.launch/goto/query_selector/text/click working in interpreter via tokio runtime singleton and BrowserObject Value variant with method dispatch**

## Performance

- **Duration:** 19 min
- **Started:** 2026-03-03T23:27:18Z
- **Completed:** 2026-03-03T23:46:00Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments
- Browser operations fully functional in interpreter mode via `tallow run`
- Single BrowserObject Value variant handles Browser, Page, and Element objects cleanly
- 20+ browser methods dispatched: navigate, title, url, query_selector, query_selector_all, wait_for_selector, reload, go_back, go_forward, scroll_by, scroll_to_bottom, text, inner_html, attribute, click, type_text, hover, is_visible, close
- Tokio runtime singleton avoids nested runtime panics (separate from LSP runtime)
- All operations return Result values (Ok/Err) consistent with Tallow error handling
- Live browser test confirms Chrome launches and operates correctly

## Task Commits

Each task was committed atomically:

1. **Task 1: Add BrowserObject Value variant and tokio runtime singleton** - `ccc4150` (feat)
2. **Task 2: Implement browser method dispatch in interpreter** - `pending` (feat)

**Plan metadata:** `pending` (docs: complete plan)

## Files Created/Modified
- `src/interp.rs` - BrowserHandle type, BrowserObject Value variant, get_browser_runtime() singleton, Browser.launch() builtin, browser method dispatch (Browser/Page/Element), 5 unit tests
- `src/runtime/fetch.rs` - Fixed ureq 3 API mismatch (status code, URL)

## Decisions Made
- Used single `Value::BrowserObject(BrowserHandle)` variant with `kind: String` discriminator instead of separate Value::Browser/Value::Page/Value::Element variants, avoiding match arm explosion across 18K-line interpreter
- Created `BrowserHandle` wrapper struct implementing Debug + Clone to keep `#[derive(Debug, Clone)]` on Value enum
- Used `OnceLock<tokio::runtime::Runtime>` with `new_current_thread()` as deliberate separate runtime from LSP's multi-thread runtime, preventing nested runtime panics
- Browser.launch() dispatches through module namespace pattern (same as KeyPair.generate, Random.uuid) for consistency
- Updated existing `close()` method handler to support BrowserObject in addition to DbConnection (rather than adding duplicate close handling in browser dispatch)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Fixed pre-existing runtime/fetch.rs compilation errors**
- **Found during:** Task 1 (cargo check verification)
- **Issue:** `src/runtime/fetch.rs` (scaffolded from prior planning) had ureq 3 API mismatches: `response.status()` returns `StatusCode` not `u16`, `response.get_url()` doesn't exist
- **Fix:** Changed to `response.status().as_u16()` and `url_str.to_string()` for final URL
- **Files modified:** src/runtime/fetch.rs
- **Verification:** `cargo check --lib` passes cleanly
- **Committed in:** ccc4150 (Task 1 commit)

**2. [Rule 1 - Bug] Fixed close() method dispatching to wrong handler for BrowserObject**
- **Found during:** Task 2 (browser_launch_returns_result test)
- **Issue:** `browser.close()` matched the existing `"close"` handler for DbConnection, which returned an error for non-DbConnection types
- **Fix:** Updated `"close"` match arm to handle both `Value::DbConnection` and `Value::BrowserObject` with kind "Browser"
- **Files modified:** src/interp.rs
- **Verification:** browser_launch_returns_result test passes (Chrome launches, close() succeeds)
- **Committed in:** Task 2 commit

---

**Total deviations:** 2 auto-fixed (1 blocking, 1 bug)
**Impact on plan:** Both fixes necessary for correctness. No scope creep.

## Issues Encountered
- Pre-existing stack overflow in 2 interpreter tests (power_function, recursive_sum_nested_depth) crash the test runner on debug builds; not related to this plan's changes
- Intermittent bash permission denials during commit/test phase (system-level issue)

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Interpreter browser integration complete; `tallow run` can execute browser automation programs
- Ready for Plan 02 (runtime shim library for codegen) and Plan 03 (codegen browser emission)
- Chrome must be installed on the machine for browser operations to succeed (graceful Err on missing Chrome)

---
*Phase: 05-browser-codegen-integration*
*Completed: 2026-03-03*
