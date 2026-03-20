// codegen.tl -- LLVM IR code generator for the Tallow self-hosted compiler
//
// Takes an Arena-based AST (from parser.tl) and emits LLVM IR text (.ll files)
// that clang can compile to native binaries.
//
// Architecture:
//   - CodegenState is threaded through all functions (same pattern as typeck)
//   - Phase 1: Collect string literals + function signatures
//   - Phase 2: Emit module header, external declarations, string constants
//   - Phase 3: Emit each function definition
//   - Phase 4: Emit main() entry point wrapper
//
// Scope (core subset):
//   - Function definitions with integer/string/bool/float params and returns
//   - Integer arithmetic: add, sub, mul, sdiv, srem
//   - Float arithmetic: fadd, fsub, fmul, fdiv
//   - Comparisons: icmp eq/ne/slt/sgt/sle/sge, fcmp oeq/one/olt/ogt/ole/oge
//   - String literals as global constants
//   - Variables (let/var) via alloca/store/load
//   - If/else with branching
//   - While loops
//   - For loops over ranges (converted to while)
//   - Function calls
//   - Return statements + implicit return
//   - print() builtin (strings and integers)
//   - Boolean operators: and, or, xor on i1
//   - Unary negation and logical not
//   - String interpolation via sprintf
//   - Array literals via malloc
//   - Compound assignment (+=, -=, etc.)

import types

// ======================================================================
//  CodegenState -- threaded through all codegen functions
// ======================================================================

// A registered string constant
struct StringEntry {
    text: String,
    idx:  i32,
}

// A variable in the current function: alloca register + type
struct VarEntry {
    name:     String,
    reg:      String,     // alloca register, e.g. "%x.addr"
    var_type: String,     // "i64", "double", "ptr", "i1"
}

// A function signature for call emission
struct CgFnSig {
    name:        String,
    param_types: []String,   // LLVM types: "i64", "ptr", etc.
    ret_type:    String,     // "i64", "void", "ptr", etc.
    param_count: i32,
}

// The result of emitting an expression: (register name, type)
struct EmitResult {
    cg:       CodegenState,
    reg:      String,
    reg_type: String,
}

// Loop context for break/continue
struct LoopCtx {
    cond_label: String,
    end_label:  String,
}

// Enum variant info: enum name + variant list for discriminant resolution
struct EnumInfo {
    enum_name:   String,
    variants:    []String,   // variant names in order (index = discriminant)
    max_payload: i32,        // max number of payload fields across all variants
}

// Impl method mapping: struct_name -> list of method fn_decl indices
struct ImplMethodEntry {
    struct_name: String,
    method_name: String,
    fn_idx:      i32,        // index into fn_decls[]
}

struct CodegenState {
    output:       String,         // accumulated LLVM IR for function bodies
    globals:      String,         // global declarations (strings, externs)
    strings:      []StringEntry,  // string constant pool
    string_count: i32,
    label_count:  i32,
    reg_count:    i32,
    vars:         []VarEntry,     // variable table for current function
    fn_sigs:      []CgFnSig,     // function signature table
    arena:        Arena,          // the AST
    indent:       String,         // current indentation
    loop_stack:   []LoopCtx,     // loop context stack for break/continue
    has_main:     bool,           // whether a main() function was found
    enums:        []EnumInfo,     // enum declarations for discriminant lookup
    impl_methods: []ImplMethodEntry,  // impl method mappings
    lifted:       String,         // lifted closure function definitions
    closure_count: i32,           // counter for unique closure names
}

// ======================================================================
//  CodegenState constructors and helpers
// ======================================================================

fn new_cg(arena: Arena) -> CodegenState {
    CodegenState {
        output:       "",
        globals:      "",
        strings:      [],
        string_count: 0,
        label_count:  0,
        reg_count:    0,
        vars:         [],
        fn_sigs:      [],
        arena:        arena,
        indent:       "  ",
        loop_stack:   [],
        has_main:     false,
        enums:        [],
        impl_methods: [],
        lifted:       "",
        closure_count: 0,
    }
}

fn cg_emit(cg: CodegenState, line: String) -> CodegenState {
    CodegenState { ...cg, output: cg.output + cg.indent + line + "\n" }
}

fn cg_emit_raw(cg: CodegenState, line: String) -> CodegenState {
    CodegenState { ...cg, output: cg.output + line + "\n" }
}

fn cg_emit_global(cg: CodegenState, line: String) -> CodegenState {
    CodegenState { ...cg, globals: cg.globals + line + "\n" }
}

fn cg_next_reg(cg: CodegenState) -> (CodegenState, String) {
    let name = "%r" + to_string(cg.reg_count)
    let cg2 = CodegenState { ...cg, reg_count: cg.reg_count + 1 }
    return (cg2, name)
}

fn cg_next_label(cg: CodegenState, prefix: String) -> (CodegenState, String) {
    let name = prefix + "." + to_string(cg.label_count)
    let cg2 = CodegenState { ...cg, label_count: cg.label_count + 1 }
    return (cg2, name)
}

fn cg_add_string(cg: CodegenState, s: String) -> (CodegenState, i32) {
    // Check if already exists
    var i = 0
    while i < cg.strings.len {
        if cg.strings[i].text == s {
            return (cg, cg.strings[i].idx)
        }
        i = i + 1
    }
    let idx = cg.string_count
    let entry = StringEntry { text: s, idx: idx }
    let cg2 = CodegenState { ...cg,
        strings: cg.strings + [entry],
        string_count: idx + 1,
    }
    return (cg2, idx)
}

fn cg_reset_fn(cg: CodegenState) -> CodegenState {
    CodegenState { ...cg,
        reg_count:  0,
        vars:       [],
        loop_stack: [],
    }
}

fn cg_add_var(cg: CodegenState, name: String, reg: String, var_type: String) -> CodegenState {
    let entry = VarEntry { name: name, reg: reg, var_type: var_type }
    CodegenState { ...cg, vars: cg.vars + [entry] }
}

fn cg_lookup_var(cg: CodegenState, name: String) -> VarEntry {
    // Search backwards (inner scope shadows outer)
    var i = cg.vars.len - 1
    while i >= 0 {
        if cg.vars[i].name == name {
            return cg.vars[i]
        }
        i = i - 1
    }
    VarEntry { name: "", reg: "", var_type: "" }
}

fn cg_add_fn_sig(cg: CodegenState, sig: CgFnSig) -> CodegenState {
    CodegenState { ...cg, fn_sigs: cg.fn_sigs + [sig] }
}

fn cg_lookup_fn(cg: CodegenState, name: String) -> CgFnSig {
    var i = cg.fn_sigs.len - 1
    while i >= 0 {
        if cg.fn_sigs[i].name == name {
            return cg.fn_sigs[i]
        }
        i = i - 1
    }
    CgFnSig { name: "", param_types: [], ret_type: "", param_count: 0 }
}

fn cg_push_loop(cg: CodegenState, cond: String, end_l: String) -> CodegenState {
    let ctx = LoopCtx { cond_label: cond, end_label: end_l }
    CodegenState { ...cg, loop_stack: cg.loop_stack + [ctx] }
}

fn cg_pop_loop(cg: CodegenState) -> CodegenState {
    if cg.loop_stack.len == 0 { return cg }
    var new_stack: []LoopCtx = []
    var i = 0
    while i < cg.loop_stack.len - 1 {
        new_stack = new_stack + [cg.loop_stack[i]]
        i = i + 1
    }
    CodegenState { ...cg, loop_stack: new_stack }
}

fn cg_current_loop(cg: CodegenState) -> LoopCtx {
    if cg.loop_stack.len == 0 {
        return LoopCtx { cond_label: "", end_label: "" }
    }
    cg.loop_stack[cg.loop_stack.len - 1]
}

// ── Enum helpers ─────────────────────────────────────────────────────

fn cg_lookup_enum(cg: CodegenState, name: String) -> EnumInfo {
    var i = 0
    while i < cg.enums.len {
        if cg.enums[i].enum_name == name {
            return cg.enums[i]
        }
        i = i + 1
    }
    EnumInfo { enum_name: "", variants: [], max_payload: 0 }
}

fn cg_variant_discriminant(cg: CodegenState, variant_name: String) -> i64 {
    // Search all enums for this variant name, return its index
    var ei = 0
    while ei < cg.enums.len {
        var vi = 0
        while vi < cg.enums[ei].variants.len {
            if cg.enums[ei].variants[vi] == variant_name {
                return vi
            }
            vi = vi + 1
        }
        ei = ei + 1
    }
    -1
}

fn cg_variant_enum_name(cg: CodegenState, variant_name: String) -> String {
    var ei = 0
    while ei < cg.enums.len {
        var vi = 0
        while vi < cg.enums[ei].variants.len {
            if cg.enums[ei].variants[vi] == variant_name {
                return cg.enums[ei].enum_name
            }
            vi = vi + 1
        }
        ei = ei + 1
    }
    ""
}

fn cg_variant_max_payload(cg: CodegenState, variant_name: String) -> i32 {
    var ei = 0
    while ei < cg.enums.len {
        var vi = 0
        while vi < cg.enums[ei].variants.len {
            if cg.enums[ei].variants[vi] == variant_name {
                return cg.enums[ei].max_payload
            }
            vi = vi + 1
        }
        ei = ei + 1
    }
    0
}

fn cg_is_variant_name(cg: CodegenState, name: String) -> bool {
    var ei = 0
    while ei < cg.enums.len {
        var vi = 0
        while vi < cg.enums[ei].variants.len {
            if cg.enums[ei].variants[vi] == name {
                return true
            }
            vi = vi + 1
        }
        ei = ei + 1
    }
    false
}

// ── Impl method helpers ──────────────────────────────────────────────

fn cg_lookup_impl_method(cg: CodegenState, struct_name: String, method_name: String) -> i32 {
    var i = 0
    while i < cg.impl_methods.len {
        if cg.impl_methods[i].struct_name == struct_name && cg.impl_methods[i].method_name == method_name {
            return cg.impl_methods[i].fn_idx
        }
        i = i + 1
    }
    -1
}

// ======================================================================
//  Type mapping: Tallow type name -> LLVM IR type
// ======================================================================

fn tallow_type_to_llvm(type_name: String) -> String {
    if type_name == "i32"    { return "i64" }  // promote i32 to i64 for simplicity
    if type_name == "i64"    { return "i64" }
    if type_name == "i8"     { return "i64" }
    if type_name == "i16"    { return "i64" }
    if type_name == "u8"     { return "i64" }
    if type_name == "u16"    { return "i64" }
    if type_name == "u32"    { return "i64" }
    if type_name == "u64"    { return "i64" }
    if type_name == "isize"  { return "i64" }
    if type_name == "usize"  { return "i64" }
    if type_name == "f32"    { return "double" }
    if type_name == "f64"    { return "double" }
    if type_name == "bool"   { return "i1" }
    if type_name == "String" { return "ptr" }
    if type_name == ""       { return "void" }
    if type_name == "()"     { return "void" }
    // Note: enum/struct types with payloads resolved in resolve_return_type
    // which has access to CodegenState. This default catches simple enums.
    "i64"
}

fn resolve_return_type(cg: CodegenState, type_idx: i32) -> String {
    if type_idx < 0 { return "void" }
    if type_idx >= cg.arena.types.len { return "i64" }
    let tnode = cg.arena.types[type_idx]
    if tnode.kind == TEK_NAMED {
        // Check if the type is an enum with data variants -> return ptr
        let ei = cg_lookup_enum(cg, tnode.str_val)
        if ei.enum_name != "" && ei.max_payload > 0 {
            return "ptr"
        }
        return tallow_type_to_llvm(tnode.str_val)
    }
    "i64"
}

fn resolve_type_name_cg(cg: CodegenState, type_idx: i32) -> String {
    if type_idx < 0 { return "" }
    if type_idx >= cg.arena.types.len { return "unknown" }
    let tnode = cg.arena.types[type_idx]
    if tnode.kind == TEK_NAMED {
        return tnode.str_val
    }
    if tnode.kind == TEK_SLICE {
        return "slice"
    }
    if tnode.kind == TEK_GENERIC {
        // Generic type like Result<i64> - return base name
        return tnode.str_val
    }
    "unknown"
}

// Enhanced type mapping that knows about enums
fn tallow_type_to_llvm_cg(cg: CodegenState, type_name: String) -> String {
    // Check if type_name is an enum with data variants
    let ei = cg_lookup_enum(cg, type_name)
    if ei.enum_name != "" && ei.max_payload > 0 {
        return "ptr"
    }
    tallow_type_to_llvm(type_name)
}

// ======================================================================
//  LLVM string escaping
// ======================================================================

fn escape_llvm_string(s: String) -> String {
    var result = ""
    var i = 0
    while i < s.len {
        let c = s.substring(i, i + 1)
        if c == "\n" {
            result = result + "\\0A"
        } else if c == "\r" {
            result = result + "\\0D"
        } else if c == "\t" {
            result = result + "\\09"
        } else if c == "\\" {
            result = result + "\\5C"
        } else if c == "\"" {
            result = result + "\\22"
        } else {
            result = result + c
        }
        i = i + 1
    }
    result
}

// ======================================================================
//  Phase 1: Collect function signatures
// ======================================================================

fn collect_fn_signatures(cg: CodegenState) -> CodegenState {
    var s = cg
    var i = 0
    while i < s.arena.items.len {
        let item = s.arena.items[i]
        if item.kind == IK_FN {
            let fd = s.arena.fn_decls[item.idx]
            var param_types: []String = []
            var pi = 0
            while pi < fd.params_count {
                let param = s.arena.params[fd.params_start + pi]
                let pt = resolve_type_name_cg(s, param.type_idx)
                let llvm_t = tallow_type_to_llvm_cg(s, pt)
                param_types = param_types + [llvm_t]
                pi = pi + 1
            }
            let ret = resolve_return_type(s, fd.return_type)
            let sig = CgFnSig {
                name:        fd.name,
                param_types: param_types,
                ret_type:    ret,
                param_count: fd.params_count,
            }
            s = cg_add_fn_sig(s, sig)
            if fd.name == "main" {
                s = CodegenState { ...s, has_main: true }
            }
        }

        // Collect enum declarations
        if item.kind == IK_ENUM {
            let ed = s.arena.enum_decls[item.idx]
            var variant_names: []String = []
            var max_payload: i32 = 0
            var vi = 0
            while vi < ed.variants_count {
                let v = s.arena.variants[ed.variants_start + vi]
                variant_names = variant_names + [v.name]
                if v.fields_count > max_payload {
                    max_payload = v.fields_count
                }
                vi = vi + 1
            }
            let ei = EnumInfo {
                enum_name:   ed.name,
                variants:    variant_names,
                max_payload: max_payload,
            }
            s = CodegenState { ...s, enums: s.enums + [ei] }
        }

        // Collect impl block method signatures
        if item.kind == IK_IMPL {
            let imp = s.arena.impl_decls[item.idx]
            var mi = 0
            while mi < imp.methods_count {
                let fd = s.arena.fn_decls[imp.methods_start + mi]
                let mangled_name = imp.target_name + "::" + fd.name

                // Build param types: first param is self (ptr), then the rest
                var param_types: []String = []
                var pi = 0
                while pi < fd.params_count {
                    let param = s.arena.params[fd.params_start + pi]
                    let pname = param.name
                    if pname == "self" {
                        param_types = param_types + ["ptr"]
                    } else {
                        let pt = resolve_type_name_cg(s, param.type_idx)
                        let llvm_t = tallow_type_to_llvm(pt)
                        param_types = param_types + [llvm_t]
                    }
                    pi = pi + 1
                }

                let ret = resolve_return_type(s, fd.return_type)
                let sig = CgFnSig {
                    name:        mangled_name,
                    param_types: param_types,
                    ret_type:    ret,
                    param_count: fd.params_count,
                }
                s = cg_add_fn_sig(s, sig)

                let entry = ImplMethodEntry {
                    struct_name: imp.target_name,
                    method_name: fd.name,
                    fn_idx:      imp.methods_start + mi,
                }
                s = CodegenState { ...s, impl_methods: s.impl_methods + [entry] }
                mi = mi + 1
            }
        }
        i = i + 1
    }
    s
}

// ======================================================================
//  Phase 2: Emit module header + external declarations
// ======================================================================

fn emit_header(cg: CodegenState) -> CodegenState {
    var s = cg
    s = cg_emit_global(s, "; Generated by Tallow self-hosted compiler")
    s = cg_emit_global(s, "target datalayout = \"e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-f80:128-n8:16:32:64-S128\"")
    s = cg_emit_global(s, "target triple = \"x86_64-pc-windows-msvc\"")
    s = cg_emit_global(s, "")
    s = cg_emit_global(s, "; External declarations")
    s = cg_emit_global(s, "declare i32 @printf(ptr, ...)")
    s = cg_emit_global(s, "declare ptr @malloc(i64)")
    s = cg_emit_global(s, "declare void @free(ptr)")
    s = cg_emit_global(s, "declare i64 @strlen(ptr)")
    s = cg_emit_global(s, "declare i32 @strcmp(ptr, ptr)")
    s = cg_emit_global(s, "declare ptr @strcpy(ptr, ptr)")
    s = cg_emit_global(s, "declare ptr @strcat(ptr, ptr)")
    s = cg_emit_global(s, "declare i32 @sprintf(ptr, ptr, ...)")
    s = cg_emit_global(s, "declare ptr @memcpy(ptr, ptr, i64)")
    s = cg_emit_global(s, "declare ptr @strstr(ptr, ptr)")
    s = cg_emit_global(s, "declare i32 @strncmp(ptr, ptr, i64)")
    s = cg_emit_global(s, "declare i32 @toupper(i32)")
    s = cg_emit_global(s, "declare i32 @tolower(i32)")
    s = cg_emit_global(s, "declare void @llvm.memset.p0.i64(ptr, i8, i64, i1)")
    s = cg_emit_global(s, "")
    s
}

// ======================================================================
//  Phase 2b: Emit string constants
// ======================================================================

fn emit_string_constants(cg: CodegenState) -> String {
    var out = ""
    if cg.strings.len > 0 {
        out = out + "; String constants\n"
    }
    var i = 0
    while i < cg.strings.len {
        let entry = cg.strings[i]
        let escaped = escape_llvm_string(entry.text)
        let byte_len = entry.text.len + 1
        out = out + "@.str." + to_string(entry.idx) + " = private unnamed_addr constant [" + to_string(byte_len) + " x i8] c\"" + escaped + "\\00\"\n"
        i = i + 1
    }
    if cg.strings.len > 0 {
        out = out + "\n"
    }
    out
}

// ======================================================================
//  Expression emission
// ======================================================================

