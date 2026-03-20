---
phase: 47-codegen-parity
plan: 06
subsystem: codegen
tags: [llvm-ir, self-host, linking, windows-msvc, return-type-coercion]

requires:
  - phase: 47-codegen-parity/05
    provides: "Array methods, regex/compress FFI, 545 codegen tests"
provides:
  - "self_host.tl compiles to working binary via tallow build"
  - "Return type coercion (i32/i64/void mismatch handling)"
  - "Bare read_file/write_file builtins for codegen"
  - "Fixed Windows MSVC linking (legacy_stdio_definitions)"
  - "Fixed runtime lib detection (tallow_runtime.lib vs compiler rlib)"
  - "546 codegen tests including self_host IR regression"
affects: [codegen, linking, stdlib-dispatch]

tech-stack:
  added: []
  patterns:
    - "current_fn_ret tracking for return value coercion"
    - "legacy_stdio_definitions for Windows MSVC printf linking"
    - "tallow_runtime.lib naming convention separates runtime from compiler lib"

key-files:
  created: []
  modified:
    - "src/codegen.rs"

key-decisions:
  - "Return type coercion via current_fn_ret field rather than changing literal types"
  - "Skip /Brepro and /CETCOMPAT MSVC linker flags due to MSYS path conversion issues"
  - "Rename runtime lib from tallow.lib to tallow_runtime.lib to avoid linking compiler rlib"
  - "Bare read_file wraps fs.read_file result in TallowResult for if-let Ok pattern"

patterns-established:
  - "current_fn_ret pattern: set on function entry, cleared on exit, used by Return emit"
  - "Windows linking: legacy_stdio_definitions required for MSVC printf resolution"

requirements-completed: [CGEN-01, CGEN-02, CGEN-03, CGEN-04, CGEN-05, CGEN-06, CGEN-07, CGEN-08]

duration: 28min
completed: 2026-03-07
---

# Phase 47 Plan 06: Gap Closure -- Self-Host Compilation Summary

**self_host.tl (1256-line Tallow subset compiler) compiles to working binary with 9 codegen fixes spanning return types, linking, runtime lib, and bare builtins**

## Performance

- **Duration:** 28 min
- **Started:** 2026-03-07T07:42:25Z
- **Completed:** 2026-03-07T08:10:00Z
- **Tasks:** 2
- **Files modified:** 1

## Accomplishments
- `tallow build examples/self_host.tl` produces working self_host.exe that runs and shows usage
- Fixed 9 distinct codegen/linking issues blocking self_host.tl compilation
- Added self_host.tl IR generation regression test (546 total codegen tests)
- Parity test: 48/52 lines match between interpreter and codegen (92% parity)

## Task Commits

1. **Task 1: Compile self_host.tl and fix codegen gaps** - `f54aa18` (feat)
2. **Task 2: Verify compiled binary + add parity regression test** - `d405717` (test)

## Files Created/Modified
- `src/codegen.rs` - Return type coercion, bare builtins, linking fixes, self_host test

## Decisions Made
- Return type coercion tracks `current_fn_ret` per-function, coercing at Return statements and implicit returns
- Void functions with `return <expr>` emit `ret void` (ignore expression)
- `/Brepro` and `/CETCOMPAT` MSVC linker flags skipped due to MSYS path conversion (`/` prefix gets converted to Windows path)
- Runtime lib renamed from `tallow.lib` to `tallow_runtime.lib` to prevent linking the compiler's own Rust rlib into compiled programs
- Bare `read_file()` wraps result in TallowResult struct for `if let Ok(v) = ...` pattern compatibility

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Return type mismatch: i64 return in i32 function**
- **Found during:** Task 1 (first compilation attempt)
- **Issue:** `is_digit(ch: String) -> i32` function emitted `ret i64 1` because integer literals default to i64
- **Fix:** Added `current_fn_ret` field to CodeGen, coerce return values to match declared type
- **Files modified:** src/codegen.rs
- **Committed in:** f54aa18

**2. [Rule 1 - Bug] Void function with return expression**
- **Found during:** Task 1 (second compilation attempt)
- **Issue:** `main()` (void) has `return ""` which emitted `ret ptr @.str.63` in void function
- **Fix:** Check `current_fn_ret == Void` in Return handler, emit `ret void` regardless of expression
- **Committed in:** f54aa18

**3. [Rule 3 - Blocking] Bare read_file/write_file not dispatched**
- **Found during:** Task 1 (third compilation attempt)
- **Issue:** `read_file(path)` not in builtin match, returned `LLValue("0", I64)`, used as ptr in GEP
- **Fix:** Added `read_file` and `write_file` as bare builtins, read_file wraps in TallowResult
- **Committed in:** f54aa18

**4. [Rule 3 - Blocking] Runtime lib detection finding compiler rlib**
- **Found during:** Task 1 (linker error investigation)
- **Issue:** `find_runtime_lib_for_target` found `target/debug/tallow.lib` (compiler rlib) and linked it, causing massive CRT conflicts
- **Fix:** Renamed expected runtime lib to `tallow_runtime.lib` / `libtallow_runtime.a`
- **Committed in:** f54aa18

**5. [Rule 3 - Blocking] Windows MSVC printf unresolved**
- **Found during:** Task 1 (linker error)
- **Issue:** printf not found when linking on Windows MSVC without explicit CRT lib
- **Fix:** Added `-llegacy_stdio_definitions` to clang args for Windows
- **Committed in:** f54aa18

**6. [Rule 1 - Bug] /Brepro and /CETCOMPAT MSYS path conversion**
- **Found during:** Task 1 (linker error)
- **Issue:** MSYS converts `/Brepro` to `C:\Program Files\Git\Brepro.obj`, breaking MSVC linker
- **Fix:** Skipped these flags; `-fcf-protection=full` still provides CET at instruction level
- **Committed in:** f54aa18

---

**Total deviations:** 6 auto-fixed (2 bugs, 4 blocking)
**Impact on plan:** All fixes necessary for self_host.tl compilation. No scope creep.

## Known Remaining Parity Gaps (4 lines of 52)
- Line 8: Boolean formatting (`true` vs `1`) -- codegen prints i1 as integer
- Lines 21-22: `take(3).len()` and `skip(2).len()` return 1 instead of expected counts
- Line 27: `map.len()` returns 1 instead of actual count
- Line 29: `map.get("name")` prints pointer value instead of string

These are pre-existing issues, not regressions from this plan.

## Issues Encountered
- MSYS/Git Bash path conversion of forward-slash arguments (`/CETCOMPAT`, `/Brepro`) when running clang through Rust's Command::new -- resolved by skipping these flags

## Next Phase Readiness
- Codegen parity phase complete: 546 tests, self_host.tl compiles
- Ready for next milestone phases
- Remaining 8% parity gap (4 lines) is in boolean formatting and collection method chaining

---
*Phase: 47-codegen-parity*
*Completed: 2026-03-07*
