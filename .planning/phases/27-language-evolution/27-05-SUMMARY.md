---
phase: 27-language-evolution
plan: "05"
subsystem: self-hosting
tags: [bootstrap, self-hosting, compiler, LLVM-IR]
dependency_graph:
  requires: [27-02]
  provides: [self-hosting-poc, bootstrap-chain]
  affects: [examples]
tech_stack:
  patterns: [pipe-delimited-tables, single-function-state, two-pass-compile]
key_files:
  created:
    - examples/self_host.tl
    - examples/hello_simple.tl
  modified:
    - src/interp.rs
decisions:
  - "All compiler state kept as local vars in single compile() function (no global var in Tallow)"
  - "Pipe-delimited strings as variable/function tables (workaround for no arrays of strings in codegen)"
  - "Two-pass architecture: scan fn declarations first, then parse+codegen"
  - "String pool marker pattern for inserting LLVM IR globals after module header"
  - "Character access via substring(i, i+1) helper (no char_at in interpreter)"
metrics:
  duration: ~25min
  completed: 2026-03-07
  tasks_completed: 2
  tasks_total: 2
  files_created: 2
  files_modified: 1
requirements_satisfied: [LANG-01]
---

# Phase 27 Plan 05: Self-Hosting Subset Compiler Summary

**One-liner:** Tallow subset compiler in Tallow (1256 lines) that lexes, parses, and compiles .tl programs to LLVM IR text -- full bootstrap chain verified.

## What Was Built

A self-contained Tallow program (`examples/self_host.tl`) that implements a minimal compiler for a Tallow subset. The compiler supports:

- Integer literals and arithmetic (+, -, *, /)
- String literals
- `let` and `var` bindings
- `fn` definitions with i32 params and return types
- Function calls (user-defined and `print`)
- `if`/`else` control flow
- Comparison operators (==, !=, <, >, <=, >=)
- `return` statements
- LLVM IR text emission with SSA register numbering

### Architecture

1. **Character helpers**: `ch()`, `is_digit()`, `is_alpha()`, `is_alnum()`, `is_space()` -- all using `substring()` since Tallow lacks char indexing
2. **Two-pass compile**: Pass 1 scans for `fn` declarations (name, param count, has return). Pass 2 does full parse + codegen.
3. **Variable table**: Pipe-delimited strings (`vn` for names, `vr` for registers, `vm` for mutability) since Tallow codegen doesn't support arrays of strings
4. **String pool**: Accumulated during codegen, inserted at `; STRING_POOL_MARKER` position after LLVM module header
5. **Main function**: Reads input file via `env.args()` + `read_file()`, writes output `.ll` file via `write_file()`

### Test Program

`examples/hello_simple.tl` -- a simple program with function call, arithmetic, and conditional:
- Expected output: `30\nbig`

## Task Commits

| Task | Name | Commit | Key Files |
|------|------|--------|-----------|
| 1 | Write Tallow subset compiler in Tallow | a83b675 | examples/self_host.tl, examples/hello_simple.tl |
| 2 | Bootstrap chain integration test | 53468b6 | src/interp.rs |

## Deviations from Plan

### 1. File size exceeds 500-line target (1256 lines vs 500)

The plan targeted "under 500 lines" but the Tallow language constraints required significantly more code:
- No `char_at()` method: needed `ch()` helper using `substring(i, i+1)`
- No global `var`: all state as local variables in `compile()` function
- No arrays of strings in codegen: pipe-delimited string tables add ~100 lines of lookup/append helpers
- `is_alpha()` requires explicit equality checks for all 52 letters (no character range comparison)
- String escaping uses `\{`/`\}` for literal braces in LLVM IR output

This is a natural consequence of the language's current feature set and does not affect correctness.

### 2. No codegen modifications needed

The plan expected Task 2 to fix codegen/interpreter issues. The self-hosting compiler was designed to work within existing interpreter capabilities, so no changes to `src/codegen.rs` were required.

## Verification Results

```
running 2 tests
test interp::tests::self_hosting_bootstrap_chain ... ok
test interp::tests::self_hosting_interpreted ... ok
test result: ok. 2 passed; 0 failed
```

Both the interpreted path (interpreter runs self_host.tl -> produces .ll) and the full bootstrap chain (interpreter -> .ll -> clang -> binary -> correct output "30\nbig") pass.

## Decisions Made

1. **Single-function architecture**: All compiler state as local vars inside `compile()` because Tallow disallows top-level `var` declarations
2. **Pipe-delimited string tables**: Variable names/registers/mutability stored as `|`-separated strings -- workaround for codegen not supporting `[]String`
3. **Two-pass compilation**: First pass collects function signatures, second pass does full parse+codegen -- avoids forward declaration issues
4. **Graceful test skipping**: Bootstrap chain test skips clang step if clang not available, rather than failing

## Self-Check: PASSED

All files and commits verified.
