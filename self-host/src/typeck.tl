// typeck.tl -- Tallow self-hosted type checker
//
// Walks the Arena-based AST and performs:
//   1. Type environment with nested scopes
//   2. Type inference for let/var bindings
//   3. Function signature checking (argument count & types)
//   4. Binary/unary operator type rules
//   5. Return type verification
//   6. Struct field access validation
//   7. Privacy qualifier tracking (private/secret)
//   8. Mutability enforcement (let = immutable)
//
// Uses the same state-threading pattern as the parser (PS -> TS).
// All functions take TS and return TS; side effects flow through
// the diagnostics field.

import types

// ======================================================================
//  Privacy qualifier constants
// ======================================================================

const QUAL_NONE    = 0
const QUAL_PRIVATE = 1
const QUAL_SECRET  = 2

// ======================================================================
//  Helper structs (replacing tuples -- Tallow has no tuple types in arrays)
// ======================================================================

// A named field with its type name
struct NamedType {
    name:      String,
    type_name: String,
}

// A type alias record
struct AliasRecord {
    alias_name:  String,
    target_type: String,
    qualifier:   i32,
}

// A variable binding in a scope
struct VarInfo {
    name:      String,
    type_name: String,
    mutable:   bool,
    qualifier: i32,
}

// A registered struct type
struct StructInfo {
    name:   String,
    fields: []NamedType,
}

// A registered function signature
struct FnSig {
    name:         String,
    param_names:  []String,
    param_types:  []String,
    return_type:  String,
}

// A single scope level
struct Scope {
    vars:   []VarInfo,
    parent: i32,
}

// ======================================================================
//  TypeState -- threaded through all checker functions
// ======================================================================

struct TypeState {
    arena:            Arena,
    scopes:           []Scope,
    current_scope:    i32,
    fn_sigs:          []FnSig,
    struct_infos:     []StructInfo,
    diags:            Diagnostics,
    filename:         String,
    current_fn_return: String,
    type_aliases:     []AliasRecord,
}

// ======================================================================
//  TypeState helpers
// ======================================================================

fn new_ts(arena: Arena, filename: String) -> TypeState {
    let global = Scope { vars: [], parent: -1 }
    TypeState {
        arena:            arena,
        scopes:           [global],
        current_scope:    0,
        fn_sigs:          [],
        struct_infos:     [],
        diags:            new_diagnostics(),
        filename:         filename,
        current_fn_return: "",
        type_aliases:     [],
    }
}

fn ts_error(ts: TypeState, code: String, msg: String, line: i32, col: i32) -> TypeState {
    TypeState {
        ...ts,
        diags: report_error(ts.diags, code, msg, line, col, ts.filename),
    }
}

fn ts_warning(ts: TypeState, code: String, msg: String, line: i32, col: i32) -> TypeState {
    TypeState {
        ...ts,
        diags: report_warning(ts.diags, code, msg, line, col, ts.filename),
    }
}

fn ts_push_scope(ts: TypeState) -> TypeState {
    let new_scope = Scope { vars: [], parent: ts.current_scope }
    let idx = ts.scopes.len
    TypeState {
        ...ts,
        scopes: ts.scopes + [new_scope],
        current_scope: idx,
    }
}

fn ts_pop_scope(ts: TypeState) -> TypeState {
    let parent = ts.scopes[ts.current_scope].parent
    if parent < 0 { return ts }
    TypeState { ...ts, current_scope: parent }
}

fn ts_define_var(ts: TypeState, name: String, type_name: String, mutable: bool, qualifier: i32) -> TypeState {
    let vi = VarInfo { name: name, type_name: type_name, mutable: mutable, qualifier: qualifier }
    let scope = ts.scopes[ts.current_scope]
    let new_scope = Scope { ...scope, vars: scope.vars + [vi] }

    // Rebuild scopes array with updated scope
    var new_scopes: []Scope = []
    var i = 0
    while i < ts.scopes.len {
        if i == ts.current_scope {
            new_scopes = new_scopes + [new_scope]
        } else {
            new_scopes = new_scopes + [ts.scopes[i]]
        }
        i = i + 1
    }
    TypeState { ...ts, scopes: new_scopes }
}

fn ts_lookup_var(ts: TypeState, name: String) -> VarInfo {
    var scope_idx = ts.current_scope
    while scope_idx >= 0 {
        let scope = ts.scopes[scope_idx]
        var i = scope.vars.len - 1
        while i >= 0 {
            if scope.vars[i].name == name {
                return scope.vars[i]
            }
            i = i - 1
        }
        scope_idx = scope.parent
    }
    VarInfo { name: "", type_name: "", mutable: false, qualifier: QUAL_NONE }
}

fn ts_add_fn_sig(ts: TypeState, sig: FnSig) -> TypeState {
    TypeState { ...ts, fn_sigs: ts.fn_sigs + [sig] }
}

fn ts_lookup_fn(ts: TypeState, name: String) -> FnSig {
    var i = ts.fn_sigs.len - 1
    while i >= 0 {
        if ts.fn_sigs[i].name == name {
            return ts.fn_sigs[i]
        }
        i = i - 1
    }
    FnSig { name: "", param_names: [], param_types: [], return_type: "" }
}

fn ts_add_struct_info(ts: TypeState, info: StructInfo) -> TypeState {
    TypeState { ...ts, struct_infos: ts.struct_infos + [info] }
}

fn ts_lookup_struct(ts: TypeState, name: String) -> StructInfo {
    var i = ts.struct_infos.len - 1
    while i >= 0 {
        if ts.struct_infos[i].name == name {
            return ts.struct_infos[i]
        }
        i = i - 1
    }
    StructInfo { name: "", fields: [] }
}

fn ts_add_type_alias(ts: TypeState, alias: String, target: String, qual: i32) -> TypeState {
    let rec = AliasRecord { alias_name: alias, target_type: target, qualifier: qual }
    TypeState { ...ts, type_aliases: ts.type_aliases + [rec] }
}

