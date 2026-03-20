# Phase 47: Codegen Parity - Research

**Researched:** 2026-03-06
**Domain:** LLVM IR code generation, C FFI, compiler backend
**Confidence:** HIGH

## Summary

The Tallow codegen (`src/codegen.rs`, 13,406 lines, 463 passing tests) emits LLVM IR text that clang compiles to native binaries. It currently supports: basic arithmetic, string interpolation, if/else, match (int/string/Result), while/for-range/for-in-array loops, break/continue, closures with captures, structs with field access and methods, simple enums (discriminant-only), Result Ok/Err construction, the ? operator, generics via monomorphization, and stdlib modules (math, env, time, fs, json).

The interpreter (`src/interp.rs`, 24,431 lines) is the reference implementation. Gap analysis reveals the codegen is missing: ~20 string methods, ~35 array methods, all map methods (keys/values/entries/get/set/remove/merge), Result/Option methods (unwrap_or, is_ok, is_err, map, and_then), enum data variants (tagged unions with payload), range-as-value types, import/multi-file compilation, and 9 stdlib modules (regex, process, rand, log, url, compress, crypto, http, net, db).

**Primary recommendation:** Work bottom-up starting with string/array/map methods and Result methods (pure codegen, no new FFI), then enum data variants, then stdlib modules (C FFI shims), and imports last (requires linker changes).

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| CGEN-01 | while/for loop codegen | ALREADY IMPLEMENTED - while, for-range, for-in-array, while-let, loop, break/continue all work. Verified via 463 passing tests. |
| CGEN-02 | String method codegen (30+ methods via C FFI) | ~14 methods exist (len, contains, starts_with, ends_with, upper, lower, trim, replace, split, char_at, to_int, to_float, repeat, slice). Need ~16 more: trim_start, trim_end, pad_left, pad_right, chars, bytes, reverse, find, index_of (partial), count, is_numeric, is_alpha, to_bytes, from_bytes, etc. |
| CGEN-03 | Array/Map collection method codegen (40+ array, 15+ map) | Array has 7 methods (len, sum, reverse, push, join, map, filter, each). Need ~30 more: sort, flatten, unique, first, last, take, skip, find, any, all, reduce, zip, index_of, count, min, max, contains, pop, insert, remove, slice, chunk, enumerate, flat_map. Map has 0 methods. Need all: keys, values, entries, get, set, has_key, remove, merge, len, contains_key. |
| CGEN-04 | Enum data variants + range types | Enums are discriminant-only (i64 tag). Need tagged union representation for data variants. Range is only usable in for-loops, not as values. |
| CGEN-05 | Import system in codegen | Completely missing. Interp has resolve_import + load_import_file. Codegen needs multi-file compilation: parse each file, emit separate IR, link objects. |
| CGEN-06 | Stdlib codegen tier 1 (regex, process, rand, log, url, compress) | All missing from codegen. Need C FFI shims for each. |
| CGEN-07 | Stdlib codegen tier 2 (crypto, http, net, db) | All missing from codegen. More complex FFI (OpenSSL, libcurl, SQLite). |
| CGEN-08 | Result/Option method codegen | Ok/Err construction and ? operator work. Missing methods: unwrap_or, unwrap_or_else, unwrap, is_ok, is_err, map, and_then, or_else, filter_ok, collect_ok, partition_result. |
</phase_requirements>

## Current State Assessment

### What Codegen Already Handles (HIGH confidence)

| Feature | Status | Lines | Tests |
|---------|--------|-------|-------|
| Int/Float/Bool/String literals | Complete | ~50 | ~20 |
| String interpolation | Complete | ~100 | ~15 |
| Binary/Unary operators | Complete | ~300 | ~30 |
| If/else/if-let expressions | Complete | ~200 | ~20 |
| Match (int/string/Result/enum-disc) | Complete | ~300 | ~25 |
| While/For-range/For-in-array loops | Complete | ~200 | ~20 |
| Break/Continue/Loop | Complete | ~50 | ~10 |
| Closures (lifting + capture via global env) | Complete | ~200 | ~15 |
| Structs (alloc, field access, methods) | Complete | ~300 | ~30 |
| Enums (discriminant only, no data) | Partial | ~50 | ~10 |
| Ok/Err construction | Complete | ~100 | ~10 |
| ? operator (try) | Complete | ~50 | ~5 |
| Generic monomorphization | Complete | ~150 | ~10 |
| Stdlib: math, env, time, fs, json | Complete | ~250 | ~15 |
| Async stub (spawn/await as sync) | Complete | ~50 | ~5 |
| Browser FFI (launch/page/element) | Complete | ~200 | ~10 |
| Cross-compilation (6 targets) | Complete | ~100 | ~5 |
| **Total** | | ~2650 | **463** |

