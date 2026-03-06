---
phase: 19-core-networking
plan: 02
subsystem: networking
tags: [dns, doh, tls-fingerprint, ja3, ja4, hickory-resolver, thread-local]

requires:
  - phase: 19-core-networking/01
    provides: "QUIC/WebSocket/PacketCapture types and net.rs dispatch infrastructure"
provides:
  - "Thread-local DNS policy context (DnsPolicy enum, set/get)"
  - "DNS-over-HTTPS resolution via hickory-resolver (Cloudflare)"
  - "TLS fingerprint profile table (Chrome 120, Firefox 121, Safari 17)"
  - "Thread-local fingerprint context for TLS configuration"
  - "@dns_policy and @fingerprint annotation handling in interpreter"
  - "Positional annotation argument parsing support"
affects: [20-osint-types, 22-intelligence, 23-stealth, http-client]

tech-stack:
  added: [hickory-resolver (DoH)]
  patterns: [thread-local annotation context, data-driven profile table]

key-files:
  created: []
  modified: [src/stdlib/net.rs, src/interp.rs, src/parser.rs]

key-decisions:
  - "Parser updated to support positional annotation args (@dns_policy(.doh) syntax)"
  - "DoH uses Cloudflare endpoint via hickory-resolver AsyncResolver"
  - "Fingerprint profiles are data-driven (match table) for easy extension"
  - "Combined fingerprint data structures in Task 1 to avoid intermediate compile errors"

patterns-established:
  - "Thread-local annotation context: set on function entry, clear on exit (DNS_POLICY, FINGERPRINT_PROFILE)"
  - "Annotation processing in interp.rs call_function: check func.annotations before exec_block"

requirements-completed: [NET-02, NET-03]

duration: 12min
completed: 2026-03-06
---

# Phase 19 Plan 02: DNS Policy and TLS Fingerprint Annotations Summary

**Thread-local @dns_policy(DoH) and @fingerprint(chrome_120) annotation contexts with hickory-resolver DoH resolution and JA3/JA4 profile table**

## Performance

- **Duration:** 12 min
- **Started:** 2026-03-06T13:49:30Z
- **Completed:** 2026-03-06T14:01:30Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments
- DNS-over-HTTPS resolution via hickory-resolver with Cloudflare endpoint, activated by @dns_policy(.doh) annotation
- Data-driven TLS fingerprint profiles (Chrome 120, Firefox 121, Safari 17) with JA3/JA4 hashes, cipher suites, extensions, groups, ALPN
- Thread-local annotation contexts set/cleared on function entry/exit in interpreter
- 19 net module tests passing, 3064 total lib tests passing

## Task Commits

Each task was committed atomically:

1. **Task 1: Add thread-local annotation context and DoH resolution** - `0cd1dcc` (feat)
2. **Task 2: Add JA3/JA4 TLS fingerprint profile table and annotation context** - `f741b98` (feat)

## Files Created/Modified
- `src/stdlib/net.rs` - DnsPolicy enum, FingerprintProfile struct, DoH/system DNS resolution, fingerprint_info/list_fingerprints dispatch, 6 new tests
- `src/interp.rs` - @dns_policy and @fingerprint annotation handling in call_function (set on entry, clear on exit)
- `src/parser.rs` - Positional annotation argument support (for @dns_policy(.doh) syntax)

## Decisions Made
- Parser extended to support positional annotation args -- plan assumed parser handled `@dns_policy(.doh)` but it required `name: value` format. Added fallback for `.dotIdent` and bare ident positional args.
- DoH resolver uses Cloudflare endpoint (cloudflare_https) -- Google DNS as backup would be trivial to add.
- Fingerprint data combined with DNS infrastructure in Task 1 commit to avoid intermediate compile errors from interp.rs referencing not-yet-defined functions.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Parser did not support positional annotation arguments**
- **Found during:** Task 1 (annotation handling)
- **Issue:** Plan stated "parser already handles @dns_policy(.doh)" but parse_annotation_arg required name:value format. @dns_policy(.doh) would fail to parse.
- **Fix:** Extended parse_annotation_arg to handle positional args starting with `.` (DotIdent) or bare idents without colon
- **Files modified:** src/parser.rs
- **Verification:** @dns_policy(.doh) parses correctly, all existing annotation tests still pass
- **Committed in:** 0cd1dcc (Task 1 commit)

---

**Total deviations:** 1 auto-fixed (1 blocking)
**Impact on plan:** Essential fix -- without it, @dns_policy(.doh) annotations would fail to parse. No scope creep.

## Issues Encountered
- Value type is not Send (contains Rc<RefCell>), so DoH resolver collects as Vec<String> in async block then converts to Vec<Value> after thread join.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- DNS policy and fingerprint annotation infrastructure ready for consumption by HTTP client, OSINT tools, and stealth modules
- DoT (DNS-over-TLS) declared but returns "not yet implemented" -- available for future plan
- Fingerprint profiles available via get_fingerprint() for TLS connection configuration in future HTTP/QUIC client work

---
*Phase: 19-core-networking*
*Completed: 2026-03-06*
