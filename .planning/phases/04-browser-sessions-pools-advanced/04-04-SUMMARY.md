---
phase: 04-browser-sessions-pools-advanced
plan: 04
subsystem: browser
tags: [auth, totp, oauth, captcha, recaptcha, hcaptcha, turnstile, 2captcha, hmac-sha1, base32, rfc6238]

# Dependency graph
requires:
  - phase: 04-browser-sessions-pools-advanced
    provides: Session persistence (capture_session/restore_session), CdpClient, BrowserError
provides:
  - Login session save/restore wrapping session module encryption + SQLite persistence
  - TOTP code generation (RFC 6238 HMAC-SHA1) with base32 secret decoding
  - OAuth redirect capture with query string and URL fragment parsing
  - CAPTCHA detection for reCAPTCHA v2/v3, hCaptcha, Cloudflare Turnstile
  - 2Captcha-compatible external solver integration with polling
  - Manual CAPTCHA solve mode with headless detection warning
affects: [05-browser-testing-distribution]

# Tech tracking
tech-stack:
  added: [sha1 0.10 (HMAC-SHA1 for TOTP), ureq json feature (solver HTTP)]
  patterns: [RFC 6238 TOTP with HMAC-SHA1 dynamic truncation, 2Captcha createTask/getTaskResult API pattern, DOM-based CAPTCHA detection via JS injection]

key-files:
  created: [src/browser/auth.rs, src/browser/captcha.rs]
  modified: [src/browser/error.rs, src/browser/mod.rs, src/browser/retry.rs, Cargo.toml]

key-decisions:
  - "HMAC-SHA1 for TOTP instead of SHA-256 -- RFC 6238 default, Google Authenticator/Authy compatibility"
  - "Manual base32 decoding instead of adding base32 crate -- trivial algorithm, no new dependency"
  - "Fragment-first OAuth param parsing -- implicit flow tokens in fragment take precedence over query"
  - "Synchronous (blocking) solve_captcha using std::thread::sleep -- solver APIs are inherently polling-based with multi-second intervals"
  - "Added ureq json feature for solver HTTP POST with JSON body"

patterns-established:
  - "TOTP: HMAC-SHA1(secret, counter_be_bytes) -> dynamic truncation -> modulo 10^digits -> zero-pad"
  - "OAuth capture: poll window.location.href every 200ms until prefix match, parse query+fragment"
  - "CAPTCHA detection: single JS function checking 7 selectors in priority order, returning JSON"
  - "Solver integration: createTask POST -> poll getTaskResult every N seconds -> extract solution field"

requirements-completed: [BRAT-01, BRAT-02, BRAT-03, BRCA-01, BRCA-02, BRCA-03]

# Metrics
duration: 25min
completed: 2026-03-03
---

# Phase 04 Plan 04: Auth Helpers & CAPTCHA Handling Summary

**TOTP 2FA generation (RFC 6238 HMAC-SHA1), OAuth redirect capture, login session persistence, and CAPTCHA detection/solving for reCAPTCHA v2/v3, hCaptcha, and Cloudflare Turnstile**

## Performance

- **Duration:** 25 min
- **Started:** 2026-03-03T21:47:22Z
- **Completed:** 2026-03-03T22:12:22Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments
- TOTP generation verified against all 6 RFC 6238 SHA-1 test vectors (T=59 through T=20000000000)
- Base32 secret decoding with padding, whitespace, and case insensitivity
- OAuth redirect capture supporting both authorization code (query) and implicit (fragment) flows
- CAPTCHA detection via 7 DOM selectors covering reCAPTCHA v2/v3, hCaptcha, and Cloudflare Turnstile
- 2Captcha-compatible solver API integration with createTask + polling + timeout
- Manual CAPTCHA solve mode with headless browser detection warning
- 43 new tests (25 auth + 18 captcha), 2454 total tests passing

## Task Commits

Each task was committed atomically:

1. **Task 1: Auth helpers -- login persistence, TOTP, OAuth** - `d028ee8` (feat)
2. **Task 2: CAPTCHA detection, solver integration, manual mode** - `b3717f3` (feat)

