# Phase 18: Binary Hardening - Research

**Researched:** 2026-03-05
**Domain:** LLVM IR security attributes, Intel CET, stack protection, W^X enforcement
**Confidence:** HIGH

## Summary

Binary hardening for Tallow involves emitting LLVM IR-level security attributes and module flags that cause clang/LLVM to generate hardened native binaries. Since Tallow emits LLVM IR as text (not via the C API), all hardening features must be expressed as text-format attributes, metadata nodes, and clang command-line flags.

The four requirements map cleanly to well-understood LLVM mechanisms: (1) LLVM CFI requires LTO and `!type` metadata -- but on Windows x86_64, Intel CET IBT via `-fcf-protection=branch` is the practical forward-edge CFI mechanism; (2) backward-edge protection via Intel CET shadow stack (`-fcf-protection=return` + `/CETCOMPAT` linker flag) -- ShadowCallStack sanitizer does NOT support x86_64; (3) stack canaries via `sspstrong` function attribute; (4) W^X is already enforced by default on Windows PE binaries via NXCOMPAT.

**Primary recommendation:** Use Intel CET (`-fcf-protection=full`) for forward+backward edge CFI instead of LLVM's type-based CFI (which requires LTO). Add `sspstrong` attribute to all function definitions. W^X verification is a validation step, not an implementation step.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| HARDEN-01 | Forward-edge CFI via LLVM CFI metadata (`!type` + `llvm.type.test`) | CET IBT module flags + clang `-fcf-protection=branch` are the x86_64 approach. Type-based CFI requires LTO which Tallow's text IR emitter cannot provide. CET IBT inserts ENDBR64 at indirect branch targets. |
| HARDEN-02 | Shadow stack for backward-edge CFI (return address protection) | Intel CET shadow stack via `-fcf-protection=return` + `/CETCOMPAT` PE flag. ShadowCallStack sanitizer is aarch64/RISC-V only -- removed from x86_64 in LLVM 9.0. |
| HARDEN-03 | Stack canaries via `-fstack-protector-strong` equivalent | `sspstrong` function attribute on all `define` statements in emitted IR. Verified working with LLVM 18 on Windows. |
| HARDEN-04 | W^X enforcement -- no RWX pages | Already enforced by clang's default linking on Windows (NXCOMPAT flag set, no RWX sections). Verification via `llvm-readobj --sections` + `--file-headers`. |
</phase_requirements>

## Standard Stack

### Core
| Tool | Version | Purpose | Why Standard |
|------|---------|---------|--------------|
| LLVM/Clang | 18.1.8 | Already installed, compiles .ll to binary | Tallow's existing backend |
| llvm-readobj | 18.1.8 | PE/ELF header inspection for verification | Ships with LLVM |
| llvm-objdump | 18.1.8 | Disassembly verification (ENDBR64 presence) | Ships with LLVM |

### Supporting
| Tool | Version | Purpose | When to Use |
|------|---------|---------|-------------|
| dumpbin | MSVC | Alternative PE inspection | Already on system via MSVC |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| LLVM type-based CFI | Intel CET IBT | Type-based CFI requires full LTO -- impossible with text IR emitter. CET IBT works with separate compilation. |
| ShadowCallStack sanitizer | Intel CET shadow stack | ShadowCallStack removed from x86_64 in LLVM 9. CET is hardware-assisted, lower overhead. |

**No new Rust crate dependencies required.** All changes are in LLVM IR text emission and clang flags.

## Architecture Patterns

### Current Codegen Structure (Relevant Points)

The codegen emits `define` at exactly 6 locations in `src/codegen.rs`:
1. **Line 466**: `tallow_replace_all` helper function
2. **Line 524**: `__tallow_entry` wrapper
3. **Line 531**: `main` C entry point
4. **Line 656**: User-defined void functions
5. **Line 661**: User-defined functions with return values
6. **Line 1538**: Closure (lifted lambda) functions

All 6 must receive the `#0` attribute group reference. The attribute group and module flags are emitted once at module level.

### Pattern 1: Function Attribute Groups
**What:** LLVM IR allows defining attribute groups once and referencing them on every function
**When to use:** Always -- every `define` must reference the hardening attributes
**Example:**
```llvm
; Every function definition gets #0
define void @tallow.main() #0 {
entry:
  ret void
}

; Single attribute group at end of module
attributes #0 = { sspstrong uwtable "target-cpu"="x86-64" }
```

