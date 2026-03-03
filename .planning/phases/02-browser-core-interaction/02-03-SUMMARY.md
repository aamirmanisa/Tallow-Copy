---
phase: 02-browser-core-interaction
plan: 03
subsystem: browser
tags: [cdp, hover, drag-and-drop, shadow-dom, iframe, frame-tree, mouse-events, dom-traversal]

# Dependency graph
requires:
  - phase: 02-browser-core-interaction/02
    provides: "ElementHandle with click, type_text, select_option, upload_files, scroll_into_view, focus, clear, dispatch_mouse_event"
provides:
  - "ElementHandle::hover (mouseMoved at center for CSS :hover and JS mouseover)"
  - "ElementHandle::drag_to (full mouse drag sequence: move, press, delay, move, release)"
  - "ElementHandle::shadow_root for open (JS) and closed (CDP describeNode) shadow roots"
  - "ShadowRoot struct with query_selector/query_selector_all within shadow boundary"
  - "Page::frames() via Page.getFrameTree with recursive frame tree parsing"
  - "Page::enter_iframe(selector) returning iframe-scoped Page with callFunctionOn-based queries"
  - "FrameInfo struct for frame tree data"
  - "BrowserError::ShadowRootNotFound and IframeAccessDenied variants"
affects: [03-browser-legal, 04-browser-stealth, 05-browser-advanced]

# Tech tracking
tech-stack:
  added: []
  patterns: [CDP DOM.describeNode for shadow root discovery and iframe frameId, Runtime.callFunctionOn for iframe-scoped queries, contentDocument access for same-origin iframes, Page.getFrameTree for frame enumeration]

key-files:
  created:
    - src/browser/frame.rs
  modified:
    - src/browser/element.rs
    - src/browser/page.rs
    - src/browser/error.rs
    - src/browser/mod.rs
    - src/browser/retry.rs
    - src/browser/cdp.rs

key-decisions:
  - "Hover dispatches single mouseMoved event at element center (triggers CSS :hover and JS mouseover/mouseenter)"
  - "Drag-and-drop uses mouse event sequence (move+press+delay+move+release) — covers common case; HTML5 Drag API with custom dataTransfer deferred"
  - "Shadow root access tries JS this.shadowRoot first (open), then CDP DOM.describeNode with pierce:true (closed)"
  - "enter_iframe uses contentDocument via callFunctionOn for same-origin scoping; OOPIF (out-of-process iframes) deferred"
  - "Iframe-scoped Page uses callFunctionOn against contentDocument objectId instead of Runtime.evaluate"
  - "Page struct gains iframe_doc_object_id field to distinguish top-level vs iframe-scoped pages"

patterns-established:
  - "Iframe scoping: iframe Page stores contentDocument objectId and uses callFunctionOn for all DOM queries"
  - "Frame tree parsing: recursive walk of CDP getFrameTree response into flat FrameInfo list with parent_id chain"
  - "Shadow root access: two-phase approach (JS for open, CDP for closed) returning Option<ShadowRoot>"

requirements-completed: [BRPI-06, BRPI-08, BRPI-09]

# Metrics
duration: 6min
completed: 2026-03-03
---

# Phase 02 Plan 03: Browser Core Interaction - Hover, Drag, Iframe & Shadow DOM Summary

**Mouse hover/drag-and-drop, iframe traversal with contentDocument scoping, shadow DOM access via JS and CDP, and frame tree enumeration**

## Performance

- **Duration:** 6 min
- **Started:** 2026-03-03T17:50:33Z
- **Completed:** 2026-03-03T17:57:11Z
- **Tasks:** 2
- **Files modified:** 7

## Accomplishments
- Hover and drag-and-drop complete the mouse interaction surface (click was Plan 02-02, now hover and drag added)
- Shadow DOM access supports both open (JS this.shadowRoot) and closed (CDP DOM.describeNode with pierce) shadow roots
- Iframe traversal via enter_iframe returns a Page scoped to the iframe's content document using callFunctionOn
- Frame tree enumeration via Page::frames() with recursive parse_frame_tree parsing nested CDP responses
- All Phase 2 requirements (BRPI-01 through BRPI-09, BREX-02 through BREX-06, BRTD-01) are addressed
- 21 new tests across element.rs, error.rs, frame.rs, and page.rs (170 browser tests total, up from 149)