fn emit_expr(cg: CodegenState, expr_idx: i32) -> EmitResult {
    if expr_idx < 0 || expr_idx >= cg.arena.exprs.len {
        return EmitResult { cg: cg, reg: "0", reg_type: "i64" }
    }
    let expr = cg.arena.exprs[expr_idx]

    // -- Integer literal --
    if expr.kind == EK_INT_LIT {
        let val = to_string(expr.int_val)
        return EmitResult { cg: cg, reg: val, reg_type: "i64" }
    }

    // -- Float literal --
    if expr.kind == EK_FLOAT_LIT {
        // LLVM requires hex float or exact decimal for doubles
        let val = to_string(expr.float_val)
        return EmitResult { cg: cg, reg: val, reg_type: "double" }
    }

    // -- Bool literal --
    if expr.kind == EK_BOOL_LIT {
        if expr.int_val == 1 {
            return EmitResult { cg: cg, reg: "1", reg_type: "i1" }
        }
        return EmitResult { cg: cg, reg: "0", reg_type: "i1" }
    }

    // -- Nil --
    if expr.kind == EK_NIL {
        return EmitResult { cg: cg, reg: "0", reg_type: "i64" }
    }

    // -- String literal --
    if expr.kind == EK_STRING_LIT {
        let (cg2, idx) = cg_add_string(cg, expr.str_val)
        let (cg3, reg) = cg_next_reg(cg2)
        let byte_len = expr.str_val.len + 1
        let cg4 = cg_emit(cg3, reg + " = getelementptr [" + to_string(byte_len) + " x i8], ptr @.str." + to_string(idx) + ", i64 0, i64 0")
        return EmitResult { cg: cg4, reg: reg, reg_type: "ptr" }
    }

    // -- Identifier --
    if expr.kind == EK_IDENT {
        let vi = cg_lookup_var(cg, expr.str_val)
        if vi.name != "" {
            let (cg2, reg) = cg_next_reg(cg)
            let cg3 = cg_emit(cg2, reg + " = load " + vi.var_type + ", ptr " + vi.reg)
            return EmitResult { cg: cg3, reg: reg, reg_type: vi.var_type }
        }
        // Check if this is an enum variant name
        let disc = cg_variant_discriminant(cg, expr.str_val)
        if disc >= 0 {
            let max_p = cg_variant_max_payload(cg, expr.str_val)
            if max_p == 0 {
                // Unit variant: just the discriminant
                return EmitResult { cg: cg, reg: to_string(disc), reg_type: "i64" }
            }
            // Data variant without args: allocate tagged union with zero payload
            let struct_size = (1 + max_p) * 8
            var s = cg
            let (s2, ptr_reg) = cg_next_reg(s)
            s = cg_emit(s2, ptr_reg + " = call ptr @malloc(i64 " + to_string(struct_size) + ")")
            let (s3, disc_gep) = cg_next_reg(s)
            s = cg_emit(s3, disc_gep + " = getelementptr i64, ptr " + ptr_reg + ", i64 0")
            s = cg_emit(s, "store i64 " + to_string(disc) + ", ptr " + disc_gep)
            return EmitResult { cg: s, reg: ptr_reg, reg_type: "ptr" }
        }
        // Could be a constant or function name -- return 0 as fallback
        return EmitResult { cg: cg, reg: "0", reg_type: "i64" }
    }

    // -- Binary expression --
    if expr.kind == EK_BINARY {
        return emit_binary(cg, expr)
    }

    // -- Unary expression --
    if expr.kind == EK_UNARY {
        return emit_unary(cg, expr)
    }

    // -- Function call --
    if expr.kind == EK_CALL {
        return emit_call(cg, expr)
    }

    // -- If expression --
    if expr.kind == EK_IF {
        return emit_if_expr(cg, expr)
    }

    // -- If-let expression (Gap 7) --
    if expr.kind == EK_IF_LET {
        return emit_if_let_expr(cg, expr)
    }

    // -- Try (?) expression (Gap 8) --
    if expr.kind == EK_TRY {
        return emit_try_expr(cg, expr)
    }

    // -- Block expression --
    if expr.kind == EK_BLOCK {
        return emit_block_expr(cg, expr)
    }

    // -- Assign expression --
    if expr.kind == EK_ASSIGN {
        return emit_assign(cg, expr)
    }

    // -- Array literal --
    if expr.kind == EK_ARRAY {
        return emit_array_lit(cg, expr)
    }

    // -- Index expression --
    if expr.kind == EK_INDEX {
        return emit_index(cg, expr)
    }

    // -- String interpolation --
    if expr.kind == EK_INTERPOLATION {
        return emit_interpolation(cg, expr)
    }

    // -- Field access (e.g., array.len) --
    if expr.kind == EK_FIELD_ACCESS {
        return emit_field_access(cg, expr)
    }

    // -- Method call (e.g., s.substring(...)) --
    if expr.kind == EK_METHOD_CALL {
        return emit_method_call(cg, expr)
    }

    // -- Match expression --
    if expr.kind == EK_MATCH {
        return emit_match_expr(cg, expr)
    }

    // -- Closure expression --
    if expr.kind == EK_CLOSURE {
        return emit_closure_expr(cg, expr)
    }

    // -- Struct literal --
    if expr.kind == EK_STRUCT_LIT {
        return emit_struct_lit(cg, expr)
    }

    // -- DotIdent (.Variant for enum constructors) --
    if expr.kind == EK_DOT_IDENT {
        return emit_dot_ident(cg, expr)
    }

    // -- Range (start..end) --
    if expr.kind == EK_RANGE {
        // Ranges are handled by for-loop emission; here just emit start
        return emit_expr(cg, expr.left)
    }

    // -- Cast --
    if expr.kind == EK_CAST {
        return emit_expr(cg, expr.left)
    }

    // Fallback
    EmitResult { cg: cg, reg: "0", reg_type: "i64" }
}

// ── Binary expression emission ──────────────────────────────────────

fn emit_binary(cg: CodegenState, expr: ExprNode) -> EmitResult {
    let left_r = emit_expr(cg, expr.left)
    let right_r = emit_expr(left_r.cg, expr.right)
    var s = right_r.cg
    let op = expr.int_val

    let left_reg = left_r.reg
    let right_reg = right_r.reg
    let left_type = left_r.reg_type
    let right_type = right_r.reg_type

    // Determine if this is a float operation
    let is_float = left_type == "double" || right_type == "double"

    // If one is float and other is integer, convert int to float
    var actual_left = left_reg
    var actual_right = right_reg
    if is_float {
        if left_type == "i64" {
            let (s2, conv_reg) = cg_next_reg(s)
            s = cg_emit(s2, conv_reg + " = sitofp i64 " + left_reg + " to double")
            actual_left = conv_reg
        }
        if right_type == "i64" {
            let (s3, conv_reg2) = cg_next_reg(s)
            s = cg_emit(s3, conv_reg2 + " = sitofp i64 " + right_reg + " to double")
            actual_right = conv_reg2
        }
    }

    // For string comparison, both sides are ptr
    let is_string_cmp = left_type == "ptr" && right_type == "ptr"

    let (s2, result_reg) = cg_next_reg(s)
    s = s2

    let ir_type = "i64"
    if is_float { ir_type = "double" }

    // Arithmetic operators
    if op == BOP_ADD {
        if is_float {
            s = cg_emit(s, result_reg + " = fadd double " + actual_left + ", " + actual_right)
            return EmitResult { cg: s, reg: result_reg, reg_type: "double" }
        }
        // String concatenation: ptr + ptr
        if left_type == "ptr" && right_type == "ptr" {
            return emit_string_concat(s, result_reg, left_reg, right_reg)
        }
        s = cg_emit(s, result_reg + " = add i64 " + actual_left + ", " + actual_right)
        return EmitResult { cg: s, reg: result_reg, reg_type: "i64" }
    }
    if op == BOP_SUB {
        if is_float {
            s = cg_emit(s, result_reg + " = fsub double " + actual_left + ", " + actual_right)
            return EmitResult { cg: s, reg: result_reg, reg_type: "double" }
        }
        s = cg_emit(s, result_reg + " = sub i64 " + actual_left + ", " + actual_right)
        return EmitResult { cg: s, reg: result_reg, reg_type: "i64" }
    }
    if op == BOP_MUL {
        if is_float {
            s = cg_emit(s, result_reg + " = fmul double " + actual_left + ", " + actual_right)
            return EmitResult { cg: s, reg: result_reg, reg_type: "double" }
        }
        s = cg_emit(s, result_reg + " = mul i64 " + actual_left + ", " + actual_right)
        return EmitResult { cg: s, reg: result_reg, reg_type: "i64" }
    }
    if op == BOP_DIV {
        if is_float {
            s = cg_emit(s, result_reg + " = fdiv double " + actual_left + ", " + actual_right)
            return EmitResult { cg: s, reg: result_reg, reg_type: "double" }
        }
        s = cg_emit(s, result_reg + " = sdiv i64 " + actual_left + ", " + actual_right)
        return EmitResult { cg: s, reg: result_reg, reg_type: "i64" }
    }
    if op == BOP_MOD {
        s = cg_emit(s, result_reg + " = srem i64 " + actual_left + ", " + actual_right)
        return EmitResult { cg: s, reg: result_reg, reg_type: "i64" }
    }

    // Comparison operators
    if op == BOP_EQ {
        if is_string_cmp {
            return emit_string_compare(s, result_reg, left_reg, right_reg, "eq")
        }
        if is_float {
            s = cg_emit(s, result_reg + " = fcmp oeq double " + actual_left + ", " + actual_right)
        } else {
            s = cg_emit(s, result_reg + " = icmp eq i64 " + actual_left + ", " + actual_right)
        }
        return EmitResult { cg: s, reg: result_reg, reg_type: "i1" }
    }
    if op == BOP_NEQ {
        if is_string_cmp {
            return emit_string_compare(s, result_reg, left_reg, right_reg, "ne")
        }
        if is_float {
            s = cg_emit(s, result_reg + " = fcmp one double " + actual_left + ", " + actual_right)
        } else {
            s = cg_emit(s, result_reg + " = icmp ne i64 " + actual_left + ", " + actual_right)
        }
        return EmitResult { cg: s, reg: result_reg, reg_type: "i1" }
    }
    if op == BOP_LT {
        if is_float {
            s = cg_emit(s, result_reg + " = fcmp olt double " + actual_left + ", " + actual_right)
        } else {
            s = cg_emit(s, result_reg + " = icmp slt i64 " + actual_left + ", " + actual_right)
        }
        return EmitResult { cg: s, reg: result_reg, reg_type: "i1" }
    }
    if op == BOP_GT {
        if is_float {
            s = cg_emit(s, result_reg + " = fcmp ogt double " + actual_left + ", " + actual_right)
        } else {
            s = cg_emit(s, result_reg + " = icmp sgt i64 " + actual_left + ", " + actual_right)
        }
        return EmitResult { cg: s, reg: result_reg, reg_type: "i1" }
    }
    if op == BOP_LTE {
        if is_float {
            s = cg_emit(s, result_reg + " = fcmp ole double " + actual_left + ", " + actual_right)
        } else {
            s = cg_emit(s, result_reg + " = icmp sle i64 " + actual_left + ", " + actual_right)
        }
        return EmitResult { cg: s, reg: result_reg, reg_type: "i1" }
    }
    if op == BOP_GTE {
        if is_float {
            s = cg_emit(s, result_reg + " = fcmp oge double " + actual_left + ", " + actual_right)
        } else {
            s = cg_emit(s, result_reg + " = icmp sge i64 " + actual_left + ", " + actual_right)
        }
        return EmitResult { cg: s, reg: result_reg, reg_type: "i1" }
    }

    // Logical operators (short-circuit)
    if op == BOP_AND {
        // Coerce both to i1 if needed
        var a_reg = actual_left
        if left_type != "i1" {
            let (s3, trunc_reg) = cg_next_reg(s)
            s = cg_emit(s3, trunc_reg + " = trunc i64 " + actual_left + " to i1")
            a_reg = trunc_reg
        }
        var b_reg = actual_right
        if right_type != "i1" {
            let (s4, trunc_reg2) = cg_next_reg(s)
            s = cg_emit(s4, trunc_reg2 + " = trunc i64 " + actual_right + " to i1")
            b_reg = trunc_reg2
        }
        s = cg_emit(s, result_reg + " = and i1 " + a_reg + ", " + b_reg)
        return EmitResult { cg: s, reg: result_reg, reg_type: "i1" }
    }
    if op == BOP_OR {
        var a_reg2 = actual_left
        if left_type != "i1" {
            let (s3b, trunc_reg3) = cg_next_reg(s)
            s = cg_emit(s3b, trunc_reg3 + " = trunc i64 " + actual_left + " to i1")
            a_reg2 = trunc_reg3
        }
        var b_reg2 = actual_right
        if right_type != "i1" {
            let (s4b, trunc_reg4) = cg_next_reg(s)
            s = cg_emit(s4b, trunc_reg4 + " = trunc i64 " + actual_right + " to i1")
            b_reg2 = trunc_reg4
        }
        s = cg_emit(s, result_reg + " = or i1 " + a_reg2 + ", " + b_reg2)
        return EmitResult { cg: s, reg: result_reg, reg_type: "i1" }
    }

    // Bitwise operators
    if op == BOP_BIT_AND {
        s = cg_emit(s, result_reg + " = and i64 " + actual_left + ", " + actual_right)
        return EmitResult { cg: s, reg: result_reg, reg_type: "i64" }
    }
    if op == BOP_BIT_OR {
        s = cg_emit(s, result_reg + " = or i64 " + actual_left + ", " + actual_right)
        return EmitResult { cg: s, reg: result_reg, reg_type: "i64" }
    }
    if op == BOP_BIT_XOR {
        s = cg_emit(s, result_reg + " = xor i64 " + actual_left + ", " + actual_right)
        return EmitResult { cg: s, reg: result_reg, reg_type: "i64" }
    }
    if op == BOP_SHL {
        s = cg_emit(s, result_reg + " = shl i64 " + actual_left + ", " + actual_right)
        return EmitResult { cg: s, reg: result_reg, reg_type: "i64" }
    }
    if op == BOP_SHR {
        s = cg_emit(s, result_reg + " = ashr i64 " + actual_left + ", " + actual_right)
        return EmitResult { cg: s, reg: result_reg, reg_type: "i64" }
    }

    // Default: return 0
    EmitResult { cg: s, reg: "0", reg_type: "i64" }
}

// ── String concatenation helper ─────────────────────────────────────

fn emit_string_concat(cg: CodegenState, result_reg: String, left: String, right: String) -> EmitResult {
    var s = cg
    // strlen(left)
    let (s2, len1_reg) = cg_next_reg(s)
    s = cg_emit(s2, len1_reg + " = call i64 @strlen(ptr " + left + ")")
    // strlen(right)
    let (s3, len2_reg) = cg_next_reg(s)
    s = cg_emit(s3, len2_reg + " = call i64 @strlen(ptr " + right + ")")
    // total = len1 + len2 + 1
    let (s4, total_reg) = cg_next_reg(s)
    s = cg_emit(s4, total_reg + " = add i64 " + len1_reg + ", " + len2_reg)
    let (s5, total1_reg) = cg_next_reg(s)
    s = cg_emit(s5, total1_reg + " = add i64 " + total_reg + ", 1")
    // malloc(total+1)
    let (s6, buf_reg) = cg_next_reg(s)
    s = cg_emit(s6, buf_reg + " = call ptr @malloc(i64 " + total1_reg + ")")
    // strcpy(buf, left)
    let (s7, _r1) = cg_next_reg(s)
    s = cg_emit(s7, _r1 + " = call ptr @strcpy(ptr " + buf_reg + ", ptr " + left + ")")
    // strcat(buf, right)
    let (s8, _r2) = cg_next_reg(s)
    s = cg_emit(s8, _r2 + " = call ptr @strcat(ptr " + buf_reg + ", ptr " + right + ")")
    EmitResult { cg: s, reg: buf_reg, reg_type: "ptr" }
}

// ── String comparison helper ────────────────────────────────────────

fn emit_string_compare(cg: CodegenState, result_reg: String, left: String, right: String, cmp_kind: String) -> EmitResult {
    var s = cg
    // strcmp returns i32: 0 if equal
    let (s2, cmp_reg) = cg_next_reg(s)
    s = cg_emit(s2, cmp_reg + " = call i32 @strcmp(ptr " + left + ", ptr " + right + ")")
    if cmp_kind == "eq" {
        s = cg_emit(s, result_reg + " = icmp eq i32 " + cmp_reg + ", 0")
    } else {
        s = cg_emit(s, result_reg + " = icmp ne i32 " + cmp_reg + ", 0")
    }
    EmitResult { cg: s, reg: result_reg, reg_type: "i1" }
}

// ── Unary expression emission ───────────────────────────────────────

fn emit_unary(cg: CodegenState, expr: ExprNode) -> EmitResult {
    let inner_r = emit_expr(cg, expr.left)
    var s = inner_r.cg
    let op = expr.int_val

    let (s2, result_reg) = cg_next_reg(s)
    s = s2

    if op == UOP_NEG {
        if inner_r.reg_type == "double" {
            s = cg_emit(s, result_reg + " = fneg double " + inner_r.reg)
            return EmitResult { cg: s, reg: result_reg, reg_type: "double" }
        }
        s = cg_emit(s, result_reg + " = sub i64 0, " + inner_r.reg)
        return EmitResult { cg: s, reg: result_reg, reg_type: "i64" }
    }

    if op == UOP_NOT {
        if inner_r.reg_type == "i1" {
            s = cg_emit(s, result_reg + " = xor i1 " + inner_r.reg + ", 1")
            return EmitResult { cg: s, reg: result_reg, reg_type: "i1" }
        }
        // Treat as != 0 then negate
        let (s3, cmp_reg) = cg_next_reg(s)
        s = cg_emit(s3, cmp_reg + " = icmp eq i64 " + inner_r.reg + ", 0")
        return EmitResult { cg: s, reg: cmp_reg, reg_type: "i1" }
    }

    if op == UOP_BIT_NOT {
        s = cg_emit(s, result_reg + " = xor i64 " + inner_r.reg + ", -1")
        return EmitResult { cg: s, reg: result_reg, reg_type: "i64" }
    }

    EmitResult { cg: s, reg: inner_r.reg, reg_type: inner_r.reg_type }
}

// ── Function call emission ──────────────────────────────────────────

// Count the actual number of arguments in a call by looking at the children array.
// Due to arena-based children sharing, nested calls' args may be mixed in.
// The actual args for THIS call are the ones added by parse_call_args,
// which adds one child per argument expression (the top-level expression,
// not sub-expressions). We use the function signature to determine
// the expected arg count.
fn call_actual_arg_count(cg: CodegenState, expr: ExprNode, fn_name: String) -> i32 {
    let sig = cg_lookup_fn(cg, fn_name)
    if sig.name != "" && fn_name != "print" {
        return sig.param_count
    }
    // For print and unknown functions, use 1 if children > 0
    if expr.children_count > 0 {
        return 1
    }
    0
}

fn emit_call(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg
    let callee = s.arena.exprs[expr.left]

    // Get function name
    var fn_name = ""
    if callee.kind == EK_IDENT {
        fn_name = callee.str_val
    } else if callee.kind == EK_FIELD_ACCESS {
        // Module.function style: e.g., env.args
        let obj = s.arena.exprs[callee.left]
        if obj.kind == EK_IDENT {
            fn_name = obj.str_val + "." + callee.str_val
        }
    }

    // Handle builtins
    if fn_name == "print" {
        return emit_print_call(s, expr)
    }
    if fn_name == "to_string" {
        return emit_to_string_call(s, expr)
    }
    if fn_name == "len" {
        return emit_len_call(s, expr)
    }
    if fn_name == "exit" {
        return emit_exit_call(s, expr)
    }

    // Check if this is calling a variable that holds a closure
    if fn_name != "" {
        let vi = cg_lookup_var(s, fn_name)
        if vi.name != "" && vi.var_type == "closure" {
            // Load the closure id from the variable and call it
            // For now, closures stored as closure type can't be called via indirect
            // They should be called by name
        }
    }

    // Check if fn_name matches an enum variant constructor: e.g., Ok(val)
    if fn_name != "" {
        let disc = cg_variant_discriminant(s, fn_name)
        if disc >= 0 {
            let max_p = cg_variant_max_payload(s, fn_name)
            if max_p == 0 && expr.children_count == 0 {
                return EmitResult { cg: s, reg: to_string(disc), reg_type: "i64" }
            }
            // Allocate tagged union
            let struct_size = (1 + max_p) * 8
            let (s2, ptr_reg) = cg_next_reg(s)
            s = cg_emit(s2, ptr_reg + " = call ptr @malloc(i64 " + to_string(struct_size) + ")")
            let (s3, disc_gep) = cg_next_reg(s)
            s = cg_emit(s3, disc_gep + " = getelementptr i64, ptr " + ptr_reg + ", i64 0")
            s = cg_emit(s, "store i64 " + to_string(disc) + ", ptr " + disc_gep)
            // Store args as payload
            var actual_count = expr.children_count
            let arg_offset = 0
            var ai = 0
            while ai < actual_count && ai < max_p {
                let arg_idx = s.arena.children[expr.children_start + arg_offset + ai]
                let arg_r = emit_expr(s, arg_idx)
                s = arg_r.cg
                let (s4, pay_gep) = cg_next_reg(s)
                s = cg_emit(s4, pay_gep + " = getelementptr i64, ptr " + ptr_reg + ", i64 " + to_string(ai + 1))
                var store_val = arg_r.reg
                if arg_r.reg_type == "ptr" {
                    let (s5, ptoi) = cg_next_reg(s)
                    s = cg_emit(s5, ptoi + " = ptrtoint ptr " + arg_r.reg + " to i64")
                    store_val = ptoi
                }
                if arg_r.reg_type == "i1" {
                    let (s5b, ext) = cg_next_reg(s)
                    s = cg_emit(s5b, ext + " = zext i1 " + arg_r.reg + " to i64")
                    store_val = ext
                }
                s = cg_emit(s, "store i64 " + store_val + ", ptr " + pay_gep)
                ai = ai + 1
            }
            // Zero remaining payload slots
            while ai < max_p {
                let (s6, pay_gep2) = cg_next_reg(s)
                s = cg_emit(s6, pay_gep2 + " = getelementptr i64, ptr " + ptr_reg + ", i64 " + to_string(ai + 1))
                s = cg_emit(s, "store i64 0, ptr " + pay_gep2)
                ai = ai + 1
            }
            return EmitResult { cg: s, reg: ptr_reg, reg_type: "ptr" }
        }
    }

    // Regular function call
    let sig = cg_lookup_fn(s, fn_name)

    // Determine actual arg count and offset
    // Due to arena children sharing, the actual args are the LAST N entries
    // where N = sig.param_count (or children_count if signature unknown)
    var actual_count = expr.children_count
    if sig.name != "" {
        actual_count = sig.param_count
    }
    let arg_offset = expr.children_count - actual_count

    // Emit arguments (starting from the correct offset)
    var arg_regs: []String = []
    var arg_types: []String = []
    var ai = 0
    while ai < actual_count {
        let arg_idx = s.arena.children[expr.children_start + arg_offset + ai]
        let arg_r = emit_expr(s, arg_idx)
        s = arg_r.cg

        // Coerce type to match signature if available
        var arg_type = arg_r.reg_type
        var arg_val = arg_r.reg
        if sig.name != "" && ai < sig.param_types.len {
            let expected = sig.param_types[ai]
            if expected != arg_type {
                if expected == "i64" && arg_type == "i1" {
                    let (s2, ext_reg) = cg_next_reg(s)
                    s = cg_emit(s2, ext_reg + " = zext i1 " + arg_val + " to i64")
                    arg_val = ext_reg
                    arg_type = "i64"
                }
            }
        }

        arg_regs = arg_regs + [arg_val]
        arg_types = arg_types + [arg_type]
        ai = ai + 1
    }

    // Build the call instruction
    var ret_type = "i64"
    if sig.name != "" {
        ret_type = sig.ret_type
    }

    var call_str = ""
    if ret_type == "void" {
        call_str = "call void @tallow." + fn_name + "("
    } else {
        let (s3, call_reg) = cg_next_reg(s)
        s = s3
        call_str = call_reg + " = call " + ret_type + " @tallow." + fn_name + "("
    }

    // Append arguments
    var pi = 0
    while pi < arg_regs.len {
        if pi > 0 { call_str = call_str + ", " }
        call_str = call_str + arg_types[pi] + " " + arg_regs[pi]
        pi = pi + 1
    }
    call_str = call_str + ")"
    s = cg_emit(s, call_str)

    if ret_type == "void" {
        return EmitResult { cg: s, reg: "0", reg_type: "i64" }
    }

    // The call_reg was the last allocated register
    let call_result = "%r" + to_string(s.reg_count - 1)
    EmitResult { cg: s, reg: call_result, reg_type: ret_type }
}

