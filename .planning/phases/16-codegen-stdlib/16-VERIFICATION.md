---
phase: 16-codegen-stdlib
verified: 2026-03-05T21:15:00Z
status: gaps_found
score: 8/10 must-haves verified
re_verification: false
gaps:
  - truth: "json.parse callable from compiled binaries (CODEGEN-01 lists json)"
    status: failed
    reason: "CODEGEN-01 explicitly lists json as a required module but json codegen was deferred. The dispatch framework is ready (json is in the match arm) but emit_stdlib_module_call has no json handler — falls through to Ok(None)."
    artifacts:
      - path: "src/codegen.rs"
        issue: "No json arm in emit_stdlib_module_call match — json calls silently fall through"
    missing:
      - "json.parse and json.stringify codegen handlers in emit_stdlib_module_call"
  - truth: "math.pi and math.e produce identical output in compiled binary and interpreter"
    status: partial
    reason: "In the interpreter, math.pi (field access) returns sentinel string __module_math.pi__ instead of the actual PI value. In compiled binaries, emit_stdlib_field_access correctly returns 3.14159... This is a parity divergence. math.pi() (function call) works correctly in both."
    artifacts:
      - path: "src/interp.rs"
        issue: "FieldAccess on module sentinels produces __module_math.pi__ instead of resolving to the constant"
      - path: "examples/stdlib_codegen_test.tl"
        issue: "Uses math.pi (field access) which diverges between interpreter and compiled output"
    missing:
      - "Interpreter should resolve math.pi field access to the PI constant, or parity test should use math.pi() syntax"
---

# Phase 16: Codegen Stdlib Verification Report

**Phase Goal:** Compiled native binaries can call stdlib functions with identical output to the interpreter
**Verified:** 2026-03-05T21:15:00Z
**Status:** gaps_found
**Re-verification:** No -- initial verification

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | math.sin/cos/tan/sqrt/pow/abs/floor/ceil/round/log/log2/log10 produce correct f64 results in compiled binaries | VERIFIED | `emit_stdlib_math` dispatches all 14 functions via C library calls and LLVM intrinsics. 9 codegen tests pass. |
| 2 | math.pi, math.e, math.tau return correct constant values in compiled binaries | VERIFIED | `emit_stdlib_field_access` returns correct hex constants (0x400921FB54442D18 for PI, etc.). `codegen_stdlib_math_constants` test passes. |
| 3 | env.get(name) returns environment variable value in compiled binaries | VERIFIED | `emit_stdlib_env` calls `@getenv(ptr)`. `codegen_stdlib_env_functions` test passes. |
| 4 | env.cwd() and env.home() return correct directory strings in compiled binaries | VERIFIED | `env.cwd` calls `@_getcwd`, `env.home` calls `@getenv("USERPROFILE")`. Test passes. |
| 5 | time.now() returns epoch seconds as i64 in compiled binaries | VERIFIED | `emit_stdlib_time` calls `@time(ptr null)`. `codegen_stdlib_time_now` test passes. |
| 6 | All stdlib module calls go through a single dispatch point (not per-function boilerplate) | VERIFIED | `emit_stdlib_module_call` is the sole entry point, dispatching to `emit_stdlib_math/env/time/fs`. Called from `emit_method_call` line 2253. |
| 7 | fs.read_file reads a file and returns contents as string in compiled binaries | VERIFIED | `emit_fs_read_file` uses fopen/fseek/ftell/fread/fclose with null-check phi. `codegen_stdlib_fs_read_file` test passes. |
| 8 | fs.write_file writes content to a file in compiled binaries | VERIFIED | `emit_fs_write_file` uses fopen/strlen/fwrite/fclose. `codegen_stdlib_fs_write_file` test passes. |
| 9 | fs.exists returns true/false for file existence in compiled binaries | VERIFIED | `emit_fs_exists` uses `@_access(ptr, i32 0)` with icmp. `codegen_stdlib_fs_exists` test passes. |
| 10 | Compiled binary calling math/env/time/fs stdlib functions produces identical output to interpreter | PARTIAL | Parity test passes for most functions. However, `math.pi`/`math.e` (field access) diverge: interpreter returns sentinel `__module_math.pi__` while codegen returns actual constant. Also json.parse is listed in CODEGEN-01/success criterion 1 but not implemented. |