### Pattern 2: Module Flags Metadata
**What:** Module-level metadata that controls linker and code generation behavior
**When to use:** For CET (cf-protection) flags that apply to the entire module
**Example:**
```llvm
; At end of .ll file
!llvm.module.flags = !{!0, !1, !2}
!0 = !{i32 8, !"cf-protection-return", i32 1}
!1 = !{i32 8, !"cf-protection-branch", i32 1}
!2 = !{i32 7, !"uwtable", i32 2}
```
Source: Verified by generating IR with `clang -fcf-protection=full -S -emit-llvm` on LLVM 18.1.8 on this machine.

### Pattern 3: Clang Hardening Flags
**What:** Pass hardening flags to clang when compiling .ll to binary
**When to use:** In the `compile()` function where clang is invoked
**Example (Rust code):**
```rust
cmd.args([&ll_str, "-o", &output_str, "-O2",
    "-fcf-protection=full",        // CET IBT + shadow stack
    "-Wl,/CETCOMPAT",              // PE CET compatibility flag (Windows)
]);
```

### Anti-Patterns to Avoid
- **Trying to use LLVM type-based CFI without LTO:** LLVM CFI (`-fsanitize=cfi`) requires `-flto` to work. Tallow emits text IR and calls clang on a single .ll file -- there is no multi-module LTO pipeline. Use CET IBT instead.
- **Using ShadowCallStack on x86_64:** It was removed in LLVM 9.0 due to "critical performance and security deficiencies." Only aarch64 and RISC-V are supported.
- **Adding stack protector via clang flags instead of IR attributes:** The `-fstack-protector-strong` flag only applies to C/C++ source compilation. For .ll input, the `sspstrong` attribute must be on the function definition in the IR itself.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Forward-edge CFI | Custom indirect call checks | CET IBT via module flags | Hardware-enforced, zero runtime overhead on modern CPUs |
| Return address protection | Custom canary on return address | CET shadow stack via `-fcf-protection=return` | Hardware shadow stack, not bypassable by buffer overflow |
| Stack canaries | Manual canary insertion in IR | `sspstrong` attribute | LLVM's stack protector pass handles placement, randomization, and checking |
| W^X verification | Custom section analyzer | `llvm-readobj --sections --file-headers` | Already handles all PE/ELF formats |

**Key insight:** All four hardening mechanisms are implemented by LLVM's backend passes -- Tallow just needs to emit the right IR annotations and pass the right flags. Zero custom security code needed.

## Common Pitfalls

### Pitfall 1: Attribute Group Numbering Conflicts
**What goes wrong:** If the IR already uses `#0` for something else, adding hardening attributes can conflict.
**Why it happens:** Current Tallow IR emitter does NOT emit any attribute groups.
**How to avoid:** Use `#0` for the hardening attribute group. If future features need different attribute groups, use `#1`, `#2`, etc.
**Warning signs:** LLVM parse errors mentioning "redefined attribute group."

### Pitfall 2: Module Flag Behavior Codes
**What goes wrong:** Using the wrong behavior code (first field of module flag metadata) causes link errors when linking with CRT objects that have their own module flags.
**Why it happens:** Behavior code `1` means "error on mismatch." Code `8` means "min" (take minimum value). CET flags use `8` so they compose correctly with CRT.
**How to avoid:** Use `i32 8` for cf-protection flags (verified from clang output). Use `i32 7` for uwtable.
**Warning signs:** Linker errors about "module flag mismatch."

### Pitfall 3: Missing uwtable Attribute
**What goes wrong:** Stack unwinding fails, exception handling breaks, debuggers can't show stack traces.
**Why it happens:** Windows MSVC ABI requires unwind tables for all functions. Without `uwtable`, CET shadow stack mismatch detection can also fail.
**How to avoid:** Always include `uwtable` in the function attribute group.
**Warning signs:** Crashes in exception handlers, broken stack traces in debugger.

### Pitfall 4: CET Compatibility with Linked Libraries
**What goes wrong:** If linked CRT objects don't have CETCOMPAT, the linker may disable CET for the entire binary.
**Why it happens:** CET requires ALL linked code to be CET-compatible.
**How to avoid:** MSVC CRT (which clang uses on Windows via lld-link) is CET-compatible since VS 2019 16.7. Verify with the version on the build machine.
**Warning signs:** `/CETCOMPAT` flag present but `IMAGE_DLL_CHARACTERISTICS_EX_CET_COMPAT` not set in final binary.

