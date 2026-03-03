---
phase: 03-browser-stealth-network
plan: 03
subsystem: browser
tags: [cdp, emulation, viewport, timezone, locale, geolocation, websocket, proxy, stealth-profile, environment-spoofing]

# Dependency graph
requires:
  - phase: 03-browser-stealth-network
    provides: StealthProfile struct (03-01), NetworkInterceptor and HarRecorder in network.rs (03-02)
provides:
  - 6 individual CDP Emulation domain spoofing functions (viewport, touch, timezone, locale, geolocation, UA)
  - Atomic apply_stealth_profile configuring all environment properties from StealthProfile
  - DeviceProfile enum with 6 common device presets
  - WebSocketMonitor for passive frame capture via CDP Network domain events
  - WebSocketInterceptor with JS-level proxy for frame modification via addScriptToEvaluateOnNewDocument
  - WebSocketInterceptConfig with on_send/on_message transforms and URL pattern filtering
affects: [browser-page-lifecycle, scraping-workflows, anti-bot-evasion, real-time-data-capture]

# Tech tracking
tech-stack:
  added: []
  patterns: [CDP Emulation domain for environment spoofing, JS Proxy pattern for WebSocket modification, addScriptToEvaluateOnNewDocument for pre-navigation injection]

key-files:
  created:
    - src/browser/emulation.rs
  modified:
    - src/browser/network.rs
    - src/browser/mod.rs

key-decisions:
  - "Mobile detection via max_touch_points > 0 in apply_stealth_profile (same heuristic as StealthProfile presets)"
  - "set_user_agent uses Network.setUserAgentOverride (not Emulation domain) since CDP requires the Network domain for UA override"
  - "WebSocket modification via JS-level Proxy wrapping constructor (established pattern used by puppeteer-extra); CDP only supports monitoring"
  - "WebSocketInterceptor uses Page.addScriptToEvaluateOnNewDocument without isolated world (needs access to page's WebSocket instances)"
  - "build_proxy_script as standalone pub fn for testability without CdpClient"
  - "Null/undefined return from transform functions suppresses the frame (send not called, handler not invoked)"

patterns-established:
  - "Environment spoofing pattern: individual functions for each CDP Emulation command, composite apply function for atomic configuration"
  - "WebSocket monitoring pattern: HashMap<requestId, Connection> with process_event dispatcher"
  - "JS proxy injection pattern: build script as string, inject via addScriptToEvaluateOnNewDocument before navigation"

requirements-completed: [BRNI-04, BREN-01, BREN-02, BREN-03, BREN-04, BREN-05]

# Metrics
duration: 8min
completed: 2026-03-03
---

# Phase 3 Plan 3: Environment Spoofing & WebSocket Monitoring/Modification Summary

**CDP Emulation domain environment spoofing with atomic StealthProfile application, WebSocket monitoring via Network events, and WebSocket frame modification via JS constructor proxy**

## Performance

- **Duration:** 8 min
- **Started:** 2026-03-03T19:25:49Z
- **Completed:** 2026-03-03T19:33:50Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments
- 6 individual environment spoofing functions (set_viewport, set_touch_emulation, set_timezone, set_locale, set_geolocation, set_user_agent) each calling the correct CDP command
- Atomic apply_stealth_profile configures all environment properties from a StealthProfile in correct order with mobile detection via touch points
- DeviceProfile enum with 6 presets (Desktop1080p, Desktop1440p, iPhone14, iPhone15Pro, Pixel7, iPadPro) returning (width, height, scale, mobile) tuples
- WebSocketMonitor processes 4 CDP Network domain event types and tracks connection frame history with direction, opcode, payload, and timestamp
- WebSocketInterceptor injects JS-level WebSocket constructor Proxy for send/receive frame modification with URL pattern filtering and null-return suppression
- 38 new tests (17 emulation + 21 WebSocket) -- total test count now 2309

## Task Commits

Each task was committed atomically:

1. **Task 1: Environment spoofing via CDP Emulation domain** - `c36d9df` (feat)
2. **Task 2: WebSocket monitoring and JS proxy frame modification** - `8522ccf` (feat)

## Files Created/Modified
- `src/browser/emulation.rs` - Environment spoofing functions, DeviceProfile enum, apply_stealth_profile, clear functions (new, 536 lines)
- `src/browser/network.rs` - WebSocketMonitor, WebSocketInterceptor, WebSocketInterceptConfig, build_proxy_script (appended, 685 lines added)
- `src/browser/mod.rs` - Added emulation module and WebSocket type pub use exports

## Decisions Made
- Mobile detection uses `max_touch_points > 0` (consistent with StealthProfile presets where desktop has 0, mobile has 5)
- set_user_agent calls Network.setUserAgentOverride (not Emulation domain) because CDP requires the Network domain for HTTP-level UA override
- WebSocket modification uses JS-level Proxy wrapping the constructor (the established pattern; CDP only supports passive monitoring)
- build_proxy_script is a standalone pub fn for testability without needing a live CdpClient
- Null/undefined return from user transform functions suppresses the frame entirely

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- All 3 plans in Phase 03 (Browser Stealth & Network) are now complete
- Environment spoofing + stealth profiles + network interception + HAR recording + WebSocket monitoring/modification all ready
- Foundation is set for page-level integration and scraping workflows
- Phase 04 can build on these primitives for higher-level automation APIs

---
*Phase: 03-browser-stealth-network*
*Completed: 2026-03-03*
