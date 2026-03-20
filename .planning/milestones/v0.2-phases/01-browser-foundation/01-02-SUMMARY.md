---
phase: 01-browser-foundation
plan: 02
subsystem: browser
tags: [chrome-for-testing, download, zip, cross-platform, version-management, cli]

# Dependency graph
requires:
  - phase: 01-browser-foundation/01
    provides: "BrowserError with DownloadFailed variant, browser module structure"
provides:
  - "BrowserPlatform: detect(), CfT string mapping, executable path resolution for all 5 platforms"
  - "CfT JSON API integration: fetch latest stable version, parse downloads, find platform URL"
  - "Managed browser downloads: zip extraction with Unix permission preservation"
  - "Version management: list_installed(), remove_version(), browser_install_dir()"
  - "Auto-detection: find_installed_chrome() checks managed + system Chrome locations"
  - "ensure_browser_available(): transparent first-use auto-download for zero-friction browser launch"
  - "CLI: tallow browser install/list/remove/path subcommands"
affects: [01-browser-foundation/03, 02-browser-interaction, 03-browser-legal, 04-browser-stealth]

# Tech tracking
tech-stack:
  added: [zip 2, dirs 5]
  patterns: [CfT JSON API direct fetch via ureq, platform-aware executable path resolution, managed browser install directory under data_dir/tallow/browsers]

key-files:
  created:
    - src/browser/download.rs
  modified:
    - src/browser/mod.rs
    - src/main.rs
    - Cargo.toml
    - Cargo.lock

key-decisions:
  - "Direct CfT JSON API fetch with ureq instead of chrome-for-testing crate (avoids reqwest async dep tree conflict)"
  - "dirs::data_dir() for cross-platform browser install directory (~/.tallow/browsers equivalent)"
  - "ureq into_with_config().limit(500MB).reader() for streaming download with size limit"
  - "Transparent auto-download via ensure_browser_available() instead of embedding 30-50MB binary"

patterns-established:
  - "Browser install directory: data_dir/tallow/browsers/{variant}-{version}/"
  - "Version naming: chrome-headless-shell-{version} for headless, chrome-{version} for full"
  - "Auto-detection priority: managed installs first, then system Chrome, then auto-download"

requirements-completed: [BRDL-01, BRDL-02, BRDL-03, BRDL-04]

# Metrics
duration: 12min
completed: 2026-03-03
---

# Phase 01 Plan 02: Browser Download & Version Management Summary

**Chrome for Testing integration with managed downloads, cross-platform detection, version management, and `tallow browser install/list/remove/path` CLI commands**

## Performance

- **Duration:** 12 min
- **Started:** 2026-03-03T16:35:47Z
- **Completed:** 2026-03-03T16:47:50Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- Full Chrome for Testing (CfT) download pipeline: platform detection, version discovery via JSON API, zip download with streaming reader, extraction with Unix permission preservation
- Version management: list installed browsers, remove by version, auto-detect managed and system Chrome
- `ensure_browser_available()` provides zero-friction browser launch by transparently downloading chrome-headless-shell on first use if no Chrome is found
- CLI commands: `tallow browser install [--full]`, `tallow browser list`, `tallow browser remove <version>`, `tallow browser path`
- 11 unit tests covering platform detection, CfT JSON parsing, URL lookup, install directory, version listing

## Task Commits

Each task was committed atomically:

1. **Task 1: Chrome for Testing download, extraction, and version management** - `04d7925` (feat)
2. **Task 2: CLI commands for tallow browser install/list/remove/path** - captured in `f93b89a` (concurrent agent committed main.rs with BrowserAction changes)

## Files Created/Modified
- `src/browser/download.rs` - BrowserPlatform detection, CfT API integration, zip download/extraction, version management, auto-detection
- `src/browser/mod.rs` - Added download module declaration and public re-exports
- `src/main.rs` - BrowserAction enum with Install/List/Remove/Path subcommands and handler
- `Cargo.toml` - Added zip 2 and dirs 5 dependencies
- `Cargo.lock` - Updated with new dependency tree

## Decisions Made
- Used direct CfT JSON API fetching with ureq instead of the `chrome-for-testing` crate, which depends on reqwest (async HTTP) and would conflict with our ureq-based sync approach and add a large dependency tree
- Used `dirs::data_dir()` for platform-appropriate install directories instead of hardcoded paths
- Streaming download via `ureq::Body::into_with_config().limit(500MB).reader()` to handle large zip files without loading entire body into memory
- `ensure_browser_available()` implements the BRDL-03 "hybrid embedding" approach: instead of literally embedding a 30-50MB Chrome binary, it auto-downloads chrome-headless-shell on first use and caches it

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
- ureq 3.x `Body` type does not implement `std::io::Read` directly. Used `into_with_config().limit().reader()` to get a `BodyReader` that implements `Read`.
- Concurrent agent (Plan 01-03) committed `main.rs` while this plan was executing, capturing Task 2's BrowserAction changes in its commit. No code conflicts resulted.

## Out-of-Scope Discoveries
- `browser::robots::tests::robots_specific_user_agent` test failure in Plan 03's robots module. Logged to `deferred-items.md`. Not caused by this plan's changes.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Download infrastructure is complete and ready for browser launch integration
- `ensure_browser_available()` can be called from BrowserConfig to auto-resolve Chrome path
- Version management CLI enables users to manage multiple Chrome installations
- All 5 platforms covered: linux64, mac-arm64, mac-x64, win32, win64

## Self-Check: PASSED

All files verified on disk (download.rs, mod.rs, main.rs, SUMMARY.md). Both task commits (04d7925, f93b89a) verified in git log. BrowserPlatform (45 refs) and BrowserAction (6 refs) confirmed in source.

---
*Phase: 01-browser-foundation*
*Completed: 2026-03-03*
