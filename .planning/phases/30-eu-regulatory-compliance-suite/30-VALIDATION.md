---
phase: 30
slug: eu-regulatory-compliance-suite
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-03-17
---

# Phase 30 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust `#[test]` + `cargo test` |
| **Config file** | Cargo.toml (existing) |
| **Quick run command** | `cargo test --lib cra_ nis2_ dora_ -- --nocapture` |
| **Full suite command** | `RUST_MIN_STACK=8388608 cargo test 2>&1` |
| **Estimated runtime** | ~45 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo test --lib cra_ nis2_ dora_ -- --nocapture`
- **After every plan wave:** Run `RUST_MIN_STACK=8388608 cargo test 2>&1`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 60 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 30-01-01 | 01 | 1 | CRA-01 | unit | `cargo test --lib cra_sbom` | ❌ W0 | ⬜ pending |
| 30-01-02 | 01 | 1 | CRA-02 | unit | `cargo test --lib cra_vuln` | ❌ W0 | ⬜ pending |
| 30-01-03 | 01 | 1 | CRA-03 | unit | `cargo test --lib cra_class` | ❌ W0 | ⬜ pending |
| 30-01-04 | 01 | 1 | CRA-04 | unit | `cargo test --lib cra_pass` | ❌ W0 | ⬜ pending |
| 30-01-05 | 01 | 1 | CRA-05 | unit | `cargo test --lib cra_audit` | ❌ W0 | ⬜ pending |
| 30-02-01 | 02 | 1 | NIS2-01 | unit | `cargo test --lib nis2_bsi` | ❌ W0 | ⬜ pending |
| 30-02-02 | 02 | 1 | NIS2-02 | unit | `cargo test --lib nis2_warn` | ❌ W0 | ⬜ pending |
| 30-02-03 | 02 | 1 | NIS2-03 | unit | `cargo test --lib nis2_audit` | ❌ W0 | ⬜ pending |
| 30-03-01 | 03 | 2 | DORA-01 | unit | `cargo test --lib dora_incident` | ❌ W0 | ⬜ pending |
| 30-03-02 | 03 | 2 | DORA-02 | unit | `cargo test --lib dora_severity` | ❌ W0 | ⬜ pending |
| 30-03-03 | 03 | 2 | DORA-03 | unit | `cargo test --lib dora_audit` | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] Test stubs for CRA pass (E19xx error codes)
- [ ] Test stubs for NIS2 pass (E20xx/W20xx codes)
- [ ] Test stubs for DORA incident types
- [ ] Test fixtures: `tests/fixtures/cra_valid.tl`, `tests/fixtures/nis2_valid.tl`

*Existing test infrastructure (cargo test, RUST_MIN_STACK) covers framework needs.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Audit report readability | CRA-05 | Human judgment on report format | Run `tallow audit --cra` on example project, verify JSON is parseable and human-readable |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 60s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