## Files Created/Modified
- `src/browser/auth.rs` - Login session save/restore, TOTP generation (RFC 6238 HMAC-SHA1), base32 decoding, OAuth redirect capture with query+fragment parsing (296 lines)
- `src/browser/captcha.rs` - CAPTCHA type enum, DOM detection, 2Captcha solver integration, JS injection, manual solve mode (530 lines)
- `src/browser/error.rs` - Added AuthError, CaptchaError, CaptchaSolveTimeout, CaptchaNotFound variants
- `src/browser/mod.rs` - Added auth and captcha module declarations and re-exports
- `src/browser/retry.rs` - Added match arms for new error variants (all non-retryable)
- `Cargo.toml` - Added sha1 0.10 dependency, enabled ureq json feature

## Decisions Made
- Used HMAC-SHA1 (not SHA-256) for TOTP per RFC 6238 default -- ensures compatibility with Google Authenticator, Authy, and all standard TOTP apps
- Implemented base32 decoding manually (35 lines) rather than adding a crate -- trivial algorithm with well-defined spec
- OAuth parameter parsing checks URL fragment first, then query string -- implicit flow puts tokens in fragment which should take precedence
- solve_captcha is synchronous/blocking (uses std::thread::sleep) since solver APIs require multi-second polling intervals and the function is meant to be called from a blocking context
- Added ureq json feature for clean JSON POST support in solver integration

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed base32 test expected values**
- **Found during:** Task 1 (unit tests)
- **Issue:** Test expected "JBSWY3DPEHPK3PXP" to decode to "Hello!DEF" but actual base32 decode produces bytes [0x48, 0x65, 0x6C, 0x6C, 0x6F, 0x21, 0xDE, 0xAD, 0xBE, 0xEF]
- **Fix:** Corrected test assertions to use correct hex byte values
- **Files modified:** src/browser/auth.rs
- **Committed in:** d028ee8

**2. [Rule 3 - Blocking] Added ureq json feature for solver HTTP**
- **Found during:** Task 2 (compilation)
- **Issue:** ureq v3 requires `json` feature for `send_json()` method, not enabled in Cargo.toml
- **Fix:** Added `json` to ureq features list in Cargo.toml
- **Files modified:** Cargo.toml
- **Committed in:** b3717f3

**3. [Rule 3 - Blocking] Fixed ureq v3 response reading API**
- **Found during:** Task 2 (compilation)
- **Issue:** ureq v3 uses `into_body().read_to_string()` not `body_mut().read_json()` for response parsing
- **Fix:** Changed to `into_body().read_to_string()` + `serde_json::from_str()` with explicit type annotations
- **Files modified:** src/browser/captcha.rs
- **Committed in:** b3717f3

---

**Total deviations:** 3 auto-fixed (1 bug, 2 blocking)
**Impact on plan:** All fixes necessary for correctness and compilation. No scope creep.

## Issues Encountered
None beyond the auto-fixed deviations above.

## User Setup Required
None - no external service configuration required. CAPTCHA solver API keys are passed at runtime.

## Next Phase Readiness
- Auth and CAPTCHA modules complete for browser automation workflows
- Session persistence + auth + CAPTCHA provide full login automation pipeline
- 2454 total tests passing, no regressions
- One remaining plan in phase 04 (04-05)

## Self-Check: PASSED

- [x] src/browser/auth.rs exists (296 lines, min 200 required)
- [x] src/browser/captcha.rs exists (530 lines, min 250 required)
- [x] src/browser/error.rs has AuthError, CaptchaError, CaptchaSolveTimeout, CaptchaNotFound
- [x] src/browser/mod.rs has pub mod auth, pub mod captcha and re-exports
- [x] Commit d028ee8 exists in git history
- [x] Commit b3717f3 exists in git history
- [x] 25 auth tests pass
- [x] 18 captcha tests pass
- [x] 2454 total tests pass (no regressions)

---
*Phase: 04-browser-sessions-pools-advanced*
*Completed: 2026-03-03*