// ======================================================================
//  Helper: Check if a statement index is a top-level statement in a body
// ======================================================================
//
// The parser stores ALL statements (including nested ones) in a flat array.
// A function body_start/body_count includes inner statements of for/while/loop.
// This helper determines which statements are NOT owned by compound stmts
// within the same range. We check whether stmt_idx falls inside the
// children range of any compound statement in the body.

fn is_stmt_owned(arena: Arena, stmt_idx: i32, body_start: i32, body_count: i32) -> bool {
    // Check if stmt_idx falls within any compound stmt's children range
    var i = body_start
    while i < body_start + body_count {
        if i != stmt_idx && i < arena.stmts.len {
            let s = arena.stmts[i]
            if s.kind == SK_FOR || s.kind == SK_WHILE || s.kind == SK_LOOP || s.kind == SK_WHILE_LET {
                if s.children_count > 0 {
                    if stmt_idx >= s.children_start && stmt_idx < s.children_start + s.children_count {
                        return true
                    }
                }
            }
            // Check if-expression, if-let, and match bodies (stmts stored inline)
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
                // Match expression: arm bodies may contain stmts
                if e.kind == EK_MATCH {
                    var mi = 0
                    while mi < e.children_count {
                        let arm_idx = e.children_start + mi
                        if arm_idx < arena.match_arms.len {
                            let arm = arena.match_arms[arm_idx]
                            if arm.body >= 0 && arm.body < arena.exprs.len {
                                let body_expr = arena.exprs[arm.body]
                                if body_expr.kind == EK_BLOCK && body_expr.children_count > 0 {
                                    // EK_BLOCK children_start/count are raw stmt indices
                                    if stmt_idx >= body_expr.children_start && stmt_idx < body_expr.children_start + body_expr.children_count {
                                        return true
                                    }
                                }
                            }
                        }
                        mi = mi + 1
                    }
                }
            }
        }
        i = i + 1
    }
    false
}

// ======================================================================
//  Resolve a TypeNode index to a type name string
// ======================================================================

fn resolve_type_name(ts: TypeState, type_idx: i32) -> String {
    if type_idx < 0 { return "" }
    if type_idx >= ts.arena.types.len { return "unknown" }
    let tnode = ts.arena.types[type_idx]

    if tnode.kind == TEK_NAMED {
        return tnode.str_val
    }
    if tnode.kind == TEK_SLICE {
        let elem = resolve_type_name(ts, tnode.left)
        return "[]{elem}"
    }
    if tnode.kind == TEK_OPTIONAL {
        let inner = resolve_type_name(ts, tnode.left)
        return "{inner}?"
    }
    if tnode.kind == TEK_GENERIC {
        return tnode.str_val
    }
    if tnode.kind == TEK_TUPLE {
        return "tuple"
    }
    if tnode.kind == TEK_FUNCTION {
        return "fn"
    }
    "unknown"
}

// ======================================================================
//  Type classification helpers
// ======================================================================

fn is_numeric_type(t: String) -> bool {
    if t == "i32"   { return true }
    if t == "i64"   { return true }
    if t == "f32"   { return true }
    if t == "f64"   { return true }
    if t == "u8"    { return true }
    if t == "u16"   { return true }
    if t == "u32"   { return true }
    if t == "u64"   { return true }
    if t == "isize" { return true }
    if t == "usize" { return true }
    false
}

fn is_integer_type(t: String) -> bool {
    if t == "i32"   { return true }
    if t == "i64"   { return true }
    if t == "u8"    { return true }
    if t == "u16"   { return true }
    if t == "u32"   { return true }
    if t == "u64"   { return true }
    if t == "isize" { return true }
    if t == "usize" { return true }
    false
}

fn is_float_type(t: String) -> bool {
    if t == "f32" { return true }
    if t == "f64" { return true }
    false
}

fn is_builtin_type(t: String) -> bool {
    if is_numeric_type(t)   { return true }
    if t == "bool"          { return true }
    if t == "String"        { return true }
    if t == "Bytes"         { return true }
    if t == ""              { return true }
    false
}

fn is_privacy_type(name: String) -> i32 {
    // Built-in private types
    if name == "Email"     { return QUAL_PRIVATE }
    if name == "IPAddress" { return QUAL_PRIVATE }
    if name == "Name"      { return QUAL_PRIVATE }
    if name == "Phone"     { return QUAL_PRIVATE }
    if name == "Location"  { return QUAL_PRIVATE }
    if name == "SSN"       { return QUAL_PRIVATE }
    // Built-in secret types
    if name == "Password"   { return QUAL_SECRET }
    if name == "APIKey"     { return QUAL_SECRET }
    if name == "PrivateKey" { return QUAL_SECRET }
    if name == "Token"      { return QUAL_SECRET }
    QUAL_NONE
}

fn types_compatible(a: String, b: String) -> bool {
    if a == b { return true }
    if a == "" || b == "" { return true }
    if a == "unknown" || b == "unknown" { return true }
    if a == "nil" { return true }
    if b == "nil" { return true }
    if is_integer_type(a) && is_integer_type(b) { return true }
    if is_float_type(a) && is_float_type(b) { return true }
    if is_integer_type(a) && is_float_type(b) { return true }
    if is_float_type(a) && is_integer_type(b) { return true }
    false
}

// ======================================================================
//  Register built-in functions
// ======================================================================

fn register_builtins(ts: TypeState) -> TypeState {
    var s = ts
    s = ts_add_fn_sig(s, FnSig { name: "print",     param_names: ["msg"],  param_types: ["String"],  return_type: "" })
    s = ts_add_fn_sig(s, FnSig { name: "len",       param_names: ["val"],  param_types: ["unknown"], return_type: "i32" })
    s = ts_add_fn_sig(s, FnSig { name: "exit",      param_names: ["code"], param_types: ["i32"],     return_type: "" })
    s = ts_add_fn_sig(s, FnSig { name: "read_file", param_names: ["path"], param_types: ["String"],  return_type: "Result" })
    s = ts_add_fn_sig(s, FnSig { name: "to_string", param_names: ["val"],  param_types: ["unknown"], return_type: "String" })

    // Result constructors
    s = ts_add_fn_sig(s, FnSig { name: "Ok",  param_names: ["val"], param_types: ["unknown"], return_type: "Result" })
    s = ts_add_fn_sig(s, FnSig { name: "Err", param_names: ["msg"], param_types: ["String"],  return_type: "Result" })

    // Env module
    s = ts_add_fn_sig(s, FnSig { name: "env.args", param_names: [], param_types: [], return_type: "[]String" })

    s
}

