---
phase: 21
slug: privacy-consent
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-03-06
---

# Phase 21 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in (`#[test]`) + integration tests |
| **Config file** | Cargo.toml `[dev-dependencies]` |
| **Quick run command** | `cargo test privacy_consent -- --test-threads=1` |
| **Full suite command** | `RUST_MIN_STACK=8388608 cargo test` |
| **Estimated runtime** | ~20 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo test privacy_consent -- --test-threads=1`
- **After every plan wave:** Run `RUST_MIN_STACK=8388608 cargo test`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 20 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 21-01-01 | 01 | 1 | PRIV-01 | unit | `cargo test epsilon_annotation` | ❌ W0 | ⬜ pending |
| 21-01-02 | 01 | 1 | PRIV-02 | unit | `cargo test noise_primitives` | ❌ W0 | ⬜ pending |
| 21-01-03 | 01 | 1 | PRIV-03 | unit | `cargo test dp_budget_pass` | ❌ W0 | ⬜ pending |
| 21-02-01 | 02 | 2 | PRIV-05 | unit | `cargo test consent_type` | ❌ W0 | ⬜ pending |
| 21-02-02 | 02 | 2 | PRIVX-01 | unit | `cargo test jurisdiction_enforcement` | ❌ W0 | ⬜ pending |
| 21-03-01 | 03 | 2 | PRIVX-02 | unit | `cargo test erasable_tracking` | ❌ W0 | ⬜ pending |
| 21-03-02 | 03 | 2 | PRIVX-05 | unit+integration | `cargo test pia_generation` | ❌ W0 | ⬜ pending |
| 21-03-03 | 03 | 2 | PRIV-04 | unit | `cargo test purpose_annotation` | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `src/privacy_consent.rs` — new compiler pass for DP budget, jurisdiction, erasability
- [ ] `src/stdlib/privacy.rs` — new stdlib module for noise primitives, consent ops, purge
- [ ] Tests in respective modules

*Existing test infrastructure covers framework needs. Only module creation needed.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| PIA report format | PRIVX-05 | Requires human review of generated document quality | Run `tallow pia` on test project, review output structure |
| Consent withdrawal cascade | PRIV-05 | Complex runtime propagation | Create multi-level consent chain, withdraw root, verify all derived values invalidated |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 20s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
