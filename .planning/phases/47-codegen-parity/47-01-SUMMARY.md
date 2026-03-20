---
phase: 47-codegen-parity
plan: 01
subsystem: codegen
tags: [codegen, methods, string, array, result]
dependency_graph:
  requires: []
  provides: [string-methods-codegen, result-methods-codegen, array-methods-codegen]
  affects: [src/codegen.rs]
tech_stack:
  added: []
  patterns: [LLVM-IR-loop-pattern, phi-node-merge, closure-inline-emit]
key_files:
  created: []
  modified: [src/codegen.rs]
decisions:
  - Result methods placed before array dispatch section (ResultPtr type check)
  - String reverse reused existing emit_string_reverse helper
  - pad_left/pad_right use branch+phi-free approach (always allocate buf)
  - Array closure methods follow emit_array_foreach_inline pattern with alloca param binding
  - Sort uses insertion sort on a heap-copied array (O(n^2) but simple)
  - flat_map deferred per plan guidance
metrics:
  duration: 20m
  completed: "2026-03-07T06:36:00Z"
  tasks_completed: 2
  tasks_total: 2
  tests_added: 30
  tests_passing: 506
  lines_added: ~2200
requirements: [CGEN-02, CGEN-08, CGEN-03]
---

# Phase 47 Plan 01: Codegen Method Parity Summary

String, Result, and Array method codegen for compiled Tallow binaries via LLVM IR emit_method_call extensions.

## What Was Done

### Task 1: String Methods + Result/Option Methods (4595494)

**12 new string method match arms + 10 helper functions:**
- trim_start/trim_left, trim_end/trim_right: whitespace loop with 4-char check (space/tab/nl/cr)
- pad_left/pad_start, pad_right/pad_end: memset + memcpy with branch for no-pad case
- chars: returns length-prefixed i64 array of ptrtoint'd 2-byte string mallocs
- bytes/to_bytes: returns length-prefixed i64 array of zext'd byte values
- reverse: wired existing emit_string_reverse to string match section (was array-only)
- count(needle): strstr loop counting non-overlapping occurrences
- is_numeric: loop checking all bytes in 48-57 range with short-circuit
- is_alpha: loop checking all bytes in A-Z or a-z ranges with short-circuit

**4 Result method match arms (new ResultPtr section):**
- unwrap_or(default): GEP tag, GEP value, select i1 based on tag==0
- unwrap: GEP tag, branch to exit(1) on Err, return value on Ok
- is_ok: GEP tag, icmp eq 0, return I1
- is_err: GEP tag, icmp eq 1, return I1

**14 tests added** covering all new string and result methods.

### Task 2: Array Methods (590fd09)

**20+ new array method match arms + 14 helper functions:**

Simple methods (GEP + load):
- first: GEP index 1, load with empty-check phi
- last: load len, GEP index len, load with empty-check phi
- is_empty: load len, icmp eq 0
- pop: load last element

Loop-based methods:
- contains(val): linear search with icmp eq, phi true/false
- index_of(val): linear search returning i or -1 via phi
- min: iterate with slt select, empty returns 0
- max: iterate with sgt select, empty returns 0
- take(n): min(n,len) copy loop to new array
- skip(n): offset copy loop to new array
- slice(start,end): range copy loop to new array
- sort: insertion sort on heap-copied array

Closure-based methods (follow emit_array_foreach_inline pattern):
- find({ x -> pred }): first truthy element, alloca result
- any({ x -> pred }): short-circuit true on first truthy, phi I1
- all({ x -> pred }): short-circuit false on first falsy, phi I1
- reduce(init, { acc, x -> body }): accumulator alloca, fold loop
- count({ x -> pred }): increment counter on truthy, return count

**16 tests added** covering all new array methods.

## Deviations from Plan

None - plan executed exactly as written. flat_map deferred per plan guidance.

## Decisions Made

1. Result methods inserted as new `obj.ty == LLType::ResultPtr` section before array dispatch
2. String.reverse wired to existing helper (no duplicate code)
3. pad_left/pad_right always allocate buffer (avoids complex phi for no-pad path)
4. Closure-based array methods use alloca + variables.insert pattern (consistent with existing map/filter/each)
5. Sort is insertion sort on copy -- adequate for codegen parity, can optimize later

## Verification

```
RUST_MIN_STACK=8388608 cargo test --lib codegen -- --test-threads=1
test result: ok. 506 passed; 0 failed; 0 ignored
```

All 506 codegen tests pass (476 pre-existing + 30 new). Zero regressions.

## Key Metrics

| Metric | Value |
|--------|-------|
| New match arms | ~40 |
| New helper functions | ~24 |
| New tests | 30 |
| Total codegen tests | 506 |
| codegen.rs size | 15,943 lines |
| Duration | 20 minutes |