// ── print() builtin emission ────────────────────────────────────────

fn emit_print_call(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg
    if expr.children_count == 0 {
        // print() with no args: emit newline
        let (s2, nl_idx) = cg_add_string(s, "\n")
        s = s2
        let (s3, nl_reg) = cg_next_reg(s)
        s = cg_emit(s3, nl_reg + " = getelementptr [2 x i8], ptr @.str." + to_string(nl_idx) + ", i64 0, i64 0")
        let (s4, _pr) = cg_next_reg(s)
        s = cg_emit(s4, _pr + " = call i32 (ptr, ...) @printf(ptr " + nl_reg + ")")
        return EmitResult { cg: s, reg: "0", reg_type: "i64" }
    }

    // print with one argument -- use LAST child (arena children sharing workaround)
    let arg_idx = s.arena.children[expr.children_start + expr.children_count - 1]
    let arg_r = emit_expr(s, arg_idx)
    s = arg_r.cg

    if arg_r.reg_type == "ptr" {
        // String: printf("%s\n", str)
        let (s2, fmt_idx) = cg_add_string(s, "%s\n")
        s = s2
        let (s3, fmt_reg) = cg_next_reg(s)
        let fmt_len = 4  // "%s\n" + null = 4 bytes
        s = cg_emit(s3, fmt_reg + " = getelementptr [" + to_string(fmt_len) + " x i8], ptr @.str." + to_string(fmt_idx) + ", i64 0, i64 0")
        let (s4, _pr2) = cg_next_reg(s)
        s = cg_emit(s4, _pr2 + " = call i32 (ptr, ...) @printf(ptr " + fmt_reg + ", ptr " + arg_r.reg + ")")
    } else if arg_r.reg_type == "double" {
        // Float: printf("%g\n", val)
        let (s2f, fmt_idx_f) = cg_add_string(s, "%g\n")
        s = s2f
        let (s3f, fmt_reg_f) = cg_next_reg(s)
        let fmt_len_f = 4
        s = cg_emit(s3f, fmt_reg_f + " = getelementptr [" + to_string(fmt_len_f) + " x i8], ptr @.str." + to_string(fmt_idx_f) + ", i64 0, i64 0")
        let (s4f, _pr3) = cg_next_reg(s)
        s = cg_emit(s4f, _pr3 + " = call i32 (ptr, ...) @printf(ptr " + fmt_reg_f + ", double " + arg_r.reg + ")")
    } else if arg_r.reg_type == "i1" {
        // Bool: convert to i64 then print
        let (s2b, ext_reg) = cg_next_reg(s)
        s = cg_emit(s2b, ext_reg + " = zext i1 " + arg_r.reg + " to i64")
        let (s3b, fmt_idx_b) = cg_add_string(s, "%ld\n")
        s = s3b
        let (s4b, fmt_reg_b) = cg_next_reg(s)
        let fmt_len_b = 5
        s = cg_emit(s4b, fmt_reg_b + " = getelementptr [" + to_string(fmt_len_b) + " x i8], ptr @.str." + to_string(fmt_idx_b) + ", i64 0, i64 0")
        let (s5b, _pr4) = cg_next_reg(s)
        s = cg_emit(s5b, _pr4 + " = call i32 (ptr, ...) @printf(ptr " + fmt_reg_b + ", i64 " + ext_reg + ")")
    } else {
        // Integer: printf("%ld\n", val)
        let (s2i, fmt_idx_i) = cg_add_string(s, "%ld\n")
        s = s2i
        let (s3i, fmt_reg_i) = cg_next_reg(s)
        let fmt_len_i = 5  // "%ld\n" + null = 5 bytes
        s = cg_emit(s3i, fmt_reg_i + " = getelementptr [" + to_string(fmt_len_i) + " x i8], ptr @.str." + to_string(fmt_idx_i) + ", i64 0, i64 0")
        let (s4i, _pr5) = cg_next_reg(s)
        s = cg_emit(s4i, _pr5 + " = call i32 (ptr, ...) @printf(ptr " + fmt_reg_i + ", i64 " + arg_r.reg + ")")
    }

    EmitResult { cg: s, reg: "0", reg_type: "i64" }
}

// ── to_string() builtin ─────────────────────────────────────────────

fn emit_to_string_call(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg
    if expr.children_count == 0 {
        return EmitResult { cg: s, reg: "null", reg_type: "ptr" }
    }
    let arg_idx = s.arena.children[expr.children_start + expr.children_count - 1]
    let arg_r = emit_expr(s, arg_idx)
    s = arg_r.cg

    if arg_r.reg_type == "ptr" {
        // Already a string
        return EmitResult { cg: s, reg: arg_r.reg, reg_type: "ptr" }
    }

    // Allocate buffer and sprintf the integer
    let (s2, buf_reg) = cg_next_reg(s)
    s = cg_emit(s2, buf_reg + " = call ptr @malloc(i64 32)")
    let (s3, fmt_idx) = cg_add_string(s, "%ld")
    s = s3
    let (s4, fmt_reg) = cg_next_reg(s)
    let fmt_len = 4
    s = cg_emit(s4, fmt_reg + " = getelementptr [" + to_string(fmt_len) + " x i8], ptr @.str." + to_string(fmt_idx) + ", i64 0, i64 0")
    let (s5, _sr) = cg_next_reg(s)
    s = cg_emit(s5, _sr + " = call i32 (ptr, ptr, ...) @sprintf(ptr " + buf_reg + ", ptr " + fmt_reg + ", i64 " + arg_r.reg + ")")
    EmitResult { cg: s, reg: buf_reg, reg_type: "ptr" }
}

// ── len() builtin ───────────────────────────────────────────────────

fn emit_len_call(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg
    if expr.children_count == 0 {
        return EmitResult { cg: s, reg: "0", reg_type: "i64" }
    }
    let arg_idx = s.arena.children[expr.children_start + expr.children_count - 1]
    let arg_r = emit_expr(s, arg_idx)
    s = arg_r.cg

    if arg_r.reg_type == "ptr" {
        // String length via strlen
        let (s2, len_reg) = cg_next_reg(s)
        s = cg_emit(s2, len_reg + " = call i64 @strlen(ptr " + arg_r.reg + ")")
        return EmitResult { cg: s, reg: len_reg, reg_type: "i64" }
    }

    // For other types, return 0
    EmitResult { cg: s, reg: "0", reg_type: "i64" }
}

// ── exit() builtin ──────────────────────────────────────────────────

fn emit_exit_call(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg
    var exit_code = "0"
    if expr.children_count > 0 {
        let arg_idx = s.arena.children[expr.children_start + expr.children_count - 1]
        let arg_r = emit_expr(s, arg_idx)
        s = arg_r.cg
        exit_code = arg_r.reg
    }
    // Truncate to i32 for exit
    let (s2, trunc_reg) = cg_next_reg(s)
    s = cg_emit(s2, trunc_reg + " = trunc i64 " + exit_code + " to i32")
    // Declare and call exit (it's a C standard function)
    let (s3, _er) = cg_next_reg(s)
    s = cg_emit(s3, "call void @exit(i32 " + trunc_reg + ")")
    s = cg_emit(s, "unreachable")
    EmitResult { cg: s, reg: "0", reg_type: "i64" }
}

// ── If expression emission ──────────────────────────────────────────

fn emit_if_expr(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg

    // Emit condition
    let cond_r = emit_expr(s, expr.left)
    s = cond_r.cg

    // Coerce condition to i1 if needed
    var cond_reg = cond_r.reg
    if cond_r.reg_type != "i1" {
        let (s2, cmp_reg) = cg_next_reg(s)
        s = cg_emit(s2, cmp_reg + " = icmp ne i64 " + cond_r.reg + ", 0")
        cond_reg = cmp_reg
    }

    // Generate labels
    let (s3, then_label) = cg_next_label(s, "then")
    s = s3
    let (s4, else_label) = cg_next_label(s, "else")
    s = s4
    let (s5, merge_label) = cg_next_label(s, "merge")
    s = s5

    // Branch
    s = cg_emit(s, "br i1 " + cond_reg + ", label %" + then_label + ", label %" + else_label)

    // Then block: children_start/children_count are stmt indices
    s = cg_emit_raw(s, then_label + ":")
    var ti = 0
    while ti < expr.children_count {
        let stmt_idx = expr.children_start + ti
        if stmt_idx < s.arena.stmts.len {
            if !is_stmt_owned_by_expr(s.arena, stmt_idx, expr.children_start, expr.children_count) {
                s = emit_stmt(s, stmt_idx)
            }
        }
        ti = ti + 1
    }
    s = cg_emit(s, "br label %" + merge_label)

    // Else block
    s = cg_emit_raw(s, else_label + ":")
    if expr.extra >= 0 && expr.extra < s.arena.else_branches.len {
        let eb = s.arena.else_branches[expr.extra]
        if eb.kind == EB_BLOCK {
            // Else body: emit statements from eb.target..eb.target+eb.count
            var bi = 0
            while bi < eb.count {
                let stmt_idx = eb.target + bi
                if stmt_idx < s.arena.stmts.len {
                    if !is_stmt_owned_by_expr(s.arena, stmt_idx, eb.target, eb.count) {
                        s = emit_stmt(s, stmt_idx)
                    }
                }
                bi = bi + 1
            }
        } else if eb.kind == EB_ELSE_IF {
            // else if: eb.target is an expr index
            let else_if_r = emit_expr(s, eb.target)
            s = else_if_r.cg
        }
    }
    s = cg_emit(s, "br label %" + merge_label)

    // Merge
    s = cg_emit_raw(s, merge_label + ":")

    EmitResult { cg: s, reg: "0", reg_type: "i64" }
}

// ── Block expression emission ───────────────────────────────────────

fn emit_block_expr(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg
    var last_reg = "0"
    var last_type = "i64"
    var bi = 0
    while bi < expr.children_count {
        // EK_BLOCK's children_start/count are raw stmt indices (not children[] array)
        let stmt_idx = expr.children_start + bi
        if stmt_idx < s.arena.stmts.len {
            // Check if this is the last stmt and it's an expression (implicit return of block)
            if bi == expr.children_count - 1 {
                let stmt = s.arena.stmts[stmt_idx]
                if stmt.kind == SK_EXPR {
                    let r = emit_expr(s, stmt.left)
                    s = r.cg
                    last_reg = r.reg
                    last_type = r.reg_type
                } else {
                    s = emit_stmt(s, stmt_idx)
                }
            } else {
                s = emit_stmt(s, stmt_idx)
            }
        }
        bi = bi + 1
    }
    EmitResult { cg: s, reg: last_reg, reg_type: last_type }
}

// ── Assign expression emission ──────────────────────────────────────

fn emit_assign(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg
    let target = s.arena.exprs[expr.left]
    let val_r = emit_expr(s, expr.right)
    s = val_r.cg

    if target.kind == EK_IDENT {
        let vi = cg_lookup_var(s, target.str_val)
        if vi.name != "" {
            // Coerce if needed
            var store_val = val_r.reg
            if vi.var_type != val_r.reg_type {
                if vi.var_type == "i64" && val_r.reg_type == "i1" {
                    let (s2, ext_reg) = cg_next_reg(s)
                    s = cg_emit(s2, ext_reg + " = zext i1 " + val_r.reg + " to i64")
                    store_val = ext_reg
                }
                if vi.var_type == "i1" && val_r.reg_type == "i64" {
                    let (s3, trunc_reg) = cg_next_reg(s)
                    s = cg_emit(s3, trunc_reg + " = trunc i64 " + val_r.reg + " to i1")
                    store_val = trunc_reg
                }
            }
            s = cg_emit(s, "store " + vi.var_type + " " + store_val + ", ptr " + vi.reg)
        }
    }

    if target.kind == EK_INDEX {
        // arr[idx] = val -- store to array element
        let arr_r = emit_expr(s, target.left)
        s = arr_r.cg
        let idx_r = emit_expr(s, target.right)
        s = idx_r.cg
        let (s2, gep_reg) = cg_next_reg(s)
        s = cg_emit(s2, gep_reg + " = getelementptr i64, ptr " + arr_r.reg + ", i64 " + idx_r.reg)
        s = cg_emit(s, "store i64 " + val_r.reg + ", ptr " + gep_reg)
    }

    EmitResult { cg: s, reg: val_r.reg, reg_type: val_r.reg_type }
}

// ── Array literal emission ──────────────────────────────────────────

fn emit_array_lit(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg
    let count = expr.children_count

    // Allocate: malloc(count * 8)  (each element is i64 = 8 bytes)
    let byte_size = count * 8
    let (s2, arr_reg) = cg_next_reg(s)
    s = cg_emit(s2, arr_reg + " = call ptr @malloc(i64 " + to_string(byte_size) + ")")

    // Store each element
    var ei = 0
    while ei < count {
        let elem_idx = s.arena.children[expr.children_start + ei]
        let elem_r = emit_expr(s, elem_idx)
        s = elem_r.cg
        let (s3, gep_reg) = cg_next_reg(s)
        s = cg_emit(s3, gep_reg + " = getelementptr i64, ptr " + arr_reg + ", i64 " + to_string(ei))
        s = cg_emit(s, "store i64 " + elem_r.reg + ", ptr " + gep_reg)
        ei = ei + 1
    }

    EmitResult { cg: s, reg: arr_reg, reg_type: "ptr" }
}

// ── Index expression emission ───────────────────────────────────────

fn emit_index(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg
    let arr_r = emit_expr(s, expr.left)
    s = arr_r.cg
    let idx_r = emit_expr(s, expr.right)
    s = idx_r.cg

    if arr_r.reg_type == "ptr" {
        // String indexing: get character at position
        // For strings: getelementptr i8, ptr %str, i64 %idx
        // then load i8, but we'll treat it as substring for now
        // Actually, for array access: getelementptr i64
        let (s2, gep_reg) = cg_next_reg(s)
        s = cg_emit(s2, gep_reg + " = getelementptr i64, ptr " + arr_r.reg + ", i64 " + idx_r.reg)
        let (s3, val_reg) = cg_next_reg(s)
        s = cg_emit(s3, val_reg + " = load i64, ptr " + gep_reg)
        return EmitResult { cg: s, reg: val_reg, reg_type: "i64" }
    }

    EmitResult { cg: s, reg: "0", reg_type: "i64" }
}

// ── String interpolation emission ───────────────────────────────────

fn emit_interpolation(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg

    // Strategy: build each part and concatenate with strcat
    // Start with an empty string (malloc a buffer)
    let (s2, buf_reg) = cg_next_reg(s)
    s = cg_emit(s2, buf_reg + " = call ptr @malloc(i64 1024)")
    // Initialize with empty string
    let (s3, empty_idx) = cg_add_string(s, "")
    s = s3
    let (s4, empty_reg) = cg_next_reg(s)
    s = cg_emit(s4, empty_reg + " = getelementptr [1 x i8], ptr @.str." + to_string(empty_idx) + ", i64 0, i64 0")
    let (s5, _cp) = cg_next_reg(s)
    s = cg_emit(s5, _cp + " = call ptr @strcpy(ptr " + buf_reg + ", ptr " + empty_reg + ")")

    var pi = 0
    while pi < expr.children_count {
        let part = s.arena.string_parts[expr.children_start + pi]
        if part.kind == SP_LIT {
            // Literal text: add string constant and strcat
            if part.str_val.len > 0 {
                let (s6, lit_idx) = cg_add_string(s, part.str_val)
                s = s6
                let (s7, lit_reg) = cg_next_reg(s)
                let lit_len = part.str_val.len + 1
                s = cg_emit(s7, lit_reg + " = getelementptr [" + to_string(lit_len) + " x i8], ptr @.str." + to_string(lit_idx) + ", i64 0, i64 0")
                let (s8, _cat) = cg_next_reg(s)
                s = cg_emit(s8, _cat + " = call ptr @strcat(ptr " + buf_reg + ", ptr " + lit_reg + ")")
            }
        } else if part.kind == SP_EXPR {
            // Expression part: emit expr, convert to string if needed, strcat
            let expr_r = emit_expr(s, part.expr)
            s = expr_r.cg
            if expr_r.reg_type == "ptr" {
                // Already a string
                let (s9, _cat2) = cg_next_reg(s)
                s = cg_emit(s9, _cat2 + " = call ptr @strcat(ptr " + buf_reg + ", ptr " + expr_r.reg + ")")
            } else {
                // Convert to string via sprintf into temp buffer
                let (s10, tmp_reg) = cg_next_reg(s)
                s = cg_emit(s10, tmp_reg + " = call ptr @malloc(i64 32)")
                let (s11, int_fmt_idx) = cg_add_string(s, "%ld")
                s = s11
                let (s12, int_fmt_reg) = cg_next_reg(s)
                let int_fmt_len = 4
                s = cg_emit(s12, int_fmt_reg + " = getelementptr [" + to_string(int_fmt_len) + " x i8], ptr @.str." + to_string(int_fmt_idx) + ", i64 0, i64 0")
                let (s13, _sp) = cg_next_reg(s)
                s = cg_emit(s13, _sp + " = call i32 (ptr, ptr, ...) @sprintf(ptr " + tmp_reg + ", ptr " + int_fmt_reg + ", i64 " + expr_r.reg + ")")
                let (s14, _cat3) = cg_next_reg(s)
                s = cg_emit(s14, _cat3 + " = call ptr @strcat(ptr " + buf_reg + ", ptr " + tmp_reg + ")")
                // Free temp buffer
                s = cg_emit(s, "call void @free(ptr " + tmp_reg + ")")
            }
        }
        pi = pi + 1
    }

    EmitResult { cg: s, reg: buf_reg, reg_type: "ptr" }
}

// ======================================================================
//  Match expression emission (Gap 1)
// ======================================================================

fn emit_match_expr(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg
    // expr.left = subject expr index
    // expr.children_start/count = indices into match_arms[]
    let subj_r = emit_expr(s, expr.left)
    s = subj_r.cg

    let arm_count = expr.children_count
    if arm_count == 0 {
        return EmitResult { cg: s, reg: "0", reg_type: "i64" }
    }

    // Determine match type: integer, string, or enum discriminant
    let subj_type = subj_r.reg_type

    if subj_type == "ptr" {
        // Could be string match or enum data match
        // Check if any arm has a PK_VARIANT pattern -> enum match
        var has_variant_arm = false
        var ai = 0
        while ai < arm_count {
            let arm = s.arena.match_arms[expr.children_start + ai]
            let pat = s.arena.patterns[arm.pattern]
            if pat.kind == PK_VARIANT {
                has_variant_arm = true
            }
            // Check PK_IDENT that matches an enum variant
            if pat.kind == PK_IDENT && cg_is_variant_name(s, pat.str_val) {
                has_variant_arm = true
            }
            ai = ai + 1
        }

        if has_variant_arm {
            return emit_enum_match(s, subj_r.reg, subj_type, expr)
        }
        // String match: chain of strcmp
        return emit_string_match_expr(s, subj_r.reg, expr)
    }

    // Integer / bool match: switch instruction
    return emit_int_match(s, subj_r.reg, subj_type, expr)
}

// ── Integer/bool match via LLVM switch ──────────────────────────────