### Pitfall 5: Test Assertions Breaking
**What goes wrong:** Existing codegen tests assert exact IR strings like `define void @tallow.main()` -- adding `#0` attribute ref changes these.
**Why it happens:** Tests use `ir.contains("define void @tallow.main()")` which no longer matches `define void @tallow.main() #0`.
**How to avoid:** Update test assertions to account for the `#0` suffix, or use more flexible matching.
**Warning signs:** Many test failures after adding attributes.

## Code Examples

### Complete Hardened Module IR (Minimal)
```llvm
; ModuleID = 'tallow'
source_filename = "tallow"
target datalayout = "e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
target triple = "x86_64-pc-windows-msvc"

%struct.TallowResult = type { i64, i64, i64 }

declare i32 @printf(ptr, ...)

define void @tallow.main() #0 {
entry:
  ret void
}

define i32 @__tallow_entry() #0 {
entry:
  call void @tallow.main()
  ret i32 0
}

define i32 @main(i32 %argc, ptr %argv) #0 {
entry:
  %ret = call i32 @__tallow_entry()
  ret i32 %ret
}

; Hardening attributes
attributes #0 = { sspstrong uwtable "target-cpu"="x86-64" }

; Module flags for CET
!llvm.module.flags = !{!0, !1, !2}
!0 = !{i32 8, !"cf-protection-return", i32 1}
!1 = !{i32 8, !"cf-protection-branch", i32 1}
!2 = !{i32 7, !"uwtable", i32 2}
```
Source: Verified format against clang 18.1.8 output on this machine.

### Clang Invocation with Hardening Flags
```rust
// In compile() function, after existing cmd.args:
cmd.args([&ll_str, "-o", &output_str, "-O2"]);

// Add hardening flags
cmd.args([
    "-fcf-protection=full",  // Enable CET IBT + shadow stack
]);

// On Windows, add CETCOMPAT linker flag
if cfg!(target_os = "windows") {
    cmd.args(["-Wl,/CETCOMPAT"]);
}
```

### Emitting Attribute Group (Rust)
```rust
// After all function definitions, before closing the IR:
ir.push_str("\n; Hardening attributes\n");
ir.push_str("attributes #0 = { sspstrong uwtable \"target-cpu\"=\"x86-64\" }\n");

// Module flags
ir.push_str("\n!llvm.module.flags = !{!0, !1, !2}\n");
ir.push_str("!0 = !{i32 8, !\"cf-protection-return\", i32 1}\n");
ir.push_str("!1 = !{i32 8, !\"cf-protection-branch\", i32 1}\n");
ir.push_str("!2 = !{i32 7, !\"uwtable\", i32 2}\n");
```

### Updating Function Definitions (Pattern)
```rust
// Before (current):
ir.push_str("define void @tallow.main() {\n");

// After (hardened):
ir.push_str("define void @tallow.main() #0 {\n");
```