// ======================================================================
//  Pass 1: Collect all declarations (structs, functions, consts, aliases)
// ======================================================================

fn collect_declarations(ts: TypeState) -> TypeState {
    var s = ts
    var i = 0
    while i < s.arena.items.len {
        let item = s.arena.items[i]

        if item.kind == IK_STRUCT {
            let sd = s.arena.struct_decls[item.idx]
            var fields: []NamedType = []
            var fi = 0
            while fi < sd.fields_count {
                let field = s.arena.fields[sd.fields_start + fi]
                let ft = resolve_type_name(s, field.type_idx)
                fields = fields + [NamedType { name: field.name, type_name: ft }]
                fi = fi + 1
            }
            s = ts_add_struct_info(s, StructInfo { name: sd.name, fields: fields })
        }

        if item.kind == IK_FN {
            let fd = s.arena.fn_decls[item.idx]
            var pnames: []String = []
            var ptypes: []String = []
            var pi = 0
            while pi < fd.params_count {
                let param = s.arena.params[fd.params_start + pi]
                let pt = resolve_type_name(s, param.type_idx)
                pnames = pnames + [param.name]
                ptypes = ptypes + [pt]
                pi = pi + 1
            }
            let ret = resolve_type_name(s, fd.return_type)
            s = ts_add_fn_sig(s, FnSig { name: fd.name, param_names: pnames, param_types: ptypes, return_type: ret })
        }

        if item.kind == IK_ENUM {
            let ed = s.arena.enum_decls[item.idx]
            // Register enum name as a global variable so Color.Red works
            let saved_scope = s.current_scope
            s = TypeState { ...s, current_scope: 0 }
            s = ts_define_var(s, ed.name, ed.name, false, QUAL_NONE)
            // Register each variant as a function signature for constructor calls
            var vi = 0
            while vi < ed.variants_count {
                let v = s.arena.variants[ed.variants_start + vi]
                if v.fields_count > 0 {
                    // Variant with fields: register as function returning the enum type
                    var vpnames: []String = []
                    var vptypes: []String = []
                    var fi = 0
                    while fi < v.fields_count {
                        let field = s.arena.fields[v.fields_start + fi]
                        let ft = resolve_type_name(s, field.type_idx)
                        vpnames = vpnames + [field.name]
                        vptypes = vptypes + [ft]
                        fi = fi + 1
                    }
                    s = ts_add_fn_sig(s, FnSig { name: v.name, param_names: vpnames, param_types: vptypes, return_type: ed.name })
                } else {
                    // Unit variant: register as variable
                    s = ts_define_var(s, v.name, ed.name, false, QUAL_NONE)
                }
                vi = vi + 1
            }
            s = TypeState { ...s, current_scope: saved_scope }
        }

        if item.kind == IK_CONST {
            let cd = s.arena.const_decls[item.idx]
            let saved_scope = s.current_scope
            s = TypeState { ...s, current_scope: 0 }
            let inferred = infer_expr_type(s, cd.value)
            s = inferred.ts
            let ct = inferred.result
            s = ts_define_var(s, cd.name, ct, false, QUAL_NONE)
            s = TypeState { ...s, current_scope: saved_scope }
        }

        if item.kind == IK_TYPE_ALIAS {
            let ta = s.arena.type_aliases[item.idx]
            let target = resolve_type_name(s, ta.type_idx)
            s = ts_add_type_alias(s, ta.name, target, ta.qualifier)
        }

        i = i + 1
    }
    s
}

// ======================================================================
//  Expression type inference
// ======================================================================

struct InferResult {
    ts:     TypeState,
    result: String,
}