fn emit_int_match(cg: CodegenState, subj_reg: String, subj_type: String, expr: ExprNode) -> EmitResult {
    var s = cg
    let arm_count = expr.children_count

    // Coerce subject to i64 for switch
    var switch_reg = subj_reg
    if subj_type == "i1" {
        let (s2, ext_reg) = cg_next_reg(s)
        s = cg_emit(s2, ext_reg + " = zext i1 " + subj_reg + " to i64")
        switch_reg = ext_reg
    }

    // Generate labels for each arm and a merge
    let (s2, merge_label) = cg_next_label(s, "match.merge")
    s = s2

    var arm_labels: []String = []
    var default_label = ""
    var default_arm_idx = -1
    var ai = 0
    while ai < arm_count {
        let (s3, arm_label) = cg_next_label(s, "match.arm")
        s = s3
        arm_labels = arm_labels + [arm_label]

        let arm = s.arena.match_arms[expr.children_start + ai]
        let pat = s.arena.patterns[arm.pattern]
        if pat.kind == PK_WILDCARD {
            if default_label == "" {
                default_label = arm_label
                default_arm_idx = ai
            }
        }
        if pat.kind == PK_IDENT && !cg_is_variant_name(s, pat.str_val) {
            if default_label == "" {
                default_label = arm_label
                default_arm_idx = ai
            }
        }
        ai = ai + 1
    }

    // Default fallthrough block if no wildcard
    var default_fallthrough = ""
    var has_default_arm = default_label != ""
    if !has_default_arm {
        let (s4, dfl) = cg_next_label(s, "match.default")
        s = s4
        default_fallthrough = dfl
        default_label = dfl
    }

    // Build switch instruction
    var switch_str = "switch i64 " + switch_reg + ", label %" + default_label + " [\n"
    ai = 0
    while ai < arm_count {
        let arm = s.arena.match_arms[expr.children_start + ai]
        let pat = s.arena.patterns[arm.pattern]
        if pat.kind == PK_LITERAL && pat.left >= 0 {
            let lit = s.arena.exprs[pat.left]
            if lit.kind == EK_INT_LIT {
                switch_str = switch_str + "    i64 " + to_string(lit.int_val) + ", label %" + arm_labels[ai] + "\n"
            }
            if lit.kind == EK_BOOL_LIT {
                switch_str = switch_str + "    i64 " + to_string(lit.int_val) + ", label %" + arm_labels[ai] + "\n"
            }
            if lit.kind == EK_UNARY {
                // Negative literal: -N
                if lit.int_val == UOP_NEG && lit.left >= 0 {
                    let inner = s.arena.exprs[lit.left]
                    if inner.kind == EK_INT_LIT {
                        switch_str = switch_str + "    i64 -" + to_string(inner.int_val) + ", label %" + arm_labels[ai] + "\n"
                    }
                }
            }
        }
        // Enum variant pattern matching on i64 discriminant
        if pat.kind == PK_IDENT && cg_is_variant_name(s, pat.str_val) {
            let disc = cg_variant_discriminant(s, pat.str_val)
            switch_str = switch_str + "    i64 " + to_string(disc) + ", label %" + arm_labels[ai] + "\n"
        }
        if pat.kind == PK_VARIANT {
            let disc = cg_variant_discriminant(s, pat.str_val)
            if disc >= 0 {
                switch_str = switch_str + "    i64 " + to_string(disc) + ", label %" + arm_labels[ai] + "\n"
            }
        }
        ai = ai + 1
    }
    switch_str = switch_str + "  ]"
    s = cg_emit(s, switch_str)

    // Emit default fallthrough if no wildcard
    if !has_default_arm {
        s = cg_emit_raw(s, default_fallthrough + ":")
        s = cg_emit(s, "br label %" + merge_label)
    }

    // Emit each arm body
    var result_regs: []String = []
    var result_types: []String = []
    var result_labels: []String = []
    ai = 0
    while ai < arm_count {
        s = cg_emit_raw(s, arm_labels[ai] + ":")
        let arm = s.arena.match_arms[expr.children_start + ai]
        let pat = s.arena.patterns[arm.pattern]

        // Bind subject value to ident pattern variable
        if pat.kind == PK_IDENT && !cg_is_variant_name(s, pat.str_val) && pat.str_val != "_" {
            let alloca_name = "%" + pat.str_val + "." + to_string(s.reg_count) + ".addr"
            s = CodegenState { ...s, reg_count: s.reg_count + 1 }
            s = cg_emit(s, alloca_name + " = alloca i64")
            s = cg_emit(s, "store i64 " + switch_reg + ", ptr " + alloca_name)
            s = cg_add_var(s, pat.str_val, alloca_name, "i64")
        }

        let body_r = emit_expr(s, arm.body)
        s = body_r.cg
        // Record the label AFTER emitting (it may have changed due to nested branches)
        let exit_label = arm_labels[ai]
        s = cg_emit(s, "br label %" + merge_label)
        result_regs = result_regs + [body_r.reg]
        result_types = result_types + [body_r.reg_type]
        result_labels = result_labels + [arm_labels[ai]]
        ai = ai + 1
    }

    // Merge block with PHI
    s = cg_emit_raw(s, merge_label + ":")

    if result_regs.len == 0 {
        return EmitResult { cg: s, reg: "0", reg_type: "i64" }
    }

    // Determine result type from first arm
    var phi_type = result_types[0]

    let (s5, phi_reg) = cg_next_reg(s)
    s = s5
    var phi_str = phi_reg + " = phi " + phi_type + " "

    // Add default fallthrough entry if no wildcard
    if !has_default_arm {
        var default_val = "0"
        if phi_type == "ptr" { default_val = "null" }
        if phi_type == "double" { default_val = "0.0" }
        phi_str = phi_str + "[ " + default_val + ", %" + default_fallthrough + " ], "
    }

    ai = 0
    while ai < result_regs.len {
        if ai > 0 { phi_str = phi_str + ", " }
        // Coerce value to phi_type if needed
        var val = result_regs[ai]
        if result_types[ai] != phi_type {
            if phi_type == "i64" && result_types[ai] == "i1" {
                // Need to zext — but we can't emit before PHI. Use 0/1
                // Actually we emit a zext before the br in the arm.
                // For simplicity, treat mismatches as-is (LLVM will accept same-sized)
                val = result_regs[ai]
            }
        }
        phi_str = phi_str + "[ " + val + ", %" + result_labels[ai] + " ]"
        ai = ai + 1
    }
    s = cg_emit(s, phi_str)

    EmitResult { cg: s, reg: phi_reg, reg_type: phi_type }
}

// ── String match via strcmp chain ────────────────────────────────────

fn emit_string_match_expr(cg: CodegenState, subj_reg: String, expr: ExprNode) -> EmitResult {
    var s = cg
    let arm_count = expr.children_count

    let (s2, merge_label) = cg_next_label(s, "match.merge")
    s = s2

    let (s3, first_check) = cg_next_label(s, "match.check")
    s = s3
    s = cg_emit(s, "br label %" + first_check)

    var result_regs: []String = []
    var result_types: []String = []
    var result_labels: []String = []
    var had_default = false

    var ai = 0
    var next_label = first_check
    while ai < arm_count {
        s = cg_emit_raw(s, next_label + ":")
        let arm = s.arena.match_arms[expr.children_start + ai]
        let pat = s.arena.patterns[arm.pattern]

        let (s4, body_label) = cg_next_label(s, "match.body")
        s = s4

        if pat.kind == PK_LITERAL && pat.left >= 0 {
            let lit = s.arena.exprs[pat.left]
            if lit.kind == EK_STRING_LIT {
                // strcmp(subject, pattern_str)
                let (s5, str_idx) = cg_add_string(s, lit.str_val)
                s = s5
                let str_len = lit.str_val.len + 1
                let (s6, str_reg) = cg_next_reg(s)
                s = cg_emit(s6, str_reg + " = getelementptr [" + to_string(str_len) + " x i8], ptr @.str." + to_string(str_idx) + ", i64 0, i64 0")
                let (s7, cmp_reg) = cg_next_reg(s)
                s = cg_emit(s7, cmp_reg + " = call i32 @strcmp(ptr " + subj_reg + ", ptr " + str_reg + ")")
                let (s8, is_eq) = cg_next_reg(s)
                s = cg_emit(s8, is_eq + " = icmp eq i32 " + cmp_reg + ", 0")

                if ai + 1 < arm_count {
                    let (s9, nl) = cg_next_label(s, "match.check")
                    s = s9
                    next_label = nl
                } else {
                    next_label = merge_label
                }
                s = cg_emit(s, "br i1 " + is_eq + ", label %" + body_label + ", label %" + next_label)
            } else {
                s = cg_emit(s, "br label %" + body_label)
                next_label = merge_label
            }
        } else if pat.kind == PK_WILDCARD || pat.kind == PK_IDENT {
            had_default = true
            // Bind ident
            if pat.kind == PK_IDENT && pat.str_val != "_" {
                let alloca_name = "%" + pat.str_val + "." + to_string(s.reg_count) + ".addr"
                s = CodegenState { ...s, reg_count: s.reg_count + 1 }
                s = cg_emit(s, alloca_name + " = alloca ptr")
                s = cg_emit(s, "store ptr " + subj_reg + ", ptr " + alloca_name)
                s = cg_add_var(s, pat.str_val, alloca_name, "ptr")
            }
            s = cg_emit(s, "br label %" + body_label)
            next_label = merge_label
        } else {
            if ai + 1 < arm_count {
                let (s9b, nl2) = cg_next_label(s, "match.check")
                s = s9b
                next_label = nl2
            } else {
                next_label = merge_label
            }
            s = cg_emit(s, "br label %" + next_label)
            ai = ai + 1
            continue
        }

        // Emit arm body
        s = cg_emit_raw(s, body_label + ":")
        let body_r = emit_expr(s, arm.body)
        s = body_r.cg
        s = cg_emit(s, "br label %" + merge_label)
        result_regs = result_regs + [body_r.reg]
        result_types = result_types + [body_r.reg_type]
        result_labels = result_labels + [body_label]

        ai = ai + 1
    }

    // If we ended without matching all arms, add fallback branch
    if next_label != merge_label {
        s = cg_emit_raw(s, next_label + ":")
        s = cg_emit(s, "br label %" + merge_label)
        if !had_default {
            result_regs = result_regs + ["0"]
            result_types = result_types + ["i64"]
            result_labels = result_labels + [next_label]
        }
    }

    // Merge with PHI
    s = cg_emit_raw(s, merge_label + ":")
    if result_regs.len == 0 {
        return EmitResult { cg: s, reg: "0", reg_type: "i64" }
    }

    var phi_type = result_types[0]
    let (s10, phi_reg) = cg_next_reg(s)
    s = s10
    var phi_str = phi_reg + " = phi " + phi_type + " "
    var ri = 0
    while ri < result_regs.len {
        if ri > 0 { phi_str = phi_str + ", " }
        phi_str = phi_str + "[ " + result_regs[ri] + ", %" + result_labels[ri] + " ]"
        ri = ri + 1
    }
    s = cg_emit(s, phi_str)

    EmitResult { cg: s, reg: phi_reg, reg_type: phi_type }
}

// ── Enum data match (tagged union with payload) ─────────────────────

fn emit_enum_match(cg: CodegenState, subj_reg: String, subj_type: String, expr: ExprNode) -> EmitResult {
    var s = cg
    let arm_count = expr.children_count

    // Load discriminant from the tagged struct (offset 0)
    let (s2, disc_gep) = cg_next_reg(s)
    s = cg_emit(s2, disc_gep + " = getelementptr i64, ptr " + subj_reg + ", i64 0")
    let (s3, disc_reg) = cg_next_reg(s)
    s = cg_emit(s3, disc_reg + " = load i64, ptr " + disc_gep)

    let (s4, merge_label) = cg_next_label(s, "enum.merge")
    s = s4

    // Generate labels
    var arm_labels: []String = []
    var default_label = ""
    var ai = 0
    while ai < arm_count {
        let (s5, arm_label) = cg_next_label(s, "enum.arm")
        s = s5
        arm_labels = arm_labels + [arm_label]

        let arm = s.arena.match_arms[expr.children_start + ai]
        let pat = s.arena.patterns[arm.pattern]
        if pat.kind == PK_WILDCARD && default_label == "" {
            default_label = arm_label
        }
        if pat.kind == PK_IDENT && !cg_is_variant_name(s, pat.str_val) && default_label == "" {
            default_label = arm_label
        }
        ai = ai + 1
    }

    var default_fallthrough = ""
    var has_default_arm = default_label != ""
    if !has_default_arm {
        let (s6, dfl) = cg_next_label(s, "enum.default")
        s = s6
        default_fallthrough = dfl
        default_label = dfl
    }

    // Build switch on discriminant
    var switch_str = "switch i64 " + disc_reg + ", label %" + default_label + " [\n"
    ai = 0
    while ai < arm_count {
        let arm = s.arena.match_arms[expr.children_start + ai]
        let pat = s.arena.patterns[arm.pattern]
        if pat.kind == PK_VARIANT {
            let disc = cg_variant_discriminant(s, pat.str_val)
            if disc >= 0 {
                switch_str = switch_str + "    i64 " + to_string(disc) + ", label %" + arm_labels[ai] + "\n"
            }
        }
        if pat.kind == PK_IDENT && cg_is_variant_name(s, pat.str_val) {
            let disc = cg_variant_discriminant(s, pat.str_val)
            switch_str = switch_str + "    i64 " + to_string(disc) + ", label %" + arm_labels[ai] + "\n"
        }
        ai = ai + 1
    }
    switch_str = switch_str + "  ]"
    s = cg_emit(s, switch_str)

    // Default fallthrough
    if !has_default_arm {
        s = cg_emit_raw(s, default_fallthrough + ":")
        s = cg_emit(s, "br label %" + merge_label)
    }

    // Emit each arm body
    var result_regs: []String = []
    var result_types: []String = []
    var result_labels: []String = []
    ai = 0
    while ai < arm_count {
        s = cg_emit_raw(s, arm_labels[ai] + ":")
        let arm = s.arena.match_arms[expr.children_start + ai]
        let pat = s.arena.patterns[arm.pattern]

        // For PK_VARIANT with children, bind payload fields
        if pat.kind == PK_VARIANT && pat.children_count > 0 {
            var fi = 0
            while fi < pat.children_count {
                let child_pat_idx = s.arena.children[pat.children_start + fi]
                let child_pat = s.arena.patterns[child_pat_idx]
                if child_pat.kind == PK_IDENT && child_pat.str_val != "_" {
                    // Load payload from offset fi+1 in the tagged struct
                    let (s7, pay_gep) = cg_next_reg(s)
                    s = cg_emit(s7, pay_gep + " = getelementptr i64, ptr " + subj_reg + ", i64 " + to_string(fi + 1))
                    let (s8, pay_val) = cg_next_reg(s)
                    s = cg_emit(s8, pay_val + " = load i64, ptr " + pay_gep)
                    // Use reg counter to make alloca unique (avoid duplicate names)
                    let alloca_name = "%" + child_pat.str_val + "." + to_string(s.reg_count) + ".addr"
                    s = CodegenState { ...s, reg_count: s.reg_count + 1 }
                    s = cg_emit(s, alloca_name + " = alloca i64")
                    s = cg_emit(s, "store i64 " + pay_val + ", ptr " + alloca_name)
                    s = cg_add_var(s, child_pat.str_val, alloca_name, "i64")
                }
                fi = fi + 1
            }
        }

        // Bind ident to discriminant for non-variant ident patterns
        if pat.kind == PK_IDENT && !cg_is_variant_name(s, pat.str_val) && pat.str_val != "_" {
            let alloca_name = "%" + pat.str_val + "." + to_string(s.reg_count) + ".addr"
            s = CodegenState { ...s, reg_count: s.reg_count + 1 }
            s = cg_emit(s, alloca_name + " = alloca i64")
            s = cg_emit(s, "store i64 " + disc_reg + ", ptr " + alloca_name)
            s = cg_add_var(s, pat.str_val, alloca_name, "i64")
        }

        let body_r = emit_expr(s, arm.body)
        s = body_r.cg
        s = cg_emit(s, "br label %" + merge_label)
        result_regs = result_regs + [body_r.reg]
        result_types = result_types + [body_r.reg_type]
        result_labels = result_labels + [arm_labels[ai]]
        ai = ai + 1
    }

    // Merge with PHI
    s = cg_emit_raw(s, merge_label + ":")
    if result_regs.len == 0 {
        return EmitResult { cg: s, reg: "0", reg_type: "i64" }
    }

    var phi_type = result_types[0]
    let (s9, phi_reg) = cg_next_reg(s)
    s = s9
    var phi_str = phi_reg + " = phi " + phi_type + " "
    if !has_default_arm {
        var default_val = "0"
        if phi_type == "ptr" { default_val = "null" }
        if phi_type == "double" { default_val = "0.0" }
        phi_str = phi_str + "[ " + default_val + ", %" + default_fallthrough + " ], "
    }
    var ri = 0
    while ri < result_regs.len {
        if ri > 0 { phi_str = phi_str + ", " }
        phi_str = phi_str + "[ " + result_regs[ri] + ", %" + result_labels[ri] + " ]"
        ri = ri + 1
    }
    s = cg_emit(s, phi_str)

    EmitResult { cg: s, reg: phi_reg, reg_type: phi_type }
}

// ======================================================================
//  Enum construction (Gap 2)
// ======================================================================

// .Variant or Variant() enum construction via call syntax
fn emit_dot_ident(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg
    let variant_name = expr.str_val
    let disc = cg_variant_discriminant(s, variant_name)
    if disc >= 0 {
        let max_p = cg_variant_max_payload(s, variant_name)
        if max_p == 0 {
            // Simple enum: just the discriminant as i64
            return EmitResult { cg: s, reg: to_string(disc), reg_type: "i64" }
        }
        // Tagged union: allocate { disc, payload... }, store disc, zero payloads
        let struct_size = (1 + max_p) * 8
        let (s2, ptr_reg) = cg_next_reg(s)
        s = cg_emit(s2, ptr_reg + " = call ptr @malloc(i64 " + to_string(struct_size) + ")")
        // Store discriminant
        let (s3, disc_gep) = cg_next_reg(s)
        s = cg_emit(s3, disc_gep + " = getelementptr i64, ptr " + ptr_reg + ", i64 0")
        s = cg_emit(s, "store i64 " + to_string(disc) + ", ptr " + disc_gep)
        // Zero out payload slots
        var pi = 0
        while pi < max_p {
            let (s4, pay_gep) = cg_next_reg(s)
            s = cg_emit(s4, pay_gep + " = getelementptr i64, ptr " + ptr_reg + ", i64 " + to_string(pi + 1))
            s = cg_emit(s, "store i64 0, ptr " + pay_gep)
            pi = pi + 1
        }
        return EmitResult { cg: s, reg: ptr_reg, reg_type: "ptr" }
    }
    // Unknown dot ident
    EmitResult { cg: s, reg: "0", reg_type: "i64" }
}

// ── Struct literal emission (also handles enum variant construction) ──

fn emit_struct_lit(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg
    let name = expr.str_val

    // Check if this is an enum variant constructor: Variant { field: val }
    // or Variant(val) which the parser may represent as EK_STRUCT_LIT
    let disc = cg_variant_discriminant(s, name)
    if disc >= 0 {
        let max_p = cg_variant_max_payload(s, name)
        let struct_size = (1 + max_p) * 8
        if struct_size < 8 { return EmitResult { cg: s, reg: to_string(disc), reg_type: "i64" } }
        let (s2, ptr_reg) = cg_next_reg(s)
        s = cg_emit(s2, ptr_reg + " = call ptr @malloc(i64 " + to_string(struct_size) + ")")
        // Store discriminant
        let (s3, disc_gep) = cg_next_reg(s)
        s = cg_emit(s3, disc_gep + " = getelementptr i64, ptr " + ptr_reg + ", i64 0")
        s = cg_emit(s, "store i64 " + to_string(disc) + ", ptr " + disc_gep)
        // Store field values as payload
        var fi = 0
        while fi < expr.children_count {
            let field_val_idx = s.arena.children[expr.children_start + fi]
            let field_r = emit_expr(s, field_val_idx)
            s = field_r.cg
            let (s4, pay_gep) = cg_next_reg(s)
            s = cg_emit(s4, pay_gep + " = getelementptr i64, ptr " + ptr_reg + ", i64 " + to_string(fi + 1))
            // Coerce to i64 if needed
            var store_val = field_r.reg
            if field_r.reg_type == "ptr" {
                let (s5, ptoi) = cg_next_reg(s)
                s = cg_emit(s5, ptoi + " = ptrtoint ptr " + field_r.reg + " to i64")
                store_val = ptoi
            }
            if field_r.reg_type == "i1" {
                let (s5b, ext) = cg_next_reg(s)
                s = cg_emit(s5b, ext + " = zext i1 " + field_r.reg + " to i64")
                store_val = ext
            }
            s = cg_emit(s, "store i64 " + store_val + ", ptr " + pay_gep)
            fi = fi + 1
        }
        // Zero remaining payload slots
        while fi < max_p {
            let (s6, pay_gep2) = cg_next_reg(s)
            s = cg_emit(s6, pay_gep2 + " = getelementptr i64, ptr " + ptr_reg + ", i64 " + to_string(fi + 1))
            s = cg_emit(s, "store i64 0, ptr " + pay_gep2)
            fi = fi + 1
        }
        return EmitResult { cg: s, reg: ptr_reg, reg_type: "ptr" }
    }

    // Regular struct literal: allocate fields as a flat i64 array
    // Each field is stored at offset index * 8
    let field_count = expr.children_count
    if field_count == 0 {
        return EmitResult { cg: s, reg: "0", reg_type: "i64" }
    }
    let struct_size = field_count * 8
    let (s2b, struct_reg) = cg_next_reg(s)
    s = cg_emit(s2b, struct_reg + " = call ptr @malloc(i64 " + to_string(struct_size) + ")")
    var fi = 0
    while fi < field_count {
        let field_val_idx = s.arena.children[expr.children_start + fi]
        let field_r = emit_expr(s, field_val_idx)
        s = field_r.cg
        let (s3b, field_gep) = cg_next_reg(s)
        s = cg_emit(s3b, field_gep + " = getelementptr i64, ptr " + struct_reg + ", i64 " + to_string(fi))
        var store_val = field_r.reg
        if field_r.reg_type == "ptr" {
            let (s4b, ptoi) = cg_next_reg(s)
            s = cg_emit(s4b, ptoi + " = ptrtoint ptr " + field_r.reg + " to i64")
            store_val = ptoi
        }
        if field_r.reg_type == "i1" {
            let (s5c, ext) = cg_next_reg(s)
            s = cg_emit(s5c, ext + " = zext i1 " + field_r.reg + " to i64")
            store_val = ext
        }
        s = cg_emit(s, "store i64 " + store_val + ", ptr " + field_gep)
        fi = fi + 1
    }
    EmitResult { cg: s, reg: struct_reg, reg_type: "ptr" }
}