### Architecture Quick Reference

**Key types:**
- `LLType` enum: I1, I8, I32, I64, F64, I8Ptr, ResultPtr, Void
- `LLValue { reg: String, ty: LLType }` -- SSA register + type
- `%struct.TallowResult = type { i64, i64, i64 }` -- tag (0=Ok,1=Err), value (i64-encoded), value_type (0=int,1=float,2=ptr)

**Memory model:**
- Strings: `ptr` to null-terminated C strings (via malloc)
- Arrays: `ptr` to heap `[len_i64, elem0_i64, elem1_i64, ...]` -- length-prefixed i64 slots
- Maps: `ptr` to heap `[count_i64, key0_i64, val0_i64, key1_i64, val1_i64, ...]` -- flat interleaved
- Structs: `ptr` to heap `%struct.Name { field0_ty, field1_ty, ... }` via malloc
- Enums: bare `i64` discriminant (no payload support yet)
- Results: `ptr` to heap `%struct.TallowResult`

**Method dispatch pattern:**
```
emit_method_call() → check browser → check stdlib module → check struct static →
  check enum variant → check browser var → emit_expr(object) → check string methods →
  check array methods → check int/float/bool methods → check instance methods → default 0
```

## Per-Requirement Analysis

### CGEN-01: While/For Loop Codegen -- ALREADY DONE

**Status: COMPLETE** (HIGH confidence)

All loop constructs are implemented:
- `emit_while_loop()` at line 4307: `br cond → body → br cond → end`
- `emit_for_loop()` at line 4166: range (`alloca i64 counter, icmp slt, add 1`) and array iteration (`length-prefix read, GEP offset+1`)
- `WhileLet` at line 1534: Result pattern matching in loop condition
- `Loop` (infinite) at line 1660: unconditional `br` back to body
- `Break`/`Continue` at lines 1643/1651: jump to end/cond labels via `loop_stack`

**No work needed.** This requirement is satisfied.

### CGEN-02: String Method Codegen

**Status: PARTIAL** (HIGH confidence on approach)

**Already implemented (14 methods):**
| Method | Implementation | C Function |
|--------|---------------|------------|
| len/length | `@strlen` | strlen |
| to_string | identity | - |
| is_empty | load i8, icmp eq 0 | - |
| upper/to_uppercase | char loop + toupper | inline |
| lower/to_lowercase | char loop + tolower | inline |
| trim | skip whitespace loop | inline |
| contains | `@strstr` != null | strstr |
| starts_with | `@strncmp` == 0 | strncmp |
| ends_with | strlen arithmetic + strncmp | strncmp |
| repeat | malloc + loop strcat | strcat |
| replace | `@tallow_replace_all` helper | strstr+memcpy |
| char_at | GEP + load i8 | - |
| to_int/parse_int | `@strtol` | strtol |
| to_float/parse_float | `@strtod` | strtod |
| split | inline loop with strstr | strstr |
| slice/substring | GEP + memcpy | memcpy |
| index_of/find_index | strstr + ptrtoint arithmetic | strstr |

**Missing methods that interp supports (~16):**
| Method | C Implementation Strategy |
|--------|--------------------------|
| trim_start | skip leading whitespace, return ptr offset |
| trim_end | find last non-whitespace, null-terminate copy |
| pad_left/pad_start | malloc(max(len,width)), memset pad_char, memcpy |
| pad_right/pad_end | malloc(max(len,width)), strcpy, memset pad_char |
| chars | malloc array, iterate bytes, store each as 1-char string |
| bytes | malloc i64 array, iterate bytes, store each as i64 |
| reverse | malloc same len, copy chars backwards |
| count (substring) | strstr loop, count occurrences |
| is_numeric | iterate bytes, check '0'-'9' |
| is_alpha | iterate bytes, check 'a'-'z','A'-'Z' |
| to_bytes | alias for bytes |
| from_bytes | static method: iterate i64 array, store as chars |

