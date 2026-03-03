---
phase: 02-browser-core-interaction
plan: 01
subsystem: browser
tags: [cdp, xpath, css-selectors, computed-styles, headless, element-handle, dom-extraction]

# Dependency graph
requires:
  - phase: 01-browser-foundation
    provides: "CdpClient, Page, ElementHandle, BrowserConfig, call_function_on, escape_js_string"
provides:
  - "Page::query_xpath and query_xpath_all for XPath element selection"
  - "ElementHandle::query_selector and query_selector_all for scoped CSS chaining"
  - "ElementHandle::computed_style and computed_styles for CSS value extraction"
  - "ElementHandle::outer_html, tag_name, property for DOM introspection"
  - "call_function_on_ref helper for returnByValue:false CDP calls"
  - "Headless/headful mode verified and --disable-gpu conditional on headless"
affects: [02-browser-core-interaction/02, 02-browser-core-interaction/03, 03-browser-legal, 04-browser-stealth]

# Tech tracking
tech-stack:
  added: []
  patterns: [XPath via document.evaluate JS injection, element-scoped querySelector chaining via callFunctionOn, batch computed styles via single JS call, call_function_on_ref for remote object references]

key-files:
  created: []
  modified:
    - src/browser/page.rs
    - src/browser/element.rs
    - src/browser/process.rs

key-decisions:
  - "escape_js_string made pub(crate) for reuse in element.rs XPath/selector JS generation"
  - "call_function_on_ref added as separate helper (returnByValue:false) rather than modifying existing call_function_on"
  - "--disable-gpu moved inside headless conditional to avoid unnecessary flag in headful mode"
  - "computed_styles batch version builds JS object literal with all properties in single callFunctionOn"

patterns-established:
  - "XPath queries use document.evaluate with FIRST_ORDERED_NODE_TYPE (single) and ORDERED_NODE_SNAPSHOT_TYPE (all)"
  - "Element-scoped queries use Runtime.callFunctionOn with returnByValue:false then Runtime.getProperties for array iteration"
  - "Batch property extraction via single JS function returning object literal with returnByValue:true"

requirements-completed: [BREX-02, BREX-03, BREX-04, BREX-05, BREX-06, BRTD-01]

# Metrics
duration: 4min
completed: 2026-03-03
---

# Phase 02 Plan 01: Browser Core Interaction - Selectors and Styles Summary

**XPath queries on Page, element-scoped CSS selector chaining, computed style extraction, DOM property/tag inspection, and headless/headful mode switching**

## Performance

- **Duration:** 4 min
- **Started:** 2026-03-03T17:36:01Z
- **Completed:** 2026-03-03T17:40:36Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments
- XPath querying at page level (single and multiple results) using document.evaluate injection
- Element-scoped CSS selector chaining via callFunctionOn with returnByValue:false for object references
- Computed style extraction (single and batch) returning CSS values like "16px", "rgb(255, 0, 0)"
- DOM property access (value, checked, href), outer_html, tag_name methods on ElementHandle
- Headless/headful mode properly controls --headless=new and --disable-gpu flags
- 17 new unit tests (3 XPath + 4 selector chaining + 7 computed styles/methods + 3 headless config)
- Total: 125 browser tests passing (was 108 before this plan)

## Task Commits

Each task was committed atomically:

1. **Task 1: XPath queries on Page and selector chaining on ElementHandle** - `0d9b464` (feat)
2. **Task 2: Computed styles on ElementHandle and headless/headful mode config** - `d4c5914` (feat)

## Files Created/Modified
- `src/browser/page.rs` - Added query_xpath, query_xpath_all methods; escape_js_string made pub(crate)
- `src/browser/element.rs` - Added query_selector, query_selector_all (chaining), computed_style, computed_styles, outer_html, tag_name, property methods; call_function_on_ref helper
- `src/browser/process.rs` - Moved --disable-gpu inside headless conditional block

## Decisions Made
- Made `escape_js_string` pub(crate) rather than duplicating the function in element.rs -- single source of truth for JS string escaping
- Added `call_function_on_ref` as a separate private helper instead of modifying existing `call_function_on` -- preserves backward compatibility and makes intent clear (ref = remote object reference, not value)
- `computed_styles` batch version builds a single JS function that returns an object literal with all requested properties -- one CDP round-trip instead of N
- Moved `--disable-gpu` inside the headless conditional -- GPU disabling is only needed for headless rendering, headful mode benefits from GPU acceleration

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Moved --disable-gpu inside headless conditional**
- **Found during:** Task 2 (headless/headful mode verification)
- **Issue:** --disable-gpu was unconditionally added to all Chrome launches, but it is only needed in headless mode. In headful mode, GPU acceleration improves rendering.
- **Fix:** Moved `cmd.arg("--disable-gpu")` inside the `if config.headless {}` block
- **Files modified:** src/browser/process.rs
- **Verification:** Existing tests pass, new headless config tests added
- **Committed in:** d4c5914 (Task 2 commit)

---

**Total deviations:** 1 auto-fixed (1 missing critical)
**Impact on plan:** Minor correctness fix for headful mode GPU acceleration. No scope creep.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- ElementHandle now has full extraction capabilities (text, innerHTML, outerHTML, attributes, properties, computed styles, tag name, bounding box, visibility)
- Selector chaining enables scoped queries within elements -- ready for interaction methods in Plan 02-02
- XPath support provides an alternative to CSS selectors for complex document traversal
- call_function_on_ref pattern established for future methods needing remote object references (click targets, form elements)

## Self-Check: PASSED

All 3 modified files verified on disk. Both task commits (0d9b464, d4c5914) verified in git log. SUMMARY.md exists.

---
*Phase: 02-browser-core-interaction*
*Completed: 2026-03-03*
