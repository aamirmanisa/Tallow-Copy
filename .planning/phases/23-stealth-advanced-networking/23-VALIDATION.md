---
phase: 23
slug: stealth-advanced-networking
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-03-06
---

# Phase 23 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in (`#[test]`) + integration tests |
| **Config file** | Cargo.toml `[dev-dependencies]` |
| **Quick run command** | `cargo test stealth -- --test-threads=1` |
| **Full suite command** | `RUST_MIN_STACK=8388608 cargo test` |
| **Estimated runtime** | ~25 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo test stealth -- --test-threads=1`
- **After every plan wave:** Run `RUST_MIN_STACK=8388608 cargo test`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 25 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 23-01-01 | 01 | 1 | NET-05 | unit | `cargo test proxy_chain` | No W0 | pending |
| 23-01-02 | 01 | 1 | NET-06 | unit | `cargo test wireguard_tunnel` | No W0 | pending |
| 23-02-01 | 02 | 2 | NET-07 | unit | `cargo test packet_capture` | No W0 | pending |
| 23-02-02 | 02 | 2 | NET-08 | unit | `cargo test grpc_service` | No W0 | pending |
| 23-03-01 | 03 | 2 | NET-10 | unit | `cargo test identity_pass` | No W0 | pending |
| 23-03-02 | 03 | 2 | NET-11, NET-12 | unit | `cargo test pluggable_transport` | No W0 | pending |

*Status: pending / green / red / flaky*

---

## Wave 0 Requirements

- [ ] `src/stdlib/net.rs` — extended with ProxyChain, Tunnel, PacketCapture, gRPC types
- [ ] `src/identity_pass.rs` — new compiler pass for @identity annotation
- [ ] Tests in respective modules

*Existing test infrastructure covers framework needs. Only module creation/extension needed.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Real SOCKS5 proxy chain | NET-05 | Requires running proxy servers | Set up local SOCKS5, test multi-hop |
| Real WireGuard tunnel | NET-06 | Requires WireGuard peer | `cargo test --ignored wireguard_live` |
| Live packet capture | NET-07 | Requires Npcap/libpcap + root | `cargo test --ignored pcap_live` |
| Tor circuit creation | NET-05 | Requires Tor network access | `cargo test --ignored tor_circuit` |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 25s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
