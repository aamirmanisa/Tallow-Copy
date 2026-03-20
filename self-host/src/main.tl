// main.tl -- Tallow self-hosted compiler CLI entry point
//
// This is the bootstrap compiler: a Tallow compiler written in Tallow.
// It reads .tl source files, lexes, parses, type-checks, and emits
// LLVM IR that can be compiled to a native binary via clang.
//
// Usage:
//   tallow run self-host/src/main.tl -- build <file.tl>     # compile to .exe
//   tallow run self-host/src/main.tl -- run <file.tl>       # compile + run
//   tallow run self-host/src/main.tl -- check <file.tl>     # type-check only
//   tallow run self-host/src/main.tl -- emit-ir <file.tl>   # output .ll file
//   tallow run self-host/src/main.tl -- version             # show version
//   tallow run self-host/src/main.tl -- help                # show help

import types
import lexer
import parser
import typeck
import codegen
import stdlib

fn show_help() {
    print("tallow-sh: the Tallow self-hosted compiler")
    print("")
    print("Usage:")
    print("  tallow run self-host/src/main.tl -- <command> [options]")
    print("")
    print("Commands:")
    print("  build <file.tl> [-o <output>]   Compile to native binary")
    print("  run <file.tl>                   Compile and execute")
    print("  check <file.tl>                 Type-check only (no codegen)")
    print("  emit-ir <file.tl> [-o <file>]   Emit LLVM IR to file")
    print("  version                         Show version info")
    print("  help                            Show this help message")
    print("")
    print("Options:")
    print("  -o <file>       Output file path")
    print("  --emit-tokens   Print token stream (with build/check)")
    print("  --emit-ast      Print AST summary (with build/check)")
    print("")
    print("Compiler phases:")
    print("  [x] types.tl   -- Core types and Arena (901 lines)")
    print("  [x] lexer.tl   -- Tokenizer (541 lines)")
    print("  [x] parser.tl  -- Recursive descent + Pratt (1881 lines)")
    print("  [x] typeck.tl  -- Type checker (1232 lines)")
    print("  [x] codegen.tl -- LLVM IR emitter (1949 lines)")
    print("  [x] stdlib.tl  -- Runtime support")
}

fn show_version() {
    let ver = tallow_sh_version()
    print("tallow-sh {ver} (self-hosted compiler)")
    print("Target: {tallow_sh_target_triple()}")
}

// ── Import resolution (Gap 9) ──
//
// When an import statement is encountered, read the imported file,
// lex + parse it, and merge its arena nodes into the current program.
// This is a simple single-level import (no circular import detection yet).

fn get_base_dir(file_path: String) -> String {
    // Find the last '/' or '\' and return everything before it
    var last_sep = -1
    var i = 0
    while i < file_path.len {
        let c = file_path.substring(i, i + 1)
        if c == "/" || c == "\\" {
            last_sep = i
        }
        i = i + 1
    }
    if last_sep >= 0 {
        return file_path.substring(0, last_sep + 1)
    }
    ""
}