fn infer_expr_type(ts: TypeState, expr_idx: i32) -> InferResult {
    if expr_idx < 0 || expr_idx >= ts.arena.exprs.len {
        return InferResult { ts: ts, result: "unknown" }
    }
    let expr = ts.arena.exprs[expr_idx]

    // -- Literals --
    if expr.kind == EK_INT_LIT {
        return InferResult { ts: ts, result: "i64" }
    }
    if expr.kind == EK_FLOAT_LIT {
        return InferResult { ts: ts, result: "f64" }
    }
    if expr.kind == EK_STRING_LIT {
        return InferResult { ts: ts, result: "String" }
    }
    if expr.kind == EK_BOOL_LIT {
        return InferResult { ts: ts, result: "bool" }
    }
    if expr.kind == EK_NIL {
        return InferResult { ts: ts, result: "nil" }
    }

    // -- Identifier --
    if expr.kind == EK_IDENT {
        let vi = ts_lookup_var(ts, expr.str_val)
        if vi.name == "" {
            let si = ts_lookup_struct(ts, expr.str_val)
            if si.name != "" {
                return InferResult { ts: ts, result: si.name }
            }
            let fi = ts_lookup_fn(ts, expr.str_val)
            if fi.name != "" {
                return InferResult { ts: ts, result: "fn" }
            }
            let name = expr.str_val
            let line = expr.span.start
            return InferResult {
                ts: ts_error(ts, "E0501", "undefined variable: {name}", line, 0),
                result: "unknown",
            }
        }
        return InferResult { ts: ts, result: vi.type_name }
    }

    // -- Binary expression --
    if expr.kind == EK_BINARY {
        let left_r = infer_expr_type(ts, expr.left)
        let right_r = infer_expr_type(left_r.ts, expr.right)
        var s = right_r.ts
        let lt = left_r.result
        let rt = right_r.result
        let op = expr.int_val

        // Comparison operators always produce bool
        if op == BOP_EQ || op == BOP_NEQ || op == BOP_LT || op == BOP_GT || op == BOP_LTE || op == BOP_GTE {
            return InferResult { ts: s, result: "bool" }
        }
        // Logical operators
        if op == BOP_AND || op == BOP_OR {
            if lt != "bool" && lt != "unknown" {
                s = ts_error(s, "E0510", "logical operator requires bool, got {lt}", expr.span.start, 0)
            }
            if rt != "bool" && rt != "unknown" {
                s = ts_error(s, "E0510", "logical operator requires bool, got {rt}", expr.span.start, 0)
            }
            return InferResult { ts: s, result: "bool" }
        }
        // Arithmetic
        if op == BOP_ADD || op == BOP_SUB || op == BOP_MUL || op == BOP_DIV || op == BOP_MOD || op == BOP_POW {
            if op == BOP_ADD && lt == "String" && rt == "String" {
                return InferResult { ts: s, result: "String" }
            }
            if op == BOP_ADD && lt == "String" {
                return InferResult { ts: s, result: "String" }
            }
            if !is_numeric_type(lt) && lt != "unknown" && lt != "String" {
                s = ts_error(s, "E0511", "arithmetic operator requires numeric type, got {lt}", expr.span.start, 0)
            }
            if !is_numeric_type(rt) && rt != "unknown" && rt != "String" {
                s = ts_error(s, "E0511", "arithmetic operator requires numeric type, got {rt}", expr.span.start, 0)
            }
            if is_float_type(lt) || is_float_type(rt) {
                return InferResult { ts: s, result: "f64" }
            }
            return InferResult { ts: s, result: lt }
        }
        // Bitwise
        if op == BOP_BIT_AND || op == BOP_BIT_OR || op == BOP_BIT_XOR || op == BOP_SHL || op == BOP_SHR {
            if !is_integer_type(lt) && lt != "unknown" {
                s = ts_error(s, "E0512", "bitwise operator requires integer type, got {lt}", expr.span.start, 0)
            }
            return InferResult { ts: s, result: lt }
        }
        // Range
        if op == BOP_RANGE {
            return InferResult { ts: s, result: "Range" }
        }
        return InferResult { ts: s, result: lt }
    }

    // -- Unary expression --
    if expr.kind == EK_UNARY {
        let inner_r = infer_expr_type(ts, expr.left)
        var s = inner_r.ts
        let it = inner_r.result
        let op = expr.int_val
        if op == UOP_NEG {
            if !is_numeric_type(it) && it != "unknown" {
                s = ts_error(s, "E0513", "negation requires numeric type, got {it}", expr.span.start, 0)
            }
            return InferResult { ts: s, result: it }
        }
        if op == UOP_NOT {
            if it != "bool" && it != "unknown" {
                s = ts_error(s, "E0514", "logical not requires bool, got {it}", expr.span.start, 0)
            }
            return InferResult { ts: s, result: "bool" }
        }
        if op == UOP_BIT_NOT {
            if !is_integer_type(it) && it != "unknown" {
                s = ts_error(s, "E0515", "bitwise not requires integer type, got {it}", expr.span.start, 0)
            }
            return InferResult { ts: s, result: it }
        }
        return InferResult { ts: s, result: it }
    }

    // -- Function call --
    if expr.kind == EK_CALL {
        var s = ts
        let callee_r = infer_expr_type(s, expr.left)
        s = callee_r.ts
        let callee_expr = ts.arena.exprs[expr.left]

        var arg_count = expr.children_count
        var ai = 0
        while ai < arg_count {
            let arg_idx = s.arena.children[expr.children_start + ai]
            let arg_r = infer_expr_type(s, arg_idx)
            s = arg_r.ts
            ai = ai + 1
        }

        if callee_expr.kind == EK_IDENT {
            let fn_name = callee_expr.str_val
            let sig = ts_lookup_fn(s, fn_name)
            if sig.name == "" {
                let si = ts_lookup_struct(s, fn_name)
                if si.name != "" {
                    return InferResult { ts: s, result: si.name }
                }
                return InferResult { ts: s, result: "unknown" }
            }
            if fn_name != "print" && arg_count != sig.param_names.len {
                let expected = sig.param_names.len
                s = ts_error(s, "E0520", "function {fn_name} expects {expected} arguments, got {arg_count}", expr.span.start, 0)
            }
            // Gap 12: Generic type inference — if the return type is a type parameter
            // and we can infer it from the first argument, substitute it.
            var ret_type = sig.return_type
            if ret_type == "T" || ret_type == "T?" {
                // Infer T from first argument type
                if arg_count > 0 && sig.param_types.len > 0 {
                    let first_param_type = sig.param_types[0]
                    let first_arg_idx = s.arena.children[expr.children_start]
                    let first_arg_r = infer_expr_type(s, first_arg_idx)
                    s = first_arg_r.ts
                    var inferred_t = first_arg_r.result
                    // If param is []T and arg is []X, infer T=X
                    if first_param_type == "[]T" && inferred_t.starts_with("[]") {
                        inferred_t = inferred_t.substring(2, inferred_t.len)
                    }
                    if ret_type == "T?" {
                        ret_type = "{inferred_t}?"
                    } else {
                        ret_type = inferred_t
                    }
                }
            }
            return InferResult { ts: s, result: ret_type }
        }
        return InferResult { ts: s, result: "unknown" }
    }

    // -- Method call --
    if expr.kind == EK_METHOD_CALL {
        let obj_r = infer_expr_type(ts, expr.left)
        var s = obj_r.ts
        let obj_type = obj_r.result
        let method = expr.str_val

        var ai = 0
        while ai < expr.children_count {
            let arg_idx = s.arena.children[expr.children_start + ai]
            let arg_r = infer_expr_type(s, arg_idx)
            s = arg_r.ts
            ai = ai + 1
        }

        // String methods
        if obj_type == "String" {
            if method == "len"          { return InferResult { ts: s, result: "i32" } }
            if method == "trim"         { return InferResult { ts: s, result: "String" } }
            if method == "trim_start"   { return InferResult { ts: s, result: "String" } }
            if method == "trim_end"     { return InferResult { ts: s, result: "String" } }
            if method == "to_uppercase" { return InferResult { ts: s, result: "String" } }
            if method == "to_lowercase" { return InferResult { ts: s, result: "String" } }
            if method == "contains"     { return InferResult { ts: s, result: "bool" } }
            if method == "starts_with"  { return InferResult { ts: s, result: "bool" } }
            if method == "ends_with"    { return InferResult { ts: s, result: "bool" } }
            if method == "split"        { return InferResult { ts: s, result: "[]String" } }
            if method == "chars"        { return InferResult { ts: s, result: "[]String" } }
            if method == "bytes"        { return InferResult { ts: s, result: "[]String" } }
            if method == "substring"    { return InferResult { ts: s, result: "String" } }
            if method == "replace"      { return InferResult { ts: s, result: "String" } }
            if method == "parse"        { return InferResult { ts: s, result: "unknown" } }
            if method == "redact"       { return InferResult { ts: s, result: "String" } }
            if method == "hash"         { return InferResult { ts: s, result: "String" } }
            if method == "mask"         { return InferResult { ts: s, result: "String" } }
        }

        // Array methods
        if obj_type.starts_with("[]") {
            if method == "len"     { return InferResult { ts: s, result: "i32" } }
            if method == "push"    { return InferResult { ts: s, result: obj_type } }
            if method == "pop"     { return InferResult { ts: s, result: "unknown" } }
            if method == "map"     { return InferResult { ts: s, result: obj_type } }
            if method == "filter"  { return InferResult { ts: s, result: obj_type } }
            if method == "sort"    { return InferResult { ts: s, result: obj_type } }
            if method == "find"    { return InferResult { ts: s, result: "unknown" } }
            if method == "any"     { return InferResult { ts: s, result: "bool" } }
            if method == "all"     { return InferResult { ts: s, result: "bool" } }
            if method == "flatten" { return InferResult { ts: s, result: "unknown" } }
            if method == "each"    { return InferResult { ts: s, result: "" } }
            if method == "reverse" { return InferResult { ts: s, result: obj_type } }
        }

        // Privacy type methods
        if method == "redact" || method == "hash" || method == "mask" || method == "verify" {
            return InferResult { ts: s, result: "String" }
        }

        return InferResult { ts: s, result: "unknown" }
    }

    // -- Field access --
    if expr.kind == EK_FIELD_ACCESS {
        let obj_r = infer_expr_type(ts, expr.left)
        var s = obj_r.ts
        let obj_type = obj_r.result
        let field = expr.str_val

        if obj_type == "String" && field == "len" {
            return InferResult { ts: s, result: "i32" }
        }

        if obj_type.starts_with("[]") && field == "len" {
            return InferResult { ts: s, result: "i32" }
        }

        // Struct field lookup
        let si = ts_lookup_struct(s, obj_type)
        if si.name != "" {
            var fi = 0
            while fi < si.fields.len {
                let f = si.fields[fi]
                if f.name == field {
                    return InferResult { ts: s, result: f.type_name }
                }
                fi = fi + 1
            }
            s = ts_error(s, "E0530", "struct {obj_type} has no field '{field}'", expr.span.start, 0)
            return InferResult { ts: s, result: "unknown" }
        }

        return InferResult { ts: s, result: "unknown" }
    }

    // -- Index expression --
    if expr.kind == EK_INDEX {
        let obj_r = infer_expr_type(ts, expr.left)
        let idx_r = infer_expr_type(obj_r.ts, expr.right)
        var s = idx_r.ts
        if obj_r.result.starts_with("[]") {
            let elem = obj_r.result.substring(2, obj_r.result.len)
            return InferResult { ts: s, result: elem }
        }
        return InferResult { ts: s, result: "unknown" }
    }

    // -- If expression --
    if expr.kind == EK_IF {
        let cond_r = infer_expr_type(ts, expr.left)
        var s = cond_r.ts
        if cond_r.result != "bool" && cond_r.result != "unknown" {
            let ct = cond_r.result
            s = ts_error(s, "E0540", "if condition must be bool, got {ct}", expr.span.start, 0)
        }
        return InferResult { ts: s, result: "unknown" }
    }

    // -- Block expression --
    if expr.kind == EK_BLOCK {
        var s = ts
        s = ts_push_scope(s)
        var bi = 0
        while bi < expr.children_count {
            // EK_BLOCK's children_start/count are raw stmt indices
            let stmt_idx = expr.children_start + bi
            if stmt_idx < s.arena.stmts.len {
                s = check_stmt(s, stmt_idx)
            }
            bi = bi + 1
        }
        s = ts_pop_scope(s)
        return InferResult { ts: s, result: "unknown" }
    }

    // -- Array literal --
    if expr.kind == EK_ARRAY {
        var s = ts
        var elem_type = "unknown"
        var ai = 0
        while ai < expr.children_count {
            let elem_idx = s.arena.children[expr.children_start + ai]
            let elem_r = infer_expr_type(s, elem_idx)
            s = elem_r.ts
            if elem_type == "unknown" && elem_r.result != "unknown" {
                elem_type = elem_r.result
            }
            ai = ai + 1
        }
        return InferResult { ts: s, result: "[]{elem_type}" }
    }

    // -- Map literal --
    if expr.kind == EK_MAP_LIT {
        return InferResult { ts: ts, result: "Map" }
    }

    // -- String interpolation --
    if expr.kind == EK_INTERPOLATION {
        var s = ts
        var pi = 0
        while pi < expr.children_count {
            let part = s.arena.string_parts[expr.children_start + pi]
            if part.kind == SP_EXPR {
                let part_r = infer_expr_type(s, part.expr)
                s = part_r.ts
                s = check_privacy_in_interp(s, part.expr)
            }
            pi = pi + 1
        }
        return InferResult { ts: s, result: "String" }
    }

    // -- Struct literal --
    if expr.kind == EK_STRUCT_LIT {
        let struct_name = expr.str_val
        var s = ts
        var fi = 0
        while fi < expr.children_count {
            let sf_idx = expr.children_start + fi
            if sf_idx < s.arena.struct_lit_fields.len {
                let sf = s.arena.struct_lit_fields[sf_idx]
                let val_r = infer_expr_type(s, sf.value)
                s = val_r.ts
            }
            fi = fi + 1
        }
        return InferResult { ts: s, result: struct_name }
    }

    // -- Assign expression --
    if expr.kind == EK_ASSIGN {
        let val_r = infer_expr_type(ts, expr.right)
        var s = val_r.ts
        let target = ts.arena.exprs[expr.left]
        if target.kind == EK_IDENT {
            let vi = ts_lookup_var(s, target.str_val)
            if vi.name != "" && !vi.mutable {
                let vn = target.str_val
                s = ts_error(s, "E0550", "cannot assign to immutable variable '{vn}'", expr.span.start, 0)
            }
        }
        return InferResult { ts: s, result: val_r.result }
    }

    // -- Cast expression --
    if expr.kind == EK_CAST {
        let inner_r = infer_expr_type(ts, expr.left)
        let target = resolve_type_name(ts, expr.right)
        return InferResult { ts: inner_r.ts, result: target }
    }

    // -- Closure --
    if expr.kind == EK_CLOSURE {
        return InferResult { ts: ts, result: "fn" }
    }

    // -- Try (?) expression --
    if expr.kind == EK_TRY {
        let inner_r = infer_expr_type(ts, expr.left)
        // The ? operator unwraps a Result: if inner is Result, return the Ok payload type.
        // Since we don't track full generic types yet, approximate:
        // If the inner type is "Result" or an enum name, return "unknown" (the unwrapped value).
        var unwrapped = inner_r.result
        if unwrapped == "Result" { unwrapped = "unknown" }
        return InferResult { ts: inner_r.ts, result: unwrapped }
    }

    // -- Await expression --
    if expr.kind == EK_AWAIT {
        let inner_r = infer_expr_type(ts, expr.left)
        return InferResult { ts: inner_r.ts, result: inner_r.result }
    }

    // -- Range --
    if expr.kind == EK_RANGE {
        let start_r = infer_expr_type(ts, expr.left)
        let end_r = infer_expr_type(start_r.ts, expr.right)
        return InferResult { ts: end_r.ts, result: "Range" }
    }

    // -- Match expression --
    if expr.kind == EK_MATCH {
        let subj_r = infer_expr_type(ts, expr.left)
        var s = subj_r.ts
        var mi = 0
        while mi < expr.children_count {
            let arm_idx = expr.children_start + mi
            if arm_idx < s.arena.match_arms.len {
                let arm = s.arena.match_arms[arm_idx]
                // Push scope for pattern bindings
                s = ts_push_scope(s)
                // Define pattern bindings
                if arm.pattern >= 0 && arm.pattern < s.arena.patterns.len {
                    let pat = s.arena.patterns[arm.pattern]
                    if pat.kind == PK_IDENT {
                        s = ts_define_var(s, pat.str_val, "unknown", false, QUAL_NONE)
                    }
                    if pat.kind == PK_VARIANT {
                        // Variant pattern like Ok(x) -- children[] holds indices into patterns[]
                        var pi = 0
                        while pi < pat.children_count {
                            let ch_idx = pat.children_start + pi
                            if ch_idx < s.arena.children.len {
                                let sub_pat_idx = s.arena.children[ch_idx]
                                if sub_pat_idx >= 0 && sub_pat_idx < s.arena.patterns.len {
                                    let sub_pat = s.arena.patterns[sub_pat_idx]
                                    if sub_pat.kind == PK_IDENT {
                                        s = ts_define_var(s, sub_pat.str_val, "unknown", false, QUAL_NONE)
                                    }
                                }
                            }
                            pi = pi + 1
                        }
                    }
                }
                let body_r = infer_expr_type(s, arm.body)
                s = body_r.ts
                s = ts_pop_scope(s)
            }
            mi = mi + 1
        }
        return InferResult { ts: s, result: "unknown" }
    }

    // -- Bail expression --
    if expr.kind == EK_BAIL {
        let msg_r = infer_expr_type(ts, expr.left)
        return InferResult { ts: msg_r.ts, result: "" }
    }

    // -- Dot ident (.Variant) --
    if expr.kind == EK_DOT_IDENT {
        return InferResult { ts: ts, result: "unknown" }
    }

    // -- If-let --
    if expr.kind == EK_IF_LET {
        var s = ts
        // Evaluate scrutinee
        let scr_r = infer_expr_type(s, expr.left)
        s = scr_r.ts
        // Push scope for then-block and define pattern bindings
        s = ts_push_scope(s)
        let pat_idx = expr.int_val
        if pat_idx >= 0 && pat_idx < s.arena.patterns.len {
            let pat = s.arena.patterns[pat_idx]
            if pat.kind == PK_VARIANT && pat.children_count > 0 {
                var pi = 0
                while pi < pat.children_count {
                    let ch_idx = pat.children_start + pi
                    if ch_idx < s.arena.children.len {
                        let sub_pat_idx = s.arena.children[ch_idx]
                        if sub_pat_idx >= 0 && sub_pat_idx < s.arena.patterns.len {
                            let sub_pat = s.arena.patterns[sub_pat_idx]
                            if sub_pat.kind == PK_IDENT {
                                s = ts_define_var(s, sub_pat.str_val, "unknown", false, QUAL_NONE)
                            }
                        }
                    }
                    pi = pi + 1
                }
            }
            if pat.kind == PK_IDENT {
                s = ts_define_var(s, pat.str_val, "unknown", false, QUAL_NONE)
            }
        }
        // Check then body stmts
        var bi = 0
        while bi < expr.children_count {
            let stmt_idx = expr.children_start + bi
            if stmt_idx < s.arena.stmts.len {
                if !is_stmt_owned(s.arena, stmt_idx, expr.children_start, expr.children_count) {
                    s = check_stmt(s, stmt_idx)
                }
            }
            bi = bi + 1
        }
        s = ts_pop_scope(s)
        // Check else branch if present
        if expr.extra >= 0 && expr.extra < s.arena.else_branches.len {
            let eb = s.arena.else_branches[expr.extra]
            if eb.kind == EB_BLOCK {
                s = ts_push_scope(s)
                var ei = 0
                while ei < eb.count {
                    let stmt_idx = eb.target + ei
                    if stmt_idx < s.arena.stmts.len {
                        s = check_stmt(s, stmt_idx)
                    }
                    ei = ei + 1
                }
                s = ts_pop_scope(s)
            }
        }
        return InferResult { ts: s, result: "unknown" }
    }

    // Fallback
    InferResult { ts: ts, result: "unknown" }
}

