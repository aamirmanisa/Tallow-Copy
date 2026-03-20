---
phase: 27
slug: language-evolution
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-03-07
---

# Phase 27 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in (`#[test]`) + integration tests |
| **Config file** | Cargo.toml `[dev-dependencies]` |
| **Quick run command** | `cargo test lang_evo -- --test-threads=1` |
| **Full suite command** | `RUST_MIN_STACK=8388608 cargo test` |
| **Estimated runtime** | ~30 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo test lang_evo -- --test-threads=1`
- **After every plan wave:** Run `RUST_MIN_STACK=8388608 cargo test`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 30 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 27-01-01 | 01 | 1 | LANG-05 | unit | `cargo test async_codegen` | No W0 | pending |
| 27-01-02 | 01 | 1 | LANG-05 | integration | `cargo test async_runtime` | No W0 | pending |
| 27-02-01 | 02 | 1 | LANG-07 | unit | `cargo test trait_parse trait_ast` | No W0 | pending |
| 27-02-02 | 02 | 1 | LANG-06, LANG-07 | unit | `cargo test trait_system trait_dispatch` | No W0 | pending |
| 27-02-03 | 02 | 1 | LANG-06 | unit | `cargo test monomorphize generic_codegen` | No W0 | pending |
| 27-03-01 | 03 | 1 | LANG-08 | unit | `cargo test test_framework` | No W0 | pending |
| 27-03-02 | 03 | 1 | LANG-08 | integration | `cargo test test_coverage` | No W0 | pending |
| 27-04-01 | 04 | 1 | LANG-02 | unit | `cargo test target_config cross_compile wasm_target macos_target` | No W0 | pending |
| 27-04-02 | 04 | 1 | LANG-03, LANG-04 | unit | `cargo test cli_target` | No W0 | pending |
| 27-05-01 | 05 | 2 | LANG-01 | integration | `cargo test self_hosting` | No W0 | pending |
| 27-05-02 | 05 | 2 | LANG-01 | integration | `cargo test self_hosting` | No W0 | pending |

*Status: pending / green / red / flaky*

---

## Wave 0 Requirements

- [ ] `src/async_runtime.rs` — Async runtime FFI bridge for compiled Tallow code
- [ ] `src/monomorphize.rs` — Monomorphization pass for generics codegen
- [ ] `src/trait_system.rs` or AST extensions — Trait declarations and impl dispatch
- [ ] Tests in respective modules

*Existing test infrastructure covers framework needs. Only module creation needed.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Real io_uring async on Linux | LANG-05 | Requires Linux 5.1+ kernel | Run async test program on Linux, verify concurrent I/O |
| Cross-compiled binary runs on ARM64 | LANG-02 | Requires ARM64 hardware/emulator | Build with --target arm64-linux, run under qemu-aarch64 |
| WASM binary runs in wasmtime | LANG-03 | Requires wasi-sdk + wasmtime | Build --target wasm, run `wasmtime output.wasm` |
| macOS binary compilation | LANG-04 | Requires macOS build environment | Build on macOS, verify Mach-O binary |
| Self-hosting proof | LANG-01 | Requires full compiler pipeline | Compile subset compiler with itself |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 30s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