// ======================================================================
//  Closure expression emission (Gap 3)
// ======================================================================

fn emit_closure_expr(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg

    // expr.extra = closure_params start index
    // expr.children_start/count = body stmts
    let cp_start = expr.extra
    // Determine param count: find the next closure's param_start to compute boundary
    // Scan all exprs for the next EK_CLOSURE whose extra > cp_start
    var cp_count = 0
    if cp_start >= 0 {
        var next_cp_start = s.arena.closure_params.len
        var ei = 0
        while ei < s.arena.exprs.len {
            let e = s.arena.exprs[ei]
            if e.kind == EK_CLOSURE && e.extra > cp_start {
                if e.extra < next_cp_start {
                    next_cp_start = e.extra
                }
            }
            ei = ei + 1
        }
        cp_count = next_cp_start - cp_start
    }

    let closure_id = s.closure_count
    s = CodegenState { ...s, closure_count: s.closure_count + 1 }
    let fn_name = "tallow.__closure_" + to_string(closure_id)

    // Build parameter list for the lifted function
    var param_str = ""
    var param_names: []String = []
    var param_types: []String = []
    var pi = 0
    while pi < cp_count {
        let cp = s.arena.closure_params[cp_start + pi]
        let ptype = "i64"
        if cp.type_idx >= 0 {
            let pt_name = resolve_type_name_cg(s, cp.type_idx)
            ptype = tallow_type_to_llvm(pt_name)
        }
        if pi > 0 { param_str = param_str + ", " }
        param_str = param_str + ptype + " %param." + cp.name
        param_names = param_names + [cp.name]
        param_types = param_types + [ptype]
        pi = pi + 1
    }

    // Save current function body and register state
    let saved_output = s.output
    let saved_vars = s.vars
    let saved_reg = s.reg_count
    let saved_label = s.label_count
    s = CodegenState { ...s, output: "", reg_count: 0, label_count: 0, vars: [] }

    // Emit closure function definition
    s = cg_emit_raw(s, "define i64 @" + fn_name + "(" + param_str + ") \{")
    s = cg_emit_raw(s, "entry:")

    // Allocate parameters
    pi = 0
    while pi < param_names.len {
        let pname = param_names[pi]
        let ptype = param_types[pi]
        let alloca_name = "%" + pname + ".addr"
        s = cg_emit(s, alloca_name + " = alloca " + ptype)
        s = cg_emit(s, "store " + ptype + " %param." + pname + ", ptr " + alloca_name)
        s = cg_add_var(s, pname, alloca_name, ptype)
        pi = pi + 1
    }

    // Emit body stmts
    var has_return = false
    var last_reg = "0"
    var last_type = "i64"
    var bi = 0
    while bi < expr.children_count {
        let stmt_idx = expr.children_start + bi
        if stmt_idx < s.arena.stmts.len {
            let stmt = s.arena.stmts[stmt_idx]
            if stmt.kind == SK_RETURN { has_return = true }
            // Check if this is the last stmt and it's an expression (implicit return)
            if bi == expr.children_count - 1 && stmt.kind == SK_EXPR {
                let r = emit_expr(s, stmt.left)
                s = r.cg
                last_reg = r.reg
                last_type = r.reg_type
            } else {
                s = emit_stmt(s, stmt_idx)
            }
        }
        bi = bi + 1
    }

    // Emit return
    if !has_return {
        if last_reg != "0" || last_type != "i64" {
            var ret_val = last_reg
            if last_type == "ptr" {
                let (s2, ptoi) = cg_next_reg(s)
                s = cg_emit(s2, ptoi + " = ptrtoint ptr " + last_reg + " to i64")
                ret_val = ptoi
            }
            if last_type == "i1" {
                let (s3, ext) = cg_next_reg(s)
                s = cg_emit(s3, ext + " = zext i1 " + last_reg + " to i64")
                ret_val = ext
            }
            s = cg_emit(s, "ret i64 " + ret_val)
        } else {
            s = cg_emit(s, "ret i64 0")
        }
    }

    s = cg_emit_raw(s, "\}")
    s = cg_emit_raw(s, "")

    // Move closure body to lifted buffer
    let closure_body = s.output
    s = CodegenState { ...s,
        output: saved_output,
        vars: saved_vars,
        reg_count: saved_reg,
        label_count: saved_label,
        lifted: s.lifted + closure_body,
    }

    // Register the closure as a known function
    let sig = CgFnSig {
        name:        "__closure_" + to_string(closure_id),
        param_types: param_types,
        ret_type:    "i64",
        param_count: cp_count,
    }
    s = cg_add_fn_sig(s, sig)

    // Return the function pointer (as a pointer value)
    // For now, we can't represent function pointers as first-class i64.
    // Instead, we'll handle call sites that invoke closures by name.
    // Store closure id as metadata: caller will use @tallow.__closure_N
    EmitResult { cg: s, reg: to_string(closure_id), reg_type: "closure" }
}

// ======================================================================
//  Field access emission (e.g., arr.len, s.len) (enhanced for structs)
// ======================================================================

fn emit_field_access(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg
    let field = expr.str_val

    if field == "len" {
        let obj_r = emit_expr(s, expr.left)
        s = obj_r.cg
        if obj_r.reg_type == "ptr" {
            // strlen for strings
            let (s2, len_reg) = cg_next_reg(s)
            s = cg_emit(s2, len_reg + " = call i64 @strlen(ptr " + obj_r.reg + ")")
            return EmitResult { cg: s, reg: len_reg, reg_type: "i64" }
        }
    }

    // Check if this is a struct field access on a ptr
    let obj_r2 = emit_expr(s, expr.left)
    s = obj_r2.cg
    if obj_r2.reg_type == "ptr" {
        // Try to find the field index from struct declarations
        // For now, look up the struct name from the variable type info
        // Since we store structs as flat i64 arrays, we need a field index
        let field_idx = resolve_struct_field_index(s, expr.left, field)
        if field_idx >= 0 {
            let (s3, gep_reg) = cg_next_reg(s)
            s = cg_emit(s3, gep_reg + " = getelementptr i64, ptr " + obj_r2.reg + ", i64 " + to_string(field_idx))
            let (s4, val_reg) = cg_next_reg(s)
            s = cg_emit(s4, val_reg + " = load i64, ptr " + gep_reg)
            return EmitResult { cg: s, reg: val_reg, reg_type: "i64" }
        }
    }

    // Fallback
    EmitResult { cg: obj_r2.cg, reg: "0", reg_type: "i64" }
}

// Helper: Try to resolve a struct field index by looking at struct declarations
fn resolve_struct_field_index(cg: CodegenState, obj_expr_idx: i32, field: String) -> i32 {
    // Search all struct declarations for a matching field name
    // This is a simple linear search; returns the first match
    var si = 0
    while si < cg.arena.struct_decls.len {
        let sd = cg.arena.struct_decls[si]
        var fi = 0
        while fi < sd.fields_count {
            let f = cg.arena.fields[sd.fields_start + fi]
            if f.name == field {
                return fi
            }
            fi = fi + 1
        }
        si = si + 1
    }
    -1
}

// ======================================================================
//  Method call emission (Gaps 4, 5, 6: struct methods, string methods, array methods)
// ======================================================================

fn emit_method_call(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg
    let method = expr.str_val

    // Check if object is an identifier that is an enum name (static method / variant constructor)
    let obj_expr = s.arena.exprs[expr.left]
    if obj_expr.kind == EK_IDENT {
        let obj_name = obj_expr.str_val

        // Enum variant construction: EnumName.Variant(args...)
        let disc = cg_variant_discriminant(s, method)
        if disc >= 0 {
            let en_name = cg_variant_enum_name(s, method)
            if en_name == obj_name {
                let max_p = cg_variant_max_payload(s, method)
                if max_p == 0 && expr.children_count == 0 {
                    return EmitResult { cg: s, reg: to_string(disc), reg_type: "i64" }
                }
                // Allocate tagged union and fill payload
                let struct_size = (1 + max_p) * 8
                let (s2, ptr_reg) = cg_next_reg(s)
                s = cg_emit(s2, ptr_reg + " = call ptr @malloc(i64 " + to_string(struct_size) + ")")
                let (s3, disc_gep) = cg_next_reg(s)
                s = cg_emit(s3, disc_gep + " = getelementptr i64, ptr " + ptr_reg + ", i64 0")
                s = cg_emit(s, "store i64 " + to_string(disc) + ", ptr " + disc_gep)
                // Store arguments as payload
                var ai = 0
                while ai < expr.children_count && ai < max_p {
                    let arg_idx = s.arena.children[expr.children_start + ai]
                    let arg_r = emit_expr(s, arg_idx)
                    s = arg_r.cg
                    let (s4, pay_gep) = cg_next_reg(s)
                    s = cg_emit(s4, pay_gep + " = getelementptr i64, ptr " + ptr_reg + ", i64 " + to_string(ai + 1))
                    var store_val = arg_r.reg
                    if arg_r.reg_type == "ptr" {
                        let (s5, ptoi) = cg_next_reg(s)
                        s = cg_emit(s5, ptoi + " = ptrtoint ptr " + arg_r.reg + " to i64")
                        store_val = ptoi
                    }
                    if arg_r.reg_type == "i1" {
                        let (s5b, ext) = cg_next_reg(s)
                        s = cg_emit(s5b, ext + " = zext i1 " + arg_r.reg + " to i64")
                        store_val = ext
                    }
                    s = cg_emit(s, "store i64 " + store_val + ", ptr " + pay_gep)
                    ai = ai + 1
                }
                // Zero remaining
                while ai < max_p {
                    let (s6, pay_gep2) = cg_next_reg(s)
                    s = cg_emit(s6, pay_gep2 + " = getelementptr i64, ptr " + ptr_reg + ", i64 " + to_string(ai + 1))
                    s = cg_emit(s, "store i64 0, ptr " + pay_gep2)
                    ai = ai + 1
                }
                return EmitResult { cg: s, reg: ptr_reg, reg_type: "ptr" }
            }
        }

        // Static struct method call: StructName.method(args...)
        let static_mangled = obj_name + "::" + method
        let static_sig = cg_lookup_fn(s, static_mangled)
        if static_sig.name != "" {
            var arg_regs: []String = []
            var arg_types: []String = []
            var ai = 0
            while ai < expr.children_count {
                let arg_idx = s.arena.children[expr.children_start + ai]
                let arg_r = emit_expr(s, arg_idx)
                s = arg_r.cg
                arg_regs = arg_regs + [arg_r.reg]
                arg_types = arg_types + [arg_r.reg_type]
                ai = ai + 1
            }
            return emit_impl_call(s, static_mangled, static_sig, arg_regs, arg_types)
        }
    }

    // Emit the object
    let obj_r = emit_expr(s, expr.left)
    s = obj_r.cg

    // ── String methods (Gap 5) ──────────────────────────────────

    if obj_r.reg_type == "ptr" {
        // String.substring(start, end)
        if method == "substring" && expr.children_count >= 2 {
            return emit_str_substring(s, obj_r.reg, expr)
        }
        // String.contains(sub)
        if method == "contains" && expr.children_count >= 1 {
            let arg_idx = s.arena.children[expr.children_start + expr.children_count - 1]
            let arg_r = emit_expr(s, arg_idx)
            s = arg_r.cg
            let (s2, found_reg) = cg_next_reg(s)
            s = cg_emit(s2, found_reg + " = call ptr @strstr(ptr " + obj_r.reg + ", ptr " + arg_r.reg + ")")
            let (s3, is_found) = cg_next_reg(s)
            s = cg_emit(s3, is_found + " = icmp ne ptr " + found_reg + ", null")
            return EmitResult { cg: s, reg: is_found, reg_type: "i1" }
        }
        // String.starts_with(prefix)
        if method == "starts_with" && expr.children_count >= 1 {
            let arg_idx = s.arena.children[expr.children_start + expr.children_count - 1]
            let arg_r = emit_expr(s, arg_idx)
            s = arg_r.cg
            let (s2, plen) = cg_next_reg(s)
            s = cg_emit(s2, plen + " = call i64 @strlen(ptr " + arg_r.reg + ")")
            let (s3, cmp_reg) = cg_next_reg(s)
            s = cg_emit(s3, cmp_reg + " = call i32 @strncmp(ptr " + obj_r.reg + ", ptr " + arg_r.reg + ", i64 " + plen + ")")
            let (s4, is_eq) = cg_next_reg(s)
            s = cg_emit(s4, is_eq + " = icmp eq i32 " + cmp_reg + ", 0")
            return EmitResult { cg: s, reg: is_eq, reg_type: "i1" }
        }
        // String.ends_with(suffix)
        if method == "ends_with" && expr.children_count >= 1 {
            let arg_idx = s.arena.children[expr.children_start + expr.children_count - 1]
            let arg_r = emit_expr(s, arg_idx)
            s = arg_r.cg
            // str_len = strlen(obj), suf_len = strlen(suffix)
            let (s2, str_len) = cg_next_reg(s)
            s = cg_emit(s2, str_len + " = call i64 @strlen(ptr " + obj_r.reg + ")")
            let (s3, suf_len) = cg_next_reg(s)
            s = cg_emit(s3, suf_len + " = call i64 @strlen(ptr " + arg_r.reg + ")")
            // offset = str_len - suf_len
            let (s4, offset_reg) = cg_next_reg(s)
            s = cg_emit(s4, offset_reg + " = sub i64 " + str_len + ", " + suf_len)
            // Check offset >= 0
            let (s5, is_valid) = cg_next_reg(s)
            s = cg_emit(s5, is_valid + " = icmp sge i64 " + offset_reg + ", 0")
            // Get pointer to end of string
            let (s6, end_ptr) = cg_next_reg(s)
            s = cg_emit(s6, end_ptr + " = getelementptr i8, ptr " + obj_r.reg + ", i64 " + offset_reg)
            // strcmp(end_ptr, suffix)
            let (s7, cmp_reg) = cg_next_reg(s)
            s = cg_emit(s7, cmp_reg + " = call i32 @strcmp(ptr " + end_ptr + ", ptr " + arg_r.reg + ")")
            let (s8, is_eq) = cg_next_reg(s)
            s = cg_emit(s8, is_eq + " = icmp eq i32 " + cmp_reg + ", 0")
            // AND with is_valid
            let (s9, result) = cg_next_reg(s)
            s = cg_emit(s9, result + " = and i1 " + is_valid + ", " + is_eq)
            return EmitResult { cg: s, reg: result, reg_type: "i1" }
        }
        // String.to_uppercase()
        if method == "to_uppercase" || method == "upper" {
            return emit_str_case_convert(s, obj_r.reg, true)
        }
        // String.to_lowercase()
        if method == "to_lowercase" || method == "lower" {
            return emit_str_case_convert(s, obj_r.reg, false)
        }
        // String.trim()
        if method == "trim" {
            return emit_str_trim(s, obj_r.reg)
        }
        // String.replace(from, to)
        if method == "replace" && expr.children_count >= 2 {
            // For now, treat as identity (complex runtime operation)
            return EmitResult { cg: s, reg: obj_r.reg, reg_type: "ptr" }
        }

        // ── Array methods (Gap 6) ──────────────────────────────────
        // Check if this looks like array.map or array.filter
        // The last arg might be a closure (reg_type: "closure")

        if method == "map" && expr.children_count >= 1 {
            return emit_array_map(s, obj_r.reg, expr)
        }
        if method == "filter" && expr.children_count >= 1 {
            return emit_array_filter(s, obj_r.reg, expr)
        }
    }

    // ── Instance struct method call (Gap 4) ─────────────────────
    // obj.method(args) where obj is a struct instance
    // Try to find a matching impl method
    var found_method = false
    var mi = 0
    while mi < s.impl_methods.len {
        if s.impl_methods[mi].method_name == method {
            found_method = true
            let mangled = s.impl_methods[mi].struct_name + "::" + method
            let sig = cg_lookup_fn(s, mangled)
            if sig.name != "" {
                // Build args: self pointer first, then the call args
                var arg_regs: []String = [obj_r.reg]
                var arg_types: []String = ["ptr"]
                var ai = 0
                while ai < expr.children_count {
                    let arg_idx = s.arena.children[expr.children_start + ai]
                    let arg_r = emit_expr(s, arg_idx)
                    s = arg_r.cg
                    arg_regs = arg_regs + [arg_r.reg]
                    arg_types = arg_types + [arg_r.reg_type]
                    ai = ai + 1
                }
                return emit_impl_call(s, mangled, sig, arg_regs, arg_types)
            }
        }
        mi = mi + 1
    }

    // Fallback
    EmitResult { cg: s, reg: obj_r.reg, reg_type: obj_r.reg_type }
}

// ── Helper: call an impl method by mangled name ─────────────────────

fn emit_impl_call(cg: CodegenState, mangled_name: String, sig: CgFnSig, arg_regs: []String, arg_types: []String) -> EmitResult {
    var s = cg
    let ret_type = sig.ret_type
    // Mangle the function name for LLVM: replace :: with .
    var llvm_name = ""
    var ci = 0
    while ci < mangled_name.len {
        let c = mangled_name.substring(ci, ci + 1)
        if c == ":" {
            llvm_name = llvm_name + "."
            // Skip the second colon
            if ci + 1 < mangled_name.len {
                let c2 = mangled_name.substring(ci + 1, ci + 2)
                if c2 == ":" { ci = ci + 1 }
            }
        } else {
            llvm_name = llvm_name + c
        }
        ci = ci + 1
    }

    var call_str = ""
    if ret_type == "void" {
        call_str = "call void @tallow." + llvm_name + "("
    } else {
        let (s2, call_reg) = cg_next_reg(s)
        s = s2
        call_str = call_reg + " = call " + ret_type + " @tallow." + llvm_name + "("
    }

    var pi = 0
    while pi < arg_regs.len {
        if pi > 0 { call_str = call_str + ", " }
        var at = "i64"
        if pi < arg_types.len { at = arg_types[pi] }
        // Coerce type to match sig if available
        if pi < sig.param_types.len { at = sig.param_types[pi] }
        call_str = call_str + at + " " + arg_regs[pi]
        pi = pi + 1
    }
    call_str = call_str + ")"
    s = cg_emit(s, call_str)

    if ret_type == "void" {
        return EmitResult { cg: s, reg: "0", reg_type: "i64" }
    }
    let result_reg = "%r" + to_string(s.reg_count - 1)
    EmitResult { cg: s, reg: result_reg, reg_type: ret_type }
}

// ── String.substring helper ─────────────────────────────────────────

fn emit_str_substring(cg: CodegenState, obj_reg: String, expr: ExprNode) -> EmitResult {
    var s = cg
    let start_idx = s.arena.children[expr.children_start]
    let end_idx = s.arena.children[expr.children_start + 1]
    let start_r = emit_expr(s, start_idx)
    s = start_r.cg
    let end_r = emit_expr(s, end_idx)
    s = end_r.cg

    // length = end - start
    let (s2, len_reg) = cg_next_reg(s)
    s = cg_emit(s2, len_reg + " = sub i64 " + end_r.reg + ", " + start_r.reg)
    // alloc = malloc(length + 1)
    let (s3, alloc_size) = cg_next_reg(s)
    s = cg_emit(s3, alloc_size + " = add i64 " + len_reg + ", 1")
    let (s4, buf) = cg_next_reg(s)
    s = cg_emit(s4, buf + " = call ptr @malloc(i64 " + alloc_size + ")")
    // src_ptr = getelementptr i8, ptr obj, i64 start
    let (s5, src_ptr) = cg_next_reg(s)
    s = cg_emit(s5, src_ptr + " = getelementptr i8, ptr " + obj_reg + ", i64 " + start_r.reg)
    // memcpy(buf, src_ptr, length)
    let (s6, _mc) = cg_next_reg(s)
    s = cg_emit(s6, _mc + " = call ptr @memcpy(ptr " + buf + ", ptr " + src_ptr + ", i64 " + len_reg + ")")
    // null-terminate
    let (s7, end_ptr) = cg_next_reg(s)
    s = cg_emit(s7, end_ptr + " = getelementptr i8, ptr " + buf + ", i64 " + len_reg)
    s = cg_emit(s, "store i8 0, ptr " + end_ptr)
    EmitResult { cg: s, reg: buf, reg_type: "ptr" }
}