// ======================================================================
//  Privacy checks in string interpolation
// ======================================================================

fn check_privacy_in_interp(ts: TypeState, expr_idx: i32) -> TypeState {
    if expr_idx < 0 || expr_idx >= ts.arena.exprs.len { return ts }
    let expr = ts.arena.exprs[expr_idx]

    if expr.kind == EK_IDENT {
        let vi = ts_lookup_var(ts, expr.str_val)
        if vi.qualifier == QUAL_PRIVATE {
            let vn = expr.str_val
            return ts_error(ts, "E0200", "private type '{vn}' cannot be used in string interpolation; use .redact()", expr.span.start, 0)
        }
        if vi.qualifier == QUAL_SECRET {
            let vn = expr.str_val
            return ts_error(ts, "E0201", "secret type '{vn}' cannot appear in strings", expr.span.start, 0)
        }
    }

    if expr.kind == EK_METHOD_CALL {
        let method = expr.str_val
        if method == "redact" || method == "hash" || method == "mask" {
            return ts
        }
    }

    ts
}

// ======================================================================
//  Statement checking
// ======================================================================

fn check_stmt(ts: TypeState, stmt_idx: i32) -> TypeState {
    if stmt_idx < 0 || stmt_idx >= ts.arena.stmts.len {
        return ts
    }
    let stmt = ts.arena.stmts[stmt_idx]

    // -- Let binding --
    if stmt.kind == SK_LET {
        var s = ts
        let val_r = infer_expr_type(s, stmt.left)
        s = val_r.ts
        var type_name = val_r.result

        if stmt.extra >= 0 {
            type_name = resolve_type_name(s, stmt.extra)
            if val_r.result != "unknown" && !types_compatible(val_r.result, type_name) {
                let vt = val_r.result
                s = ts_error(s, "E0502", "type mismatch: expected {type_name}, got {vt}", stmt.span.start, 0)
            }
        }

        var qual = is_privacy_type(type_name)
        if qual == QUAL_NONE {
            var ai = 0
            while ai < s.type_aliases.len {
                let alias = s.type_aliases[ai]
                if alias.alias_name == type_name && alias.qualifier != QUAL_NONE {
                    qual = alias.qualifier
                }
                ai = ai + 1
            }
        }

        s = ts_define_var(s, stmt.str_val, type_name, false, qual)
        return s
    }

    // -- Var binding --
    if stmt.kind == SK_VAR {
        var s = ts
        let val_r = infer_expr_type(s, stmt.left)
        s = val_r.ts
        var type_name = val_r.result

        if stmt.extra >= 0 {
            type_name = resolve_type_name(s, stmt.extra)
        }

        var qual = is_privacy_type(type_name)
        s = ts_define_var(s, stmt.str_val, type_name, true, qual)
        return s
    }

    // -- Expression statement --
    if stmt.kind == SK_EXPR {
        let r = infer_expr_type(ts, stmt.left)
        return r.ts
    }

    // -- Return statement --
    if stmt.kind == SK_RETURN {
        var s = ts
        if stmt.left >= 0 {
            let val_r = infer_expr_type(s, stmt.left)
            s = val_r.ts
            if s.current_fn_return != "" && val_r.result != "unknown" {
                if !types_compatible(val_r.result, s.current_fn_return) {
                    let expected = s.current_fn_return
                    let got = val_r.result
                    s = ts_error(s, "E0503", "return type mismatch: expected {expected}, got {got}", stmt.span.start, 0)
                }
            }
        }
        return s
    }

    // -- For loop --
    if stmt.kind == SK_FOR {
        var s = ts
        let iter_r = infer_expr_type(s, stmt.left)
        s = iter_r.ts
        s = ts_push_scope(s)

        var elem_type = "unknown"
        if iter_r.result.starts_with("[]") {
            elem_type = iter_r.result.substring(2, iter_r.result.len)
        }
        if iter_r.result == "Range" {
            elem_type = "i64"
        }
        if iter_r.result == "String" {
            elem_type = "String"
        }
        s = ts_define_var(s, stmt.str_val, elem_type, false, QUAL_NONE)

        var bi = 0
        while bi < stmt.children_count {
            let body_idx = stmt.children_start + bi
            if body_idx < s.arena.stmts.len {
                if !is_stmt_owned(s.arena, body_idx, stmt.children_start, stmt.children_count) {
                    s = check_stmt(s, body_idx)
                }
            }
            bi = bi + 1
        }
        s = ts_pop_scope(s)
        return s
    }

    // -- While loop --
    if stmt.kind == SK_WHILE {
        var s = ts
        let cond_r = infer_expr_type(s, stmt.left)
        s = cond_r.ts
        if cond_r.result != "bool" && cond_r.result != "unknown" {
            let ct = cond_r.result
            s = ts_error(s, "E0540", "while condition must be bool, got {ct}", stmt.span.start, 0)
        }
        s = ts_push_scope(s)
        var bi = 0
        while bi < stmt.children_count {
            let body_idx = stmt.children_start + bi
            if body_idx < s.arena.stmts.len {
                if !is_stmt_owned(s.arena, body_idx, stmt.children_start, stmt.children_count) {
                    s = check_stmt(s, body_idx)
                }
            }
            bi = bi + 1
        }
        s = ts_pop_scope(s)
        return s
    }

    // -- Loop --
    if stmt.kind == SK_LOOP {
        var s = ts
        s = ts_push_scope(s)
        var bi = 0
        while bi < stmt.children_count {
            let body_idx = stmt.children_start + bi
            if body_idx < s.arena.stmts.len {
                if !is_stmt_owned(s.arena, body_idx, stmt.children_start, stmt.children_count) {
                    s = check_stmt(s, body_idx)
                }
            }
            bi = bi + 1
        }
        s = ts_pop_scope(s)
        return s
    }

    // -- Bail --
    if stmt.kind == SK_BAIL {
        if stmt.left >= 0 {
            let r = infer_expr_type(ts, stmt.left)
            return r.ts
        }
        return ts
    }

    // -- Let destructure --
    if stmt.kind == SK_LET_DESTRUCT {
        var s = ts
        let val_r = infer_expr_type(s, stmt.left)
        s = val_r.ts
        var di = 0
        while di < stmt.children_count {
            let str_idx = stmt.children_start + di
            if str_idx < s.arena.strings.len {
                let name = s.arena.strings[str_idx]
                s = ts_define_var(s, name, "unknown", false, QUAL_NONE)
            }
            di = di + 1
        }
        return s
    }

    // -- Break / Continue --
    if stmt.kind == SK_BREAK || stmt.kind == SK_CONTINUE {
        return ts
    }

    // -- While-let --
    if stmt.kind == SK_WHILE_LET {
        var s = ts
        let scr_r = infer_expr_type(s, stmt.left)
        s = scr_r.ts
        s = ts_push_scope(s)
        var bi = 0
        while bi < stmt.children_count {
            let body_idx = stmt.children_start + bi
            if body_idx < s.arena.stmts.len {
                if !is_stmt_owned(s.arena, body_idx, stmt.children_start, stmt.children_count) {
                    s = check_stmt(s, body_idx)
                }
            }
            bi = bi + 1
        }
        s = ts_pop_scope(s)
        return s
    }

    ts
}