**Pattern:** Each string method is a self-contained match arm in `emit_method_call()` (line 2996). All use C stdlib FFI (strlen, strstr, strncmp, memcpy, malloc). The existing pattern is clear and consistent -- new methods follow the same template.

**Risk: NONE.** Pure additive work, no architectural changes.

### CGEN-03: Array/Map Collection Method Codegen

**Status: PARTIAL** (HIGH confidence on arrays, MEDIUM on maps)

**Already implemented array methods (8):**
len, sum, reverse, push, join, map (inline closure), filter (inline closure), each/for_each (inline closure)

**Missing array methods (~30) grouped by implementation complexity:**

**Simple (GEP + load, no loops):**
| Method | Pattern |
|--------|---------|
| first | GEP index 1, load |
| last | load len, GEP index len, load |
| is_empty | load len, icmp eq 0 |

**Loop-based (iterate array, collect results):**
| Method | Pattern |
|--------|---------|
| contains | loop + icmp, return i1 |
| index_of | loop + icmp, return index or -1 |
| min/max | loop + icmp slt/sgt, track best |
| flatten | double loop, count total, allocate, copy |
| unique | nested loop for dedup, allocate result |
| sort | insertion sort inline (sufficient for codegen; not perf-critical) |
| take/skip | allocate min(n,len), copy subset |
| slice | allocate (end-start), copy subset |
| count | loop + predicate closure, count matches |
| enumerate | allocate 2x array of [index, value] pairs |
| zip | iterate min(len1,len2), produce pairs |

**Closure-based (like existing map/filter pattern):**
| Method | Pattern |
|--------|---------|
| find | iterate + closure predicate, return first match |
| any | iterate + closure predicate, short-circuit true |
| all | iterate + closure predicate, short-circuit false |
| reduce/fold | iterate + accumulator closure |
| flat_map | map + flatten combined |
| sort_by | insertion sort with closure comparator |

**Missing map methods (ALL, ~12):**

Map layout: `[count_i64, key0_i64, val0_i64, key1_i64, val1_i64, ...]`

| Method | Implementation |
|--------|---------------|
| len/size | load index 0 (count) |
| keys | allocate array, iterate pairs, copy key slots |
| values | allocate array, iterate pairs, copy value slots |
| entries | allocate array of pairs |
| get(key) | iterate pairs, compare keys, return value or nil |
| set(key, val) / insert | find existing or append, realloc if needed |
| has_key / contains_key | iterate pairs, compare keys, return bool |
| remove / delete | find key, shift remaining pairs, decrement count |
| merge | allocate combined, copy both, dedup keys |

**Key design decision: Map get/set with realloc.**
Maps are flat interleaved arrays. `set` needs to either:
1. Find existing key and overwrite value slot (O(n) scan)
2. Realloc to append new pair (grow by 16 bytes)

For codegen, option 1+2 combined: scan for key, if found overwrite, else realloc and append. This matches the interp behavior.

**Risk: MEDIUM.** Closure-based array methods (find, any, all, reduce) require emitting the closure body inline within a loop, using the same pattern as the existing `emit_array_map_inline`. The pattern exists; extending it is mechanical.

### CGEN-04: Enum Data Variants + Range Types

**Status: NOT IMPLEMENTED** (MEDIUM confidence on approach)

**Current state:** Enums are plain i64 discriminants. `collect_enums()` (line 804) stores `Vec<String>` variant names. No field/payload data is tracked. Match uses LLVM `switch` on discriminant only.

**Target state:** Tagged unions where each variant can carry data fields.

**Recommended LLVM IR representation:**

```llvm
; Enum with data: Status { Active, Inactive, Pending(reason: String) }
; Use a tagged struct with enough space for the largest variant
%struct.Enum.Status = type { i64, i64 }  ; { discriminant, payload_i64 }
```

