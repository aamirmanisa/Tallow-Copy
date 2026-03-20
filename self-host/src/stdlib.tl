// stdlib.tl -- Minimal standard library for the Tallow self-hosted compiler
//
// The self-hosted compiler runs inside the Rust-built tallow interpreter.
// It uses the interpreter's built-in functions for I/O:
//   - print(msg)           -- console output
//   - read_file(path)      -- file reading (returns Result)
//   - write_file(path, s)  -- file writing
//   - env.args()           -- command-line arguments
//   - env.get(name)        -- environment variables
//   - process.run(cmd, a)  -- execute a subprocess
//   - exit(code)           -- terminate with exit code
//
// The codegen (codegen.tl) emits LLVM IR that calls C runtime functions:
//   - printf       (for print)
//   - malloc/free  (for strings/arrays)
//   - strlen       (for string length)
//   - strcmp        (for string comparison)
//   - sprintf      (for string interpolation)
//   - memcpy       (for string concatenation)
//
// This file provides compile-time helper functions used by main.tl.

import types

// ── Version ────────────────────────────────────────────

fn tallow_sh_version() -> String {
    "0.1.0"
}

// ── Platform Detection ─────────────────────────────────

fn tallow_sh_target_triple() -> String {
    let os = env.get("OS")
    if os == "Windows_NT" {
        return "x86_64-pc-windows-msvc"
    }
    // Check for common Linux/macOS indicators
    let home = env.get("HOME")
    if home != "" {
        // Unix-like system
        let uname = env.get("OSTYPE")
        if uname == "darwin" {
            return "aarch64-apple-darwin"
        }
        return "x86_64-unknown-linux-gnu"
    }
    "x86_64-unknown-linux-gnu"
}

// ── Process helpers ───────────────────────────────────

// Safe wrapper around process.run that handles Err returns
// Returns a ProcessResult-like value: success=false if command not found
fn safe_run(cmd: String, args: []String) -> String {
    // process.run returns ProcessResult on success, Err on failure
    // We use match to safely distinguish them
    let r = process.run(cmd, args)
    let is_err = r match {
        Err(e) -> true
        _      -> false
    }
    if is_err {
        return "ERR"
    }
    // At this point r is a ProcessResult struct
    if r.status == 0 {
        return "OK"
    }
    "FAIL"
}

fn safe_run_output(cmd: String, args: []String) -> String {
    let r = process.run(cmd, args)
    let is_err = r match {
        Err(e) -> true
        _      -> false
    }
    if is_err {
        return ""
    }
    r.stdout
}

fn safe_run_status(cmd: String, args: []String) -> i32 {
    let r = process.run(cmd, args)
    let is_err = r match {
        Err(e) -> true
        _      -> false
    }
    if is_err {
        return -1
    }
    r.status
}

fn safe_run_stderr(cmd: String, args: []String) -> String {
    let r = process.run(cmd, args)
    let is_err = r match {
        Err(e) -> true
        _      -> false
    }
    if is_err {
        return ""
    }
    r.stderr
}

// ── Clang Discovery ────────────────────────────────────

fn tallow_sh_find_clang() -> String {
    // Try 'clang' first
    if safe_run("clang", ["--version"]) == "OK" {
        return "clang"
    }
    // Try versioned clang
    if safe_run("clang-18", ["--version"]) == "OK" {
        return "clang-18"
    }
    if safe_run("clang-17", ["--version"]) == "OK" {
        return "clang-17"
    }
    // Try gcc as fallback (can compile .ll files too)
    if safe_run("gcc", ["--version"]) == "OK" {
        return "gcc"
    }
    ""
}

// ── Compiler Feature Support ───────────────────────────

// Language features supported by the self-hosted compiler
fn tallow_sh_supported_features() -> []String {
    [
        "functions",
        "integer_arithmetic",
        "float_arithmetic",
        "string_literals",
        "string_interpolation",
        "boolean_logic",
        "if_else",
        "while_loops",
        "for_in_range",
        "let_var_bindings",
        "return_statements",
        "function_calls",
        "print_builtin",
        "recursive_functions",
        "comparison_operators",
        "compound_assignment",
        "array_literals",
        "unary_operators"
    ]
}

// Language features NOT yet in the self-hosted compiler
fn tallow_sh_unsupported_features() -> []String {
    [
        "structs_and_methods",
        "enums_and_match",
        "closures",
        "generics",
        "import_system",
        "array_map_operations",
        "string_interpolation_codegen",
        "legal_annotations",
        "agent_task_annotations",
        "privacy_types",
        "error_handling_result",
        "traits"
    ]
}

// ── Statistics ─────────────────────────────────────────

// Print a summary of the self-hosted compiler itself
fn tallow_sh_print_stats() {
    print("tallow-sh self-hosted compiler statistics:")
    print("  types.tl   -- 901 lines (Token, AST, Arena)")
    print("  lexer.tl   -- 541 lines (tokenizer)")
    print("  parser.tl  -- 1881 lines (recursive descent + Pratt)")
    print("  typeck.tl  -- 1232 lines (type checker)")
    print("  codegen.tl -- 1949 lines (LLVM IR emitter)")
    print("  main.tl    -- CLI entry point")
    print("  stdlib.tl  -- runtime support")
    print("  TOTAL      -- ~7,000 lines of Tallow compiling Tallow")
}