// ======================================================================
//  Function body checking
// ======================================================================

fn check_fn_body(ts: TypeState, fn_idx: i32) -> TypeState {
    if fn_idx < 0 || fn_idx >= ts.arena.fn_decls.len { return ts }
    let fd = ts.arena.fn_decls[fn_idx]

    var s = ts
    let ret_type = resolve_type_name(s, fd.return_type)
    s = TypeState { ...s, current_fn_return: ret_type }
    s = ts_push_scope(s)

    // Define parameters as variables
    var pi = 0
    while pi < fd.params_count {
        let param = s.arena.params[fd.params_start + pi]
        let pt = resolve_type_name(s, param.type_idx)
        var qual = is_privacy_type(pt)
        if param.name == "self" {
            s = ts_define_var(s, "self", "Self", false, QUAL_NONE)
        } else {
            s = ts_define_var(s, param.name, pt, false, qual)
        }
        pi = pi + 1
    }

    // Check body statements -- skip nested stmts owned by compound stmts
    var bi = 0
    while bi < fd.body_count {
        let stmt_idx = fd.body_start + bi
        if stmt_idx < s.arena.stmts.len {
            if !is_stmt_owned(s.arena, stmt_idx, fd.body_start, fd.body_count) {
                s = check_stmt(s, stmt_idx)
            }
        }
        bi = bi + 1
    }

    s = ts_pop_scope(s)
    s = TypeState { ...s, current_fn_return: "" }
    s
}