**Implementation plan:**
1. **collect_enums enhancement:** Track which variants have fields, compute max payload size
2. **Enum construction with data:** `Status.Pending("review")` → malloc struct, store disc + payload
3. **Match with binding:** `Pending(reason) -> ...` → switch on disc, extract payload from struct field 1
4. **Memory layout:** `{ i64 discriminant, i64 payload0, i64 payload1, ... }` -- one i64 slot per field in the largest variant, stored as i64 (with ptrtoint for strings/ptrs, bitcast for floats)

This mirrors the existing `%struct.TallowResult = type { i64, i64, i64 }` pattern exactly. Result IS a tagged union (tag=0/1, value, value_type). Enum data variants are the generalized form.

**Range types:**
Currently `BinOp::Range` returns `LLValue(0, I64)` -- it's a no-op. For range-as-value:
- Represent as `{ start_i64, end_i64, step_i64 }` struct
- Support `.len`, `.contains`, iteration via for-in
- Relatively low priority -- ranges work in for-loops already, standalone range values are rarely needed

**Risk: MEDIUM.** Enum data variants require changes to `collect_enums`, `emit_method_call` (for variant construction), and `emit_int_switch` (for payload extraction in match arms). The TallowResult pattern provides a proven template.

### CGEN-05: Import System in Codegen

**Status: NOT IMPLEMENTED** (MEDIUM confidence)

**Current interp approach (line 824-835):**
1. `resolve_import(&path)` → `ImportSource::Stdlib | LocalFile(path) | TallowModule(path)`
2. For file imports: parse the file, merge items into current interpreter state
3. Stdlib imports: just register module name for dispatch

**Codegen strategy options:**

**Option A: Single-unit compilation (RECOMMENDED for v0.4)**
- Parse all imported files, merge ASTs into a single `Program`
- Emit one combined `.ll` file
- No linking needed
- Simple, matches how the interp works
- Downside: recompiles everything every time

**Option B: Separate compilation (future)**
- Each `.tl` file → separate `.ll` → separate `.o`
- Link all `.o` files with clang
- Requires symbol visibility / name mangling coordination
- Better for large projects, incremental builds

**Recommendation:** Option A. It's straightforward to implement:
1. Before `emit_module()`, resolve all `Item::Import` entries
2. Parse each imported file
3. Merge imported `Program.items` into the main program's items
4. Proceed with normal codegen (all functions/structs/enums available)

**Implementation:**
```rust
// In emit_module() or a pre-pass:
for item in &self.program.items {
    if let Item::Import(import) = item {
        let path = resolve_import_path(&import.path);
        if let Some(file_path) = path.as_local_file() {
            let source = std::fs::read_to_string(file_path)?;
            let tokens = lexer::lex(&source)?;
            let imported = parser::parse(&tokens)?;
            merged_items.extend(imported.items);
        }
    }
}
```

**Risk: LOW for Option A.** The parser and lexer already work. Merging ASTs is straightforward. Name collision handling (same function defined in two files) can use "last wins" like the interp.

### CGEN-06: Stdlib Codegen Tier 1

**Status: NOT IMPLEMENTED** (HIGH confidence on approach)

The existing pattern for stdlib codegen is well-established in `emit_stdlib_module_call()` (line 5716). Each module is a match arm that dispatches to module-specific emitters.

| Module | C FFI Functions Needed | Complexity |
|--------|----------------------|------------|
| **rand** | `rand()`, `srand()`, or `/dev/urandom` read | LOW |
| **log** | `printf` with level prefix | LOW |
| **url** | Hand-rolled parse (no C dep) or just string ops | LOW |
| **process** | `system()`, `popen()`, `getpid()`, `getenv()` | MEDIUM |
| **regex** | PCRE2 (`pcre2_compile`, `pcre2_match`) or simple hand-rolled | MEDIUM-HIGH |
| **compress** | zlib (`compress2`, `uncompress`) | MEDIUM |

**Implementation pattern (same as math/env/time/fs):**
1. Add C function declarations to `emit_module()` (like existing `declare ptr @getenv(ptr)`)
2. Add match arm in `emit_stdlib_module_call()`
3. Add emitter function `emit_stdlib_<module>()`

**rand implementation:**
```llvm
declare i32 @rand()
declare void @srand(i32)
declare i64 @time(ptr)
```
- `rand.int(min, max)` → `rand() % (max - min) + min`
- `rand.float()` → `(double)(rand()) / RAND_MAX`
- `rand.bytes(n)` → loop calling rand(), storing bytes

