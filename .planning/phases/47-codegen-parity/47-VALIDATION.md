---
phase: 47
slug: codegen-parity
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-03-06
---

# Phase 47 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in (`#[test]`) + integration tests |
| **Config file** | Cargo.toml `[dev-dependencies]` |
| **Quick run command** | `cargo test codegen -- --test-threads=1` |
| **Full suite command** | `RUST_MIN_STACK=8388608 cargo test` |
| **Estimated runtime** | ~45 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo test codegen -- --test-threads=1`
- **After every plan wave:** Run `RUST_MIN_STACK=8388608 cargo test`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 45 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 47-01-01 | 01 | 1 | CGEN-02 | unit | `cargo test codegen_string_methods` | No W0 | pending |
| 47-01-02 | 01 | 1 | CGEN-08 | unit | `cargo test codegen_result_option` | No W0 | pending |
| 47-01-03 | 01 | 1 | CGEN-03 | unit | `cargo test codegen_array_methods` | No W0 | pending |
| 47-02-01 | 02 | 1 | CGEN-04 | unit | `cargo test codegen_enum_data` | No W0 | pending |
| 47-02-02 | 02 | 1 | CGEN-03 | unit | `cargo test codegen_map_methods` | No W0 | pending |
| 47-02-03 | 02 | 1 | CGEN-04 | unit | `cargo test codegen_range_type` | No W0 | pending |
| 47-03-01 | 03 | 2 | CGEN-05 | integration | `cargo test codegen_import` | No W0 | pending |
| 47-03-02 | 03 | 2 | CGEN-06 | integration | `cargo test codegen_stdlib_tier1` | No W0 | pending |
| 47-04-01 | 04 | 2 | CGEN-07 | integration | `cargo test codegen_stdlib_tier2` | No W0 | pending |
| 47-04-02 | 04 | 2 | CGEN-01..08 | integration | `cargo test codegen_parity` | No W0 | pending |

*Status: pending / green / red / flaky*

---

## Wave 0 Requirements

- [ ] Tests in `src/codegen.rs` — test stubs for string/array/map/result method codegen
- [ ] Test fixtures in `tests/fixtures/` — .tl files exercising each method category

*Existing test infrastructure covers framework needs. Only test case creation needed.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Compiled binary output matches interpreter | CGEN-01..08 | Requires running both modes and diffing | `tallow run test.tl > interp.txt && tallow build test.tl && ./test > codegen.txt && diff interp.txt codegen.txt` |
| Multi-file compiled binary links correctly | CGEN-05 | Requires actual .tl file dependency tree | Build examples/multifile/ via codegen, verify output |
| Stdlib FFI works on clean system | CGEN-06, CGEN-07 | Requires system without dev libraries | Test on minimal Windows/Linux install |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [x] Feedback latency < 45s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
