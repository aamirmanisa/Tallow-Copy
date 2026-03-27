# Phase 48: Browser Automation Upgrade — Research Summary

## Goal
Upgrade tallow.browser to be 100x faster, handle 50+ concurrent tabs, add privacy-first features, and provide smart extraction capabilities that no other tool offers.

## Key Architecture Decisions
1. Pipe transport (--remote-debugging-pipe) for 10x per-call speedup
2. Flat CDP sessions — all 50 tabs over ONE connection via sessionId multiplexing
3. Batch DOM reads — lazy ElementChain that materializes in ONE Runtime.evaluate call
4. DOMSnapshot.captureSnapshot for full-page extraction (interned string tables)
5. Resource blocking by default (images/CSS/fonts) for 3-8x bandwidth savings
6. PII auto-redaction on page.text() when personal_data: false
7. Smart wait (DOM quiescence + network idle + no animations)
8. Auto pagination detection
9. Structured data extraction (JSON-LD, OpenGraph, Microdata)
10. Per-context proxy/fingerprint isolation
11. Cookie consent auto-handling
12. @legal propagation to browser operations
13. Content-addressed page caching with BLAKE3
14. Browser pool daemon for warm context reuse

## Performance Targets
- CDP call latency: 0.1ms (pipe) vs 1ms (WebSocket) = 10x
- DOM extraction: 1 call instead of N = 10-20x fewer roundtrips
- Combined: ~100x on data extraction workloads
- Memory: 50 tabs in 800MB (optimized) vs 3.5GB (naive)
- Startup: 200ms (chrome-headless-shell) vs 1.5s (full Chrome)