**log implementation:**
```llvm
; Just printf with prefix
; log.info("msg") → printf("[INFO] %s\n", msg)
; log.error("msg") → printf("[ERROR] %s\n", msg)
```

**process implementation:**
```llvm
declare i32 @system(ptr)
declare ptr @popen(ptr, ptr)
declare i32 @pclose(ptr)
declare i32 @getpid()
```

**Risk: LOW for rand/log/url, MEDIUM for regex/compress (external lib linking).**

### CGEN-07: Stdlib Codegen Tier 2

**Status: NOT IMPLEMENTED** (MEDIUM confidence)

| Module | C FFI Required | External Dependency | Complexity |
|--------|---------------|-------------------|------------|
| **crypto** | OpenSSL (SHA256, AES, etc.) | libssl/libcrypto | HIGH |
| **http** | libcurl or hand-rolled sockets | libcurl | HIGH |
| **net** | BSD sockets (socket/connect/bind) | libc | MEDIUM |
| **db** | SQLite (sqlite3_open/exec/close) | libsqlite3 | MEDIUM |

These require linking against external libraries. The clang invocation already handles this for the runtime lib (line 416-435). Adding `-lssl -lcrypto -lcurl -lsqlite3` to the link step is straightforward.

**Recommended approach:** Emit thin FFI wrappers that call C functions directly. For example:
```llvm
; crypto.hash("sha256", data) → SHA256(data, len, out)
declare i32 @SHA256(ptr, i64, ptr)
```

**Risk: HIGH.** External library availability varies by platform. Need to handle "library not found" gracefully. Recommend making tier 2 optional -- emit stubs that print "not available in compiled mode" if libraries aren't linked.

### CGEN-08: Result/Option Method Codegen

**Status: PARTIAL** (HIGH confidence)

**Already working:**
- `Ok(value)` and `Err(value)` construction via `%struct.TallowResult`
- `?` operator (try): tag check → Err propagates, Ok extracts value
- `match { Ok(v) -> ..., Err(e) -> ... }`: switch on tag with value binding
- `if let Ok(v) = expr { ... }`: tag check with binding
- `while let Ok(v) = expr { ... }`: loop with tag check

**Missing methods:**
| Method | Implementation |
|--------|---------------|
| unwrap_or(default) | load tag, if Ok extract value, else use default (select instruction) |
| unwrap_or_else(closure) | load tag, if Ok extract value, else call closure with err |
| unwrap | load tag, if Ok extract value, else call exit(1) with error msg |
| is_ok | load tag, icmp eq 0, return i1 |
| is_err | load tag, icmp eq 1, return i1 |
| map(closure) | if Ok, call closure on value, wrap in new Ok; else pass Err through |
| and_then(closure) | if Ok, call closure (returns Result); else pass Err through |
| or_else(closure) | if Err, call closure (returns Result); else pass Ok through |
| filter_ok (on arrays) | iterate array of Results, collect Ok values |
| collect_ok (on arrays) | iterate array of Results, fail on first Err |
| partition_result (on arrays) | iterate, split into Ok/Err arrays |

**Pattern:** These are all variations of "load tag from TallowResult, branch on tag, do something with the value." The existing ? operator code (line 2318-2355) is the template.

**Risk: LOW.** All methods follow the same tag-check-and-branch pattern. Pure additive, no architectural changes.

## Architecture Patterns

### Recommended Implementation Order

```
Wave 1 (Foundation - no new deps):
├── CGEN-08: Result/Option methods     # extends existing TallowResult pattern
├── CGEN-02: Remaining string methods  # extends existing match arms
└── CGEN-03: Array methods             # extends existing array pattern

Wave 2 (Structural):
├── CGEN-04: Enum data variants        # new struct type, modifies collect_enums
├── CGEN-03: Map methods               # new match section for map operations
└── CGEN-05: Import system             # pre-pass AST merging

Wave 3 (FFI):
├── CGEN-06: Stdlib tier 1             # new C declarations + emitters
└── CGEN-07: Stdlib tier 2 (optional)  # external lib linking
```

### Pattern: Adding a New Method to emit_method_call

Every method follows this exact pattern:

