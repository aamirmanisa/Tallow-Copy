---
phase: 27-language-evolution
plan: 01
subsystem: codegen
tags: [async, await, ffi, llvm-ir, runtime-bridge]

requires:
  - phase: 16-codegen-stdlib
    provides: LLVM IR codegen infrastructure + clang compilation pipeline
provides:
  - Async fn codegen via FFI runtime bridge (tallow_async_spawn/await)
  - Stub async runtime for synchronous execution
  - has_async flag for conditional async plumbing
affects: [27-02 (generics codegen), future io_uring/IOCP runtime]

tech-stack:
  added: []
  patterns: [FFI runtime bridge for async, stub-first approach for incremental async support]

key-files:
  created: []
  modified: [src/codegen.rs, src/interp.rs]

key-decisions:
  - "FFI runtime bridge instead of LLVM coroutine intrinsics -- avoids complexity, enables real async via Rust crate later"
  - "Stub runtime executes synchronously (spawn calls fn directly, await returns result) -- correct sequential behavior"
  - "has_async flag + async_functions set scanned from AST before emit phase"
  - "Async wrapper returns ptr (future handle), body function keeps original return type"

patterns-established:
  - "Async body/wrapper split: async fn emits .body (real code) + wrapper (spawn call)"
  - "Conditional FFI: async declarations only emitted when has_async is true"
  - "Stub .c file auto-generated and passed to clang alongside .ll"

requirements-completed: [LANG-05]

duration: 47min
completed: 2026-03-07
---

# Phase 27 Plan 01: Async/Await Codegen Summary

**Async fn compiles to LLVM IR via FFI runtime bridge (tallow_async_spawn/await) with synchronous stub runtime for linking**

## What Was Built

### Task 1: Async Runtime FFI Declarations and Async Fn Codegen
- Added `has_async` flag and `async_functions` HashSet to CodeGen struct
- `scan_async_functions()` phase detects async functions from AST
- Async functions emit two LLVM IR functions:
  - `@tallow.<name>.body` -- the actual function body with original params/return type
  - `@tallow.<name>` -- wrapper that packages args and calls `@tallow_async_spawn`
- `Await(expr)` compiles to `call ptr @tallow_async_await(ptr <handle>)`
- FFI declarations (`tallow_async_spawn`, `tallow_async_await`, `tallow_async_runtime_init`, `tallow_async_runtime_shutdown`) only emitted when `has_async` is true
- Main entry point wraps `tallow.main()` with runtime init/shutdown when async is used
- Non-async code is completely unaffected -- no FFI overhead

### Task 2: Async Stub Runtime Library for Linking
- `CodeGen::async_stub_source()` returns C code for stub runtime
- Stub runtime: `spawn` immediately calls the function, `await` returns the result (sequential execution)
- Stub .c file auto-generated in compile pipeline and passed to clang alongside .ll
- Cleanup of temporary stub file after compilation
- Added `Interpreter::run_capturing()` for output capture in tests
- Interpreter continues to handle async sequentially (existing behavior preserved)

## Test Results

8 new tests added (5 for Task 1, 3 for Task 2):
- `async_codegen_ffi_declarations` -- FFI declarations present
- `async_codegen_spawn_wrapper` -- body function + spawn wrapper emitted
- `async_codegen_await_call` -- await compiles to tallow_async_await
- `async_codegen_non_async_unchanged` -- no async plumbing for sync code
- `async_codegen_main_runtime_init_shutdown` -- entry point has init/shutdown
- `async_runtime_stub_generated` -- stub C source is valid
- `async_runtime_interp_sequential` -- interpreter handles async sequentially
- `async_runtime_e2e_compile` -- full pipeline IR verification

Total: 3393 tests passing, 0 failures.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Fixed missing Item::Trait match arm in main.rs**
- **Found during:** Initial compilation
- **Issue:** Pre-existing `Item::Trait(_)` not covered in doc generation match (src/main.rs)
- **Fix:** Already patched by linter/auto-fix before manual intervention needed
- **Files modified:** src/main.rs (pre-existing, not committed as part of this plan)

## Commits

| Task | Commit | Description |
|------|--------|-------------|
| 1 | 945e06a | feat(27-01): add async/await codegen via FFI runtime bridge |
| 2 | d570435 | feat(27-01): add async stub runtime + interpreter run_capturing |

## Self-Check: PASSED
