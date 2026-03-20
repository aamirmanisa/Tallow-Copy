---
phase: 19
slug: core-networking
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-03-06
---

# Phase 19 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in test (cargo test) |
| **Config file** | Cargo.toml (test profile) |
| **Quick run command** | `cargo test stdlib::net --lib -- --test-threads=1` |
| **Full suite command** | `RUST_MIN_STACK=8388608 cargo test` |
| **Estimated runtime** | ~20 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo test stdlib::net --lib -- --test-threads=1`
- **After every plan wave:** Run `RUST_MIN_STACK=8388608 cargo test`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 20 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 19-01-01 | 01 | 1 | NET-01 | unit | `cargo test net::tests::quic_stream_type` | ❌ W0 | ⬜ pending |
| 19-01-02 | 01 | 1 | NET-04 | unit | `cargo test net::tests::ws_connect_type` | ❌ W0 | ⬜ pending |
| 19-01-03 | 01 | 1 | NET-09 | unit | `cargo test net::tests::capture_type` | ❌ W0 | ⬜ pending |
| 19-02-01 | 02 | 2 | NET-02 | unit+integration | `cargo test net::tests::dns_policy` | ❌ W0 | ⬜ pending |
| 19-02-02 | 02 | 2 | NET-03 | unit | `cargo test net::tests::fingerprint` | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `src/stdlib/net.rs` — expand from 2 stubs to full dispatch with QuicStream, WebSocket, PacketCapture types
- [ ] `Cargo.toml` — add quinn, h3, h3-quinn, hickory-resolver, pcap dependencies
- [ ] `stdlib/net.tl` — update API stubs with new types

*Existing test infrastructure covers framework needs. Only module expansion needed.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Real QUIC connection | NET-01 | Requires external QUIC server | `cargo test --ignored quic_live_connect` |
| Real DoH resolution | NET-02 | Requires internet access | `cargo test --ignored doh_live_resolve` |
| JA3 hash match | NET-03 | Requires TLS inspection tool | Compare ClientHello against known Chrome 120 JA3 hash |
| Pcap privilege | NET-09 | Requires admin/Npcap | Run with elevated privileges |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 20s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
