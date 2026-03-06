---
phase: 24
slug: supply-chain-audit
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-03-06
---

# Phase 24 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in (`#[test]`) + integration tests |
| **Config file** | Cargo.toml `[dev-dependencies]` |
| **Quick run command** | `cargo test supply_chain -- --test-threads=1` |
| **Full suite command** | `RUST_MIN_STACK=8388608 cargo test` |
| **Estimated runtime** | ~25 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo test supply_chain -- --test-threads=1`
- **After every plan wave:** Run `RUST_MIN_STACK=8388608 cargo test`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 25 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 24-01-01 | 01 | 1 | HARDEN-05 | unit | `cargo test sbom` | No W0 | pending |
| 24-01-02 | 01 | 1 | HARDEN-06 | unit | `cargo test reproducible` | No W0 | pending |
| 24-02-01 | 02 | 2 | HARDEN-07 | unit | `cargo test signing` | No W0 | pending |
| 24-02-02 | 02 | 2 | HARDEN-07 | unit | `cargo test sandbox` | No W0 | pending |
| 24-03-01 | 03 | 2 | AUDIT-01, AUDIT-02 | unit | `cargo test merkle_audit` | No W0 | pending |
| 24-03-02 | 03 | 2 | AUDIT-03 | unit | `cargo test provenance` | No W0 | pending |

*Status: pending / green / red / flaky*

---

## Wave 0 Requirements

- [ ] `src/supply_chain.rs` — SBOM generation, reproducible build checks, package signing
- [ ] `src/sandbox_pass.rs` — @sandbox compiler pass
- [ ] `src/audit_log.rs` — Merkle tree audit logs, provenance tracking
- [ ] Tests in respective modules

*Existing test infrastructure covers framework needs. Only module creation needed.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Byte-identical rebuild | HARDEN-06 | Requires two separate build invocations | Build twice, compare SHA256 of output binaries |
| seccomp syscall restriction | HARDEN-07 | Requires Linux with seccomp support | Run sandboxed function, verify blocked syscall fails |
| Sigstore signature verification | HARDEN-07 | Requires cosign tool installed | `cosign verify` on published package |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 25s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
