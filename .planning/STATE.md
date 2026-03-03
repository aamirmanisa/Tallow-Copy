# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-03-03)

**Core value:** Privacy, legal compliance, and AI safety enforced at compile time — not bolted on after.
**Current focus:** Phase 4: Browser Sessions, Pools & Advanced

## Current Position

Phase: 4 of 10 (Browser Sessions, Pools & Advanced)
Plan: 1 of 5 in current phase
Status: In Progress
Last activity: 2026-03-03 — Completed 04-01-PLAN.md (browser session persistence)

Progress: [██████████░░░░░░░░░░] 40%

## Performance Metrics

**Velocity:**
- Total plans completed: 10
- Average duration: 10.3min
- Total execution time: 1.72 hours

**By Phase:**

| Phase | Plans | Total | Avg/Plan |
|-------|-------|-------|----------|
| 01-browser-foundation | 3/3 | 34min | 11.3min |
| 02-browser-core-interaction | 3/3 | 14min | 4.7min |
| 03-browser-stealth-network | 3/3 | 47min | 15.7min |
| 04-browser-sessions-pools-advanced | 1/5 | 21min | 21min |

**Recent Trend:**
- Last 5 plans: 6min, 22min, 17min, 8min, 21min
- Trend: Steady

*Updated after each plan completion*
| Phase 02 P01 | 4min | 2 tasks | 3 files |
| Phase 02 P02 | 4min | 1 task | 6 files |
| Phase 02 P03 | 6min | 2 tasks | 7 files |
| Phase 03 P02 | 17min | 2 tasks | 6 files |
| Phase 03 P03 | 8min | 2 tasks | 3 files |
| Phase 03 P01 | 22min | 2 tasks | 10 files |
| Phase 04 P01 | 21min | 2 tasks | 5 files |

## Accumulated Context

### Decisions

Decisions are logged in PROJECT.md Key Decisions table.
Recent decisions affecting current work:

- Roadmap: Two independent tracks (Browser phases 1-5, Agent phases 6-10) — Phase 6 can start in parallel with browser phases
- Roadmap: Browser foundation first (CDP + downloads + @legal + error handling) before any interaction features
- 01-01: Used tungstenite Utf8Bytes API (v0.26 change) with .into()/.to_string() conversions
- 01-01: Arc<Mutex<HashMap>> for CDP response correlation (no DashMap dependency)
- 01-01: broadcast::channel(256) for CDP event multiplexing
- 01-01: Background OS thread for Chrome stderr ws:// URL parsing
- 01-02: Direct CfT JSON API fetch with ureq instead of chrome-for-testing crate (avoids reqwest dep conflict)
- 01-02: dirs::data_dir() for cross-platform browser install directory
- 01-02: Transparent auto-download via ensure_browser_available() instead of embedding Chrome binary
- 01-03: Browser methods detected as network-touching in typeck via static method name list
- 01-03: LegalPass::check() returns (Diagnostics, Vec<BrowserAuditEntry>) tuple
- 01-03: RobotsCache fail-open on all error conditions per robots.txt convention
- 01-03: Exponential backoff with +/- 10% jitter to prevent thundering herd
- 01-03: is_retryable: NavigationError::Timeout retryable, DnsFailure/SslError/ConnectionRefused not
- [Phase 01]: Browser methods detected as network-touching in typeck via static method name list
- 02-01: escape_js_string made pub(crate) for reuse in element.rs
- 02-01: call_function_on_ref as separate helper (returnByValue:false) for remote object references
- 02-01: --disable-gpu moved inside headless conditional
- 02-01: computed_styles batch version uses single JS call returning object literal
- 02-02: Click dispatches 3-event sequence (mouseMoved + mousePressed + mouseReleased) matching Playwright
- 02-02: type_text dispatches keyDown + char + keyUp per character with optional inter-keystroke delay
- 02-02: select_option uses JS injection with dispatchEvent for input + change events
- 02-02: upload_files uses DOM.describeNode + DOM.setFileInputFiles with absolute path resolution
- 02-02: keyboard_shortcut presses modifiers in order, releases in reverse
- 02-03: Hover dispatches single mouseMoved event at element center
- 02-03: Drag-and-drop uses mouse event sequence (move+press+delay+move+release); HTML5 Drag API deferred
- 02-03: Shadow root access: JS this.shadowRoot first (open), CDP DOM.describeNode with pierce (closed)
- 02-03: enter_iframe uses contentDocument via callFunctionOn for same-origin scoping; OOPIF deferred
- 02-03: Iframe-scoped Page uses callFunctionOn against contentDocument objectId instead of Runtime.evaluate
- 03-02: HarRecorderState separated from HarRecorder for testing without live CdpClient
- 03-02: find_matching_rule extracted as standalone fn to avoid unsafe test constructors
- 03-02: Body text in HAR always None in sync process_event (async CDP call needed)
- 03-02: AtomicBool for event loop stop mechanism (simpler than watch channel)
- 03-02: Response interception via Fetch.getResponseBody + Fetch.fulfillRequest pipeline
- [Phase 03]: Stealth scripts injected via Page.addScriptToEvaluateOnNewDocument in nixe-stealth isolated world
- [Phase 03]: Explicit page.apply_stealth() opt-in rather than auto-applying on page creation
- [Phase 03]: E0400 only fires on browser navigation methods, not element interactions
- 03-03: Mobile detection via max_touch_points > 0 in apply_stealth_profile
- 03-03: set_user_agent uses Network.setUserAgentOverride (not Emulation domain)
- 03-03: WebSocket modification via JS-level Proxy wrapping constructor (CDP only supports monitoring)
- 03-03: build_proxy_script as standalone pub fn for testability without CdpClient
- 04-01: SHA-256 CTR-mode + MAC for authenticated encryption (avoids aes-gcm crate dependency)
- 04-01: Session cookies identified by expires <= 0 and expires field omitted in CDP setCookie
- 04-01: DOMStorage.enable called idempotently before every storage operation
- 04-01: Security origin extracted via url::Url with default port suppression
- 04-01: Constant-time MAC comparison to prevent timing attacks

### Pending Todos

None yet.

### Blockers/Concerns

- LLVM 18 must be available on build machine for codegen phases (Phase 5)

## Session Continuity

Last session: 2026-03-03
Stopped at: Completed 04-01-PLAN.md (browser session persistence)
Resume file: None