// ── String case conversion (to_uppercase / to_lowercase) ─────────────

fn emit_str_case_convert(cg: CodegenState, obj_reg: String, to_upper: bool) -> EmitResult {
    var s = cg
    // Get length
    let (s2, len_reg) = cg_next_reg(s)
    s = cg_emit(s2, len_reg + " = call i64 @strlen(ptr " + obj_reg + ")")
    // Allocate new buffer
    let (s3, alloc_size) = cg_next_reg(s)
    s = cg_emit(s3, alloc_size + " = add i64 " + len_reg + ", 1")
    let (s4, buf) = cg_next_reg(s)
    s = cg_emit(s4, buf + " = call ptr @malloc(i64 " + alloc_size + ")")
    // Allocate loop counter
    let (s5, idx_reg) = cg_next_reg(s)
    s = cg_emit(s5, idx_reg + " = alloca i64")
    s = cg_emit(s, "store i64 0, ptr " + idx_reg)

    // Loop
    let (s6, cond_label) = cg_next_label(s, "case.cond")
    s = s6
    let (s7, body_label) = cg_next_label(s, "case.body")
    s = s7
    let (s8, end_label) = cg_next_label(s, "case.end")
    s = s8

    s = cg_emit(s, "br label %" + cond_label)
    s = cg_emit_raw(s, cond_label + ":")
    let (s9, cur_idx) = cg_next_reg(s)
    s = cg_emit(s9, cur_idx + " = load i64, ptr " + idx_reg)
    let (s10, cmp) = cg_next_reg(s)
    s = cg_emit(s10, cmp + " = icmp slt i64 " + cur_idx + ", " + len_reg)
    s = cg_emit(s, "br i1 " + cmp + ", label %" + body_label + ", label %" + end_label)

    s = cg_emit_raw(s, body_label + ":")
    // Load char
    let (s11, ch_ptr) = cg_next_reg(s)
    s = cg_emit(s11, ch_ptr + " = getelementptr i8, ptr " + obj_reg + ", i64 " + cur_idx)
    let (s12, ch_val) = cg_next_reg(s)
    s = cg_emit(s12, ch_val + " = load i8, ptr " + ch_ptr)
    // Extend to i32 for toupper/tolower
    let (s13, ch_i32) = cg_next_reg(s)
    s = cg_emit(s13, ch_i32 + " = zext i8 " + ch_val + " to i32")
    // Call toupper or tolower
    let (s14, conv_i32) = cg_next_reg(s)
    if to_upper {
        s = cg_emit(s14, conv_i32 + " = call i32 @toupper(i32 " + ch_i32 + ")")
    } else {
        s = cg_emit(s14, conv_i32 + " = call i32 @tolower(i32 " + ch_i32 + ")")
    }
    // Truncate back to i8
    let (s15, conv_i8) = cg_next_reg(s)
    s = cg_emit(s15, conv_i8 + " = trunc i32 " + conv_i32 + " to i8")
    // Store in buf
    let (s16, dst_ptr) = cg_next_reg(s)
    s = cg_emit(s16, dst_ptr + " = getelementptr i8, ptr " + buf + ", i64 " + cur_idx)
    s = cg_emit(s, "store i8 " + conv_i8 + ", ptr " + dst_ptr)
    // Increment
    let (s17, next_idx) = cg_next_reg(s)
    s = cg_emit(s17, next_idx + " = add i64 " + cur_idx + ", 1")
    s = cg_emit(s, "store i64 " + next_idx + ", ptr " + idx_reg)
    s = cg_emit(s, "br label %" + cond_label)

    s = cg_emit_raw(s, end_label + ":")
    // Null terminate
    let (s18, end_ptr) = cg_next_reg(s)
    s = cg_emit(s18, end_ptr + " = getelementptr i8, ptr " + buf + ", i64 " + len_reg)
    s = cg_emit(s, "store i8 0, ptr " + end_ptr)

    EmitResult { cg: s, reg: buf, reg_type: "ptr" }
}

// ── String.trim() ───────────────────────────────────────────────────

fn emit_str_trim(cg: CodegenState, obj_reg: String) -> EmitResult {
    var s = cg
    // Simple approach: find first and last non-whitespace, then substring
    // For simplicity, use strlen and create a substring skipping leading/trailing spaces
    // We'll implement trim by scanning from both ends

    let (s2, len_reg) = cg_next_reg(s)
    s = cg_emit(s2, len_reg + " = call i64 @strlen(ptr " + obj_reg + ")")

    // Find start: skip leading whitespace
    let (s3, start_reg) = cg_next_reg(s)
    s = cg_emit(s3, start_reg + " = alloca i64")
    s = cg_emit(s, "store i64 0, ptr " + start_reg)

    let (s4, ts_cond) = cg_next_label(s, "trim.start.cond")
    s = s4
    let (s5, ts_body) = cg_next_label(s, "trim.start.body")
    s = s5
    let (s6, ts_end) = cg_next_label(s, "trim.start.end")
    s = s6

    s = cg_emit(s, "br label %" + ts_cond)
    s = cg_emit_raw(s, ts_cond + ":")
    let (s7, si) = cg_next_reg(s)
    s = cg_emit(s7, si + " = load i64, ptr " + start_reg)
    let (s8, si_cmp) = cg_next_reg(s)
    s = cg_emit(s8, si_cmp + " = icmp slt i64 " + si + ", " + len_reg)
    s = cg_emit(s, "br i1 " + si_cmp + ", label %" + ts_body + ", label %" + ts_end)

    s = cg_emit_raw(s, ts_body + ":")
    let (s9, ch_ptr) = cg_next_reg(s)
    s = cg_emit(s9, ch_ptr + " = getelementptr i8, ptr " + obj_reg + ", i64 " + si)
    let (s10, ch_val) = cg_next_reg(s)
    s = cg_emit(s10, ch_val + " = load i8, ptr " + ch_ptr)
    let (s11, ch_ext) = cg_next_reg(s)
    s = cg_emit(s11, ch_ext + " = zext i8 " + ch_val + " to i64")
    // Check if space (32) or tab (9) or newline (10) or CR (13)
    let (s12, is_sp) = cg_next_reg(s)
    s = cg_emit(s12, is_sp + " = icmp eq i64 " + ch_ext + ", 32")
    let (s13, is_tab) = cg_next_reg(s)
    s = cg_emit(s13, is_tab + " = icmp eq i64 " + ch_ext + ", 9")
    let (s14, is_nl) = cg_next_reg(s)
    s = cg_emit(s14, is_nl + " = icmp eq i64 " + ch_ext + ", 10")
    let (s15, is_cr) = cg_next_reg(s)
    s = cg_emit(s15, is_cr + " = icmp eq i64 " + ch_ext + ", 13")
    let (s16, ws1) = cg_next_reg(s)
    s = cg_emit(s16, ws1 + " = or i1 " + is_sp + ", " + is_tab)
    let (s17, ws2) = cg_next_reg(s)
    s = cg_emit(s17, ws2 + " = or i1 " + ws1 + ", " + is_nl)
    let (s18, ws3) = cg_next_reg(s)
    s = cg_emit(s18, ws3 + " = or i1 " + ws2 + ", " + is_cr)
    // If whitespace, increment start
    let (s19, inc_label) = cg_next_label(s, "trim.start.inc")
    s = s19
    s = cg_emit(s, "br i1 " + ws3 + ", label %" + inc_label + ", label %" + ts_end)
    s = cg_emit_raw(s, inc_label + ":")
    let (s20, next_si) = cg_next_reg(s)
    s = cg_emit(s20, next_si + " = add i64 " + si + ", 1")
    s = cg_emit(s, "store i64 " + next_si + ", ptr " + start_reg)
    s = cg_emit(s, "br label %" + ts_cond)
    s = cg_emit_raw(s, ts_end + ":")

    // Load final start index
    let (s21, final_start) = cg_next_reg(s)
    s = cg_emit(s21, final_start + " = load i64, ptr " + start_reg)

    // For simplicity, find end by scanning from the end backwards
    // end = len
    let (s22, end_reg) = cg_next_reg(s)
    s = cg_emit(s22, end_reg + " = alloca i64")
    s = cg_emit(s, "store i64 " + len_reg + ", ptr " + end_reg)

    let (s23, te_cond) = cg_next_label(s, "trim.end.cond")
    s = s23
    let (s24, te_body) = cg_next_label(s, "trim.end.body")
    s = s24
    let (s25, te_end) = cg_next_label(s, "trim.end.end")
    s = s25

    s = cg_emit(s, "br label %" + te_cond)
    s = cg_emit_raw(s, te_cond + ":")
    let (s26, ei) = cg_next_reg(s)
    s = cg_emit(s26, ei + " = load i64, ptr " + end_reg)
    let (s27, ei_cmp) = cg_next_reg(s)
    s = cg_emit(s27, ei_cmp + " = icmp sgt i64 " + ei + ", " + final_start)
    s = cg_emit(s, "br i1 " + ei_cmp + ", label %" + te_body + ", label %" + te_end)

    s = cg_emit_raw(s, te_body + ":")
    // Check char at ei-1
    let (s28, prev_idx) = cg_next_reg(s)
    s = cg_emit(s28, prev_idx + " = sub i64 " + ei + ", 1")
    let (s29, ch_ptr2) = cg_next_reg(s)
    s = cg_emit(s29, ch_ptr2 + " = getelementptr i8, ptr " + obj_reg + ", i64 " + prev_idx)
    let (s30, ch_val2) = cg_next_reg(s)
    s = cg_emit(s30, ch_val2 + " = load i8, ptr " + ch_ptr2)
    let (s31, ch_ext2) = cg_next_reg(s)
    s = cg_emit(s31, ch_ext2 + " = zext i8 " + ch_val2 + " to i64")
    let (s32, is_sp2) = cg_next_reg(s)
    s = cg_emit(s32, is_sp2 + " = icmp eq i64 " + ch_ext2 + ", 32")
    let (s33, is_tab2) = cg_next_reg(s)
    s = cg_emit(s33, is_tab2 + " = icmp eq i64 " + ch_ext2 + ", 9")
    let (s34, is_nl2) = cg_next_reg(s)
    s = cg_emit(s34, is_nl2 + " = icmp eq i64 " + ch_ext2 + ", 10")
    let (s35, is_cr2) = cg_next_reg(s)
    s = cg_emit(s35, is_cr2 + " = icmp eq i64 " + ch_ext2 + ", 13")
    let (s36, ws1b) = cg_next_reg(s)
    s = cg_emit(s36, ws1b + " = or i1 " + is_sp2 + ", " + is_tab2)
    let (s37, ws2b) = cg_next_reg(s)
    s = cg_emit(s37, ws2b + " = or i1 " + ws1b + ", " + is_nl2)
    let (s38, ws3b) = cg_next_reg(s)
    s = cg_emit(s38, ws3b + " = or i1 " + ws2b + ", " + is_cr2)
    let (s39, dec_label) = cg_next_label(s, "trim.end.dec")
    s = s39
    s = cg_emit(s, "br i1 " + ws3b + ", label %" + dec_label + ", label %" + te_end)
    s = cg_emit_raw(s, dec_label + ":")
    s = cg_emit(s, "store i64 " + prev_idx + ", ptr " + end_reg)
    s = cg_emit(s, "br label %" + te_cond)
    s = cg_emit_raw(s, te_end + ":")

    // Load final end
    let (s40, final_end) = cg_next_reg(s)
    s = cg_emit(s40, final_end + " = load i64, ptr " + end_reg)

    // Compute new length
    let (s41, new_len) = cg_next_reg(s)
    s = cg_emit(s41, new_len + " = sub i64 " + final_end + ", " + final_start)
    let (s42, alloc_size) = cg_next_reg(s)
    s = cg_emit(s42, alloc_size + " = add i64 " + new_len + ", 1")
    let (s43, buf) = cg_next_reg(s)
    s = cg_emit(s43, buf + " = call ptr @malloc(i64 " + alloc_size + ")")
    let (s44, src_ptr) = cg_next_reg(s)
    s = cg_emit(s44, src_ptr + " = getelementptr i8, ptr " + obj_reg + ", i64 " + final_start)
    let (s45, _mc) = cg_next_reg(s)
    s = cg_emit(s45, _mc + " = call ptr @memcpy(ptr " + buf + ", ptr " + src_ptr + ", i64 " + new_len + ")")
    let (s46, end_ptr) = cg_next_reg(s)
    s = cg_emit(s46, end_ptr + " = getelementptr i8, ptr " + buf + ", i64 " + new_len)
    s = cg_emit(s, "store i8 0, ptr " + end_ptr)

    EmitResult { cg: s, reg: buf, reg_type: "ptr" }
}

// ======================================================================
//  Array method emission (Gap 6)
// ======================================================================

// Array.map { x -> expr }  — inline loop emitting closure call per element
fn emit_array_map(cg: CodegenState, arr_reg: String, expr: ExprNode) -> EmitResult {
    var s = cg

    // The last argument should be a closure
    let last_arg_idx = s.arena.children[expr.children_start + expr.children_count - 1]
    let last_arg_r = emit_expr(s, last_arg_idx)
    s = last_arg_r.cg

    // If it's a closure, we have its ID
    var closure_fn = ""
    if last_arg_r.reg_type == "closure" {
        closure_fn = "tallow.__closure_" + last_arg_r.reg
    } else {
        // Not a closure, can't map — return arr as-is
        return EmitResult { cg: s, reg: arr_reg, reg_type: "ptr" }
    }

    // We need the array length. Since we don't track it at type level,
    // we can't know it at compile time in general. Use a length parameter
    // if available, or fall back to a hard-coded approach.
    // For now: if there's a second argument (the array came from a known source),
    // use it. Otherwise, we need an array header format.
    // Simplification: assume the array doesn't have a length header yet.
    // We'll generate a loop using a separate length variable that the caller must provide.
    // Actually, let's check if there's a second child arg (length)
    // Most common pattern: arr.map { x -> ... } has 1 child (the closure)
    // We can't determine length without runtime info. Let's assume arrays
    // store length at offset -1 (before data). This matches a common pattern.

    // For simplicity, require arrays to have their length stored at index -1
    // Load length from arr[-1]
    let (s2, len_gep) = cg_next_reg(s)
    s = cg_emit(s2, len_gep + " = getelementptr i64, ptr " + arr_reg + ", i64 -1")
    let (s3, arr_len) = cg_next_reg(s)
    s = cg_emit(s3, arr_len + " = load i64, ptr " + len_gep)

    // Allocate result array: malloc((len+1) * 8) — +1 for length header
    let (s4, alloc_count) = cg_next_reg(s)
    s = cg_emit(s4, alloc_count + " = add i64 " + arr_len + ", 1")
    let (s5, alloc_bytes) = cg_next_reg(s)
    s = cg_emit(s5, alloc_bytes + " = mul i64 " + alloc_count + ", 8")
    let (s6, raw_buf) = cg_next_reg(s)
    s = cg_emit(s6, raw_buf + " = call ptr @malloc(i64 " + alloc_bytes + ")")
    // Store length at [0]
    s = cg_emit(s, "store i64 " + arr_len + ", ptr " + raw_buf)
    // Result data starts at [1]
    let (s7, res_data) = cg_next_reg(s)
    s = cg_emit(s7, res_data + " = getelementptr i64, ptr " + raw_buf + ", i64 1")

    // Loop counter
    let (s8, idx_alloca) = cg_next_reg(s)
    s = cg_emit(s8, idx_alloca + " = alloca i64")
    s = cg_emit(s, "store i64 0, ptr " + idx_alloca)

    let (s9, loop_cond) = cg_next_label(s, "map.cond")
    s = s9
    let (s10, loop_body) = cg_next_label(s, "map.body")
    s = s10
    let (s11, loop_end) = cg_next_label(s, "map.end")
    s = s11

    s = cg_emit(s, "br label %" + loop_cond)
    s = cg_emit_raw(s, loop_cond + ":")
    let (s12, cur_i) = cg_next_reg(s)
    s = cg_emit(s12, cur_i + " = load i64, ptr " + idx_alloca)
    let (s13, cmp) = cg_next_reg(s)
    s = cg_emit(s13, cmp + " = icmp slt i64 " + cur_i + ", " + arr_len)
    s = cg_emit(s, "br i1 " + cmp + ", label %" + loop_body + ", label %" + loop_end)

    s = cg_emit_raw(s, loop_body + ":")
    // Load element from source array
    let (s14, elem_gep) = cg_next_reg(s)
    s = cg_emit(s14, elem_gep + " = getelementptr i64, ptr " + arr_reg + ", i64 " + cur_i)
    let (s15, elem_val) = cg_next_reg(s)
    s = cg_emit(s15, elem_val + " = load i64, ptr " + elem_gep)
    // Call closure on element
    let (s16, mapped_val) = cg_next_reg(s)
    s = cg_emit(s16, mapped_val + " = call i64 @" + closure_fn + "(i64 " + elem_val + ")")
    // Store in result array
    let (s17, res_gep) = cg_next_reg(s)
    s = cg_emit(s17, res_gep + " = getelementptr i64, ptr " + res_data + ", i64 " + cur_i)
    s = cg_emit(s, "store i64 " + mapped_val + ", ptr " + res_gep)
    // Increment
    let (s18, next_i) = cg_next_reg(s)
    s = cg_emit(s18, next_i + " = add i64 " + cur_i + ", 1")
    s = cg_emit(s, "store i64 " + next_i + ", ptr " + idx_alloca)
    s = cg_emit(s, "br label %" + loop_cond)

    s = cg_emit_raw(s, loop_end + ":")
    EmitResult { cg: s, reg: res_data, reg_type: "ptr" }
}

// Array.filter { x -> predicate } — inline loop with conditional store
fn emit_array_filter(cg: CodegenState, arr_reg: String, expr: ExprNode) -> EmitResult {
    var s = cg

    let last_arg_idx = s.arena.children[expr.children_start + expr.children_count - 1]
    let last_arg_r = emit_expr(s, last_arg_idx)
    s = last_arg_r.cg

    var closure_fn = ""
    if last_arg_r.reg_type == "closure" {
        closure_fn = "tallow.__closure_" + last_arg_r.reg
    } else {
        return EmitResult { cg: s, reg: arr_reg, reg_type: "ptr" }
    }

    // Load array length from arr[-1]
    let (s2, len_gep) = cg_next_reg(s)
    s = cg_emit(s2, len_gep + " = getelementptr i64, ptr " + arr_reg + ", i64 -1")
    let (s3, arr_len) = cg_next_reg(s)
    s = cg_emit(s3, arr_len + " = load i64, ptr " + len_gep)

    // Allocate result buffer (max same size as input)
    let (s4, alloc_count) = cg_next_reg(s)
    s = cg_emit(s4, alloc_count + " = add i64 " + arr_len + ", 1")
    let (s5, alloc_bytes) = cg_next_reg(s)
    s = cg_emit(s5, alloc_bytes + " = mul i64 " + alloc_count + ", 8")
    let (s6, raw_buf) = cg_next_reg(s)
    s = cg_emit(s6, raw_buf + " = call ptr @malloc(i64 " + alloc_bytes + ")")
    let (s7, res_data) = cg_next_reg(s)
    s = cg_emit(s7, res_data + " = getelementptr i64, ptr " + raw_buf + ", i64 1")

    // Counters
    let (s8, idx_alloca) = cg_next_reg(s)
    s = cg_emit(s8, idx_alloca + " = alloca i64")
    s = cg_emit(s, "store i64 0, ptr " + idx_alloca)
    let (s9, out_idx_alloca) = cg_next_reg(s)
    s = cg_emit(s9, out_idx_alloca + " = alloca i64")
    s = cg_emit(s, "store i64 0, ptr " + out_idx_alloca)

    let (s10, loop_cond) = cg_next_label(s, "filter.cond")
    s = s10
    let (s11, loop_body) = cg_next_label(s, "filter.body")
    s = s11
    let (s12, loop_store) = cg_next_label(s, "filter.store")
    s = s12
    let (s13, loop_skip) = cg_next_label(s, "filter.skip")
    s = s13
    let (s14, loop_end) = cg_next_label(s, "filter.end")
    s = s14

    s = cg_emit(s, "br label %" + loop_cond)
    s = cg_emit_raw(s, loop_cond + ":")
    let (s15, cur_i) = cg_next_reg(s)
    s = cg_emit(s15, cur_i + " = load i64, ptr " + idx_alloca)
    let (s16, cmp) = cg_next_reg(s)
    s = cg_emit(s16, cmp + " = icmp slt i64 " + cur_i + ", " + arr_len)
    s = cg_emit(s, "br i1 " + cmp + ", label %" + loop_body + ", label %" + loop_end)

    s = cg_emit_raw(s, loop_body + ":")
    let (s17, elem_gep) = cg_next_reg(s)
    s = cg_emit(s17, elem_gep + " = getelementptr i64, ptr " + arr_reg + ", i64 " + cur_i)
    let (s18, elem_val) = cg_next_reg(s)
    s = cg_emit(s18, elem_val + " = load i64, ptr " + elem_gep)
    // Call predicate closure
    let (s19, pred_result) = cg_next_reg(s)
    s = cg_emit(s19, pred_result + " = call i64 @" + closure_fn + "(i64 " + elem_val + ")")
    // Check if nonzero (truthy)
    let (s20, pred_bool) = cg_next_reg(s)
    s = cg_emit(s20, pred_bool + " = icmp ne i64 " + pred_result + ", 0")
    s = cg_emit(s, "br i1 " + pred_bool + ", label %" + loop_store + ", label %" + loop_skip)

    // Store matching element
    s = cg_emit_raw(s, loop_store + ":")
    let (s21, out_i) = cg_next_reg(s)
    s = cg_emit(s21, out_i + " = load i64, ptr " + out_idx_alloca)
    let (s22, out_gep) = cg_next_reg(s)
    s = cg_emit(s22, out_gep + " = getelementptr i64, ptr " + res_data + ", i64 " + out_i)
    s = cg_emit(s, "store i64 " + elem_val + ", ptr " + out_gep)
    let (s23, next_out) = cg_next_reg(s)
    s = cg_emit(s23, next_out + " = add i64 " + out_i + ", 1")
    s = cg_emit(s, "store i64 " + next_out + ", ptr " + out_idx_alloca)
    s = cg_emit(s, "br label %" + loop_skip)

    // Skip / continue
    s = cg_emit_raw(s, loop_skip + ":")
    let (s24, next_i) = cg_next_reg(s)
    s = cg_emit(s24, next_i + " = add i64 " + cur_i + ", 1")
    s = cg_emit(s, "store i64 " + next_i + ", ptr " + idx_alloca)
    s = cg_emit(s, "br label %" + loop_cond)

    s = cg_emit_raw(s, loop_end + ":")
    // Store final count in length header
    let (s25, final_count) = cg_next_reg(s)
    s = cg_emit(s25, final_count + " = load i64, ptr " + out_idx_alloca)
    s = cg_emit(s, "store i64 " + final_count + ", ptr " + raw_buf)

    EmitResult { cg: s, reg: res_data, reg_type: "ptr" }
}