fn resolve_imports(program: Program) -> Program {
    let base_dir = get_base_dir(program.source_file)
    var arena = program.arena
    var imported_count = 0

    // Scan for IK_IMPORT items
    var i = 0
    while i < arena.items.len {
        let item = arena.items[i]
        if item.kind == IK_IMPORT {
            let import_path = item.str_val
            if import_path != "" {
                // Resolve relative to source file's directory
                let full_path = base_dir + import_path + ".tl"
                if let Ok(import_source) = read_file(full_path) {
                    print("  import: {import_path} ({import_source.len} bytes)")
                    let import_tokens = lex(import_source, full_path)
                    let import_result = parse(import_tokens, full_path)
                    let import_diags = get_parse_diagnostics(import_result)
                    if !import_diags.has_errors {
                        // Merge imported arena into current arena
                        // For simplicity, we merge items (declarations) only.
                        // The imported program's fn_decls, struct_decls, etc.
                        // need to be offset-adjusted. This is a simplified
                        // merge that just adds imported items.
                        let imp_arena = import_result.program.arena
                        let fn_offset = arena.fn_decls.len
                        let struct_offset = arena.struct_decls.len
                        let enum_offset = arena.enum_decls.len
                        let impl_offset = arena.impl_decls.len
                        let const_offset = arena.const_decls.len

                        // Append declaration arrays
                        var fi = 0
                        while fi < imp_arena.fn_decls.len {
                            arena = Arena { ...arena, fn_decls: arena.fn_decls + [imp_arena.fn_decls[fi]] }
                            fi = fi + 1
                        }
                        fi = 0
                        while fi < imp_arena.struct_decls.len {
                            arena = Arena { ...arena, struct_decls: arena.struct_decls + [imp_arena.struct_decls[fi]] }
                            fi = fi + 1
                        }
                        fi = 0
                        while fi < imp_arena.enum_decls.len {
                            arena = Arena { ...arena, enum_decls: arena.enum_decls + [imp_arena.enum_decls[fi]] }
                            fi = fi + 1
                        }
                        fi = 0
                        while fi < imp_arena.const_decls.len {
                            arena = Arena { ...arena, const_decls: arena.const_decls + [imp_arena.const_decls[fi]] }
                            fi = fi + 1
                        }

                        // Append items with adjusted indices
                        var ii = 0
                        while ii < imp_arena.items.len {
                            let imp_item = imp_arena.items[ii]
                            if imp_item.kind == IK_FN {
                                arena = Arena { ...arena, items: arena.items + [ItemNode { kind: IK_FN, span: imp_item.span, idx: imp_item.idx + fn_offset, str_val: "" }] }
                            }
                            if imp_item.kind == IK_STRUCT {
                                arena = Arena { ...arena, items: arena.items + [ItemNode { kind: IK_STRUCT, span: imp_item.span, idx: imp_item.idx + struct_offset, str_val: "" }] }
                            }
                            if imp_item.kind == IK_ENUM {
                                arena = Arena { ...arena, items: arena.items + [ItemNode { kind: IK_ENUM, span: imp_item.span, idx: imp_item.idx + enum_offset, str_val: "" }] }
                            }
                            if imp_item.kind == IK_CONST {
                                arena = Arena { ...arena, items: arena.items + [ItemNode { kind: IK_CONST, span: imp_item.span, idx: imp_item.idx + const_offset, str_val: "" }] }
                            }
                            ii = ii + 1
                        }

                        // Also merge sub-arrays needed by declarations
                        fi = 0
                        while fi < imp_arena.params.len {
                            arena = Arena { ...arena, params: arena.params + [imp_arena.params[fi]] }
                            fi = fi + 1
                        }
                        fi = 0
                        while fi < imp_arena.fields.len {
                            arena = Arena { ...arena, fields: arena.fields + [imp_arena.fields[fi]] }
                            fi = fi + 1
                        }
                        fi = 0
                        while fi < imp_arena.types.len {
                            arena = Arena { ...arena, types: arena.types + [imp_arena.types[fi]] }
                            fi = fi + 1
                        }
                        fi = 0
                        while fi < imp_arena.exprs.len {
                            arena = Arena { ...arena, exprs: arena.exprs + [imp_arena.exprs[fi]] }
                            fi = fi + 1
                        }
                        fi = 0
                        while fi < imp_arena.stmts.len {
                            arena = Arena { ...arena, stmts: arena.stmts + [imp_arena.stmts[fi]] }
                            fi = fi + 1
                        }
                        fi = 0
                        while fi < imp_arena.variants.len {
                            arena = Arena { ...arena, variants: arena.variants + [imp_arena.variants[fi]] }
                            fi = fi + 1
                        }

                        imported_count = imported_count + 1
                    }
                }
            }
        }
        i = i + 1
    }

    if imported_count > 0 {
        print("  resolved {imported_count} imports")
    }
    Program { ...program, arena: arena }
}

// ── Compile pipeline: lex -> parse -> typecheck -> codegen ──