```rust
// In emit_method_call(), under the appropriate type check section:
"method_name" => {
    // 1. Emit args
    let arg_val = self.emit_expr(&args[0].value)?;
    let arg_coerced = self.coerce_to_<type>(&arg_val)?;

    // 2. Emit operation (C call, inline IR, or loop)
    let result = self.fresh_reg();
    self.emit_line(&format!("{result} = call <ret_type> @<c_function>(...)"));

    // 3. Return
    return Ok(LLValue::new(result, LLType::<RetType>));
}
```

### Pattern: Adding a New Stdlib Module

```rust
// 1. Add declarations in emit_module() assembly section:
ir.push_str("declare <ret> @<c_func>(<params>)\n");

// 2. Add match arm in emit_stdlib_module_call():
"module_name" => self.emit_stdlib_module_name(method, args),

// 3. Implement the emitter:
fn emit_stdlib_module_name(&mut self, method: &str, args: &[CallArg])
    -> Result<Option<LLValue>, String>
{
    match method {
        "fn_name" => { /* emit IR */ Ok(Some(result)) }
        _ => Ok(None),
    }
}
```

### Anti-Patterns to Avoid

- **Dangling stack pointers:** NEVER use `alloca` for values returned from functions. Always `malloc` for heap data. (Known bug pattern from project memory)
- **PHI predecessor mismatch:** Every predecessor block of a merge MUST have a PHI entry. Use the `default_fallthrough` pattern from `emit_int_switch` (line 3967-3018).
- **Type confusion:** Arrays and strings are both `I8Ptr`. Use `variable_is_array` tracking to disambiguate. When adding new methods, update tracking in `Let` handling (line 1442-1453).
- **Missing unreachable block:** After `ret` or `br` to a named label, emit an unreachable block to keep LLVM's basic block structure valid (line 1512-1513).

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| String operations | Custom UTF-8 handling | C stdlib (strlen, strstr, strcmp, memcpy) | Battle-tested, handles edge cases |
| Regex | Custom regex engine | PCRE2 via FFI or simple NFA | Regex is deceptively complex |
| Compression | Custom deflate | zlib via FFI | Compression algorithms are specialized |
| Crypto | Custom hash/encrypt | OpenSSL via FFI | Security-critical, must use audited implementations |
| Sort | Custom quicksort | Insertion sort inline (small arrays) or qsort FFI | Inline insertion sort is simple and correct for codegen |

## Common Pitfalls

### Pitfall 1: Array/Map Element Type Loss
**What goes wrong:** Storing values as i64 in arrays/maps loses type information. A string pointer stored as `ptrtoint ptr to i64` needs `inttoptr i64 to ptr` on retrieval.
**How to avoid:** Use the `value_type` field pattern from TallowResult (0=int, 1=float, 2=ptr) when type recovery is needed, OR track element types via `variable_array_element_type`.

### Pitfall 2: Closure Inline Expansion in Loops
**What goes wrong:** Array methods like `map`, `filter`, `find` take closures. The closure body must be emitted inline within the loop, not as a separate function call.
**How to avoid:** Follow the existing `emit_array_map_inline` pattern (line 3184-3189): extract closure params/body from the AST, bind the loop variable, emit body directly.

### Pitfall 3: Map Reallocation on Insert
**What goes wrong:** Map `set` may need to grow the backing allocation when a new key is added.
**How to avoid:** Always realloc to `(count+1) * 16 + 8` bytes, copy existing data, append new pair. Check for existing key first (scan loop) to overwrite in place.

### Pitfall 4: Enum Data Variant Size Mismatch
**What goes wrong:** Different enum variants have different numbers of fields. Allocating based on the matched variant's size loses data if reassigned.
**How to avoid:** Allocate based on the LARGEST variant's field count. Track max payload size in `collect_enums`.

### Pitfall 5: Import Name Collisions
**What goes wrong:** Two imported files define the same function name.
**How to avoid:** Use "last definition wins" (matches interp behavior). Or prefix with module path for namespacing.

## Code Examples

### Example: Adding `unwrap_or` to Result Methods

