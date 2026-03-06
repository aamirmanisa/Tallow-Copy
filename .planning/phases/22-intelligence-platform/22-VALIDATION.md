---
phase: 22
slug: intelligence-platform
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-03-06
---

# Phase 22 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in (`#[test]`) + integration tests |
| **Config file** | Cargo.toml `[dev-dependencies]` |
| **Quick run command** | `cargo test intel -- --test-threads=1` |
| **Full suite command** | `RUST_MIN_STACK=8388608 cargo test` |
| **Estimated runtime** | ~20 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo test intel -- --test-threads=1`
- **After every plan wave:** Run `RUST_MIN_STACK=8388608 cargo test`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 20 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 22-01-01 | 01 | 1 | OSINT-07 | unit | `cargo test intel_graph` | No W0 | pending |
| 22-01-02 | 01 | 1 | OSINT-07 | unit | `cargo test stix_export` | No W0 | pending |
| 22-02-01 | 02 | 1 | OSINT-08 | unit | `cargo test ioc_enrich` | No W0 | pending |
| 22-02-02 | 02 | 1 | OSINT-09 | unit | `cargo test web_archive` | No W0 | pending |
| 22-03-01 | 03 | 2 | OSINT-10 | unit | `cargo test scanner` | No W0 | pending |
| 22-03-02 | 03 | 2 | OSINT-11 | unit | `cargo test scan_db` | No W0 | pending |
| 22-03-03 | 03 | 2 | OSINT-12 | unit | `cargo test opsec_pass` | No W0 | pending |
| 22-03-04 | 03 | 2 | OSINT-13 | unit | `cargo test intel_report` | No W0 | pending |

*Status: pending / green / red / flaky*

---

## Wave 0 Requirements

- [ ] `src/stdlib/intel.rs` — new intelligence module
- [ ] `src/opsec_pass.rs` — new compiler pass for OPSEC profiles
- [ ] Tests in respective modules

*Existing test infrastructure covers framework needs. Only module creation needed.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Real VirusTotal API query | OSINT-08 | Requires API key | `cargo test --ignored vt_live_enrich` |
| Real port scan | OSINT-10 | Requires authorized target | `cargo test --ignored scan_live` |
| Wayback Machine query | OSINT-09 | Requires internet | `cargo test --ignored wayback_live` |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 20s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
