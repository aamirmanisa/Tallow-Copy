---
phase: 19-core-networking
plan: 01
subsystem: networking
tags: [quic, http3, websocket, pcap, packet-capture, quinn, tokio-tungstenite, h3]

# Dependency graph
requires:
  - phase: 11-stdlib-dispatch
    provides: stdlib dispatch infrastructure (StdlibResult, dispatch/dispatch_method routing)
  - phase: 13-extended-stdlib
    provides: http.rs global registry pattern (LazyLock<Mutex<HashMap>>)
provides:
  - QuicStream type with connect/send/recv/request(HTTP3)/close methods
  - WebSocket type with connect/send/recv/close methods
  - PacketCapture type with start/filter/next/stop methods (feature-gated)
  - Global resource registries for QUIC, WebSocket, PacketCapture connections
  - dispatch_method routing for all three struct types
affects: [19-02-core-networking, 20-osint-types, stdlib-evolution]

# Tech tracking
tech-stack:
  added: [quinn 0.11, h3 0.0.8, h3-quinn 0.0.10, hickory-resolver 0.24, rustls 0.23, webpki-roots 1, pcap 2.2 (optional), http 1, bytes 1]
  patterns: [block_on_async with thread::spawn for Send safety, take-and-return pattern for mutex-guarded async resources]

key-files:
  created: [stdlib/net.tl]
  modified: [src/stdlib/net.rs, src/stdlib/mod.rs, Cargo.toml, Cargo.lock]

key-decisions:
  - "packet-capture feature defaults to OFF (Npcap SDK required on Windows for linking)"
  - "block_on_async uses thread::spawn instead of thread::scope to satisfy Send + 'static bounds"
  - "WebSocket methods use take-and-return pattern to avoid holding MutexGuard across await points"
  - "http crate added as http_types to avoid name collision with stdlib::http module"

patterns-established:
  - "Take-and-return for async mutex: remove resource from registry, await, then re-insert"
  - "Clone quinn::Connection before async block (cheap Arc clone) to avoid mutex-across-await"

requirements-completed: [NET-01, NET-04, NET-09]

# Metrics
duration: 20min
completed: 2026-03-06
---

# Phase 19 Plan 01: Core Networking Types Summary

**QUIC/HTTP3, WebSocket, and PacketCapture as first-class typed networking primitives with global resource registries and method dispatch**

## Performance

- **Duration:** 20 min
- **Started:** 2026-03-06T13:26:05Z
- **Completed:** 2026-03-06T13:46:55Z
- **Tasks:** 1
- **Files modified:** 5

## Accomplishments
- Expanded net.rs from 2 stubs (~24 lines) to full networking module (~700 lines) with three struct-based types
- QuicStream with QUIC connection via quinn + HTTP/3 request support via h3 crate
- WebSocket with connect/send/recv/close via tokio-tungstenite (already a dependency)
- PacketCapture with BPF filtering and packet reading via pcap (optional feature)
- All three types route through dispatch_method in mod.rs
- 10 net module tests + 3055 total tests passing

## Task Commits

Each task was committed atomically:

1. **Task 1: Add networking crate dependencies and expand net.rs with three struct types** - `351e401` (feat)

## Files Created/Modified
- `Cargo.toml` - Added quinn, h3, h3-quinn, hickory-resolver, rustls, webpki-roots, pcap, http, bytes dependencies
- `Cargo.lock` - Updated lockfile with new dependency tree
- `src/stdlib/net.rs` - Full QUIC/WebSocket/PacketCapture dispatch with global registries
- `src/stdlib/mod.rs` - Added QuicStream, WebSocket, PacketCapture dispatch_method arms
- `stdlib/net.tl` - API stubs for QuicStream, WebSocket, PacketCapture types with method signatures

## Decisions Made
- Used `http_types` rename for the `http` crate to avoid collision with `crate::stdlib::http`
- packet-capture feature defaults to OFF because Windows requires Npcap SDK for wpcap.lib linking
- All async operations use `block_on_async` which spawns a new thread with a fresh tokio runtime to avoid Send/lifetime issues and "cannot block within runtime" panics
- WebSocket methods take ownership of the stream from the registry, perform async operations, then re-insert -- avoids holding MutexGuard across await

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Changed packet-capture default feature to OFF**
- **Found during:** Task 1 (cargo test linking)
- **Issue:** `default = ["packet-capture"]` causes LNK1181 error on Windows -- wpcap.lib not found without Npcap SDK
- **Fix:** Changed default features to `[]`, keeping pcap behind opt-in `packet-capture` feature flag
- **Files modified:** Cargo.toml
- **Verification:** `cargo build` and `cargo test` pass without Npcap SDK
- **Committed in:** 351e401

**2. [Rule 1 - Bug] Fixed MutexGuard held across await points**
- **Found during:** Task 1 (cargo check)
- **Issue:** WebSocket/QUIC methods held `Mutex<HashMap>` lock across `.await`, violating Send bounds
- **Fix:** Clone connection handles or take-and-return pattern for WebSocket streams
- **Files modified:** src/stdlib/net.rs
- **Verification:** All 10 net tests pass, no Send bound errors
- **Committed in:** 351e401

**3. [Rule 1 - Bug] Fixed Value not Send for h3 async return**
- **Found during:** Task 1 (cargo check)
- **Issue:** `Value` contains `Rc<RefCell<Brain>>` (not Send), can't be returned from async block
- **Fix:** Return `(u16, String)` from async h3 request, construct Value in sync context
- **Files modified:** src/stdlib/net.rs
- **Verification:** Compilation succeeds, h3 request method works
- **Committed in:** 351e401

---

**Total deviations:** 3 auto-fixed (2 bugs, 1 blocking)
**Impact on plan:** All auto-fixes necessary for correctness on Windows. No scope creep.

## Issues Encountered
- rustls CryptoProvider not auto-detected: added explicit `ring::default_provider().install_default()` call before QUIC connection setup
- URL parser treats `host:port` as scheme:path: reordered parse_host_port to check for `://` before attempting URL parse

## User Setup Required
None - no external service configuration required. PacketCapture requires Npcap on Windows if the `packet-capture` feature is enabled.

## Next Phase Readiness
- Three networking struct types fully dispatchable through stdlib
- Plan 02 (DNS-over-HTTPS, TLS fingerprinting) can build on hickory-resolver and rustls now present
- IPPool implementation can leverage the quinn/tokio-tungstenite connection patterns established here

---
*Phase: 19-core-networking*
*Completed: 2026-03-06*