```rust
// In emit_method_call(), add after the obj_is_array check:

// Result methods (ResultPtr type)
if obj.ty == LLType::ResultPtr {
    match method {
        "unwrap_or" => {
            if let Some(arg) = args.first() {
                let default_val = self.emit_expr(&arg.value)?;
                // Load tag
                let tag_gep = self.fresh_reg();
                self.emit_line(&format!(
                    "{tag_gep} = getelementptr %struct.TallowResult, ptr {}, i64 0, i32 0",
                    obj.reg
                ));
                let tag = self.fresh_reg();
                self.emit_line(&format!("{tag} = load i64, ptr {tag_gep}"));
                let is_ok = self.fresh_reg();
                self.emit_line(&format!("{is_ok} = icmp eq i64 {tag}, 0"));
                // Load Ok value
                let val_gep = self.fresh_reg();
                self.emit_line(&format!(
                    "{val_gep} = getelementptr %struct.TallowResult, ptr {}, i64 0, i32 1",
                    obj.reg
                ));
                let ok_val = self.fresh_reg();
                self.emit_line(&format!("{ok_val} = load i64, ptr {val_gep}"));
                // Select
                let default_i64 = self.coerce_to_i64(&default_val)?;
                let result = self.fresh_reg();
                self.emit_line(&format!(
                    "{result} = select i1 {is_ok}, i64 {ok_val}, i64 {default_i64}"
                ));
                return Ok(LLValue::new(result, LLType::I64));
            }
            return Ok(LLValue::new("0".into(), LLType::I64));
        }
        "is_ok" => {
            let tag_gep = self.fresh_reg();
            self.emit_line(&format!(
                "{tag_gep} = getelementptr %struct.TallowResult, ptr {}, i64 0, i32 0",
                obj.reg
            ));
            let tag = self.fresh_reg();
            self.emit_line(&format!("{tag} = load i64, ptr {tag_gep}"));
            let result = self.fresh_reg();
            self.emit_line(&format!("{result} = icmp eq i64 {tag}, 0"));
            return Ok(LLValue::new(result, LLType::I1));
        }
        // ... more methods
        _ => {}
    }
}
```

### Example: Enum Data Variant Construction

```rust
// Status.Pending("review") → allocate tagged struct, store disc + payload
// In emit_method_call(), when object is enum name and method is variant with fields:

if let Some(variants) = self.enum_variants.get(name).cloned() {
    if let Some(idx) = variants.iter().position(|v| v.name == method) {
        let variant = &variants[idx];
        if !variant.fields.is_empty() {
            // Allocate: { i64 disc, i64 payload0, i64 payload1, ... }
            let size = (1 + variant.fields.len()) * 8;
            let ptr = self.fresh_reg();
            self.emit_line(&format!("{ptr} = call ptr @malloc(i64 {size})"));
            // Store discriminant
            self.emit_line(&format!("store i64 {idx}, ptr {ptr}"));
            // Store each field
            for (i, arg) in args.iter().enumerate() {
                let val = self.emit_expr(&arg.value)?;
                let as_i64 = self.coerce_to_i64(&val)?;
                let field_gep = self.fresh_reg();
                self.emit_line(&format!(
                    "{field_gep} = getelementptr i64, ptr {ptr}, i64 {}",
                    i + 1
                ));
                self.emit_line(&format!("store i64 {as_i64}, ptr {field_gep}"));
            }
            return Ok(LLValue::new(ptr, LLType::I8Ptr));
        }
    }
}
```

## Dependency Graph

```
CGEN-01 (loops) ─── DONE, no deps
     │
     ├──► CGEN-02 (string methods) ─── no deps, pure additive
     │         │
     ├──► CGEN-03 (array methods) ─── depends on closure inline pattern (exists)
     │         │                       map methods need array pattern established first
     │         │
     ├──► CGEN-08 (Result methods) ─── no deps, extends TallowResult pattern
     │         │
     └──► CGEN-04 (enum data) ─── no deps but benefits from CGEN-08 pattern
               │
               └──► CGEN-05 (imports) ─── no deps on other CGEN reqs
                       │                   but benefits from having methods working
                       │
                       └──► CGEN-06 (stdlib tier 1) ─── depends on method dispatch working
                               │
                               └──► CGEN-07 (stdlib tier 2) ─── depends on tier 1 pattern
```

