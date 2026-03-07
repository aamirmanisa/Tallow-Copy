---
phase: 29
slug: core-cryptography-suite
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-03-07
---

# Phase 29 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in (`#[test]`) + integration tests |
| **Config file** | Cargo.toml `[dev-dependencies]` |
| **Quick run command** | `cargo test --lib stdlib::crypto -- --test-threads=1` |
| **Full suite command** | `RUST_MIN_STACK=8388608 cargo test` |
| **Estimated runtime** | ~60 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo test --lib stdlib::crypto -- --test-threads=1`
- **After every plan wave:** Run `RUST_MIN_STACK=8388608 cargo test`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 60 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 29-01-01 | 01 | 1 | PQC-01 | unit | `cargo test slhdsa` | No W0 | pending |
| 29-01-02 | 01 | 1 | PQC-02 | unit | `cargo test falcon` | No W0 | pending |
| 29-01-03 | 01 | 1 | PQC-03 | unit | `cargo test frodo` | No W0 | pending |
| 29-01-04 | 01 | 1 | PQC-04 | unit | `cargo test mceliece` | No W0 | pending |
| 29-01-05 | 01 | 1 | PQC-05 | unit | `cargo test hybrid_ke` | No W0 | pending |
| 29-02-01 | 02 | 1 | SYM-01 | unit | `cargo test gcm_siv` | No W0 | pending |
| 29-02-02 | 02 | 1 | SYM-02 | unit | `cargo test aegis` | No W0 | pending |
| 29-02-03 | 02 | 1 | SYM-03 | unit | `cargo test xchacha20` | No W0 | pending |
| 29-02-04 | 02 | 1 | SYM-04 | unit | `cargo test kmac` | No W0 | pending |
| 29-02-05 | 02 | 1 | SYM-05 | unit | `cargo test siphash` | No W0 | pending |
| 29-02-06 | 02 | 1 | SYM-06 | unit | `cargo test poly1305_mac` | No W0 | pending |
| 29-03-01 | 03 | 2 | KINF-01 | unit | `cargo test hsm` | No W0 | pending |
| 29-03-02 | 03 | 2 | KINF-02 | unit | `cargo test key_wrap` | No W0 | pending |
| 29-03-03 | 03 | 2 | KINF-03 | unit | `cargo test hkdf` | No W0 | pending |
| 29-03-04 | 03 | 2 | KINF-04 | unit | `cargo test cert_generate` | No W0 | pending |
| 29-03-05 | 03 | 2 | KINF-05 | unit | `cargo test paseto` | No W0 | pending |

*Status: pending / green / red / flaky*

---

## Wave 0 Requirements

- All 16 test functions are new (added as part of implementation in crypto.rs mod tests)
- No framework gaps -- existing test infrastructure in crypto.rs mod tests is the pattern
- No new test files needed -- all tests go in `src/stdlib/crypto.rs` `#[cfg(test)] mod tests`

*Existing infrastructure covers all phase requirements.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| AEGIS >2x throughput vs AES-GCM | SYM-02 | Requires benchmarking on AES-NI hardware | `cargo bench` with criterion or manual timing comparison |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 60s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