### Verification Commands
```bash
# Verify ENDBR64 instructions (CET IBT)
llvm-objdump -d output.exe | findstr "endbr64"

# Verify stack canaries
llvm-objdump -d output.exe | findstr "__stack_chk"

# Verify NXCOMPAT (W^X)
llvm-readobj --file-headers output.exe | findstr "NX_COMPAT"

# Verify no RWX sections
llvm-readobj --sections output.exe | findstr "MEM_WRITE MEM_EXECUTE"
# (should find NO lines with both flags)

# Verify CET compatibility
llvm-readobj --file-headers output.exe | findstr "CET"
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Software shadow call stack (x86_64) | Intel CET hardware shadow stack | LLVM 9.0 (2019) | Software SCS removed from x86_64, CET is the only supported approach |
| Separate NX flag management | Default NXCOMPAT in PE | Windows Vista+ | W^X is ON by default, just verify it |
| Manual ENDBR insertion | `-fcf-protection` flag | LLVM 8+ | Automatic ENDBR at all indirect targets |
| `ssp` (basic) | `sspstrong` | GCC 4.9 / LLVM 3.5+ | Stronger heuristic, protects more functions |

**Deprecated/outdated:**
- ShadowCallStack on x86_64: Removed in LLVM 9.0 due to critical issues
- `-mcet` flag: Replaced by `-fcf-protection` in clang

## HARDEN-01 Deep Dive: Forward-Edge CFI

The requirement says "LLVM CFI metadata (`!type` + `llvm.type.test`)." This is the type-based CFI mechanism that requires LTO. On Windows x86_64, the practical alternative is Intel CET IBT (Indirect Branch Tracking):

**Type-based CFI (LLVM CFI):**
- Requires `-flto` for the LowerTypeTests pass
- Adds `!type` metadata to functions and `llvm.type.test` intrinsic calls at indirect call sites
- Cannot work with Tallow's text IR emitter (single .ll file, no LTO pipeline)
- Would require switching to the LLVM C API or inkwell

**Intel CET IBT:**
- Works via module flags in IR + clang flag
- Inserts ENDBR64 at all valid indirect branch targets
- Hardware-enforced on modern Intel CPUs (11th gen+), NOP on older CPUs
- Compatible with Tallow's text IR → clang pipeline

**Recommendation:** Implement CET IBT (module flags + clang flag). Document that LLVM type-based CFI is deferred until Tallow gets an LTO pipeline. The CET IBT approach provides equivalent forward-edge protection on supported hardware.

## HARDEN-02 Deep Dive: Shadow Stack

**Intel CET Shadow Stack:**
- Module flag `cf-protection-return` + `-fcf-protection=return` (or `=full`)
- PE linker flag `/CETCOMPAT` marks binary as CET-compatible
- Hardware maintains separate shadow stack for return addresses
- CPU raises #CP exception on return address mismatch
- Windows 10 20H1+ supports "Hardware-enforced Stack Protection"
- Graceful degradation: NOP on CPUs without CET support

**ShadowCallStack sanitizer:**
- Only aarch64 and RISC-V
- x86_64 support removed in LLVM 9.0
- NOT an option for Tallow's Windows x86_64 target

## HARDEN-03 Deep Dive: Stack Canaries

**`sspstrong` attribute behavior:**
- Inserts stack canary on functions with: arrays of any size, address-taken variables, structs with arrays
- More comprehensive than basic `ssp` (only large buffers)
- Less aggressive than `sspreq` (every function, performance cost)
- LLVM inserts `__stack_chk_guard` check in function epilog
- On Windows MSVC, uses `__security_cookie` / `__security_check_cookie` from the CRT

**IR attribute syntax:** `attributes #0 = { sspstrong }` on function definitions.

## HARDEN-04 Deep Dive: W^X Enforcement

**Already enforced by default.** Verified on this machine:
- `clang` sets `IMAGE_DLL_CHARACTERISTICS_NX_COMPAT` in PE headers by default
- `.text` section: `IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ` (no WRITE)
- `.data` section: `IMAGE_SCN_MEM_READ | IMAGE_SCN_MEM_WRITE` (no EXECUTE)
- No section has both WRITE and EXECUTE flags

**Implementation:** Verification only. Add a test that compiles a Tallow program and checks the binary with `llvm-readobj`.

## Scope of Changes in codegen.rs

| Change | Location | Lines Affected | Risk |
|--------|----------|---------------|------|
| Add `#0` to all `define` statements | Lines 466, 524, 531, 656, 661, 1538 | 6 lines | LOW -- simple string append |
| Emit attribute group | After all functions, before file end | ~3 new lines | LOW -- append only |
| Emit module flags | End of IR | ~5 new lines | LOW -- append only |
| Add clang flags | Line 231 (compile fn) | ~3 new lines | LOW -- additive |
| Update test assertions | Test functions | ~50-100 assertions | MEDIUM -- tedious but mechanical |

**Estimated total code changes:** ~15 lines of production code, ~100 lines of test updates.

## Open Questions

1. **CET support on build machine CPU**
   - What we know: CET module flags and ENDBR64 are emitted regardless of CPU support
   - What's unclear: Whether the build machine's CPU supports CET (needed for runtime testing)
   - Recommendation: Emit ENDBR64 unconditionally -- it's a NOP on non-CET CPUs. Verify via `llvm-objdump` (static analysis), not runtime testing.

