# Nixe Self-Hosted Compiler

The Nixe compiler written in Nixe itself. This is the bootstrap compiler (`nixe-sh`) -- approximately 7,000 lines of Nixe that can lex, parse, type-check, and emit LLVM IR for a core subset of the language.

## Components

| File | Lines | Purpose |
|------|-------|---------|
| src/types.nx | 901 | Token, AST node types, Arena data structure |
| src/lexer.nx | 541 | Tokenizer with string interpolation support |
| src/parser.nx | 1881 | Recursive descent + Pratt expression parsing |
| src/typeck.nx | 1232 | Type checker with privacy type tracking |
| src/codegen.nx | 1949 | LLVM IR text emitter |
| src/main.nx | 450 | CLI entry point (build/run/check/emit-ir) |
| src/stdlib.nx | 187 | Runtime support and platform detection |
| bootstrap.nx | 171 | Bootstrap verification script |
| **Total** | **7,312** | |

## Usage

```bash
# Compile a .nx file to native binary
nixe run self-host/src/main.nx -- build myfile.nx

# Compile with custom output name
nixe run self-host/src/main.nx -- build myfile.nx -o myapp.exe

# Compile and immediately run
nixe run self-host/src/main.nx -- run myfile.nx

# Type-check only (no codegen, no binary)
nixe run self-host/src/main.nx -- check myfile.nx

# Emit LLVM IR to file
nixe run self-host/src/main.nx -- emit-ir myfile.nx

# Show version
nixe run self-host/src/main.nx -- version

# Show help
nixe run self-host/src/main.nx -- help

# Run bootstrap verification
nixe run self-host/bootstrap.nx
```

## Bootstrap Chain

```
Step 1: Rust compiler builds nixe.exe (the host compiler)
Step 2: nixe.exe interprets self-host/src/main.nx
Step 3: main.nx reads .nx source -> lexes -> parses -> type-checks -> emits .ll
Step 4: clang compiles .ll -> native binary (.exe)
Step 5: (Future) self-host compiles itself -> new nixe.exe
```

## Supported Language Subset

The self-hosted compiler handles the following Nixe features:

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
Source (.nx) -> Lexer -> Tokens -> Parser -> AST (Arena) -> Type Checker -> Codegen -> LLVM IR (.ll) -> clang -> Binary
```

All compiler phases use **state threading** -- immutable structs are passed through and returned from functions, avoiding mutation issues with Nixe's value semantics. The AST uses an **arena-based** design where all nodes live in flat arrays and cross-reference each other via integer indices.
