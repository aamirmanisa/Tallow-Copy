# Agent 05 — Self-Host Truth

## Summary

The self-hosted compiler is a real Tallow source tree with lexer, parser, type checker, LLVM IR emitter, CLI, and tests under `self-host/`, but its true status is **partial and unverified locally**. The local machine does not have `tallow` on `PATH`, so I could not execute `tallow-sh` or its tests; I only verified source/docs and safe shell discovery.

Important truth points:

- `self-host/README.md` is stale relative to source: it says ~7,312 LOC and lists structs/enums/match/import/traits as unsupported, but the checked-in source is 10,073 LOC and contains parser/typecheck/codegen attempts for many of those features.
- Root `docs/TALLOW-CAPABILITIES.md` is closer on LOC for several files, but still appears optimistic where it implies full self-host parity. Source shows many features are parsed or partially emitted, not robustly implemented or enforcement-complete.
- The supported core is best described as: simple functions, literals, arithmetic/comparison/logical/bitwise operators, let/var, return, if/else, while, range-for, calls, basic arrays/indexing, strings/interpolation, print, basic type checking, and LLVM IR emission to be linked by clang.
- Advanced language features exist in syntax and partial codegen, but are not root-Tallow-equivalent: imports, structs/methods, enums/match, closures, Result/Option, generics, traits, privacy/legal enforcement, and stdlib/package/module behavior all have major gaps.

## Evidence inspected

Files read or searched:

- `self-host/README.md`
- `self-host/bootstrap.tl`
- `self-host/src/types.tl`
- `self-host/src/lexer.tl`
- `self-host/src/parser.tl`
- `self-host/src/typeck.tl`
- `self-host/src/codegen.tl`
- `self-host/src/main.tl`
- `self-host/src/stdlib.tl`
- `self-host/tests/basic_test.tl`
- `self-host/tests/comprehensive.tl`
- `self-host/tests/gap_match_enum.tl`
- `self-host/tests/gap10_legal.tl`
- Root comparison docs: `docs/TALLOW-CAPABILITIES.md`

Observed source evidence:

- `types.tl` defines broad token/AST coverage: tokens for `struct`, `enum`, `impl`, `trait`, `match`, `import`, `async`, `await`, privacy keywords, `?`, annotations, etc.; AST kinds include match, if-let, try, await, struct literals, closures, map literals, traits, impls, annotations.
- `lexer.tl` tokenizes keywords, literals, operators, nested block comments, line comments, escapes, number prefixes, and interpolated string token streams.
- `parser.tl` parses annotations, functions with type params, structs, enums with payload variants, impls, traits, consts, type aliases with `private`/`secret`, imports, let/var/destructuring, for/while/while-let/loop, break/continue, bail/bail_if, match, if-let, closures, map literals, struct literals, generic/optional/function/tuple/slice type expressions, and `?`.
- `typeck.tl` implements a lightweight environment, declaration collection, function signatures, struct field lookup, enum constructors/variants, simple generic return inference for `T`/`T?`, mutability checks, some operator checks, return checks, and string-interpolation privacy checks.
- `codegen.tl` emits LLVM IR for core expressions/statements, strings, print/to_string/len/exit, arrays, indexing, if/while/for, match, enum tagged-union-like data, struct literals, field access, impl methods, string methods, closures lifted to helper functions, if-let/while-let, `?`, and `@legal` audit `printf` emission. It also declares `llvm.memset` and defines `emit_secret_wipe`, but I found no call site for secret wipe.
- `main.tl` exposes `build`, `run`, `check`, `emit-ir`, `version`, and `help`; `build`/`run` call clang/gcc via helpers after emitting `.ll`.
- `stdlib.tl` is only a minimal self-host helper surface around host builtins plus feature-list metadata; it is not root standard-library parity.
- `docs/TALLOW-CAPABILITIES.md` describes root Tallow as having 29 compiler passes, privacy/legal/agent enforcement, package manager, broad stdlib modules, `Result<T>`/`Option<T>`, collections, and browser/crypto/transfer/compliance systems. The self-host source is far narrower.

## Supported subset

Best-supported / highest-confidence subset from source:

