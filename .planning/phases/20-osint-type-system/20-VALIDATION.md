---
phase: 20
slug: osint-type-system
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-03-06
---

# Phase 20 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in (`#[test]`) + integration tests |
| **Config file** | Cargo.toml `[dev-dependencies]` |
| **Quick run command** | `cargo test osint -- --test-threads=1` |
| **Full suite command** | `RUST_MIN_STACK=8388608 cargo test` |
| **Estimated runtime** | ~20 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo test osint -- --test-threads=1`
- **After every plan wave:** Run `RUST_MIN_STACK=8388608 cargo test`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 20 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 20-01-01 | 01 | 1 | OSINT-01 | unit | `cargo test stdlib_osint::test_target_constructors` | ❌ W0 | ⬜ pending |
| 20-02-01 | 02 | 2 | OSINT-02 | unit | `cargo test stdlib_osint::test_subdomain_enum` | ❌ W0 | ⬜ pending |
| 20-02-02 | 02 | 2 | OSINT-03 | unit | `cargo test stdlib_osint::test_techstack_detect` | ❌ W0 | ⬜ pending |
| 20-03-01 | 03 | 2 | OSINT-04 | unit | `cargo test stdlib_osint::test_domain_intel` | ❌ W0 | ⬜ pending |
| 20-03-02 | 03 | 2 | OSINT-05 | unit | `cargo test stdlib_osint::test_email_intel` | ❌ W0 | ⬜ pending |
| 20-03-03 | 03 | 2 | OSINT-06 | unit | `cargo test stdlib_osint::test_document_meta` | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `src/stdlib/osint.rs` — new module (does not exist yet)
- [ ] `stdlib/osint.nx` — API stub file for documentation
- [ ] Cargo.toml — add whois-rust, lopdf, kamadak-exif dependencies

*Existing test infrastructure covers framework needs. Only module creation needed.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Real WHOIS query | OSINT-04 | Rate-limited external service | `cargo test --ignored whois_live` |
| Real crt.sh query | OSINT-02 | Requires internet | `cargo test --ignored ct_log_live` |
| HIBP breach check | OSINT-05 | External API | `cargo test --ignored hibp_live` |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 20s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
