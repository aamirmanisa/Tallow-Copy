# Tallow Self-Hosted Compiler

The Tallow compiler written in Tallow itself. This is the bootstrap compiler (`tallow-sh`) -- approximately 10,000 lines of Tallow (10,148 measured `wc -l` on 2026-09-05) that can lex, parse, type-check, and emit LLVM IR for a core subset of the language.

> Counts below were re-measured with `wc -l` on 2026-09-05 (C6 docs wave). The 2026-09-05 CAP10 audit recorded 10,073 total; the delta vs 10,148 is ongoing tree edits. `src/codegen.tl` = 4,250 lines verified.

## Components

| File | Lines | Purpose |
|------|-------|---------|
| src/types.tl | 901 | Token, AST node types, Arena data structure |
| src/lexer.tl | 541 | Tokenizer with string interpolation support |
| src/parser.tl | 1881 | Recursive descent + Pratt expression parsing |
| src/typeck.tl | 1443 | Type checker with privacy type tracking |
| src/codegen.tl | 4250 | LLVM IR text emitter |
| src/main.tl | 595 | CLI entry point (build/run/check/emit-ir) |
| src/stdlib.tl | 187 | Runtime support and platform detection |
| bootstrap.tl | 175 | Bootstrap verification script |
| tests/ (6 programs) | 175 | Gap-test corpus — see orphan note below |
| **Total** | **10,148** | All `.tl` under `self-host/`, measured 2026-09-05 |

## Orphaned gap tests (report-only)

`self-host/tests/` holds six orphaned gap-test programs — `basic_test.tl`, `comprehensive.tl`, `gap7_if_let.tl`, `gap8_try.tl`, `gap10_legal.tl`, `gap_match_enum.tl` — referenced by **nothing**: `bootstrap.tl` only self-tests via an inline `_bootstrap_test.tl` plus a `tallow run self-host/src/main.tl -- build` round-trip. No runner executes them (2026-09-05 CAP10 audit; six files measured — the audit brief cited seven). Report-only per the C6 docs wave: no runner added, no files deleted.

## Usage

```bash
# Compile a .tl file to native binary
tallow run self-host/src/main.tl -- build myfile.tl

# Compile with custom output name
tallow run self-host/src/main.tl -- build myfile.tl -o myapp.exe

# Compile and immediately run
tallow run self-host/src/main.tl -- run myfile.tl

# Type-check only (no codegen, no binary)
tallow run self-host/src/main.tl -- check myfile.tl

# Emit LLVM IR to file
tallow run self-host/src/main.tl -- emit-ir myfile.tl

# Show version
tallow run self-host/src/main.tl -- version

# Show help
tallow run self-host/src/main.tl -- help

# Run bootstrap verification
tallow run self-host/bootstrap.tl
```

## Bootstrap Chain

```
Step 1: Rust compiler builds tallow.exe (the host compiler)
Step 2: tallow.exe interprets self-host/src/main.tl
Step 3: main.tl reads .tl source -> lexes -> parses -> type-checks -> emits .ll
Step 4: clang compiles .ll -> native binary (.exe)
Step 5: (Future) self-host compiles itself -> new tallow.exe
```

## Supported Language Subset

The self-hosted compiler handles the following Tallow features:

- Functions with typed parameters and return types
- Integer and float arithmetic (`+`, `-`, `*`, `/`, `%`)
- Comparison operators (`==`, `!=`, `<`, `>`, `<=`, `>=`)
- Logical operators (`&&`, `||`, `!`)
- If/else/else-if control flow
- While loops
- For-in-range loops
- Let (immutable) and var (mutable) bindings
- Return statements
- Function calls (including recursion)
- `print()` builtin for strings and integers
- String literals
- String interpolation (via sprintf in IR)
- Boolean literals and logic
- Array literals
- Compound assignment (`+=`, `-=`, `*=`, `/=`)
- Unary operators (`-`, `!`)

## Not Yet Supported

- Structs and methods
- Enums and match expressions
- Closures
- Generics
- Import system (multi-file compilation)
- Array/Map method chains
- `@legal` / `@agent_task` annotations
- Privacy type enforcement in codegen
- Result/Option types
- Traits

## Architecture

The compiler follows a classic pipeline:

```
Source (.tl) -> Lexer -> Tokens -> Parser -> AST (Arena) -> Type Checker -> Codegen -> LLVM IR (.ll) -> clang -> Binary
```

All compiler phases use **state threading** -- immutable structs are passed through and returned from functions, avoiding mutation issues with Tallow's value semantics. The AST uses an **arena-based** design where all nodes live in flat arrays and cross-reference each other via integer indices.
