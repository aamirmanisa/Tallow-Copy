---
phase: 25
slug: security-compiler-passes
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-03-07
---

# Phase 25 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in (`#[test]`) + integration tests |
| **Config file** | Cargo.toml `[dev-dependencies]` |
| **Quick run command** | `cargo test secpass -- --test-threads=1` |
| **Full suite command** | `RUST_MIN_STACK=8388608 cargo test` |
| **Estimated runtime** | ~25 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo test secpass -- --test-threads=1`
- **After every plan wave:** Run `RUST_MIN_STACK=8388608 cargo test`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 25 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 25-01-01 | 01 | 1 | SECPASS-01 | unit | `cargo test constant_time` | No W0 | pending |
| 25-01-02 | 01 | 1 | SECPASS-01 | integration | `cargo test ct_pass` | No W0 | pending |
| 25-02-01 | 02 | 1 | SECPASS-02 | unit | `cargo test contract_pass` | No W0 | pending |
| 25-02-02 | 02 | 1 | SECPASS-03 | unit | `cargo test property_test` | No W0 | pending |
| 25-03-01 | 03 | 2 | PRIVX-03 | unit | `cargo test k_anonymity` | No W0 | pending |
| 25-03-02 | 03 | 2 | PRIVX-04 | unit | `cargo test synthetic_data` | No W0 | pending |
| 25-03-03 | 03 | 2 | PRIVX-06 | unit | `cargo test ai_act` | No W0 | pending |

*Status: pending / green / red / flaky*

---

## Wave 0 Requirements

- [ ] `src/ct_pass.rs` — Constant-time verification compiler pass
- [ ] `src/contract_pass.rs` — Contract programming (@requires/@ensures/@invariant)
- [ ] `src/stdlib/privacy.rs` or extension to existing privacy modules — k-anonymity + synthetic data
- [ ] Tests in respective modules

*Existing test infrastructure covers framework needs. Only module creation needed.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Real constant-time on hardware | SECPASS-01 | Requires timing measurement on specific CPU | Run crypto function 10K times, measure variance |
| Property test randomness quality | SECPASS-03 | Statistical verification of random generators | Visual inspection of generated test values distribution |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 25s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