// ======================================================================
//  If-Let expression emission (Gap 7)
// ======================================================================
//
// if let Ok(x) = result { use(x) } else { ... }
//
// EK_IF_LET layout:
//   int_val = pattern index (into patterns[])
//   left    = scrutinee expression index
//   extra   = else branch index (-1 if none)
//   children_start/count = then body stmts

fn emit_if_let_expr(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg
    let pat_idx = expr.int_val
    let scrutinee_idx = expr.left

    // Emit the scrutinee expression
    let subj_r = emit_expr(s, scrutinee_idx)
    s = subj_r.cg

    // Generate labels
    let (s2, then_label) = cg_next_label(s, "iflet.then")
    s = s2
    let (s3, else_label) = cg_next_label(s, "iflet.else")
    s = s3
    let (s4, end_label) = cg_next_label(s, "iflet.end")
    s = s4

    // Get the pattern to determine which variant we're matching
    var target_disc: i64 = 0
    var has_payload_binding = false
    var payload_bind_name = ""

    if pat_idx >= 0 && pat_idx < s.arena.patterns.len {
        let pat = s.arena.patterns[pat_idx]
        if pat.kind == PK_VARIANT {
            // Variant pattern like Ok(x) or Err(e)
            let disc = cg_variant_discriminant(s, pat.str_val)
            if disc >= 0 {
                target_disc = disc
            }
            // Check for payload bindings
            if pat.children_count > 0 {
                let child_pat_idx = s.arena.children[pat.children_start]
                if child_pat_idx >= 0 && child_pat_idx < s.arena.patterns.len {
                    let child_pat = s.arena.patterns[child_pat_idx]
                    if child_pat.kind == PK_IDENT && child_pat.str_val != "_" {
                        has_payload_binding = true
                        payload_bind_name = child_pat.str_val
                    }
                }
            }
        }
        if pat.kind == PK_IDENT && cg_is_variant_name(s, pat.str_val) {
            let disc = cg_variant_discriminant(s, pat.str_val)
            if disc >= 0 {
                target_disc = disc
            }
        }
    }

    // Check discriminant: load from tagged union (offset 0)
    if subj_r.reg_type == "ptr" {
        // Tagged union: load disc from ptr[0]
        let (s5, disc_gep) = cg_next_reg(s)
        s = cg_emit(s5, disc_gep + " = getelementptr i64, ptr " + subj_r.reg + ", i64 0")
        let (s6, disc_reg) = cg_next_reg(s)
        s = cg_emit(s6, disc_reg + " = load i64, ptr " + disc_gep)
        let (s7, is_match) = cg_next_reg(s)
        s = cg_emit(s7, is_match + " = icmp eq i64 " + disc_reg + ", " + to_string(target_disc))
        s = cg_emit(s, "br i1 " + is_match + ", label %" + then_label + ", label %" + else_label)

        // Then block: extract payload and bind it
        s = cg_emit_raw(s, then_label + ":")
        if has_payload_binding {
            let (s8, pay_gep) = cg_next_reg(s)
            s = cg_emit(s8, pay_gep + " = getelementptr i64, ptr " + subj_r.reg + ", i64 1")
            let (s9, pay_val) = cg_next_reg(s)
            s = cg_emit(s9, pay_val + " = load i64, ptr " + pay_gep)
            let alloca_name = "%" + payload_bind_name + "." + to_string(s.reg_count) + ".addr"
            s = CodegenState { ...s, reg_count: s.reg_count + 1 }
            s = cg_emit(s, alloca_name + " = alloca i64")
            s = cg_emit(s, "store i64 " + pay_val + ", ptr " + alloca_name)
            s = cg_add_var(s, payload_bind_name, alloca_name, "i64")
        }
    } else {
        // Non-pointer subject: compare directly
        let (s5b, is_match) = cg_next_reg(s)
        s = cg_emit(s5b, is_match + " = icmp eq i64 " + subj_r.reg + ", " + to_string(target_disc))
        s = cg_emit(s, "br i1 " + is_match + ", label %" + then_label + ", label %" + else_label)

        s = cg_emit_raw(s, then_label + ":")
    }

    // Emit then body stmts
    var ti = 0
    while ti < expr.children_count {
        let stmt_idx = expr.children_start + ti
        if stmt_idx < s.arena.stmts.len {
            if !is_stmt_owned_by_expr(s.arena, stmt_idx, expr.children_start, expr.children_count) {
                s = emit_stmt(s, stmt_idx)
            }
        }
        ti = ti + 1
    }
    s = cg_emit(s, "br label %" + end_label)

    // Else block
    s = cg_emit_raw(s, else_label + ":")
    if expr.extra >= 0 && expr.extra < s.arena.else_branches.len {
        let eb = s.arena.else_branches[expr.extra]
        if eb.kind == EB_BLOCK {
            var bi = 0
            while bi < eb.count {
                let stmt_idx = eb.target + bi
                if stmt_idx < s.arena.stmts.len {
                    if !is_stmt_owned_by_expr(s.arena, stmt_idx, eb.target, eb.count) {
                        s = emit_stmt(s, stmt_idx)
                    }
                }
                bi = bi + 1
            }
        } else if eb.kind == EB_ELSE_IF {
            let else_if_r = emit_expr(s, eb.target)
            s = else_if_r.cg
        }
    }
    s = cg_emit(s, "br label %" + end_label)

    // Merge
    s = cg_emit_raw(s, end_label + ":")
    EmitResult { cg: s, reg: "0", reg_type: "i64" }
}

// ======================================================================
//  While-let statement emission (Gap 7)
// ======================================================================
//
// while let Ok(x) = expr { body }
//
// SK_WHILE_LET layout:
//   left  = scrutinee expr
//   extra = pattern index
//   children_start/count = body stmts

fn emit_while_let_stmt(cg: CodegenState, stmt: StmtNode) -> CodegenState {
    var s = cg
    let pat_idx = stmt.extra

    let (s2, cond_label) = cg_next_label(s, "whilelet.cond")
    s = s2
    let (s3, body_label) = cg_next_label(s, "whilelet.body")
    s = s3
    let (s4, end_label) = cg_next_label(s, "whilelet.end")
    s = s4

    s = cg_emit(s, "br label %" + cond_label)
    s = cg_emit_raw(s, cond_label + ":")

    // Emit the scrutinee expression
    let subj_r = emit_expr(s, stmt.left)
    s = subj_r.cg

    // Determine target discriminant from pattern
    var target_disc: i64 = 0
    var has_payload_binding = false
    var payload_bind_name = ""

    if pat_idx >= 0 && pat_idx < s.arena.patterns.len {
        let pat = s.arena.patterns[pat_idx]
        if pat.kind == PK_VARIANT {
            let disc = cg_variant_discriminant(s, pat.str_val)
            if disc >= 0 { target_disc = disc }
            if pat.children_count > 0 {
                let child_pat_idx = s.arena.children[pat.children_start]
                if child_pat_idx >= 0 && child_pat_idx < s.arena.patterns.len {
                    let child_pat = s.arena.patterns[child_pat_idx]
                    if child_pat.kind == PK_IDENT && child_pat.str_val != "_" {
                        has_payload_binding = true
                        payload_bind_name = child_pat.str_val
                    }
                }
            }
        }
        if pat.kind == PK_IDENT && cg_is_variant_name(s, pat.str_val) {
            let disc = cg_variant_discriminant(s, pat.str_val)
            if disc >= 0 { target_disc = disc }
        }
    }

    // Check discriminant
    if subj_r.reg_type == "ptr" {
        let (s5, disc_gep) = cg_next_reg(s)
        s = cg_emit(s5, disc_gep + " = getelementptr i64, ptr " + subj_r.reg + ", i64 0")
        let (s6, disc_reg) = cg_next_reg(s)
        s = cg_emit(s6, disc_reg + " = load i64, ptr " + disc_gep)
        let (s7, is_match) = cg_next_reg(s)
        s = cg_emit(s7, is_match + " = icmp eq i64 " + disc_reg + ", " + to_string(target_disc))
        s = cg_emit(s, "br i1 " + is_match + ", label %" + body_label + ", label %" + end_label)

        // Body: bind payload
        s = cg_emit_raw(s, body_label + ":")
        if has_payload_binding {
            let (s8, pay_gep) = cg_next_reg(s)
            s = cg_emit(s8, pay_gep + " = getelementptr i64, ptr " + subj_r.reg + ", i64 1")
            let (s9, pay_val) = cg_next_reg(s)
            s = cg_emit(s9, pay_val + " = load i64, ptr " + pay_gep)
            let alloca_name = "%" + payload_bind_name + "." + to_string(s.reg_count) + ".addr"
            s = CodegenState { ...s, reg_count: s.reg_count + 1 }
            s = cg_emit(s, alloca_name + " = alloca i64")
            s = cg_emit(s, "store i64 " + pay_val + ", ptr " + alloca_name)
            s = cg_add_var(s, payload_bind_name, alloca_name, "i64")
        }
    } else {
        let (s5b, is_match) = cg_next_reg(s)
        s = cg_emit(s5b, is_match + " = icmp eq i64 " + subj_r.reg + ", " + to_string(target_disc))
        s = cg_emit(s, "br i1 " + is_match + ", label %" + body_label + ", label %" + end_label)
        s = cg_emit_raw(s, body_label + ":")
    }

    s = cg_push_loop(s, cond_label, end_label)

    // Emit body stmts
    var bi = 0
    while bi < stmt.children_count {
        let body_idx = stmt.children_start + bi
        if body_idx < s.arena.stmts.len {
            if !is_stmt_owned_by_expr(s.arena, body_idx, stmt.children_start, stmt.children_count) {
                s = emit_stmt(s, body_idx)
            }
        }
        bi = bi + 1
    }

    s = cg_pop_loop(s)
    s = cg_emit(s, "br label %" + cond_label)

    // End
    s = cg_emit_raw(s, end_label + ":")
    s
}

// ======================================================================
//  Try (?) expression emission (Gap 8)
// ======================================================================
//
// expr? evaluates the inner expression (which returns a Result / tagged union).
// If it's Ok (disc=0), extract payload and continue.
// If it's Err (disc=1), early-return from the current function with the Err.

fn emit_try_expr(cg: CodegenState, expr: ExprNode) -> EmitResult {
    var s = cg

    // Emit the inner expression
    let inner_r = emit_expr(s, expr.left)
    s = inner_r.cg

    // Generate labels
    let (s2, ok_label) = cg_next_label(s, "try.ok")
    s = s2
    let (s3, err_label) = cg_next_label(s, "try.err")
    s = s3
    let (s4, cont_label) = cg_next_label(s, "try.continue")
    s = s4

    if inner_r.reg_type == "ptr" {
        // Tagged union: load discriminant from [0]
        let (s5, disc_gep) = cg_next_reg(s)
        s = cg_emit(s5, disc_gep + " = getelementptr i64, ptr " + inner_r.reg + ", i64 0")
        let (s6, disc_reg) = cg_next_reg(s)
        s = cg_emit(s6, disc_reg + " = load i64, ptr " + disc_gep)
        let (s7, is_err) = cg_next_reg(s)
        s = cg_emit(s7, is_err + " = icmp eq i64 " + disc_reg + ", 1")
        s = cg_emit(s, "br i1 " + is_err + ", label %" + err_label + ", label %" + ok_label)

        // Err path: early return the entire Result (propagate)
        s = cg_emit_raw(s, err_label + ":")
        s = cg_emit(s, "ret ptr " + inner_r.reg)

        // Ok path: extract payload from [1]
        s = cg_emit_raw(s, ok_label + ":")
        let (s8, pay_gep) = cg_next_reg(s)
        s = cg_emit(s8, pay_gep + " = getelementptr i64, ptr " + inner_r.reg + ", i64 1")
        let (s9, pay_val) = cg_next_reg(s)
        s = cg_emit(s9, pay_val + " = load i64, ptr " + pay_gep)
        s = cg_emit(s, "br label %" + cont_label)

        s = cg_emit_raw(s, cont_label + ":")
        return EmitResult { cg: s, reg: pay_val, reg_type: "i64" }
    }

    // Non-pointer: can't really do try on non-Result; just pass through
    EmitResult { cg: s, reg: inner_r.reg, reg_type: inner_r.reg_type }
}

// ======================================================================
//  @legal audit log emission (Gap 10)
// ======================================================================
//
// When a function has @legal annotation, emit a printf call at function entry
// that logs the function name, legal basis, and purpose.

fn emit_audit_entry(cg: CodegenState, fn_name: String, basis: String, purpose: String) -> CodegenState {
    var s = cg
    // Build audit log message
    let audit_msg = "[AUDIT] fn=" + fn_name + " basis=" + basis + " purpose=" + purpose + "\n"
    let (s2, msg_idx) = cg_add_string(s, audit_msg)
    s = s2
    let msg_len = audit_msg.len + 1
    let (s3, msg_reg) = cg_next_reg(s)
    s = cg_emit(s3, msg_reg + " = getelementptr [" + to_string(msg_len) + " x i8], ptr @.str." + to_string(msg_idx) + ", i64 0, i64 0")
    let (s4, _pr) = cg_next_reg(s)
    s = cg_emit(s4, _pr + " = call i32 (ptr, ...) @printf(ptr " + msg_reg + ")")
    s
}

// ======================================================================
//  Privacy enforcement helpers (Gap 11)
// ======================================================================

// Emit memset zero-wipe for a secret variable at scope exit.
// Requires llvm.memset intrinsic in the header.
fn emit_secret_wipe(cg: CodegenState, var_reg: String, size: i32) -> CodegenState {
    var s = cg
    s = cg_emit(s, "call void @llvm.memset.p0.i64(ptr " + var_reg + ", i8 0, i64 " + to_string(size) + ", i1 false)")
    s
}

// ======================================================================
//  Statement emission
// ======================================================================

fn emit_stmt(cg: CodegenState, stmt_idx: i32) -> CodegenState {
    if stmt_idx < 0 || stmt_idx >= cg.arena.stmts.len {
        return cg
    }
    let stmt = cg.arena.stmts[stmt_idx]

    // -- Let binding --
    if stmt.kind == SK_LET {
        return emit_let_stmt(cg, stmt)
    }

    // -- Var binding --
    if stmt.kind == SK_VAR {
        return emit_var_stmt(cg, stmt)
    }

    // -- Expression statement --
    if stmt.kind == SK_EXPR {
        let r = emit_expr(cg, stmt.left)
        return r.cg
    }

    // -- Return statement --
    if stmt.kind == SK_RETURN {
        return emit_return_stmt(cg, stmt)
    }

    // -- While loop --
    if stmt.kind == SK_WHILE {
        return emit_while_stmt(cg, stmt)
    }

    // -- For loop --
    if stmt.kind == SK_FOR {
        return emit_for_stmt(cg, stmt)
    }

    // -- Break --
    if stmt.kind == SK_BREAK {
        let loop_ctx = cg_current_loop(cg)
        if loop_ctx.end_label != "" {
            return cg_emit(cg, "br label %" + loop_ctx.end_label)
        }
        return cg
    }

    // -- Continue --
    if stmt.kind == SK_CONTINUE {
        let loop_ctx2 = cg_current_loop(cg)
        if loop_ctx2.cond_label != "" {
            return cg_emit(cg, "br label %" + loop_ctx2.cond_label)
        }
        return cg
    }

    // -- While-let loop (Gap 7) --
    if stmt.kind == SK_WHILE_LET {
        return emit_while_let_stmt(cg, stmt)
    }

    // -- Loop (infinite) --
    if stmt.kind == SK_LOOP {
        return emit_loop_stmt(cg, stmt)
    }

    // -- Bail --
    if stmt.kind == SK_BAIL {
        // bail "message" -- for now just print and return
        if stmt.left >= 0 {
            let r = emit_expr(cg, stmt.left)
            // Just continue; proper bail would need Result types
            return r.cg
        }
        return cg
    }

    // -- Let destructure --
    if stmt.kind == SK_LET_DESTRUCT {
        if stmt.left >= 0 {
            let r = emit_expr(cg, stmt.left)
            var s = r.cg
            // If the result is a pointer (tuple/struct), extract each field
            if r.reg_type == "ptr" {
                var di = 0
                while di < stmt.children_count {
                    let str_idx = stmt.children_start + di
                    if str_idx < s.arena.strings.len {
                        let name = s.arena.strings[str_idx]
                        if name != "_" {
                            let (s2, gep_reg) = cg_next_reg(s)
                            s = cg_emit(s2, gep_reg + " = getelementptr i64, ptr " + r.reg + ", i64 " + to_string(di))
                            let (s3, val_reg) = cg_next_reg(s)
                            s = cg_emit(s3, val_reg + " = load i64, ptr " + gep_reg)
                            let alloca_name = "%" + name + ".addr"
                            s = cg_emit(s, alloca_name + " = alloca i64")
                            s = cg_emit(s, "store i64 " + val_reg + ", ptr " + alloca_name)
                            s = cg_add_var(s, name, alloca_name, "i64")
                        }
                    }
                    di = di + 1
                }
            }
            return s
        }
        return cg
    }

    cg
}

// ── Let statement emission ──────────────────────────────────────────

fn emit_let_stmt(cg: CodegenState, stmt: StmtNode) -> CodegenState {
    var s = cg

    // Emit initial value
    let val_r = emit_expr(s, stmt.left)
    s = val_r.cg

    // Determine type
    var var_type = val_r.reg_type
    if stmt.extra >= 0 {
        let type_name = resolve_type_name_cg(s, stmt.extra)
        var_type = tallow_type_to_llvm(type_name)
    }

    // Alloca + store
    let alloca_name = "%" + stmt.str_val + ".addr"
    s = cg_emit(s, alloca_name + " = alloca " + var_type)

    // Coerce value if needed
    var store_val = val_r.reg
    if var_type != val_r.reg_type {
        if var_type == "i64" && val_r.reg_type == "i1" {
            let (s2, ext_reg) = cg_next_reg(s)
            s = cg_emit(s2, ext_reg + " = zext i1 " + val_r.reg + " to i64")
            store_val = ext_reg
        }
        if var_type == "ptr" && val_r.reg_type == "i64" {
            // Integer to pointer: inttoptr
            let (s3, cast_reg) = cg_next_reg(s)
            s = cg_emit(s3, cast_reg + " = inttoptr i64 " + val_r.reg + " to ptr")
            store_val = cast_reg
        }
    }

    s = cg_emit(s, "store " + var_type + " " + store_val + ", ptr " + alloca_name)
    s = cg_add_var(s, stmt.str_val, alloca_name, var_type)
    s
}

// ── Var statement emission ──────────────────────────────────────────

