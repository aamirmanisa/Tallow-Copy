# Deferred Items — Phase 01: Browser Foundation

## Out-of-Scope Issues Discovered During Execution

### 1. robots_specific_user_agent test failure (Plan 03)
- **Discovered during:** Plan 02 execution (final verification)
- **Location:** `src/browser/robots.rs:298` — `robots_specific_user_agent` test
- **Issue:** Test panics with "tallow-specific rule should block /blocked/" — the texting_robots crate does not match user-agent-specific rules as the test expects
- **Owner:** Plan 01-03 (robots.txt compliance)
- **Action needed:** Fix the test or adjust the robots.txt parsing logic for user-agent-specific rules