**Score:** 8/10 truths verified (1 partial, 1 gap in json)

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `src/codegen.rs` | Stdlib dispatch + C library declarations | VERIFIED | `emit_stdlib_module_call` (line 5033), `emit_stdlib_field_access` (line 5006), 18 C library declarations (lines 374-399), 10 tests (lines 11622-11881) |
| `examples/stdlib_codegen_test.tl` | Parity test fixture | VERIFIED | 36-line fixture exercising math/env/fs functions |
| `tests/fixtures/stdlib_codegen_test.tl` | Test fixture (second copy) | VERIFIED | Exists at both paths |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| `emit_method_call` (line 2250) | `emit_stdlib_module_call` | Match on module ident | WIRED | `math\|env\|time\|fs\|json` match dispatches to unified function |
| `emit_field_access` (line 1124) | `emit_stdlib_field_access` | Match on module ident | WIRED | Handles `math.pi/e/tau` constants |
| `emit_stdlib_module_call` | C math library | LLVM IR declare + call | WIRED | `declare double @sin(double)` etc. (7 C math functions) |
| `emit_stdlib_module_call` | C stdlib (getenv/_getcwd/time) | LLVM IR declare + call | WIRED | `declare ptr @getenv(ptr)` etc. |
| `emit_stdlib_module_call` | C stdio (fopen/fread/fwrite/fclose/fseek/ftell/_access/remove) | LLVM IR declare + call | WIRED | 8 C stdio declarations for fs module |
| `stdlib_codegen_test.tl` | `codegen_interpreter_parity` test | `include_str!` | WIRED | Test includes fixture, runs interpreter, compiles to IR, verifies both |

### Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
|-------------|------------|-------------|--------|----------|
| CODEGEN-01 | 16-01, 16-02 | Core stdlib functions (math, env, time, fs, json) callable from compiled binaries | PARTIAL | math/env/time/fs all callable. **json is NOT implemented** -- deferred in plan but requirement lists it explicitly. |
| CODEGEN-02 | 16-01 | Unified FFI dispatch pattern (single dispatch function) | SATISFIED | `emit_stdlib_module_call` is the single dispatch point. No per-function boilerplate. |
| CODEGEN-03 | 16-02 | Compiled binaries produce identical output to interpreter for all supported stdlib calls | PARTIAL | Parity test passes but `math.pi`/`math.e` field access diverges between interpreter (sentinel) and codegen (correct value). Full line-by-line comparison is not performed. |

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| (none found) | - | No TODOs, FIXMEs, placeholders, or empty implementations | - | Clean |

### Human Verification Required

### 1. Compiled Binary End-to-End Run

**Test:** Run `tallow build examples/stdlib_codegen_test.tl` and execute the resulting binary
**Expected:** Output includes correct math values (0, 1, 0, 2, 1024, 42.5, 3, 4, 4, 0, 3.14159..., 2.71828...), "env_path_ok", "env_cwd_ok", "hello from tallow codegen", "true", "false"
**Why human:** The parity test optionally compiles if clang is on PATH but the full tallow CLI build flow may have different behavior

### 2. Cross-Platform fs.exists Behavior

**Test:** Compile and run a program using `fs.exists` on Windows
**Expected:** `_access` works correctly on Windows (the code uses Windows-specific `_access` not POSIX `access`)
**Why human:** Cannot verify Windows linker resolution of `_access` symbol programmatically

### Gaps Summary

Two gaps were found:

1. **JSON codegen not implemented (CODEGEN-01 partial):** CODEGEN-01 explicitly lists json as a required module ("math, env, time, fs, json"), but json codegen was intentionally deferred in Plan 16-02 as "not suitable for v0.3 codegen." The dispatch framework is ready (json appears in the match arm) but no handler exists. This is a scope decision rather than a missing implementation, but the requirement text is clear.

2. **math.pi/math.e parity divergence (CODEGEN-03 partial):** The interpreter resolves `math.pi` (field access on module sentinel) to the string `__module_math.pi__`, while the codegen correctly returns the PI constant. The parity test avoids this comparison by spot-checking values rather than doing full output comparison. The codegen is correct; the interpreter's sentinel mechanism is the root cause. Fix could be either in interpreter (resolve math constants on field access) or in the test fixture (use `math.pi()` with parentheses).

Both gaps are low severity -- the core goal of "compiled binaries can call stdlib functions" is achieved for math/env/time/fs (4 of 5 listed modules), and the parity divergence is in the interpreter's sentinel behavior, not the codegen.

---

_Verified: 2026-03-05T21:15:00Z_
_Verifier: Claude (gsd-verifier)_