fn emit_var_stmt(cg: CodegenState, stmt: StmtNode) -> CodegenState {
    var s = cg

    // Emit initial value
    let val_r = emit_expr(s, stmt.left)
    s = val_r.cg

    // Determine type
    var var_type = val_r.reg_type
    if stmt.extra >= 0 {
        let type_name = resolve_type_name_cg(s, stmt.extra)
        var_type = tallow_type_to_llvm(type_name)
    }

    // Alloca + store (same as let, but variable is mutable)
    let alloca_name = "%" + stmt.str_val + ".addr"
    s = cg_emit(s, alloca_name + " = alloca " + var_type)

    var store_val = val_r.reg
    if var_type != val_r.reg_type {
        if var_type == "i64" && val_r.reg_type == "i1" {
            let (s2, ext_reg) = cg_next_reg(s)
            s = cg_emit(s2, ext_reg + " = zext i1 " + val_r.reg + " to i64")
            store_val = ext_reg
        }
        if var_type == "ptr" && val_r.reg_type == "i64" {
            let (s3, cast_reg) = cg_next_reg(s)
            s = cg_emit(s3, cast_reg + " = inttoptr i64 " + val_r.reg + " to ptr")
            store_val = cast_reg
        }
    }

    s = cg_emit(s, "store " + var_type + " " + store_val + ", ptr " + alloca_name)
    s = cg_add_var(s, stmt.str_val, alloca_name, var_type)
    s
}

// ── Return statement emission ───────────────────────────────────────

fn emit_return_stmt(cg: CodegenState, stmt: StmtNode) -> CodegenState {
    var s = cg
    if stmt.left < 0 {
        s = cg_emit(s, "ret void")
        return s
    }

    let val_r = emit_expr(s, stmt.left)
    s = val_r.cg

    // Coerce return value type if it's a string being returned from a void-looking fn
    s = cg_emit(s, "ret " + val_r.reg_type + " " + val_r.reg)
    s
}

// ── While loop emission ─────────────────────────────────────────────

fn emit_while_stmt(cg: CodegenState, stmt: StmtNode) -> CodegenState {
    var s = cg

    let (s2, cond_label) = cg_next_label(s, "while.cond")
    s = s2
    let (s3, body_label) = cg_next_label(s, "while.body")
    s = s3
    let (s4, end_label) = cg_next_label(s, "while.end")
    s = s4

    // Jump to condition check
    s = cg_emit(s, "br label %" + cond_label)
    s = cg_emit_raw(s, cond_label + ":")

    // Emit condition
    let cond_r = emit_expr(s, stmt.left)
    s = cond_r.cg

    var cond_reg = cond_r.reg
    if cond_r.reg_type != "i1" {
        let (s5, cmp_reg) = cg_next_reg(s)
        s = cg_emit(s5, cmp_reg + " = icmp ne i64 " + cond_r.reg + ", 0")
        cond_reg = cmp_reg
    }

    s = cg_emit(s, "br i1 " + cond_reg + ", label %" + body_label + ", label %" + end_label)

    // Body
    s = cg_emit_raw(s, body_label + ":")
    s = cg_push_loop(s, cond_label, end_label)

    var bi = 0
    while bi < stmt.children_count {
        let body_idx = stmt.children_start + bi
        if body_idx < s.arena.stmts.len {
            if !is_stmt_owned_by_expr(s.arena, body_idx, stmt.children_start, stmt.children_count) {
                s = emit_stmt(s, body_idx)
            }
        }
        bi = bi + 1
    }

    s = cg_pop_loop(s)
    s = cg_emit(s, "br label %" + cond_label)

    // End
    s = cg_emit_raw(s, end_label + ":")
    s
}

// ── For loop emission ───────────────────────────────────────────────

fn emit_for_stmt(cg: CodegenState, stmt: StmtNode) -> CodegenState {
    var s = cg
    let binding = stmt.str_val

    // Check if iterable is a range (EK_RANGE)
    let iter_expr = s.arena.exprs[stmt.left]

    if iter_expr.kind == EK_RANGE || (iter_expr.kind == EK_BINARY && iter_expr.int_val == BOP_RANGE) {
        // for i in start..end -> while loop with counter
        let start_r = emit_expr(s, iter_expr.left)
        s = start_r.cg
        let end_r = emit_expr(s, iter_expr.right)
        s = end_r.cg

        // Allocate loop variable
        let var_reg = "%" + binding + ".addr"
        s = cg_emit(s, var_reg + " = alloca i64")
        s = cg_emit(s, "store i64 " + start_r.reg + ", ptr " + var_reg)
        s = cg_add_var(s, binding, var_reg, "i64")

        let (s2, cond_label) = cg_next_label(s, "for.cond")
        s = s2
        let (s3, body_label) = cg_next_label(s, "for.body")
        s = s3
        let (s4, inc_label) = cg_next_label(s, "for.inc")
        s = s4
        let (s5, end_label) = cg_next_label(s, "for.end")
        s = s5

        s = cg_emit(s, "br label %" + cond_label)
        s = cg_emit_raw(s, cond_label + ":")

        // Load counter and compare
        let (s6, cur_reg) = cg_next_reg(s)
        s = cg_emit(s6, cur_reg + " = load i64, ptr " + var_reg)
        let (s7, cmp_reg) = cg_next_reg(s)
        s = cg_emit(s7, cmp_reg + " = icmp slt i64 " + cur_reg + ", " + end_r.reg)
        s = cg_emit(s, "br i1 " + cmp_reg + ", label %" + body_label + ", label %" + end_label)

        // Body
        s = cg_emit_raw(s, body_label + ":")
        s = cg_push_loop(s, inc_label, end_label)

        var bi = 0
        while bi < stmt.children_count {
            let body_idx = stmt.children_start + bi
            if body_idx < s.arena.stmts.len {
                if !is_stmt_owned_by_expr(s.arena, body_idx, stmt.children_start, stmt.children_count) {
                    s = emit_stmt(s, body_idx)
                }
            }
            bi = bi + 1
        }

        s = cg_pop_loop(s)
        s = cg_emit(s, "br label %" + inc_label)

        // Increment
        s = cg_emit_raw(s, inc_label + ":")
        let (s8, cur2_reg) = cg_next_reg(s)
        s = cg_emit(s8, cur2_reg + " = load i64, ptr " + var_reg)
        let (s9, inc_reg) = cg_next_reg(s)
        s = cg_emit(s9, inc_reg + " = add i64 " + cur2_reg + ", 1")
        s = cg_emit(s, "store i64 " + inc_reg + ", ptr " + var_reg)
        s = cg_emit(s, "br label %" + cond_label)

        // End
        s = cg_emit_raw(s, end_label + ":")
        return s
    }

    // For over an iterable (array/string): treat as index-based while loop
    let iter_r = emit_expr(s, stmt.left)
    s = iter_r.cg

    // For now, fallback: just emit body once (simplified)
    // A proper implementation would need to know the iterable's length
    var bi = 0
    while bi < stmt.children_count {
        let body_idx = stmt.children_start + bi
        if body_idx < s.arena.stmts.len {
            if !is_stmt_owned_by_expr(s.arena, body_idx, stmt.children_start, stmt.children_count) {
                s = emit_stmt(s, body_idx)
            }
        }
        bi = bi + 1
    }
    s
}

// ── Infinite loop emission ──────────────────────────────────────────

fn emit_loop_stmt(cg: CodegenState, stmt: StmtNode) -> CodegenState {
    var s = cg

    let (s2, body_label) = cg_next_label(s, "loop.body")
    s = s2
    let (s3, end_label) = cg_next_label(s, "loop.end")
    s = s3

    s = cg_emit(s, "br label %" + body_label)
    s = cg_emit_raw(s, body_label + ":")
    s = cg_push_loop(s, body_label, end_label)

    var bi = 0
    while bi < stmt.children_count {
        let body_idx = stmt.children_start + bi
        if body_idx < s.arena.stmts.len {
            if !is_stmt_owned_by_expr(s.arena, body_idx, stmt.children_start, stmt.children_count) {
                s = emit_stmt(s, body_idx)
            }
        }
        bi = bi + 1
    }

    s = cg_pop_loop(s)
    s = cg_emit(s, "br label %" + body_label)
    s = cg_emit_raw(s, end_label + ":")
    s
}

// ======================================================================
//  Function emission
// ======================================================================

// Check if a statement is "owned" by an if/match expression (i.e., it's
// part of a then-body, else-body, or match-arm body). These stmts should
// NOT be emitted at the top level of the function -- they get emitted
// when the enclosing expression is processed.
fn is_stmt_owned_by_expr(arena: Arena, stmt_idx: i32, body_start: i32, body_count: i32) -> bool {
    // Check compound statements (for/while/loop) -- same as is_stmt_owned
    if is_stmt_owned(arena, stmt_idx, body_start, body_count) {
        return true
    }

    // Check if-expression bodies: scan all stmts in body range
    // that are SK_EXPR wrapping EK_IF
    var i = body_start
    while i < body_start + body_count {
        if i != stmt_idx && i < arena.stmts.len {
            let s = arena.stmts[i]
            if s.kind == SK_EXPR && s.left >= 0 && s.left < arena.exprs.len {
                let e = arena.exprs[s.left]
                if e.kind == EK_IF || e.kind == EK_IF_LET {
                    // Then body
                    if e.children_count > 0 {
                        if stmt_idx >= e.children_start && stmt_idx < e.children_start + e.children_count {
                            return true
                        }
                    }
                    // Else body
                    if e.extra >= 0 && e.extra < arena.else_branches.len {
                        let eb = arena.else_branches[e.extra]
                        if eb.kind == EB_BLOCK {
                            if stmt_idx >= eb.target && stmt_idx < eb.target + eb.count {
                                return true
                            }
                        }
                    }
                }
            }
        }
        i = i + 1
    }
    false
}

fn emit_function(cg: CodegenState, fn_idx: i32) -> CodegenState {
    if fn_idx < 0 || fn_idx >= cg.arena.fn_decls.len { return cg }
    let fd = cg.arena.fn_decls[fn_idx]

    // Reset per-function state
    var s = cg_reset_fn(cg)

    // Determine return type
    let ret_type = resolve_return_type(s, fd.return_type)

    // Build parameter list
    var param_str = ""
    var param_names: []String = []
    var param_types: []String = []
    var pi = 0
    while pi < fd.params_count {
        let param = s.arena.params[fd.params_start + pi]
        let pt_name = resolve_type_name_cg(s, param.type_idx)
        let pt = tallow_type_to_llvm_cg(s, pt_name)
        if pi > 0 { param_str = param_str + ", " }
        param_str = param_str + pt + " %" + param.name + ".arg"
        param_names = param_names + [param.name]
        param_types = param_types + [pt]
        pi = pi + 1
    }

    // Emit function header
    let fn_name = "tallow." + fd.name
    s = cg_emit_raw(s, "define " + ret_type + " @" + fn_name + "(" + param_str + ") \{")
    s = cg_emit_raw(s, "entry:")

    // Allocate params as local variables (alloca + store pattern)
    pi = 0
    while pi < fd.params_count {
        let pname = param_names[pi]
        let ptype = param_types[pi]
        let alloca_name = "%" + pname + ".addr"
        s = cg_emit(s, alloca_name + " = alloca " + ptype)
        s = cg_emit(s, "store " + ptype + " %" + pname + ".arg, ptr " + alloca_name)
        s = cg_add_var(s, pname, alloca_name, ptype)
        pi = pi + 1
    }

    // Gap 10: Emit @legal audit log at function entry if annotated
    if fd.annotations_count > 0 {
        var ann_i = 0
        while ann_i < fd.annotations_count {
            let ann_idx = fd.annotations_start + ann_i
            if ann_idx < s.arena.annotations.len {
                let ann = s.arena.annotations[ann_idx]
                if ann.name == "legal" {
                    // Extract basis and purpose from annotation args
                    var basis = "unknown"
                    var purpose = "unspecified"
                    var arg_i = 0
                    while arg_i < ann.args_count {
                        let arg_idx = ann.args_start + arg_i
                        if arg_idx < s.arena.annotation_args.len {
                            let arg = s.arena.annotation_args[arg_idx]
                            if arg.name == "basis" && arg.value >= 0 && arg.value < s.arena.exprs.len {
                                let val_expr = s.arena.exprs[arg.value]
                                if val_expr.kind == EK_DOT_IDENT {
                                    basis = val_expr.str_val
                                }
                                if val_expr.kind == EK_STRING_LIT {
                                    basis = val_expr.str_val
                                }
                            }
                            if arg.name == "purpose" && arg.value >= 0 && arg.value < s.arena.exprs.len {
                                let val_expr = s.arena.exprs[arg.value]
                                if val_expr.kind == EK_STRING_LIT {
                                    purpose = val_expr.str_val
                                }
                            }
                        }
                        arg_i = arg_i + 1
                    }
                    s = emit_audit_entry(s, fd.name, basis, purpose)
                }
            }
            ann_i = ann_i + 1
        }
    }

    // Emit body statements (skip stmts owned by nested compounds/if-exprs)
    var has_explicit_return = false
    var last_expr_reg = ""
    var last_expr_type = ""
    var bi = 0
    while bi < fd.body_count {
        let stmt_idx = fd.body_start + bi
        if stmt_idx < s.arena.stmts.len {
            if !is_stmt_owned_by_expr(s.arena, stmt_idx, fd.body_start, fd.body_count) {
                let stmt = s.arena.stmts[stmt_idx]
                if stmt.kind == SK_RETURN {
                    has_explicit_return = true
                }
                // Check if this is the last top-level statement and it's an expression (implicit return)
                if bi == fd.body_count - 1 && stmt.kind == SK_EXPR {
                    let r = emit_expr(s, stmt.left)
                    s = r.cg
                    last_expr_reg = r.reg
                    last_expr_type = r.reg_type
                } else {
                    s = emit_stmt(s, stmt_idx)
                }
            }
        }
        bi = bi + 1
    }

    // Emit terminator if no explicit return
    if !has_explicit_return {
        if ret_type == "void" {
            s = cg_emit(s, "ret void")
        } else if last_expr_reg != "" {
            // Implicit return of last expression
            var ret_val = last_expr_reg
            if ret_type != last_expr_type {
                if ret_type == "i64" && last_expr_type == "i1" {
                    let (s2, ext_reg) = cg_next_reg(s)
                    s = cg_emit(s2, ext_reg + " = zext i1 " + last_expr_reg + " to i64")
                    ret_val = ext_reg
                }
            }
            s = cg_emit(s, "ret " + ret_type + " " + ret_val)
        } else {
            // Default return
            if ret_type == "i64" {
                s = cg_emit(s, "ret i64 0")
            } else if ret_type == "ptr" {
                s = cg_emit(s, "ret ptr null")
            } else if ret_type == "double" {
                s = cg_emit(s, "ret double 0.0")
            } else if ret_type == "i1" {
                s = cg_emit(s, "ret i1 0")
            } else {
                s = cg_emit(s, "ret void")
            }
        }
    }

    s = cg_emit_raw(s, "\}")
    s = cg_emit_raw(s, "")
    s
}

// ======================================================================
//  Emit impl block methods (Gap 4)
// ======================================================================

fn emit_impl_block(cg: CodegenState, impl_idx: i32) -> CodegenState {
    if impl_idx < 0 || impl_idx >= cg.arena.impl_decls.len { return cg }
    let imp = cg.arena.impl_decls[impl_idx]
    var s = cg

    var mi = 0
    while mi < imp.methods_count {
        let fn_idx = imp.methods_start + mi
        s = emit_impl_method(s, fn_idx, imp.target_name)
        mi = mi + 1
    }
    s
}

fn emit_impl_method(cg: CodegenState, fn_idx: i32, struct_name: String) -> CodegenState {
    if fn_idx < 0 || fn_idx >= cg.arena.fn_decls.len { return cg }
    let fd = cg.arena.fn_decls[fn_idx]

    // Reset per-function state
    var s = cg_reset_fn(cg)

    // Determine return type
    let ret_type = resolve_return_type(s, fd.return_type)

    // Build parameter list: 'self' becomes ptr
    var param_str = ""
    var param_names: []String = []
    var param_types: []String = []
    var pi = 0
    while pi < fd.params_count {
        let param = s.arena.params[fd.params_start + pi]
        var pt = "i64"
        if param.name == "self" {
            pt = "ptr"
        } else {
            let pt_name = resolve_type_name_cg(s, param.type_idx)
            pt = tallow_type_to_llvm(pt_name)
        }
        if pi > 0 { param_str = param_str + ", " }
        param_str = param_str + pt + " %" + param.name + ".arg"
        param_names = param_names + [param.name]
        param_types = param_types + [pt]
        pi = pi + 1
    }

    // Mangle the function name: tallow.StructName.method
    let fn_name = "tallow." + struct_name + "." + fd.name
    s = cg_emit_raw(s, "define " + ret_type + " @" + fn_name + "(" + param_str + ") \{")
    s = cg_emit_raw(s, "entry:")

    // Allocate params as local variables
    pi = 0
    while pi < fd.params_count {
        let pname = param_names[pi]
        let ptype = param_types[pi]
        let alloca_name = "%" + pname + ".addr"
        s = cg_emit(s, alloca_name + " = alloca " + ptype)
        s = cg_emit(s, "store " + ptype + " %" + pname + ".arg, ptr " + alloca_name)
        s = cg_add_var(s, pname, alloca_name, ptype)
        pi = pi + 1
    }

    // Emit body statements
    var has_explicit_return = false
    var last_expr_reg = ""
    var last_expr_type = ""
    var bi = 0
    while bi < fd.body_count {
        let stmt_idx = fd.body_start + bi
        if stmt_idx < s.arena.stmts.len {
            if !is_stmt_owned_by_expr(s.arena, stmt_idx, fd.body_start, fd.body_count) {
                let stmt = s.arena.stmts[stmt_idx]
                if stmt.kind == SK_RETURN {
                    has_explicit_return = true
                }
                if bi == fd.body_count - 1 && stmt.kind == SK_EXPR {
                    let r = emit_expr(s, stmt.left)
                    s = r.cg
                    last_expr_reg = r.reg
                    last_expr_type = r.reg_type
                } else {
                    s = emit_stmt(s, stmt_idx)
                }
            }
        }
        bi = bi + 1
    }

    // Emit terminator
    if !has_explicit_return {
        if ret_type == "void" {
            s = cg_emit(s, "ret void")
        } else if last_expr_reg != "" {
            var ret_val = last_expr_reg
            if ret_type != last_expr_type {
                if ret_type == "i64" && last_expr_type == "i1" {
                    let (s2, ext_reg) = cg_next_reg(s)
                    s = cg_emit(s2, ext_reg + " = zext i1 " + last_expr_reg + " to i64")
                    ret_val = ext_reg
                }
            }
            s = cg_emit(s, "ret " + ret_type + " " + ret_val)
        } else {
            if ret_type == "i64" {
                s = cg_emit(s, "ret i64 0")
            } else if ret_type == "ptr" {
                s = cg_emit(s, "ret ptr null")
            } else if ret_type == "double" {
                s = cg_emit(s, "ret double 0.0")
            } else if ret_type == "i1" {
                s = cg_emit(s, "ret i1 0")
            } else {
                s = cg_emit(s, "ret void")
            }
        }
    }

    s = cg_emit_raw(s, "\}")
    s = cg_emit_raw(s, "")
    s
}

// ======================================================================
//  Emit main entry point wrapper
// ======================================================================

fn emit_main_wrapper(cg: CodegenState) -> CodegenState {
    var s = cg
    s = cg_emit_raw(s, "; Entry point wrapper")

    // Look up main's signature to determine call convention
    let main_sig = cg_lookup_fn(s, "main")
    var main_ret = "void"
    if main_sig.name != "" {
        main_ret = main_sig.ret_type
    }

    // Declare exit for early termination
    s = cg_emit_raw(s, "declare void @exit(i32)")
    s = cg_emit_raw(s, "")

    s = cg_emit_raw(s, "define i32 @main() \{")
    s = cg_emit_raw(s, "entry:")
    if main_ret == "void" {
        s = cg_emit(s, "call void @tallow.main()")
    } else {
        s = cg_emit(s, "%ret = call " + main_ret + " @tallow.main()")
    }
    s = cg_emit(s, "ret i32 0")
    s = cg_emit_raw(s, "\}")
    s = cg_emit_raw(s, "")
    s
}

// ======================================================================
//  Main codegen entry point
// ======================================================================

fn codegen(program: Program) -> String {
    var cg = new_cg(program.arena)

    // Phase 1: Collect function signatures
    cg = collect_fn_signatures(cg)

    // Phase 2: Emit header + externals
    cg = emit_header(cg)

    // Phase 3: Emit function definitions
    var i = 0
    while i < cg.arena.items.len {
        let item = cg.arena.items[i]
        if item.kind == IK_FN {
            cg = emit_function(cg, item.idx)
        }
        i = i + 1
    }

    // Phase 3b: Emit impl method definitions
    i = 0
    while i < cg.arena.items.len {
        let item = cg.arena.items[i]
        if item.kind == IK_IMPL {
            cg = emit_impl_block(cg, item.idx)
        }
        i = i + 1
    }

    // Phase 4: Emit main wrapper
    if cg.has_main {
        cg = emit_main_wrapper(cg)
    }

    // Phase 5: Assemble final output
    //   globals (header + extern decls)
    //   string constants
    //   lifted closures
    //   function bodies + main wrapper
    let string_section = emit_string_constants(cg)
    cg.globals + string_section + cg.lifted + cg.output
}

// ======================================================================
//  Helper: Generate output path from input path
// ======================================================================

fn output_path_from_input(input: String) -> String {
    // Replace .tl with .ll
    if input.ends_with(".tl") {
        return input.substring(0, input.len - 3) + ".ll"
    }
    input + ".ll"
}
