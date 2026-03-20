---
phase: 28
slug: research-security
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-03-07
---

# Phase 28 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in (`#[test]`) + integration tests |
| **Config file** | Cargo.toml `[dev-dependencies]` |
| **Quick run command** | `cargo test zk_pass enclave_pass hw_safety he_type mpc_pass mesh -- --test-threads=1` |
| **Full suite command** | `RUST_MIN_STACK=8388608 cargo test` |
| **Estimated runtime** | ~60 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo test <phase_module> -- --test-threads=1`
- **After every plan wave:** Run `RUST_MIN_STACK=8388608 cargo test`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 60 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 28-01-01 | 01 | 1 | ADVSEC-01 | unit | `cargo test zk_pass` | No W0 | pending |
| 28-01-02 | 01 | 1 | ADVSEC-01 | unit | `cargo test zk_circuit` | No W0 | pending |
| 28-02-01 | 02 | 1 | ADVSEC-02 | unit | `cargo test enclave_pass` | No W0 | pending |
| 28-02-02 | 02 | 1 | ADVSEC-03 | unit | `cargo test hw_safety` | No W0 | pending |
| 28-03-01 | 03 | 2 | PRIVX-07 | unit | `cargo test he_type` | No W0 | pending |
| 28-03-02 | 03 | 2 | PRIVX-08 | unit | `cargo test mpc_pass` | No W0 | pending |
| 28-04-01 | 04 | 2 | NET-13 | unit | `cargo test mesh` | No W0 | pending |

*Status: pending / green / red / flaky*

---

## Wave 0 Requirements

- [ ] Tests in `src/zk_pass.rs`, `src/enclave_pass.rs`, `src/hw_safety_pass.rs` — test stubs for new compiler passes
- [ ] Tests in `src/typeck.rs` — `encrypted<T>` type recognition tests
- [ ] Tests in `src/stdlib/mesh.rs` — MeshNode method dispatch tests

*Existing test infrastructure covers framework needs. Only test case creation needed.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| ZK proof generation produces verifiable output | ADVSEC-01 | Requires interpreter execution of ZK-annotated function | `tallow run tests/fixtures/zk_test.tl` |
| MeshNode gossip propagation | NET-13 | Requires multi-node simulation | `tallow run tests/fixtures/mesh_test.tl` |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 60s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