- **Lexer:** broad token coverage for current language syntax, including comments, escaped strings, interpolated strings, numeric literals, arithmetic/comparison/logical/bitwise/compound operators, annotations, and many keywords.
- **Parser:** substantially broad syntax parser for declarations, statements, expressions, patterns, and type expressions. Parsing is much broader than the stale `self-host/README.md` “Not Yet Supported” list.
- **Type checking:** lightweight semantic checks:
  - nested scope table;
  - function signature collection and call arity/type checks;
  - numeric/bool/string operator checks;
  - return type checks;
  - immutable `let` assignment rejection;
  - basic struct field lookup;
  - enum variant registration;
  - limited privacy qualifier propagation and interpolation rejection;
  - limited trait-impl method-presence checking.
- **IR/codegen:** LLVM text emitter for a practical core:
  - functions and a generated C `main` wrapper;
  - integer promoted mostly to `i64`, floats mostly to `double`, bool to `i1`, strings/arrays/structs/enums often to `ptr`;
  - arithmetic, comparisons, boolean ops, bitwise ops, string concat/compare;
  - `print`, `to_string`, `len`, `exit` builtins;
  - if/else, while, infinite loop, range-for, break/continue;
  - let/var, assignment, destructuring in narrow cases;
  - array literals and indexing;
  - string interpolation through allocated buffers / `sprintf`-style formatting;
  - match over ints/bools/strings and partial enum tagged-union representation;
  - struct literals/field access using flat memory layouts;
  - impl method calls with name mangling;
  - limited string methods (`substring`, `contains`, `starts_with`, `ends_with`, case conversion, `trim`, partial/identity `replace`);
  - partial closures lifted to standalone functions;
  - `if let`, `while let`, and `?` with tagged-union assumptions;
  - `@legal` audit entry as a runtime `printf` message.
- **Build/run interface:** source says `tallow run self-host/src/main.tl -- <command> ...`; commands are clear, but local execution was blocked because `tallow` is missing.

## Missing features

Missing or not root-parity, despite some parser/codegen scaffolding:

- **Local executable proof:** not verified. `tallow` is not installed/on `PATH`; all self-host run/check commands failed immediately with `command not found`.
- **Compiler pass parity:** root docs claim 29 compiler passes. Self-host has one lightweight type checker plus codegen; it does not implement the legal/privacy/agent/safety/contract/crypto/etc. pass suite.
- **Imports/modules:** parser supports `import`, and `main.tl` has a resolver, but it is single-level, relative-only, no package/workspace/module namespace support, no cycle detection, no visibility model, and likely index-offset unsafe when merging imported arenas. `cmd_check` does not call `resolve_imports`, while `build`/`emit-ir` do via `compile_file`, so command behavior is inconsistent.
- **Structs/methods:** parsed and partially codegenerated, but not safe/full:
  - structs are flat `i64`/pointer storage, not ABI/type-layout complete;
  - field access resolves by first matching field name across all structs rather than reliably tracking receiver type in codegen;
  - struct literal field names are not consistently represented/validated between parser/typecheck/codegen;
  - methods are direct/mangled calls, not full method resolution or trait dispatch.
- **Enums/match:** more than a stub, but partial:
  - simple/unit and payload variants have tagged-union-like codegen;
  - matching supports ints/bools/strings/enum-ish variants;
  - exhaustiveness, payload typing, nested patterns, enum namespace correctness, and result type unification are weak or absent.
- **Generics:** parsed, but no monomorphization. Type checker has only a special-case inference for return `T`/`T?`; codegen erases many generic/named types to `i64` or `ptr`.
- **Annotations:** generic annotation parser exists. Only `@legal` gets a runtime audit `printf`; there is no compile-time validation equivalent to root legal pass. `@agent_task` is not enforced.
- **Privacy/legal enforcement:** not root-parity.
  - Privacy checks focus mainly on string interpolation and recognized `.redact()/.hash()/.mask()` methods.
  - `secret` wipe helper exists but I found no call site, so source does not prove scope-exit zeroization.
  - No robust no-log/no-transmit/no-db-write enforcement for private/secret data.
  - Legal basis, robots, consent, retention, jurisdiction, and dependency legal propagation are not implemented as self-host passes.
- **Result/Option:** not true generic stdlib parity.
  - Parser accepts generic/optional type syntax and `?`.
  - Type checker has built-in `Ok`/`Err` signatures returning plain `Result`, not `Result<T,E>`.
  - Codegen `?` assumes a pointer tagged union with discriminant 0/1 and payload at slot 1; user tests define their own `enum Result` to fit this shape.
  - `Option<T>`/`T?` has no full runtime/type semantics.
