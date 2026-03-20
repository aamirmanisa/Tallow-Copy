---
phase: 26
slug: stdlib-package-evolution
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-03-07
---

# Phase 26 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in (`#[test]`) + integration tests |
| **Config file** | Cargo.toml `[dev-dependencies]` |
| **Quick run command** | `cargo test stdlib_ext -- --test-threads=1` |
| **Full suite command** | `RUST_MIN_STACK=8388608 cargo test` |
| **Estimated runtime** | ~25 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo test stdlib_ext -- --test-threads=1`
- **After every plan wave:** Run `RUST_MIN_STACK=8388608 cargo test`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 25 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 26-01-01 | 01 | 1 | PKGX-01 | unit | `cargo test workspace` | No W0 | pending |
| 26-01-02 | 01 | 1 | PKGX-02 | unit | `cargo test registry_server` | No W0 | pending |
| 26-02-01 | 02 | 1 | PKGX-03 | unit | `cargo test legal_prop` | No W0 | pending |
| 26-02-02 | 02 | 1 | PKGX-04 | unit | `cargo test interface_file` | No W0 | pending |
| 26-02-03 | 02 | 1 | PKGX-05 | unit | `cargo test script_runner` | No W0 | pending |
| 26-03-01 | 03 | 2 | STDX-01 | unit | `cargo test fs_watch` | No W0 | pending |
| 26-03-02 | 03 | 2 | STDX-02 | unit | `cargo test io_uring` | No W0 | pending |
| 26-03-03 | 03 | 2 | STDX-03 | unit | `cargo test html_parse` | No W0 | pending |
| 26-03-04 | 03 | 2 | STDX-04 | unit | `cargo test ml_dsa` | No W0 | pending |
| 26-03-05 | 03 | 2 | STDX-05 | unit | `cargo test net_listen` | No W0 | pending |

*Status: pending / green / red / flaky*

---

## Wave 0 Requirements

- [ ] `src/pkg/workspace.rs` — Workspace support for monorepo layout
- [ ] `src/pkg/registry_server.rs` — Hosted registry HTTP server
- [ ] `src/legal_propagation.rs` — Transitive @legal composition
- [ ] `src/stdlib/html.rs` — HTML parsing with CSS selectors
- [ ] Tests in respective modules

*Existing test infrastructure covers framework needs. Only module creation needed.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Real io_uring on Linux | STDX-02 | Requires Linux 5.1+ kernel | `cargo test --ignored io_uring_live` on Linux |
| Registry publish/download | PKGX-02 | Requires running HTTP server | Start registry, run `tallow publish` + `tallow add` |
| fs.watch event delivery | STDX-01 | Requires filesystem timing | Create/modify files, verify callbacks fire |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 25s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