// ======================================================================
//  Pass 2: Check all function bodies
// ======================================================================

fn check_all_functions(ts: TypeState) -> TypeState {
    var s = ts
    var i = 0
    while i < s.arena.items.len {
        let item = s.arena.items[i]

        if item.kind == IK_FN {
            s = check_fn_body(s, item.idx)
        }

        if item.kind == IK_IMPL {
            let impl_decl = s.arena.impl_decls[item.idx]

            // Gap 12 (traits): If this impl has a trait_name, verify all
            // required trait methods are implemented
            if impl_decl.trait_name != "" {
                s = check_trait_impl(s, impl_decl)
            }

            var mi = 0
            while mi < impl_decl.methods_count {
                let method_idx = impl_decl.methods_start + mi
                s = check_fn_body(s, method_idx)
                mi = mi + 1
            }
        }

        i = i + 1
    }
    s
}

// ======================================================================
//  Trait implementation checking
// ======================================================================

fn check_trait_impl(ts: TypeState, impl_decl: ImplDeclNode) -> TypeState {
    var s = ts
    let trait_name = impl_decl.trait_name
    let target_name = impl_decl.target_name

    // Find the trait declaration
    var ti = 0
    while ti < s.arena.items.len {
        let item = s.arena.items[ti]
        if item.kind == IK_TRAIT {
            let td = s.arena.trait_decls[item.idx]
            if td.name == trait_name {
                // Check that each required trait method is present in the impl
                var mi = 0
                while mi < td.methods_count {
                    let tm = s.arena.trait_methods[td.methods_start + mi]
                    if !tm.has_default {
                        // This method must be in the impl
                        var found = false
                        var ii = 0
                        while ii < impl_decl.methods_count {
                            let impl_fd = s.arena.fn_decls[impl_decl.methods_start + ii]
                            if impl_fd.name == tm.name {
                                found = true
                                // Verify param count matches (excluding self)
                                let expected_params = tm.params_count
                                let actual_params = impl_fd.params_count
                                if expected_params != actual_params {
                                    let mname = tm.name
                                    s = ts_error(s, "E0560", "trait method '{mname}' in impl {target_name}: expected {expected_params} params, got {actual_params}", impl_decl.span.start, 0)
                                }
                            }
                            ii = ii + 1
                        }
                        if !found {
                            let mname = tm.name
                            s = ts_error(s, "E0561", "missing trait method '{mname}' in impl {trait_name} for {target_name}", impl_decl.span.start, 0)
                        }
                    }
                    mi = mi + 1
                }
                return s
            }
        }
        ti = ti + 1
    }
    s
}

// ======================================================================
//  Main entry point
// ======================================================================

struct TypeCheckResult {
    diags: Diagnostics,
}

fn check_program(program: Program) -> TypeCheckResult {
    var ts = new_ts(program.arena, program.source_file)
    ts = register_builtins(ts)
    ts = collect_declarations(ts)
    ts = check_all_functions(ts)
    TypeCheckResult { diags: ts.diags }
}

fn get_typecheck_diagnostics(result: TypeCheckResult) -> Diagnostics {
    result.diags
}