fn compile_file(source_file: String, output_file: String, emit_tokens: bool, emit_ast: bool) -> String {
    if let Ok(source) = read_file(source_file) {
        let byte_count = source.len
        print("tallow-sh: compiling {source_file} ({byte_count} bytes)")

        // -- Lex --
        let tokens = lex(source, source_file)
        let token_count = tokens.len
        print("  tokens: {token_count}")

        if emit_tokens {
            var ti = 0
            while ti < token_count {
                let t = tokens[ti]
                let kind_name = token_name(t.kind)
                let val = t.value
                let ln = t.line
                print("  [{ti}] {kind_name} = \"{val}\" (line {ln})")
                ti = ti + 1
            }
            return ""
        }

        // -- Parse --
        print("  parsing...")
        let result = parse(tokens, source_file)
        let diags = get_parse_diagnostics(result)
        var program = result.program

        if diags.has_errors {
            print("")
            print_diagnostics(diags)
            print("")
            print("tallow-sh: parse failed with errors")
            return ""
        }

        // -- Resolve Imports (Gap 9) --
        program = resolve_imports(program)

        print_ast_summary(program)

        if emit_ast {
            print("")
            print("tallow-sh: AST dump complete")
            return ""
        }

        // -- Type Check --
        print("  type checking...")
        let tc_result = check_program(program)
        let tc_diags = get_typecheck_diagnostics(tc_result)

        if tc_diags.has_errors {
            print("")
            print_diagnostics(tc_diags)
            print("")
            print("tallow-sh: type check failed with errors")
            return ""
        }

        let tc_count = tc_diags.items.len
        if tc_count > 0 {
            print("  type check: {tc_count} warnings")
            print_diagnostics(tc_diags)
        } else {
            print("  type check: OK")
        }

        // -- Codegen --
        print("  generating LLVM IR...")
        let ir_output = codegen(program)
        let ir_size = ir_output.len
        print("  IR: {ir_size} bytes")

        // -- Count stats for summary --
        let fn_count = count_functions(program)
        let line_count = count_lines(source)

        // -- Write .ll file --
        var ll_path = output_file
        if ll_path == "" {
            ll_path = output_path_from_input(source_file)
        }
        write_file(ll_path, ir_output)
        print("  IR written: {ll_path}")

        // Return the .ll path and stats as a formatted string
        return "{ll_path}|{line_count}|{fn_count}"
    } else {
        print("error: could not read file: {source_file}")
        return ""
    }
}

fn count_functions(program: Program) -> i32 {
    var count = 0
    var i = 0
    while i < program.arena.items.len {
        if program.arena.items[i].kind == IK_FN {
            count = count + 1
        }
        i = i + 1
    }
    count
}

fn count_lines(source: String) -> i32 {
    var count = 1
    var i = 0
    while i < source.len {
        if source.substring(i, i + 1) == "\n" {
            count = count + 1
        }
        i = i + 1
    }
    count
}

fn find_clang() -> String {
    let clang = tallow_sh_find_clang()
    if clang == "" {
        print("error: clang not found in PATH")
        print("  Install LLVM/Clang and ensure 'clang' is available")
        return ""
    }
    clang
}

fn ll_to_exe(ll_path: String, exe_path: String) -> bool {
    let clang = find_clang()
    if clang == "" {
        return false
    }
    print("  linking: {clang} -o {exe_path} {ll_path}")
    let status = safe_run_status(clang, ["-o", exe_path, ll_path])
    if status != 0 {
        print("error: clang failed (exit {status})")
        let err_out = safe_run_stderr(clang, ["-o", exe_path, ll_path])
        if err_out != "" {
            print(err_out)
        }
        return false
    }
    true
}

fn exe_path_from_ll(ll_path: String) -> String {
    // Strip .ll and add .exe
    if ll_path.ends_with(".ll") {
        return ll_path.substring(0, ll_path.len - 3) + ".exe"
    }
    ll_path + ".exe"
}

fn exe_path_from_source(source_file: String, output_arg: String) -> String {
    if output_arg != "" {
        return output_arg
    }
    if source_file.ends_with(".tl") {
        return source_file.substring(0, source_file.len - 3) + ".exe"
    }
    source_file + ".exe"
}

// ── Command handlers ──

fn cmd_build(source_file: String, output_file: String, emit_tokens: bool, emit_ast: bool) {
    let info = compile_file(source_file, "", emit_tokens, emit_ast)
    if info == "" {
        return ""
    }

    // Parse info: "ll_path|line_count|fn_count"
    let parts = info.split("|")
    let ll_path = parts[0]
    let line_count = parts[1]
    let fn_count = parts[2]

    let exe = exe_path_from_source(source_file, output_file)
    let ok = ll_to_exe(ll_path, exe)
    if ok {
        print("")
        print("tallow-sh: Compiled {line_count} lines, {fn_count} functions -> {exe}")
    }
}

fn cmd_run(source_file: String) {
    let info = compile_file(source_file, "", false, false)
    if info == "" {
        return ""
    }

    let parts = info.split("|")
    let ll_path = parts[0]

    let exe = exe_path_from_source(source_file, "")
    let ok = ll_to_exe(ll_path, exe)
    if !ok {
        return ""
    }

    print("")
    print("tallow-sh: running {exe}")
    print("--- output ---")
    let run_out = safe_run_output(exe, [])
    if run_out != "" {
        print(run_out)
    }
    let run_status = safe_run_status(exe, [])
    if run_status != 0 {
        print("--- exited with code {run_status} ---")
    }
}