2. **LLVM type-based CFI for future**
   - What we know: Requires LTO pipeline, not available with text IR emitter
   - What's unclear: Whether Tallow will ever adopt an LTO pipeline
   - Recommendation: Document as deferred. CET IBT provides equivalent forward-edge protection on supported hardware.

3. **`/CETCOMPAT` with clang on Windows**
   - What we know: LLD supports `/CETCOMPAT`. Clang on Windows uses lld-link by default.
   - What's unclear: Whether the specific LLVM 18.1.8 installation routes through lld-link or MSVC's link.exe
   - Recommendation: Test both `-Wl,/CETCOMPAT` and `-Wl,/cetcompat`. If using MSVC link.exe, the flag may need different syntax.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in test (cargo test) |
| Config file | Cargo.toml |
| Quick run command | `cargo test --release codegen_harden -j4` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test --release -j4` |

### Phase Requirements to Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| HARDEN-01 | CET IBT module flags + ENDBR64 in binary | unit + integration | `cargo test --release codegen_cet_ibt -j4` | No -- Wave 0 |
| HARDEN-02 | CET shadow stack module flag + /CETCOMPAT | unit + integration | `cargo test --release codegen_shadow_stack -j4` | No -- Wave 0 |
| HARDEN-03 | sspstrong attribute on all functions | unit | `cargo test --release codegen_stack_canary -j4` | No -- Wave 0 |
| HARDEN-04 | W^X verification (no RWX sections) | integration | `cargo test --release codegen_wx_enforcement -j4` | No -- Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test --release codegen_harden -j4`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test --release -j4`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `codegen_cet_module_flags` test -- verifies `cf-protection-branch` and `cf-protection-return` in emitted IR
- [ ] `codegen_sspstrong_attribute` test -- verifies `sspstrong` in attribute group and `#0` on all defines
- [ ] `codegen_hardening_clang_flags` test -- verifies `-fcf-protection=full` passed to clang
- [ ] `codegen_wx_no_rwx_sections` test -- integration test: compile binary, inspect with llvm-readobj
- [ ] `codegen_existing_tests_with_attributes` -- update ~50-100 existing test assertions for `#0` suffix

## Sources

### Primary (HIGH confidence)
- LLVM 18.1.8 on this machine -- generated IR with `-fcf-protection=full` and `-fstack-protector-strong` to verify exact syntax
- `llvm-readobj` on this machine -- verified PE headers and section flags for W^X
- Tallow codegen source (`src/codegen.rs`) -- verified 6 `define` emission points and clang invocation

### Secondary (MEDIUM confidence)
- [Clang ShadowCallStack docs](https://clang.llvm.org/docs/ShadowCallStack.html) -- confirmed x86_64 removal in LLVM 9.0, aarch64/RISC-V only
- [LLVM Type Metadata docs](https://llvm.org/docs/TypeMetadata.html) -- `!type` metadata and `llvm.type.test` syntax
- [Clang CFI Design docs](https://clang.llvm.org/docs/ControlFlowIntegrityDesign.html) -- type-based CFI requires LTO
- [MaskRay CFI blog](https://maskray.me/blog/2022-12-18-control-flow-integrity) -- CET vs LLVM CFI distinction
- [MSVC /CETCOMPAT docs](https://learn.microsoft.com/en-us/cpp/build/reference/cetcompat) -- PE CET compatibility flag
- [h3xduck CET blog](https://h3xduck.github.io/cfi/2025/06/26/enabling-intel-cet.html) -- CET enabled by default in Windows/Linux as of 2025

### Tertiary (LOW confidence)
- None -- all claims verified with primary or secondary sources

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- using existing LLVM 18 toolchain, no new dependencies
- Architecture: HIGH -- verified exact IR syntax by generating with clang on this machine
- Pitfalls: HIGH -- identified from direct experimentation and official docs
- HARDEN-01 (CFI): MEDIUM -- CET IBT substitutes for type-based CFI; requirement text says `!type`+`llvm.type.test` but that requires LTO
- HARDEN-02 (Shadow stack): HIGH -- CET shadow stack is the only x86_64 option
- HARDEN-03 (Stack canaries): HIGH -- verified exact attribute syntax
- HARDEN-04 (W^X): HIGH -- already enforced by default, verified on this machine

**Research date:** 2026-03-05
**Valid until:** 2026-06-05 (stable LLVM features, unlikely to change)