- **Traits:** parsed and some impl method-presence checking exists, but no real trait dispatch, associated types, generics, default-method codegen, object safety, or vtables.
- **Stdlib parity:** self-host `stdlib.tl` is not the root 21-module stdlib. Root modules like `tallow.crypto`, `tallow.http`, `tallow.browser`, `tallow.fs`, `tallow.net`, package manager APIs, compliance APIs, etc. are absent from self-host output/runtime.
- **Collections:** arrays are partial and maps are parsed but not emitted in `emit_expr`; array methods are inconsistent. For example, array literals allocate element storage only, while `map`/`filter` assume a length header at `arr[-1]`; for-in over non-range iterables falls back to emitting the body once.
- **Closures:** parsed and lifted to functions, but source comments say first-class function pointers are not represented; captures are not implemented.
- **Async/await:** parser token/flag exists and `.await` parses; no true async lowering/runtime was found.
- **Build robustness:** codegen uses C/LLVM externs and clang/gcc linking. `clang` exists locally, but the host `tallow` runner is missing, so end-to-end build/run could not be tested.

## Strategic recommendation

Treat self-host as a **partial prototype / bootstrap experiment**, not a production root-Tallow compiler, and do not base Tallow 1000x claims on it until it has executable proof.

Recommended next steps:

1. **Make verification reproducible first:** provide/install the host `tallow` binary in CI and define a self-host smoke ladder: `version`, `check basic_test`, `emit-ir basic_test`, clang link, run output comparison, then selected gap tests.
2. **Split claims by phase:** distinguish `lexes/parses`, `typechecks`, `emits IR`, `links`, and `runs correctly`; do not mark a feature supported just because parser/codegen scaffolding exists.
3. **Fix import arena merging or disable import claims:** imported declarations need correct offset rewriting for nested indices and command parity between `check` and `build`.
4. **Choose the self-host milestone:** either keep it as a minimal core bootstrap compiler, or invest in full parity. Full parity requires real modules/packages, generic monomorphization, Result/Option, trait lowering, privacy/legal/agent pass enforcement, and stdlib/runtime design.
5. **Update stale docs:** `self-host/README.md` contradicts current source and root docs. It should be regenerated after tests prove the actual supported subset.
6. **For Tallow 1000x upgrade:** prioritize root compiler/runtime/toolchain reliability and scraper/compliance proof. Self-host is strategically valuable later, but currently it is a truth/liability gap unless verified and scoped honestly.

## Commands run and exact outputs

Command 1:

```bash
set -o pipefail
pwd
printf '\n-- self-host line counts --\n'
wc -l self-host/README.md self-host/src/types.tl self-host/src/lexer.tl self-host/src/parser.tl self-host/src/typeck.tl self-host/src/codegen.tl self-host/src/main.tl self-host/src/stdlib.tl self-host/bootstrap.tl
printf '\n-- tallow availability --\n'
command -v tallow || true
printf '\n-- tallow version --\n'
tallow --version 2>&1 || true
printf '\n-- tallow-sh version --\n'
tallow run self-host/src/main.tl -- version 2>&1 || true
printf '\n-- tallow-sh check basic_test --\n'
tallow run self-host/src/main.tl -- check self-host/tests/basic_test.tl 2>&1 || true
printf '\n-- tallow-sh check comprehensive --\n'
tallow run self-host/src/main.tl -- check self-host/tests/comprehensive.tl 2>&1 || true
```

Exact output:

```text
/mnt/Personal/Nixe

-- self-host line counts --
   100 self-host/README.md
   901 self-host/src/types.tl
   541 self-host/src/lexer.tl
  1881 self-host/src/parser.tl
  1443 self-host/src/typeck.tl
  4250 self-host/src/codegen.tl
   595 self-host/src/main.tl
   187 self-host/src/stdlib.tl
   175 self-host/bootstrap.tl
 10073 total

-- tallow availability --

-- tallow version --
/usr/bin/bash: line 10: tallow: command not found

-- tallow-sh version --
/usr/bin/bash: line 12: tallow: command not found

-- tallow-sh check basic_test --
/usr/bin/bash: line 14: tallow: command not found

-- tallow-sh check comprehensive --
/usr/bin/bash: line 16: tallow: command not found
```

Command 2:

```bash
printf '%s\n' '-- clang availability --'
command -v clang || true
clang --version 2>&1 | head -n 1 || true
```

Exact output:

```text
-- clang availability --
/usr/bin/clang
clang version 22.1.6
```

## Files changed

- Created `/mnt/Personal/Nixe/docs/mega/phase0-agent-reports/agent-05-self-host-truth.md`