fn cmd_check(source_file: String, emit_tokens: bool, emit_ast: bool) {
    if let Ok(source) = read_file(source_file) {
        let byte_count = source.len
        print("tallow-sh: checking {source_file} ({byte_count} bytes)")

        // -- Lex --
        let tokens = lex(source, source_file)
        let token_count = tokens.len
        print("  tokens: {token_count}")

        if emit_tokens {
            var ti = 0
            while ti < token_count {
                let t = tokens[ti]
                let kind_name = token_name(t.kind)
                let val = t.value
                let ln = t.line
                print("  [{ti}] {kind_name} = \"{val}\" (line {ln})")
                ti = ti + 1
            }
            return ""
        }

        // -- Parse --
        print("  parsing...")
        let result = parse(tokens, source_file)
        let diags = get_parse_diagnostics(result)
        let program = result.program

        if diags.has_errors {
            print("")
            print_diagnostics(diags)
            print("")
            print("tallow-sh: parse failed with errors")
            return ""
        }

        print_ast_summary(program)

        if emit_ast {
            return ""
        }

        // -- Type Check --
        print("  type checking...")
        let tc_result = check_program(program)
        let tc_diags = get_typecheck_diagnostics(tc_result)

        if tc_diags.has_errors {
            print("")
            print_diagnostics(tc_diags)
            print("")
            print("tallow-sh: type check failed with errors")
            return ""
        }

        let tc_count = tc_diags.items.len
        if tc_count > 0 {
            print("  type check: {tc_count} warnings")
            print_diagnostics(tc_diags)
        } else {
            print("  type check: OK")
        }

        print("")
        print("tallow-sh: check passed")
    } else {
        print("error: could not read file: {source_file}")
    }
}

fn cmd_emit_ir(source_file: String, output_file: String) {
    let info = compile_file(source_file, "", false, false)
    if info == "" {
        return ""
    }

    let parts = info.split("|")
    let ll_path = parts[0]

    // If user specified an output file, copy the .ll there
    if output_file != "" && output_file != ll_path {
        if let Ok(ir_content) = read_file(ll_path) {
            write_file(output_file, ir_content)
            print("  IR copied to: {output_file}")
        }
    }

    print("")
    print("tallow-sh: IR emitted to {ll_path}")
}

// ── Main ──

fn main() {
    let args = env.args()

    if args.len < 1 {
        show_help()
        return ""
    }

    let command = args[0]

    // Parse options from remaining args
    var source_file = ""
    var output_file = ""
    var emit_tokens = false
    var emit_ast = false
    var i = 1
    while i < args.len {
        if args[i] == "-o" {
            if i + 1 < args.len {
                output_file = args[i + 1]
                i = i + 1
            }
        } else if args[i] == "--emit-tokens" {
            emit_tokens = true
        } else if args[i] == "--emit-ast" {
            emit_ast = true
        } else if source_file == "" {
            source_file = args[i]
        }
        i = i + 1
    }

    if command == "version" {
        show_version()
        return ""
    }

    if command == "help" || command == "--help" || command == "-h" {
        show_help()
        return ""
    }

    if command == "build" {
        if source_file == "" {
            print("error: build requires a source file")
            print("  usage: tallow-sh build <file.tl> [-o output]")
            return ""
        }
        cmd_build(source_file, output_file, emit_tokens, emit_ast)
        return ""
    }

    if command == "run" {
        if source_file == "" {
            print("error: run requires a source file")
            print("  usage: tallow-sh run <file.tl>")
            return ""
        }
        cmd_run(source_file)
        return ""
    }

    if command == "check" {
        if source_file == "" {
            print("error: check requires a source file")
            print("  usage: tallow-sh check <file.tl>")
            return ""
        }
        cmd_check(source_file, emit_tokens, emit_ast)
        return ""
    }

    if command == "emit-ir" {
        if source_file == "" {
            print("error: emit-ir requires a source file")
            print("  usage: tallow-sh emit-ir <file.tl> [-o output.ll]")
            return ""
        }
        cmd_emit_ir(source_file, output_file)
        return ""
    }

    // Unknown command -- show help
    print("error: unknown command '{command}'")
    print("")
    show_help()
}
