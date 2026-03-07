---
phase: 26-stdlib-package-evolution
plan: 03
subsystem: stdlib
tags: [fs-watch, notify, html-parser, scraper, ml-dsa, pqc, tcp-server, udp-server, sockets]

# Dependency graph
requires:
  - phase: 26-01
    provides: stdlib dispatch infrastructure and Cargo.toml dependency patterns
  - phase: 26-02
    provides: package manager legal propagation and script runner patterns
provides:
  - fs.watch filesystem watcher with notify crate (cross-platform)
  - html.parse with CSS selector queries via scraper crate
  - ML-DSA-44/65/87 post-quantum digital signatures via ml-dsa crate
  - net.listen TCP/UDP socket server with accept/send/recv lifecycle
affects: [codegen-stdlib, security-passes, networking, crypto]

# Tech tracking
tech-stack:
  added: [notify 8, scraper 0.22, ml-dsa 0.0.4]
  patterns: [global-registry-pattern for socket servers, lazy-reparse for HTML elements, hex-encode/decode for PQC keys]

key-files:
  created: [src/stdlib/html.rs]
  modified: [src/stdlib/fs.rs, src/stdlib/crypto.rs, src/stdlib/net.rs, src/stdlib/mod.rs, Cargo.toml]

key-decisions:
  - "ml-dsa 0.0.4 stable (not 0.3 as planned -- crate versioning different)"
  - "scraper 0.22 (not 0.25 -- matching plan version)"
  - "HTML elements use lazy re-parse pattern: store raw HTML, re-parse on method call"
  - "io_uring feature-gated but transparent sync fallback on all platforms"
  - "TCP/UDP servers use global LazyLock<Mutex<HashMap>> registries (consistent with QUIC/gRPC)"

patterns-established:
  - "Lazy HTML re-parse: store raw HTML in _raw field, re-parse fragment on method calls"
  - "Socket server lifecycle: listen -> accept -> send/recv -> close with ID-based global registry"
  - "PQC key serialization: encode() to fixed-size array, hex_encode for transport"

requirements-completed: [STDX-01, STDX-02, STDX-03, STDX-04, STDX-05]

# Metrics
duration: 40min
completed: 2026-03-07
---

# Phase 26 Plan 03: Stdlib Extensions Summary

**fs.watch via notify crate, HTML parsing with CSS selectors via scraper, ML-DSA-44/65/87 post-quantum signatures, and TCP/UDP socket servers with full lifecycle management**

## Performance

- **Duration:** 40 min
- **Started:** 2026-03-07T01:39:40Z
- **Completed:** 2026-03-07T02:19:43Z
- **Tasks:** 4
- **Files modified:** 7

## Accomplishments
- Cross-platform filesystem watcher (fs.watch/watch_poll/watch_stop) with notify crate
- Full HTML parsing with CSS selectors returning typed HtmlElement structs with text/attr/html/tag/classes methods
- ML-DSA post-quantum digital signatures at all three security levels (44/65/87) with sign/verify roundtrip
- TCP/UDP raw socket servers with connection accept, send/recv, and cleanup lifecycle
- 22 new tests across all four modules

## Task Commits

Each task was committed atomically:

1. **Task 1: fs.watch and io_uring backend** - `db5f413` (feat)
2. **Task 2: HTML parsing with CSS selectors** - `4ad879f` (feat)
3. **Task 3: ML-DSA post-quantum signatures** - `b0b8893` (feat)
4. **Task 4: Raw TCP/UDP socket server** - `0b90b34` (feat)
5. **Deviation fix: interp html_parse test** - `556153c` (fix)

## Files Created/Modified
- `src/stdlib/html.rs` - New module: HTML parsing with scraper, CSS selectors, typed HtmlElement/HtmlDocument
- `src/stdlib/fs.rs` - Added fs.watch/watch_poll/watch_stop, async read/write fallback, FsWatcher dispatch
- `src/stdlib/crypto.rs` - Added ML-DSA keygen/sign/verify for levels 44/65/87, generic API routing
- `src/stdlib/net.rs` - Added TCP/UDP listen/accept/send/recv/close, TcpServer/UdpServer/TcpConnection methods
- `src/stdlib/mod.rs` - Registered html module, FsWatcher/HtmlDocument/HtmlElement/TcpServer/UdpServer/TcpConnection
- `src/interp.rs` - Updated html_parse test for new stdlib html module
- `Cargo.toml` - Added notify 8, scraper 0.22, ml-dsa 0.0.4

## Decisions Made
- Used ml-dsa 0.0.4 (stable) instead of 0.3 as planned -- crate versioning was different from plan assumption
- Used scraper 0.22 matching plan spec (0.25 available but 0.22 sufficient)
- HTML elements stored as raw HTML strings and re-parsed on method calls (avoids holding scraper references across FFI boundary)
- io_uring wrappers feature-gated with transparent sync fallback (read_file_async/write_file_async just call sync versions)
- TCP/UDP socket servers follow same global registry pattern as QUIC/WebSocket/gRPC (LazyLock<Mutex<HashMap>>)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Updated interp html_parse test for new stdlib html module**
- **Found during:** Post-task verification (full test suite)
- **Issue:** Existing interp test expected html.parse to return struct with .length field (old inline stub), but new stdlib html module returns HtmlDocument with _raw field
- **Fix:** Updated test to use .text() method which extracts text content from HtmlDocument
- **Files modified:** src/interp.rs
- **Verification:** Test passes, full suite 3375 passing
- **Committed in:** 556153c

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** Minor test update required because new stdlib module supersedes old inline stub. No scope creep.

## Issues Encountered
None beyond the test deviation documented above.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- All 5 STDX requirements satisfied
- Phase 26 complete (3/3 plans done)
- HTML parsing, PQC signatures, socket servers, and fs watching ready for use in higher-level features
- New crates (notify, scraper, ml-dsa) integrated and tested

---
*Phase: 26-stdlib-package-evolution*
*Completed: 2026-03-07*
