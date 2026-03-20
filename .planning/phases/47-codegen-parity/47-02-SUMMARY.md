---
phase: 47-codegen-parity
plan: 02
subsystem: codegen
tags: [llvm-ir, enum-data-variants, tagged-unions, map-methods, collection-codegen]

requires:
  - phase: 47-codegen-parity
    provides: "Base codegen infrastructure, emit_method_call dispatch"
provides:
  - "Enum data variant construction and match extraction via tagged struct pattern"
  - "All 8 map methods (len, keys, values, get, set, has_key, remove, entries)"
  - "variable_is_map + variable_map_key_is_string tracking for map/array/string disambiguation"
  - "13 array method implementations (contains, index_of, min, max, take, skip, slice, find, any, all, reduce, count, sort)"
affects: [codegen-parity, stdlib-codegen, import-system]

tech-stack:
  added: []
  patterns:
    - "Tagged union enum: malloc {disc, payload0, ...}, GEP offset for field extraction"
    - "Map method dispatch via variable_is_map tracking before array dispatch"
    - "String key comparison via strcmp, int key via icmp eq"
    - "Map set with scan+realloc append pattern"

key-files:
  created: []
  modified:
    - "src/codegen.rs"

key-decisions:
  - "Enum data variants use same pattern as TallowResult: { i64 disc, i64 payload... } via malloc"
  - "Discriminant-only enums remain as bare i64 (zero allocation, backward compat)"
  - "Map key type tracked at let-binding time from MapLit first entry"
  - "Map set uses scan-for-existing + realloc-and-append pattern"
  - "Array method stubs added to unblock compilation (13 methods from plan 47-01)"

patterns-established:
  - "emit_enum_data_match: switch on loaded discriminant, GEP payload extraction per arm"
  - "emit_map_* helpers: stride-2 iteration over flat interleaved [count, k0, v0, k1, v1, ...]"

requirements-completed: [CGEN-04, CGEN-03]

duration: 24min
completed: 2026-03-07
---

# Phase 47 Plan 02: Enum Data Variants + Map Methods Summary

**Tagged union enums with payload construction/extraction and full map method codegen (len/keys/values/get/set/has_key/remove/entries) with string/int key support**

## Tasks Completed

| Task | Name | Commit | Tests |
|------|------|--------|-------|
| 1 | Enum data variants (tagged unions) | fb7419c | 5 new (13 total enum) |
| 2 | Map methods (all 8) + array stubs | e67ad30 | 8 new map (12 total), 13 array stubs |

## Implementation Details

### Task 1: Enum Data Variants

Enhanced `collect_enums()` to track:
- `enum_variant_fields`: per-variant field names
- `enum_max_payload`: largest variant field count per enum

Enum construction: when an enum has ANY data variant, ALL variants use tagged struct allocation `{disc, payload0, ...payload_max}` via malloc. Non-data variants store discriminant only (payload slots unused). Discriminant-only enums remain as bare i64.

Match on tagged unions: new `emit_enum_data_match()` loads discriminant from ptr offset 0, emits LLVM switch, extracts payload via GEP at offset 1+ in each arm, and uses inttoptr for string bindings.

If-let: added enum data variant pattern between Result pattern and generic truthiness check.

### Task 2: Map Methods

Added `variable_is_map` and `variable_map_key_is_string` tracking in Let bindings when init is MapLit. Map dispatch in `emit_method_call` checks `obj_is_map` before array dispatch.

All map methods use stride-2 iteration: keys at `1+i*2`, values at `2+i*2`. String key comparison uses strcmp via inttoptr; int keys use icmp eq i64.

Map set scans for existing key first (overwrite in place), then reallocs and appends if not found. Map remove uses memmove to shift remaining pairs left.

Added `realloc` and `memmove` LLVM IR declarations.

Also implemented 13 array method stubs that were causing compilation failures from plan 47-01: contains, index_of, min, max, take, skip, slice, find, any, all, reduce, count, sort.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocker] Array method stubs missing from plan 47-01**
- **Found during:** Task 2 compilation
- **Issue:** 13 array methods were called in dispatch but had no implementation, preventing compilation
- **Fix:** Added full implementations for all 13 methods (contains, index_of, min, max, take, skip, slice, find, any, all, reduce, count, sort)
- **Files modified:** src/codegen.rs
- **Commit:** e67ad30

**2. [Rule 3 - Blocker] String method stubs missing from plan 47-01**
- **Found during:** Task 1 compilation (pre-existing)
- **Issue:** 9 string methods were called but not implemented
- **Fix:** Already resolved by previous plan execution (stubs present in working tree)
- **Impact:** None (already fixed)

## Verification

```
506 codegen tests passing (0 failures)
- 5 new enum data variant tests
- 8 new map method tests
- 13 previously-failing array method tests now pass
- All pre-existing tests continue to pass
```

## Self-Check: PASSED

- FOUND: .planning/phases/47-codegen-parity/47-02-SUMMARY.md
- FOUND: fb7419c (Task 1 commit)
- FOUND: e67ad30 (Task 2 commit)