## Task Commits

Each task was committed atomically:

1. **Task 1: Hover, drag-and-drop, and Shadow DOM access on ElementHandle** - `a969a6c` (feat)
2. **Task 2: Iframe traversal and frame tree on Page** - `229fd89` (feat)

## Files Created/Modified
- `src/browser/frame.rs` - New: FrameInfo struct, parse_frame_tree recursive parser, 7 unit tests
- `src/browser/element.rs` - Added hover, drag_to, shadow_root methods; ShadowRoot struct; 8 unit tests
- `src/browser/page.rs` - Added frames, enter_iframe methods; iframe_doc_object_id field; updated query_selector/query_selector_all for iframe scoping; 7 unit tests
- `src/browser/error.rs` - Added ShadowRootNotFound and IframeAccessDenied variants; 2 tests
- `src/browser/mod.rs` - Added frame module; re-exported ShadowRoot and FrameInfo
- `src/browser/retry.rs` - Added ShadowRootNotFound and IframeAccessDenied to is_retryable (both non-retryable)
- `src/browser/cdp.rs` - Updated Page constructions with iframe_doc_object_id: None

## Decisions Made
- Hover dispatches a single mouseMoved event at the element center -- this triggers both CSS :hover and JS mouseover/mouseenter handlers
- Drag-and-drop uses the standard mouse event sequence (mouseMoved, mousePressed, 100ms delay, mouseMoved, mouseReleased) -- covers the common drag case; HTML5 Drag API with custom dataTransfer is a future enhancement
- Shadow root access uses a two-phase approach: first tries JS `this.shadowRoot` (fast, works for open shadow roots), then falls back to CDP `DOM.describeNode` with `pierce: true` + `DOM.resolveNode` (works for closed shadow roots)
- enter_iframe uses `contentDocument` via `callFunctionOn` to get the iframe's document objectId, then all queries on the returned Page use `callFunctionOn` instead of `Runtime.evaluate` -- scopes queries to the iframe's document
- OOPIF (out-of-process iframes) requiring `Target.attachToTarget` are deferred to a future phase; current approach handles same-origin iframes
- Page struct gains `iframe_doc_object_id: Option<String>` field to distinguish top-level vs iframe-scoped pages

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Added ShadowRootNotFound and IframeAccessDenied to retry.rs is_retryable match**
- **Found during:** Task 1 (compilation)
- **Issue:** Adding new BrowserError variants caused non-exhaustive match in retry.rs::is_retryable
- **Fix:** Added `BrowserError::ShadowRootNotFound => false` and `BrowserError::IframeAccessDenied { .. } => false` -- neither is retryable
- **Files modified:** src/browser/retry.rs
- **Verification:** cargo build succeeds, all tests pass
- **Committed in:** a969a6c (Task 1 commit)

**2. [Rule 3 - Blocking] Added iframe_doc_object_id: None to cdp.rs Page constructions**
- **Found during:** Task 2 (compilation)
- **Issue:** Adding new field to Page struct caused missing field errors in cdp.rs new_page and create_page
- **Fix:** Added `iframe_doc_object_id: None` to both Page construction sites in cdp.rs
- **Files modified:** src/browser/cdp.rs
- **Verification:** cargo build succeeds, all tests pass
- **Committed in:** 229fd89 (Task 2 commit)

---

**Total deviations:** 2 auto-fixed (2 blocking)
**Impact on plan:** Both fixes necessary for compilation. No scope creep.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Phase 2 (Browser Core Interaction) is now complete across all 3 plans
- ElementHandle has full interaction surface: click, type_text, select_option, upload_files, scroll_into_view, focus, clear, hover, drag_to, shadow_root
- Page has navigation, element querying (CSS + XPath), keyboard shortcuts, scroll operations, iframe traversal, and frame tree enumeration
- Browser module has comprehensive CDP support, robots.txt compliance, rate limiting, retry logic, and typed errors
- Ready for Phase 3 (Browser Legal Integration) which builds on this foundation

## Self-Check: PASSED

All files verified on disk. Task commits (a969a6c, 229fd89) verified in git log. SUMMARY.md exists.

---
*Phase: 02-browser-core-interaction*
*Completed: 2026-03-03*
