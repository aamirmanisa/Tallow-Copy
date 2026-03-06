---
phase: 18
slug: binary-hardening
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-03-05
---

# Phase 18 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in test (cargo test) |
| **Config file** | Cargo.toml |
| **Quick run command** | `cargo test --release codegen_harden -j4` |
| **Full suite command** | `RUST_MIN_STACK=8388608 cargo test --release -j4` |
| **Estimated runtime** | ~15 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo test --release codegen_harden -j4`
- **After every plan wave:** Run `RUST_MIN_STACK=8388608 cargo test --release -j4`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 15 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|-----------|-------------------|-------------|--------|
| 18-01-01 | 01 | 1 | HARDEN-01 | unit+integration | `cargo test --release codegen_cet_ibt -j4` | ❌ W0 | ⬜ pending |
| 18-01-02 | 01 | 1 | HARDEN-02 | unit+integration | `cargo test --release codegen_shadow_stack -j4` | ❌ W0 | ⬜ pending |
| 18-01-03 | 01 | 1 | HARDEN-03 | unit | `cargo test --release codegen_stack_canary -j4` | ❌ W0 | ⬜ pending |
| 18-02-01 | 02 | 1 | HARDEN-04 | integration | `cargo test --release codegen_wx_enforcement -j4` | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `codegen_cet_module_flags` test — verifies `cf-protection-branch` and `cf-protection-return` in emitted IR
- [ ] `codegen_sspstrong_attribute` test — verifies `sspstrong` in attribute group and `#0` on all defines
- [ ] `codegen_hardening_clang_flags` test — verifies `-fcf-protection=full` passed to clang
- [ ] `codegen_wx_no_rwx_sections` test — integration test: compile binary, inspect with llvm-readobj
- [ ] `codegen_existing_tests_with_attributes` — update ~50-100 existing test assertions for `#0` suffix

*Existing infrastructure covers framework needs. Only test stubs need creation.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| ENDBR64 in binary | HARDEN-01 | Requires disassembly inspection | `llvm-objdump -d output.exe \| grep endbr64` |
| CET flag in PE header | HARDEN-02 | Requires PE header analysis | `llvm-readobj --file-headers output.exe \| grep CET` |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 15s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