**Critical path:** CGEN-02/03/08 (parallel) → CGEN-04 → CGEN-05 → CGEN-06 → CGEN-07

## Risks and Mitigations

| Risk | Likelihood | Impact | Mitigation |
|------|-----------|--------|------------|
| Type erasure bugs (i64 encoding) | HIGH | MEDIUM | Test each method with strings, ints, and floats to catch ptrtoint/inttoptr issues |
| Map realloc corruption | MEDIUM | HIGH | Implement map methods with careful size tracking; test with growing maps |
| Enum data variant breaks existing enum match | MEDIUM | HIGH | Ensure discriminant-only enums continue working; add regression tests |
| External lib linking fails on some platforms | MEDIUM | LOW | Make tier 2 stdlib optional; graceful degradation |
| Import name collisions | LOW | MEDIUM | Use last-wins semantics to match interp behavior |
| Closure inline in complex array methods | LOW | MEDIUM | Use existing map/filter pattern as template; test with nested closures |

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in (#[test]) |
| Config file | Cargo.toml (workspace) |
| Quick run command | `RUST_MIN_STACK=8388608 cargo test --lib codegen -- <test_name>` |
| Full suite command | `RUST_MIN_STACK=8388608 cargo test --lib codegen` |

### Phase Requirements to Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| CGEN-01 | Loop codegen | unit | `cargo test --lib codegen -- codegen_while` | Exists (463 tests) |
| CGEN-02 | String methods | unit | `cargo test --lib codegen -- codegen_string` | Partial (needs ~16 new tests) |
| CGEN-03 | Array/Map methods | unit | `cargo test --lib codegen -- codegen_array` | Partial (needs ~40 new tests) |
| CGEN-04 | Enum data variants | unit | `cargo test --lib codegen -- codegen_enum_data` | Wave 0 |
| CGEN-05 | Import system | unit+integration | `cargo test --lib codegen -- codegen_import` | Wave 0 |
| CGEN-06 | Stdlib tier 1 | unit | `cargo test --lib codegen -- codegen_stdlib` | Partial (needs ~30 new tests) |
| CGEN-07 | Stdlib tier 2 | unit | `cargo test --lib codegen -- codegen_stdlib` | Wave 0 |
| CGEN-08 | Result/Option methods | unit | `cargo test --lib codegen -- codegen_result` | Partial (needs ~10 new tests) |

### Sampling Rate
- **Per task commit:** `RUST_MIN_STACK=8388608 cargo test --lib codegen -- <relevant_test_prefix> -x`
- **Per wave merge:** `RUST_MIN_STACK=8388608 cargo test --lib codegen`
- **Phase gate:** Full codegen test suite green + parity smoke test comparing interp vs compiled output

### Wave 0 Gaps
- [ ] Tests for each new string method (trim_start, trim_end, pad_left, etc.)
- [ ] Tests for each new array method (sort, flatten, unique, find, etc.)
- [ ] Tests for all map methods (keys, values, get, set, etc.)
- [ ] Tests for Result methods (unwrap_or, is_ok, is_err, map, etc.)
- [ ] Tests for enum data variants (construction, match, field extraction)
- [ ] Tests for import system (multi-file, name resolution)
- [ ] Tests for each new stdlib module codegen

## Sources

### Primary (HIGH confidence)
- `E:/Tallow/src/codegen.rs` (13,406 lines) -- direct code analysis
- `E:/Tallow/src/interp.rs` (24,431 lines) -- reference implementation analysis
- `E:/Tallow/src/ast.rs` -- AST types (ImportDecl, EnumVariant with fields)

### Secondary (MEDIUM confidence)
- LLVM Language Reference for IR patterns (switch, phi, getelementptr, select)
- C stdlib function signatures (POSIX)

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH -- all patterns derived from existing codegen code
- Architecture: HIGH -- extending established emit_method_call + emit_stdlib patterns
- Pitfalls: HIGH -- documented from known bug patterns in project memory + code analysis
- Enum data variants: MEDIUM -- TallowResult provides template but generalization untested
- Import system: MEDIUM -- simple AST merging approach, edge cases possible
- Stdlib tier 2: MEDIUM -- external library dependency management varies by platform

**Research date:** 2026-03-06
**Valid until:** 2026-04-06 (stable domain, no external API dependencies)
