// parser.tl -- Tallow self-hosted parser (recursive descent + Pratt expressions)
//
// Parses a token stream (from lexer.tl) into an Arena-based AST (from types.tl).
//
// Architecture:
//   - The main `parse()` function holds all mutable state as local variables
//   - Helper functions receive tokens array and position, return [result, new_pos]
//   - The arena is passed through and returned from helpers via 2-element arrays
//   - Pratt parsing for binary/unary expressions with correct precedence
//   - Recursive descent for statements, items, types, patterns
//
// Since Tallow uses value semantics for structs, and arrays are also value-typed,
// we use a two-pronged approach:
//   1. The arena is stored in the parse() function's local scope
//   2. Recursive helpers (expressions, types, patterns) return new position
//      and the arena is rebuilt by the caller
//
// ACTUALLY: Because arrays have value semantics, we need to thread the arena
// through all calls. To keep it manageable, the main parse() function handles
// all top-level logic, and helper functions are used only for pure computation
// (binding power tables, token classification, etc.).

import types

// ══════════════════════════════════════════════════════════════════════
//  Pure helper functions (no state mutation)
// ══════════════════════════════════════════════════════════════════════

// Helper to convert a single digit character to its value
fn char_digit(ch: String) -> i32 {
    if ch == "0" { return 0 }
    if ch == "1" { return 1 }
    if ch == "2" { return 2 }
    if ch == "3" { return 3 }
    if ch == "4" { return 4 }
    if ch == "5" { return 5 }
    if ch == "6" { return 6 }
    if ch == "7" { return 7 }
    if ch == "8" { return 8 }
    if ch == "9" { return 9 }
    return 0 - 1
}

fn parse_int_value(s: String) -> i64 {
    var result: i64 = 0
    var i = 0
    while i < s.len {
        let c = s.substring(i, i + 1)
        if c == "_" { i = i + 1; continue }
        let d = char_digit(c)
        if d >= 0 {
            result = result * 10 + d
        }
        i = i + 1
    }
    result
}

// Binding power tables for Pratt parsing
// Returns packed (left_bp * 100 + right_bp), 0 if not infix
fn infix_bp(kind: i32) -> i32 {
    if kind == TK_PIPE_PIPE { return 304 }
    if kind == TK_AMP_AMP   { return 506 }
    if kind == TK_PIPE      { return 708 }
    if kind == TK_CARET     { return 910 }
    if kind == TK_AMP       { return 1112 }
    if kind == TK_EQ_EQ     { return 1314 }
    if kind == TK_BANG_EQ   { return 1314 }
    if kind == TK_LT        { return 1516 }
    if kind == TK_GT        { return 1516 }
    if kind == TK_LT_EQ     { return 1516 }
    if kind == TK_GT_EQ     { return 1516 }
    if kind == TK_DOT_DOT   { return 1718 }
    if kind == TK_SHL       { return 1920 }
    if kind == TK_SHR       { return 1920 }
    if kind == TK_PLUS      { return 2122 }
    if kind == TK_MINUS     { return 2122 }
    if kind == TK_STAR      { return 2324 }
    if kind == TK_SLASH     { return 2324 }
    if kind == TK_PERCENT   { return 2324 }
    if kind == TK_STAR_STAR { return 2625 }
    0
}

fn token_to_binop(kind: i32) -> i32 {
    if kind == TK_PLUS      { return BOP_ADD }
    if kind == TK_MINUS     { return BOP_SUB }
    if kind == TK_STAR      { return BOP_MUL }
    if kind == TK_SLASH     { return BOP_DIV }
    if kind == TK_PERCENT   { return BOP_MOD }
    if kind == TK_EQ_EQ     { return BOP_EQ }
    if kind == TK_BANG_EQ   { return BOP_NEQ }
    if kind == TK_LT        { return BOP_LT }
    if kind == TK_GT        { return BOP_GT }
    if kind == TK_LT_EQ     { return BOP_LTE }
    if kind == TK_GT_EQ     { return BOP_GTE }
    if kind == TK_AMP_AMP   { return BOP_AND }
    if kind == TK_PIPE_PIPE { return BOP_OR }
    if kind == TK_AMP       { return BOP_BIT_AND }
    if kind == TK_PIPE      { return BOP_BIT_OR }
    if kind == TK_CARET     { return BOP_BIT_XOR }
    if kind == TK_SHL       { return BOP_SHL }
    if kind == TK_SHR       { return BOP_SHR }
    if kind == TK_STAR_STAR { return BOP_POW }
    if kind == TK_DOT_DOT   { return BOP_RANGE }
    0
}

fn compound_assign_binop(kind: i32) -> i32 {
    if kind == TK_PLUS_EQ      { return BOP_ADD }
    if kind == TK_MINUS_EQ     { return BOP_SUB }
    if kind == TK_STAR_EQ      { return BOP_MUL }
    if kind == TK_SLASH_EQ     { return BOP_DIV }
    if kind == TK_PERCENT_EQ   { return BOP_MOD }
    if kind == TK_STAR_STAR_EQ { return BOP_POW }
    if kind == TK_SHL_EQ       { return BOP_SHL }
    if kind == TK_SHR_EQ       { return BOP_SHR }
    if kind == TK_AMP_EQ       { return BOP_BIT_AND }
    if kind == TK_PIPE_EQ      { return BOP_BIT_OR }
    if kind == TK_CARET_EQ     { return BOP_BIT_XOR }
    return 0 - 1
}

fn binop_name(op: i32) -> String {
    if op == BOP_ADD     { return "+" }
    if op == BOP_SUB     { return "-" }
    if op == BOP_MUL     { return "*" }
    if op == BOP_DIV     { return "/" }
    if op == BOP_MOD     { return "%" }
    if op == BOP_EQ      { return "==" }
    if op == BOP_NEQ     { return "!=" }
    if op == BOP_LT      { return "<" }
    if op == BOP_GT      { return ">" }
    if op == BOP_LTE     { return "<=" }
    if op == BOP_GTE     { return ">=" }
    if op == BOP_AND     { return "&&" }
    if op == BOP_OR      { return "||" }
    if op == BOP_BIT_AND { return "&" }
    if op == BOP_BIT_OR  { return "|" }
    if op == BOP_BIT_XOR { return "^" }
    if op == BOP_SHL     { return "<<" }
    if op == BOP_SHR     { return ">>" }
    if op == BOP_POW     { return "**" }
    if op == BOP_RANGE   { return ".." }
    "?"
}

// ══════════════════════════════════════════════════════════════════════
//  Parser State struct
// ══════════════════════════════════════════════════════════════════════
// Passed by value but since we always reassign the result, this works.

struct PS {
    tokens:   []Token,
    pos:      i32,
    arena:    Arena,
    diags:    Diagnostics,
    filename: String,
}

fn new_ps(tokens: []Token, filename: String) -> PS {
    PS {
        tokens:   tokens,
        pos:      0,
        arena:    new_arena(),
        diags:    new_diagnostics(),
        filename: filename,
    }
}

// ── PS helper functions ──────────────────────────────────────────

fn ps_peek(s: PS) -> i32 {
    if s.pos < s.tokens.len { return s.tokens[s.pos].kind }
    TK_EOF
}

fn ps_peek_at(s: PS, offset: i32) -> i32 {
    let idx = s.pos + offset
    if idx < s.tokens.len { return s.tokens[idx].kind }
    TK_EOF
}

fn ps_cur(s: PS) -> Token {
    if s.pos < s.tokens.len { return s.tokens[s.pos] }
    new_token(TK_EOF, "", 0, 0)
}

fn ps_advance(s: PS) -> PS {
    if s.pos < s.tokens.len {
        return PS { ...s, pos: s.pos + 1 }
    }
    s
}

fn ps_eat(s: PS, kind: i32) -> PS {
    if ps_peek(s) == kind {
        return ps_advance(s)
    }
    s
}

fn ps_ate(s: PS, kind: i32) -> bool {
    ps_peek(s) == kind
}

fn ps_expect(s: PS, kind: i32) -> PS {
    if ps_peek(s) != kind {
        let cur = ps_cur(s)
        let expected = token_name(kind)
        let got = token_name(cur.kind)
        return ps_error(s, "expected {expected}, got {got}", cur.line, cur.col)
    }
    ps_advance(s)
}

fn ps_expect_ident(s: PS) -> PS {
    if ps_peek(s) == TK_IDENT || ps_peek(s) == TK_SELF {
        return ps_advance(s)
    }
    let cur = ps_cur(s)
    let got = token_name(cur.kind)
    ps_error(s, "expected identifier, got {got}", cur.line, cur.col)
}

fn ps_last_ident(s: PS) -> String {
    // Get the value of the token that was just advanced past
    if s.pos > 0 {
        return s.tokens[s.pos - 1].value
    }
    ""
}

fn ps_error(s: PS, msg: String, line: i32, col: i32) -> PS {
    PS {
        ...s,
        diags: report_error(s.diags, "E0000", msg, line, col, s.filename),
    }
}

fn ps_at_eof(s: PS) -> bool {
    ps_peek(s) == TK_EOF
}

fn ps_span(s: PS) -> Span {
    let cur = ps_cur(s)
    new_span(cur.line, cur.col)
}

// ══════════════════════════════════════════════════════════════════════
//  Arena add helpers that return (new_state, index)
//  Since we can't return tuples, we store the index in a convention:
//  the caller reads arena.*.len - 1 after calling the add function.
// ══════════════════════════════════════════════════════════════════════

fn ps_add_expr(s: PS, node: ExprNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, exprs: s.arena.exprs + [node] } }
}

fn ps_add_stmt(s: PS, node: StmtNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, stmts: s.arena.stmts + [node] } }
}

fn ps_add_type(s: PS, node: TypeNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, types: s.arena.types + [node] } }
}

fn ps_add_pattern(s: PS, node: PatternNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, patterns: s.arena.patterns + [node] } }
}

fn ps_add_item(s: PS, node: ItemNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, items: s.arena.items + [node] } }
}

fn ps_add_fn_decl(s: PS, node: FnDeclNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, fn_decls: s.arena.fn_decls + [node] } }
}

fn ps_add_struct_decl(s: PS, node: StructDeclNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, struct_decls: s.arena.struct_decls + [node] } }
}

fn ps_add_enum_decl(s: PS, node: EnumDeclNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, enum_decls: s.arena.enum_decls + [node] } }
}

fn ps_add_impl_decl(s: PS, node: ImplDeclNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, impl_decls: s.arena.impl_decls + [node] } }
}

fn ps_add_trait_decl(s: PS, node: TraitDeclNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, trait_decls: s.arena.trait_decls + [node] } }
}

fn ps_add_const_decl(s: PS, node: ConstDeclNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, const_decls: s.arena.const_decls + [node] } }
}

fn ps_add_type_alias(s: PS, node: TypeAliasNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, type_aliases: s.arena.type_aliases + [node] } }
}

fn ps_add_param(s: PS, node: ParamNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, params: s.arena.params + [node] } }
}

fn ps_add_field(s: PS, node: FieldDeclNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, fields: s.arena.fields + [node] } }
}

fn ps_add_variant(s: PS, node: EnumVariantNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, variants: s.arena.variants + [node] } }
}

fn ps_add_match_arm(s: PS, node: MatchArmNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, match_arms: s.arena.match_arms + [node] } }
}

fn ps_add_child(s: PS, val: i32) -> PS {
    PS { ...s, arena: Arena { ...s.arena, children: s.arena.children + [val] } }
}

fn ps_add_string_part(s: PS, node: StringPartNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, string_parts: s.arena.string_parts + [node] } }
}

fn ps_add_closure_param(s: PS, node: ClosureParamNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, closure_params: s.arena.closure_params + [node] } }
}

fn ps_add_else_branch(s: PS, node: ElseBranchNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, else_branches: s.arena.else_branches + [node] } }
}

fn ps_add_annotation(s: PS, node: AnnotationNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, annotations: s.arena.annotations + [node] } }
}

fn ps_add_annotation_arg(s: PS, node: AnnotationArgNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, annotation_args: s.arena.annotation_args + [node] } }
}

fn ps_add_trait_method(s: PS, node: TraitMethodNode) -> PS {
    PS { ...s, arena: Arena { ...s.arena, trait_methods: s.arena.trait_methods + [node] } }
}

fn ps_add_string(s: PS, val: String) -> PS {
    PS { ...s, arena: Arena { ...s.arena, strings: s.arena.strings + [val] } }
}

// ══════════════════════════════════════════════════════════════════════
//  Main parse entry point
// ══════════════════════════════════════════════════════════════════════

struct ParseResult {
    program: Program,
    diags:   Diagnostics,
}

fn parse(tokens: []Token, filename: String) -> ParseResult {
    var s = new_ps(tokens, filename)

    while !ps_at_eof(s) {
        s = parse_item(s)
    }

    ParseResult {
        program: Program {
            arena: s.arena,
            source_file: filename,
            source_text: "",
        },
        diags: s.diags,
    }
}

// ══════════════════════════════════════════════════════════════════════
//  Top-level items
// ══════════════════════════════════════════════════════════════════════

fn parse_item(s: PS) -> PS {
    // Collect annotations
    var ann_start = s.arena.annotations.len
    while ps_peek(s) == TK_AT {
        s = parse_annotation(s)
    }
    let ann_count = s.arena.annotations.len - ann_start

    // Check for async
    var is_async = false
    if ps_peek(s) == TK_ASYNC {
        s = ps_advance(s)
        is_async = true
    }

    let kind = ps_peek(s)
    let cur = ps_cur(s)

    if kind == TK_FN     { return parse_fn_decl(s, ann_start, ann_count, is_async) }
    if kind == TK_STRUCT  { return parse_struct_decl(s) }
    if kind == TK_ENUM    { return parse_enum_decl(s) }
    if kind == TK_IMPL    { return parse_impl_block(s) }
    if kind == TK_TRAIT   { return parse_trait_decl(s) }
    if kind == TK_CONST   { return parse_const_decl(s) }
    if kind == TK_TYPE    { return parse_type_alias_decl(s) }
    if kind == TK_IMPORT  { return parse_import(s) }

    let got = token_name(kind)
    s = ps_error(s, "expected item (fn, struct, enum, impl, trait, const, type, import), got {got}", cur.line, cur.col)
    ps_advance(s)
}

// ── Annotations ──────────────────────────────────────────────────

fn parse_annotation(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_AT)
    st = ps_expect_ident(st)
    let name = ps_last_ident(st)

    var args_start = st.arena.annotation_args.len
    if ps_peek(st) == TK_LPAREN {
        st = ps_advance(st)
        while ps_peek(st) != TK_RPAREN && !ps_at_eof(st) {
            st = parse_annotation_arg(st)
            if ps_peek(st) == TK_COMMA { st = ps_advance(st) }
            else { break }
        }
        st = ps_expect(st, TK_RPAREN)
    }
    let args_count = st.arena.annotation_args.len - args_start

    ps_add_annotation(st, AnnotationNode {
        name: name, args_start: args_start, args_count: args_count, span: sp,
    })
}

fn parse_annotation_arg(s: PS) -> PS {
    let sp = ps_span(s)
    // Named arg: ident : value
    if ps_peek(s) == TK_IDENT && ps_peek_at(s, 1) == TK_COLON {
        var st = ps_expect_ident(s)
        let name = ps_last_ident(st)
        st = ps_expect(st, TK_COLON)
        st = parse_ann_value(st)
        let val_idx = st.arena.exprs.len - 1
        return ps_add_annotation_arg(st, AnnotationArgNode {
            name: name, value: val_idx, span: sp,
        })
    }
    // Positional
    var st = parse_ann_value(s)
    let val_idx = st.arena.exprs.len - 1
    ps_add_annotation_arg(st, AnnotationArgNode {
        name: "", value: val_idx, span: sp,
    })
}

fn parse_ann_value(s: PS) -> PS {
    let sp = ps_span(s)
    let kind = ps_peek(s)

    if kind == TK_DOT {
        var st = ps_advance(s)
        st = ps_expect_ident(st)
        let name = ps_last_ident(st)
        return ps_add_expr(st, ExprNode { kind: EK_DOT_IDENT, span: sp, int_val: 0, float_val: 0.0, str_val: name, left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    if kind == TK_LBRACKET {
        return parse_array_literal(s)
    }
    if kind == TK_STRING_LIT {
        let cur = ps_cur(s)
        var st = ps_advance(s)
        return ps_add_expr(st, ExprNode { kind: EK_STRING_LIT, span: sp, int_val: 0, float_val: 0.0, str_val: cur.value, left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    if kind == TK_TRUE {
        var st = ps_advance(s)
        return ps_add_expr(st, ExprNode { kind: EK_BOOL_LIT, span: sp, int_val: 1, float_val: 0.0, str_val: "", left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    if kind == TK_FALSE {
        var st = ps_advance(s)
        return ps_add_expr(st, ExprNode { kind: EK_BOOL_LIT, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    if kind == TK_MINUS {
        var st = ps_advance(s)
        st = parse_ann_value(st)
        let inner = st.arena.exprs.len - 1
        return ps_add_expr(st, ExprNode { kind: EK_UNARY, span: sp, int_val: UOP_NEG, float_val: 0.0, str_val: "", left: inner, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    if kind == TK_INT_LIT {
        let cur = ps_cur(s)
        var st = ps_advance(s)
        let iv = parse_int_value(cur.value)
        return ps_add_expr(st, ExprNode { kind: EK_INT_LIT, span: sp, int_val: iv, float_val: 0.0, str_val: cur.value, left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    if kind == TK_FLOAT_LIT {
        let cur = ps_cur(s)
        var st = ps_advance(s)
        return ps_add_expr(st, ExprNode { kind: EK_FLOAT_LIT, span: sp, int_val: 0, float_val: 0.0, str_val: cur.value, left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    if kind == TK_IDENT {
        let cur = ps_cur(s)
        var st = ps_advance(s)
        return ps_add_expr(st, ExprNode { kind: EK_IDENT, span: sp, int_val: 0, float_val: 0.0, str_val: cur.value, left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }

    let cur = ps_cur(s)
    ps_error(s, "expected annotation value", cur.line, cur.col)
}

// ── Function Declaration ─────────────────────────────────────────

fn parse_fn_decl(s: PS, ann_start: i32, ann_count: i32, is_async: bool) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_FN)
    st = ps_expect_ident(st)
    let name = ps_last_ident(st)

    // Generic type params
    var type_params: []String = []
    if ps_peek(st) == TK_LT {
        st = ps_advance(st)
        while ps_peek(st) != TK_GT && !ps_at_eof(st) {
            st = ps_expect_ident(st)
            type_params = type_params + [ps_last_ident(st)]
            if ps_peek(st) == TK_COMMA { st = ps_advance(st) }
            else { break }
        }
        st = ps_expect(st, TK_GT)
    }

    // Parameters
    st = ps_expect(st, TK_LPAREN)
    let params_start = st.arena.params.len
    st = parse_params(st)
    let params_count = st.arena.params.len - params_start
    st = ps_expect(st, TK_RPAREN)

    // Return type
    var return_type = NO_NODE
    if ps_peek(st) == TK_ARROW {
        st = ps_advance(st)
        st = parse_type_expr(st)
        return_type = st.arena.types.len - 1
    }

    // Body
    let body_start = st.arena.stmts.len
    st = parse_block(st)
    let body_count = st.arena.stmts.len - body_start

    let fn_idx = st.arena.fn_decls.len
    st = ps_add_fn_decl(st, FnDeclNode {
        name: name, is_async: is_async, type_params: type_params,
        return_type: return_type, params_start: params_start, params_count: params_count,
        body_start: body_start, body_count: body_count,
        annotations_start: ann_start, annotations_count: ann_count, span: sp,
    })

    ps_add_item(st, ItemNode { kind: IK_FN, span: sp, idx: fn_idx, str_val: name })
}

fn parse_params(s: PS) -> PS {
    var st = s
    // Handle self
    if ps_peek(st) == TK_SELF {
        let sp = ps_span(st)
        st = ps_advance(st)
        st = ps_add_type(st, TypeNode { kind: TEK_NAMED, span: sp, str_val: "Self", left: NO_NODE, children_start: 0, children_count: 0 })
        let ti = st.arena.types.len - 1
        st = ps_add_param(st, ParamNode { name: "self", type_idx: ti, span: sp })
        if ps_peek(st) != TK_COMMA { return st }
        st = ps_advance(st)
    }

    while ps_peek(st) != TK_RPAREN && !ps_at_eof(st) {
        let sp = ps_span(st)
        st = ps_expect_ident(st)
        let pname = ps_last_ident(st)
        st = ps_expect(st, TK_COLON)
        st = parse_type_expr(st)
        let ti = st.arena.types.len - 1
        st = ps_add_param(st, ParamNode { name: pname, type_idx: ti, span: sp })
        if ps_peek(st) == TK_COMMA { st = ps_advance(st) }
        else { break }
    }
    st
}

// ── Struct Declaration ───────────────────────────────────────────

fn parse_struct_decl(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_STRUCT)
    st = ps_expect_ident(st)
    let name = ps_last_ident(st)

    var type_params: []String = []
    if ps_peek(st) == TK_LT {
        st = ps_advance(st)
        while ps_peek(st) != TK_GT && !ps_at_eof(st) {
            st = ps_expect_ident(st)
            type_params = type_params + [ps_last_ident(st)]
            if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
        }
        st = ps_expect(st, TK_GT)
    }

    st = ps_expect(st, TK_LBRACE)
    let fields_start = st.arena.fields.len
    while ps_peek(st) != TK_RBRACE && !ps_at_eof(st) {
        let fsp = ps_span(st)
        st = ps_expect_ident(st)
        let fname = ps_last_ident(st)
        st = ps_expect(st, TK_COLON)
        st = parse_type_expr(st)
        let ftype = st.arena.types.len - 1
        var default_val = NO_NODE
        if ps_peek(st) == TK_EQ {
            st = ps_advance(st)
            st = parse_expr(st)
            default_val = st.arena.exprs.len - 1
        }
        st = ps_add_field(st, FieldDeclNode { name: fname, type_idx: ftype, default_val: default_val, span: fsp })
        if ps_peek(st) == TK_COMMA { st = ps_advance(st) }
    }
    let fields_count = st.arena.fields.len - fields_start
    st = ps_expect(st, TK_RBRACE)

    let idx = st.arena.struct_decls.len
    st = ps_add_struct_decl(st, StructDeclNode { name: name, type_params: type_params, fields_start: fields_start, fields_count: fields_count, span: sp })
    ps_add_item(st, ItemNode { kind: IK_STRUCT, span: sp, idx: idx, str_val: name })
}

// ── Enum Declaration ─────────────────────────────────────────────

fn parse_enum_decl(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_ENUM)
    st = ps_expect_ident(st)
    let name = ps_last_ident(st)

    var type_params: []String = []
    if ps_peek(st) == TK_LT {
        st = ps_advance(st)
        while ps_peek(st) != TK_GT && !ps_at_eof(st) {
            st = ps_expect_ident(st)
            type_params = type_params + [ps_last_ident(st)]
            if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
        }
        st = ps_expect(st, TK_GT)
    }

    st = ps_expect(st, TK_LBRACE)
    let variants_start = st.arena.variants.len
    while ps_peek(st) != TK_RBRACE && !ps_at_eof(st) {
        let vsp = ps_span(st)
        st = ps_expect_ident(st)
        let vname = ps_last_ident(st)
        var vf_start = NO_NODE
        var vf_count: i32 = 0
        if ps_peek(st) == TK_LPAREN {
            st = ps_advance(st)
            vf_start = st.arena.fields.len
            while ps_peek(st) != TK_RPAREN && !ps_at_eof(st) {
                let ffsp = ps_span(st)
                st = ps_expect_ident(st)
                let ffname = ps_last_ident(st)
                st = ps_expect(st, TK_COLON)
                st = parse_type_expr(st)
                let fftype = st.arena.types.len - 1
                st = ps_add_field(st, FieldDeclNode { name: ffname, type_idx: fftype, default_val: NO_NODE, span: ffsp })
                if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
            }
            vf_count = st.arena.fields.len - vf_start
            st = ps_expect(st, TK_RPAREN)
        }
        st = ps_add_variant(st, EnumVariantNode { name: vname, fields_start: vf_start, fields_count: vf_count, span: vsp })
        if ps_peek(st) == TK_COMMA { st = ps_advance(st) }
    }
    let variants_count = st.arena.variants.len - variants_start
    st = ps_expect(st, TK_RBRACE)

    let idx = st.arena.enum_decls.len
    st = ps_add_enum_decl(st, EnumDeclNode { name: name, type_params: type_params, variants_start: variants_start, variants_count: variants_count, span: sp })
    ps_add_item(st, ItemNode { kind: IK_ENUM, span: sp, idx: idx, str_val: name })
}

// ── Impl Block ───────────────────────────────────────────────────

fn parse_impl_block(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_IMPL)
    st = ps_expect_ident(st)
    let first_name = ps_last_ident(st)

    var type_params: []String = []
    if ps_peek(st) == TK_LT {
        st = ps_advance(st)
        while ps_peek(st) != TK_GT && !ps_at_eof(st) {
            st = ps_expect_ident(st)
            type_params = type_params + [ps_last_ident(st)]
            if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
        }
        st = ps_expect(st, TK_GT)
    }

    var target_name = first_name
    var trait_name = ""
    if ps_peek(st) == TK_FOR {
        st = ps_advance(st)
        trait_name = first_name
        st = ps_expect_ident(st)
        target_name = ps_last_ident(st)
    }

    st = ps_expect(st, TK_LBRACE)
    let methods_start = st.arena.fn_decls.len
    while ps_peek(st) != TK_RBRACE && !ps_at_eof(st) {
        // Method annotations
        var m_ann_start = st.arena.annotations.len
        while ps_peek(st) == TK_AT { st = parse_annotation(st) }
        let m_ann_count = st.arena.annotations.len - m_ann_start

        var m_async = false
        if ps_peek(st) == TK_ASYNC { st = ps_advance(st); m_async = true }

        let msp = ps_span(st)
        st = ps_expect(st, TK_FN)
        st = ps_expect_ident(st)
        let mname = ps_last_ident(st)

        var mtp: []String = []
        if ps_peek(st) == TK_LT {
            st = ps_advance(st)
            while ps_peek(st) != TK_GT && !ps_at_eof(st) {
                st = ps_expect_ident(st)
                mtp = mtp + [ps_last_ident(st)]
                if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
            }
            st = ps_expect(st, TK_GT)
        }

        st = ps_expect(st, TK_LPAREN)
        let mp_start = st.arena.params.len
        st = parse_params(st)
        let mp_count = st.arena.params.len - mp_start
        st = ps_expect(st, TK_RPAREN)

        var m_ret = NO_NODE
        if ps_peek(st) == TK_ARROW {
            st = ps_advance(st)
            st = parse_type_expr(st)
            m_ret = st.arena.types.len - 1
        }

        let mb_start = st.arena.stmts.len
        st = parse_block(st)
        let mb_count = st.arena.stmts.len - mb_start

        st = ps_add_fn_decl(st, FnDeclNode {
            name: mname, is_async: m_async, type_params: mtp,
            return_type: m_ret, params_start: mp_start, params_count: mp_count,
            body_start: mb_start, body_count: mb_count,
            annotations_start: m_ann_start, annotations_count: m_ann_count, span: msp,
        })
    }
    let methods_count = st.arena.fn_decls.len - methods_start
    st = ps_expect(st, TK_RBRACE)

    let idx = st.arena.impl_decls.len
    st = ps_add_impl_decl(st, ImplDeclNode { target_name: target_name, trait_name: trait_name, type_params: type_params, methods_start: methods_start, methods_count: methods_count, span: sp })
    ps_add_item(st, ItemNode { kind: IK_IMPL, span: sp, idx: idx, str_val: target_name })
}

// ── Trait Declaration ────────────────────────────────────────────

fn parse_trait_decl(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_TRAIT)
    st = ps_expect_ident(st)
    let name = ps_last_ident(st)

    var type_params: []String = []
    if ps_peek(st) == TK_LT {
        st = ps_advance(st)
        while ps_peek(st) != TK_GT && !ps_at_eof(st) {
            st = ps_expect_ident(st)
            type_params = type_params + [ps_last_ident(st)]
            if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
        }
        st = ps_expect(st, TK_GT)
    }

    st = ps_expect(st, TK_LBRACE)
    let methods_start = st.arena.trait_methods.len
    while ps_peek(st) != TK_RBRACE && !ps_at_eof(st) {
        let tmsp = ps_span(st)
        st = ps_expect(st, TK_FN)
        st = ps_expect_ident(st)
        let tmname = ps_last_ident(st)

        st = ps_expect(st, TK_LPAREN)
        let tmp_start = st.arena.params.len
        st = parse_params(st)
        let tmp_count = st.arena.params.len - tmp_start
        st = ps_expect(st, TK_RPAREN)

        var tm_ret = NO_NODE
        if ps_peek(st) == TK_ARROW {
            st = ps_advance(st)
            st = parse_type_expr(st)
            tm_ret = st.arena.types.len - 1
        }

        var has_default = false
        var tmb_start = NO_NODE
        var tmb_count: i32 = 0
        if ps_peek(st) == TK_LBRACE {
            has_default = true
            tmb_start = st.arena.stmts.len
            st = parse_block(st)
            tmb_count = st.arena.stmts.len - tmb_start
        }

        st = ps_add_trait_method(st, TraitMethodNode { name: tmname, return_type: tm_ret, params_start: tmp_start, params_count: tmp_count, has_default: has_default, body_start: tmb_start, body_count: tmb_count, span: tmsp })
    }
    let methods_count = st.arena.trait_methods.len - methods_start
    st = ps_expect(st, TK_RBRACE)

    let idx = st.arena.trait_decls.len
    st = ps_add_trait_decl(st, TraitDeclNode { name: name, type_params: type_params, methods_start: methods_start, methods_count: methods_count, span: sp })
    ps_add_item(st, ItemNode { kind: IK_TRAIT, span: sp, idx: idx, str_val: name })
}

// ── Const Declaration ────────────────────────────────────────────

fn parse_const_decl(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_CONST)
    st = ps_expect_ident(st)
    let name = ps_last_ident(st)

    var type_idx = NO_NODE
    if ps_peek(st) == TK_COLON {
        st = ps_advance(st)
        st = parse_type_expr(st)
        type_idx = st.arena.types.len - 1
    }
    st = ps_expect(st, TK_EQ)
    st = parse_expr(st)
    let value = st.arena.exprs.len - 1

    let idx = st.arena.const_decls.len
    st = ps_add_const_decl(st, ConstDeclNode { name: name, type_idx: type_idx, value: value, span: sp })
    ps_add_item(st, ItemNode { kind: IK_CONST, span: sp, idx: idx, str_val: name })
}

// ── Type Alias ───────────────────────────────────────────────────

fn parse_type_alias_decl(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_TYPE)
    st = ps_expect_ident(st)
    let name = ps_last_ident(st)
    st = ps_expect(st, TK_EQ)

    var qualifier: i32 = 0
    if ps_peek(st) == TK_PRIVATE { st = ps_advance(st); qualifier = 1 }
    else if ps_peek(st) == TK_SECRET { st = ps_advance(st); qualifier = 2 }

    st = parse_type_expr(st)
    let type_idx = st.arena.types.len - 1

    let idx = st.arena.type_aliases.len
    st = ps_add_type_alias(st, TypeAliasNode { name: name, qualifier: qualifier, type_idx: type_idx, span: sp })
    ps_add_item(st, ItemNode { kind: IK_TYPE_ALIAS, span: sp, idx: idx, str_val: name })
}

// ── Import ───────────────────────────────────────────────────────

fn parse_import(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_IMPORT)

    var path = ""
    if ps_peek(st) == TK_STRING_LIT {
        let cur = ps_cur(st)
        st = ps_advance(st)
        path = cur.value
    } else {
        st = ps_expect_ident(st)
        path = ps_last_ident(st)
        while ps_peek(st) == TK_DOT {
            st = ps_advance(st)
            st = ps_expect_ident(st)
            path = path + "." + ps_last_ident(st)
        }
    }

    ps_add_item(st, ItemNode { kind: IK_IMPORT, span: sp, idx: NO_NODE, str_val: path })
}

// ══════════════════════════════════════════════════════════════════════
//  Block and Statements
// ══════════════════════════════════════════════════════════════════════

fn parse_block(s: PS) -> PS {
    var st = ps_expect(s, TK_LBRACE)
    while ps_peek(st) != TK_RBRACE && !ps_at_eof(st) {
        st = parse_stmt(st)
    }
    ps_expect(st, TK_RBRACE)
}

fn parse_stmt(s: PS) -> PS {
    let kind = ps_peek(s)
    let sp = ps_span(s)

    if kind == TK_LET      { return parse_let_stmt(s) }
    if kind == TK_VAR      { return parse_var_stmt(s) }
    if kind == TK_RETURN   { return parse_return_stmt(s) }
    if kind == TK_FOR      { return parse_for_stmt(s) }
    if kind == TK_WHILE    { return parse_while_stmt(s) }
    if kind == TK_LOOP     { return parse_loop_stmt(s) }
    if kind == TK_BREAK    { var st = ps_advance(s); st = ps_eat(st, TK_SEMI); return ps_add_stmt(st, StmtNode { kind: SK_BREAK, span: sp, str_val: "", left: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 }) }
    if kind == TK_CONTINUE { var st = ps_advance(s); st = ps_eat(st, TK_SEMI); return ps_add_stmt(st, StmtNode { kind: SK_CONTINUE, span: sp, str_val: "", left: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 }) }
    if kind == TK_BAIL     { return parse_bail_stmt(s) }
    if kind == TK_BAIL_IF  { return parse_bail_if_stmt(s) }

    // Expression statement
    var st = parse_expr(s)
    let expr_id = st.arena.exprs.len - 1
    st = ps_eat(st, TK_SEMI)
    ps_add_stmt(st, StmtNode { kind: SK_EXPR, span: sp, str_val: "", left: expr_id, extra: NO_NODE, children_start: 0, children_count: 0 })
}

fn parse_let_stmt(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_LET)

    // Tuple destructuring: let (a, b) = expr
    if ps_peek(st) == TK_LPAREN {
        st = ps_advance(st)
        let str_start = st.arena.strings.len
        while ps_peek(st) != TK_RPAREN && !ps_at_eof(st) {
            st = ps_expect_ident(st)
            st = ps_add_string(st, ps_last_ident(st))
            if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
        }
        let str_count = st.arena.strings.len - str_start
        st = ps_expect(st, TK_RPAREN)
        st = ps_expect(st, TK_EQ)
        st = parse_expr(st)
        let val = st.arena.exprs.len - 1
        st = ps_eat(st, TK_SEMI)
        return ps_add_stmt(st, StmtNode { kind: SK_LET_DESTRUCT, span: sp, str_val: "", left: val, extra: NO_NODE, children_start: str_start, children_count: str_count })
    }

    // Allow _ as discard
    var name = ""
    if ps_peek(st) == TK_UNDERSCORE {
        st = ps_advance(st)
        name = "_"
    } else {
        st = ps_expect_ident(st)
        name = ps_last_ident(st)
    }

    var type_idx = NO_NODE
    if ps_peek(st) == TK_COLON {
        st = ps_advance(st)
        st = parse_type_expr(st)
        type_idx = st.arena.types.len - 1
    }
    st = ps_expect(st, TK_EQ)
    st = parse_expr(st)
    let val = st.arena.exprs.len - 1
    st = ps_eat(st, TK_SEMI)

    ps_add_stmt(st, StmtNode { kind: SK_LET, span: sp, str_val: name, left: val, extra: type_idx, children_start: 0, children_count: 0 })
}

fn parse_var_stmt(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_VAR)
    st = ps_expect_ident(st)
    let name = ps_last_ident(st)

    var type_idx = NO_NODE
    if ps_peek(st) == TK_COLON {
        st = ps_advance(st)
        st = parse_type_expr(st)
        type_idx = st.arena.types.len - 1
    }
    st = ps_expect(st, TK_EQ)
    st = parse_expr(st)
    let val = st.arena.exprs.len - 1
    st = ps_eat(st, TK_SEMI)

    ps_add_stmt(st, StmtNode { kind: SK_VAR, span: sp, str_val: name, left: val, extra: type_idx, children_start: 0, children_count: 0 })
}

fn parse_return_stmt(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_RETURN)
    var val = NO_NODE
    if ps_peek(st) != TK_RBRACE && ps_peek(st) != TK_SEMI && !ps_at_eof(st) {
        st = parse_expr(st)
        val = st.arena.exprs.len - 1
    }
    st = ps_eat(st, TK_SEMI)
    ps_add_stmt(st, StmtNode { kind: SK_RETURN, span: sp, str_val: "", left: val, extra: NO_NODE, children_start: 0, children_count: 0 })
}

fn parse_for_stmt(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_FOR)
    st = ps_expect_ident(st)
    let binding = ps_last_ident(st)
    st = ps_expect(st, TK_IN)
    st = parse_expr(st)
    let iter_expr = st.arena.exprs.len - 1
    let body_start = st.arena.stmts.len
    st = parse_block(st)
    let body_count = st.arena.stmts.len - body_start
    ps_add_stmt(st, StmtNode { kind: SK_FOR, span: sp, str_val: binding, left: iter_expr, extra: NO_NODE, children_start: body_start, children_count: body_count })
}

fn parse_while_stmt(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_WHILE)

    // while let
    if ps_peek(st) == TK_LET {
        st = ps_advance(st)
        st = parse_pattern(st)
        let pat = st.arena.patterns.len - 1
        st = ps_expect(st, TK_EQ)
        st = parse_expr(st)
        let scrutinee = st.arena.exprs.len - 1
        let body_start = st.arena.stmts.len
        st = parse_block(st)
        let body_count = st.arena.stmts.len - body_start
        return ps_add_stmt(st, StmtNode { kind: SK_WHILE_LET, span: sp, str_val: "", left: scrutinee, extra: pat, children_start: body_start, children_count: body_count })
    }

    st = parse_expr(st)
    let cond = st.arena.exprs.len - 1
    let body_start = st.arena.stmts.len
    st = parse_block(st)
    let body_count = st.arena.stmts.len - body_start
    ps_add_stmt(st, StmtNode { kind: SK_WHILE, span: sp, str_val: "", left: cond, extra: NO_NODE, children_start: body_start, children_count: body_count })
}

fn parse_loop_stmt(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_LOOP)
    let body_start = st.arena.stmts.len
    st = parse_block(st)
    let body_count = st.arena.stmts.len - body_start
    ps_add_stmt(st, StmtNode { kind: SK_LOOP, span: sp, str_val: "", left: NO_NODE, extra: NO_NODE, children_start: body_start, children_count: body_count })
}

fn parse_bail_stmt(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_BAIL)
    st = parse_expr(st)
    let val = st.arena.exprs.len - 1
    st = ps_eat(st, TK_SEMI)
    ps_add_stmt(st, StmtNode { kind: SK_BAIL, span: sp, str_val: "", left: val, extra: NO_NODE, children_start: 0, children_count: 0 })
}

fn parse_bail_if_stmt(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_BAIL_IF)
    st = parse_expr(st)
    let cond = st.arena.exprs.len - 1
    st = ps_expect(st, TK_COMMA)
    st = parse_expr(st)
    let msg = st.arena.exprs.len - 1
    st = ps_eat(st, TK_SEMI)
    ps_add_stmt(st, StmtNode { kind: SK_BAIL, span: sp, str_val: "bail_if", left: msg, extra: cond, children_start: 0, children_count: 0 })
}

// ══════════════════════════════════════════════════════════════════════
//  Expressions — Pratt parser
// ══════════════════════════════════════════════════════════════════════

fn parse_expr(s: PS) -> PS {
    parse_expr_bp(s, 0)
}

fn parse_expr_bp(s: PS, min_bp: i32) -> PS {
    var st = parse_prefix(s)

    while true {
        st = parse_postfix(st)
        let kind = ps_peek(st)
        let lhs = st.arena.exprs.len - 1

        // Assignment
        if kind == TK_EQ && min_bp == 0 {
            st = ps_advance(st)
            st = parse_expr_bp(st, 0)
            let rhs = st.arena.exprs.len - 1
            st = ps_add_expr(st, ExprNode { kind: EK_ASSIGN, span: ps_span(st), int_val: 0, float_val: 0.0, str_val: "", left: lhs, right: rhs, extra: NO_NODE, children_start: 0, children_count: 0 })
            continue
        }

        // Compound assignment
        let cop = compound_assign_binop(kind)
        if cop >= 0 && min_bp == 0 {
            st = ps_advance(st)
            st = parse_expr_bp(st, 0)
            let rhs = st.arena.exprs.len - 1
            let ssp = ps_span(st)
            st = ps_add_expr(st, ExprNode { kind: EK_BINARY, span: ssp, int_val: cop, float_val: 0.0, str_val: "", left: lhs, right: rhs, extra: NO_NODE, children_start: 0, children_count: 0 })
            let binexpr = st.arena.exprs.len - 1
            st = ps_add_expr(st, ExprNode { kind: EK_ASSIGN, span: ssp, int_val: 0, float_val: 0.0, str_val: "", left: lhs, right: binexpr, extra: NO_NODE, children_start: 0, children_count: 0 })
            continue
        }

        // Infix binary
        let bp = infix_bp(kind)
        if bp > 0 {
            let l_bp = bp / 100
            let r_bp = bp % 100
            if l_bp < min_bp { break }
            let op = token_to_binop(kind)
            st = ps_advance(st)
            st = parse_expr_bp(st, r_bp)
            let rhs = st.arena.exprs.len - 1
            st = ps_add_expr(st, ExprNode { kind: EK_BINARY, span: ps_span(st), int_val: op, float_val: 0.0, str_val: "", left: lhs, right: rhs, extra: NO_NODE, children_start: 0, children_count: 0 })
            continue
        }

        // as cast
        if kind == TK_AS {
            if 23 < min_bp { break }
            st = ps_advance(st)
            st = parse_type_expr(st)
            let ty_idx = st.arena.types.len - 1
            st = ps_add_expr(st, ExprNode { kind: EK_CAST, span: ps_span(st), int_val: 0, float_val: 0.0, str_val: "", left: lhs, right: ty_idx, extra: NO_NODE, children_start: 0, children_count: 0 })
            continue
        }

        // postfix match
        if kind == TK_MATCH && ps_peek_at(st, 1) == TK_LBRACE {
            st = ps_advance(st)
            st = ps_expect(st, TK_LBRACE)
            let arms_start = st.arena.match_arms.len
            st = parse_match_arms(st)
            let arms_count = st.arena.match_arms.len - arms_start
            st = ps_expect(st, TK_RBRACE)
            st = ps_add_expr(st, ExprNode { kind: EK_MATCH, span: ps_span(st), int_val: 0, float_val: 0.0, str_val: "", left: lhs, right: NO_NODE, extra: NO_NODE, children_start: arms_start, children_count: arms_count })
            continue
        }

        break
    }

    st
}

fn parse_prefix(s: PS) -> PS {
    let sp = ps_span(s)
    let kind = ps_peek(s)

    if kind == TK_MINUS {
        var st = ps_advance(s)
        st = parse_expr_bp(st, 27)
        let operand = st.arena.exprs.len - 1
        return ps_add_expr(st, ExprNode { kind: EK_UNARY, span: sp, int_val: UOP_NEG, float_val: 0.0, str_val: "", left: operand, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    if kind == TK_BANG {
        var st = ps_advance(s)
        st = parse_expr_bp(st, 27)
        let operand = st.arena.exprs.len - 1
        return ps_add_expr(st, ExprNode { kind: EK_UNARY, span: sp, int_val: UOP_NOT, float_val: 0.0, str_val: "", left: operand, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    if kind == TK_TILDE {
        var st = ps_advance(s)
        st = parse_expr_bp(st, 27)
        let operand = st.arena.exprs.len - 1
        return ps_add_expr(st, ExprNode { kind: EK_UNARY, span: sp, int_val: UOP_BIT_NOT, float_val: 0.0, str_val: "", left: operand, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }

    parse_primary(s)
}

fn parse_primary(s: PS) -> PS {
    let sp = ps_span(s)
    let kind = ps_peek(s)
    let cur = ps_cur(s)

    // Integer
    if kind == TK_INT_LIT {
        var st = ps_advance(s)
        let iv = parse_int_value(cur.value)
        return ps_add_expr(st, ExprNode { kind: EK_INT_LIT, span: sp, int_val: iv, float_val: 0.0, str_val: cur.value, left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    // Float
    if kind == TK_FLOAT_LIT {
        var st = ps_advance(s)
        return ps_add_expr(st, ExprNode { kind: EK_FLOAT_LIT, span: sp, int_val: 0, float_val: 0.0, str_val: cur.value, left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    // String
    if kind == TK_STRING_LIT {
        var st = ps_advance(s)
        return ps_add_expr(st, ExprNode { kind: EK_STRING_LIT, span: sp, int_val: 0, float_val: 0.0, str_val: cur.value, left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    // Interpolated string
    if kind == TK_STRING_START {
        var st = ps_advance(s)
        return parse_interp_string(st, cur.value)
    }
    // true
    if kind == TK_TRUE {
        var st = ps_advance(s)
        return ps_add_expr(st, ExprNode { kind: EK_BOOL_LIT, span: sp, int_val: 1, float_val: 0.0, str_val: "", left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    // false
    if kind == TK_FALSE {
        var st = ps_advance(s)
        return ps_add_expr(st, ExprNode { kind: EK_BOOL_LIT, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    // nil
    if kind == TK_NIL {
        var st = ps_advance(s)
        return ps_add_expr(st, ExprNode { kind: EK_NIL, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    // Identifier (or struct literal)
    if kind == TK_IDENT {
        var st = ps_advance(s)
        let name = cur.value
        if ps_peek(st) == TK_LBRACE && looks_like_struct_lit(st) {
            return parse_struct_literal(st, name)
        }
        return ps_add_expr(st, ExprNode { kind: EK_IDENT, span: sp, int_val: 0, float_val: 0.0, str_val: name, left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    // self
    if kind == TK_SELF {
        var st = ps_advance(s)
        return ps_add_expr(st, ExprNode { kind: EK_IDENT, span: sp, int_val: 0, float_val: 0.0, str_val: "self", left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    // .variant
    if kind == TK_DOT {
        var st = ps_advance(s)
        st = ps_expect_ident(st)
        let name = ps_last_ident(st)
        return ps_add_expr(st, ExprNode { kind: EK_DOT_IDENT, span: sp, int_val: 0, float_val: 0.0, str_val: name, left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
    }
    // Grouped or tuple: (expr) or (a, b)
    if kind == TK_LPAREN {
        var st = ps_advance(s)
        if ps_peek(st) == TK_RPAREN {
            st = ps_advance(st)
            return ps_add_expr(st, ExprNode { kind: EK_NIL, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
        }
        st = parse_expr(st)
        let first = st.arena.exprs.len - 1
        if ps_peek(st) == TK_COMMA {
            st = ps_advance(st)
            let ch_start = st.arena.children.len
            st = ps_add_child(st, first)
            while ps_peek(st) != TK_RPAREN && !ps_at_eof(st) {
                st = parse_expr(st)
                st = ps_add_child(st, st.arena.exprs.len - 1)
                if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
            }
            let ch_count = st.arena.children.len - ch_start
            st = ps_expect(st, TK_RPAREN)
            return ps_add_expr(st, ExprNode { kind: EK_ARRAY, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: ch_start, children_count: ch_count })
        }
        st = ps_expect(st, TK_RPAREN)
        return st  // grouped expression, result already in arena
    }
    // Array literal
    if kind == TK_LBRACKET { return parse_array_literal(s) }
    // If expression
    if kind == TK_IF { return parse_if_expr(s) }
    // Match expression
    if kind == TK_MATCH { return parse_match_expr(s) }
    // Block, map, or closure
    if kind == TK_LBRACE {
        if looks_like_map_lit(s) { return parse_map_literal(s) }
        if looks_like_closure(s) { return parse_closure(s) }
        let body_start = s.arena.stmts.len
        var st = parse_block(s)
        let body_count = st.arena.stmts.len - body_start
        return ps_add_expr(st, ExprNode { kind: EK_BLOCK, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: body_start, children_count: body_count })
    }

    let got = token_name(kind)
    var st = ps_error(s, "expected expression, got {got}", cur.line, cur.col)
    st = ps_advance(st)
    ps_add_expr(st, ExprNode { kind: EK_NIL, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
}

// ── Postfix ──────────────────────────────────────────────────────

fn parse_postfix(s: PS) -> PS {
    var st = s
    while true {
        let kind = ps_peek(st)
        let sp = ps_span(st)
        let lhs = st.arena.exprs.len - 1

        // Call: expr(args)
        if kind == TK_LPAREN {
            st = ps_advance(st)
            let ch_start = st.arena.children.len
            st = parse_call_args(st)
            let ch_count = st.arena.children.len - ch_start
            st = ps_expect(st, TK_RPAREN)
            st = ps_add_expr(st, ExprNode { kind: EK_CALL, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: lhs, right: NO_NODE, extra: NO_NODE, children_start: ch_start, children_count: ch_count })
            continue
        }

        // Field access / method call
        if kind == TK_DOT {
            if ps_peek_at(st, 1) == TK_DOT { break }
            st = ps_advance(st)
            if ps_peek(st) == TK_AWAIT {
                st = ps_advance(st)
                st = ps_add_expr(st, ExprNode { kind: EK_AWAIT, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: lhs, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
                continue
            }
            st = ps_expect_ident(st)
            let field = ps_last_ident(st)
            if ps_peek(st) == TK_LPAREN {
                st = ps_advance(st)
                let ch_start = st.arena.children.len
                st = parse_call_args(st)
                let ch_count = st.arena.children.len - ch_start
                st = ps_expect(st, TK_RPAREN)
                // Trailing closure
                if ps_peek(st) == TK_LBRACE && looks_like_closure(st) {
                    st = parse_closure(st)
                    let cl = st.arena.exprs.len - 1
                    st = ps_add_child(st, cl)
                    let ch_count2 = st.arena.children.len - ch_start
                    st = ps_add_expr(st, ExprNode { kind: EK_METHOD_CALL, span: sp, int_val: 0, float_val: 0.0, str_val: field, left: lhs, right: NO_NODE, extra: NO_NODE, children_start: ch_start, children_count: ch_count2 })
                } else {
                    st = ps_add_expr(st, ExprNode { kind: EK_METHOD_CALL, span: sp, int_val: 0, float_val: 0.0, str_val: field, left: lhs, right: NO_NODE, extra: NO_NODE, children_start: ch_start, children_count: ch_count })
                }
            } else if ps_peek(st) == TK_LBRACE && looks_like_closure(st) {
                st = parse_closure(st)
                let cl = st.arena.exprs.len - 1
                let ch_start = st.arena.children.len
                st = ps_add_child(st, cl)
                st = ps_add_expr(st, ExprNode { kind: EK_METHOD_CALL, span: sp, int_val: 0, float_val: 0.0, str_val: field, left: lhs, right: NO_NODE, extra: NO_NODE, children_start: ch_start, children_count: 1 })
            } else {
                st = ps_add_expr(st, ExprNode { kind: EK_FIELD_ACCESS, span: sp, int_val: 0, float_val: 0.0, str_val: field, left: lhs, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
            }
            continue
        }

        // Index: expr[idx]
        if kind == TK_LBRACKET {
            if ps_peek_at(st, 1) == TK_RBRACKET { break }
            st = ps_advance(st)
            st = parse_expr(st)
            let idx_expr = st.arena.exprs.len - 1
            st = ps_expect(st, TK_RBRACKET)
            st = ps_add_expr(st, ExprNode { kind: EK_INDEX, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: lhs, right: idx_expr, extra: NO_NODE, children_start: 0, children_count: 0 })
            continue
        }

        // Try: expr?
        if kind == TK_QUESTION {
            st = ps_advance(st)
            st = ps_add_expr(st, ExprNode { kind: EK_TRY, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: lhs, right: NO_NODE, extra: NO_NODE, children_start: 0, children_count: 0 })
            continue
        }

        break
    }
    st
}

fn parse_call_args(s: PS) -> PS {
    var st = s
    while ps_peek(st) != TK_RPAREN && !ps_at_eof(st) {
        st = parse_expr(st)
        let val = st.arena.exprs.len - 1
        st = ps_add_child(st, val)
        if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
    }
    st
}

// ── If Expression ────────────────────────────────────────────────

fn parse_if_expr(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_IF)

    // if let
    if ps_peek(st) == TK_LET {
        st = ps_advance(st)
        st = parse_pattern(st)
        let pat = st.arena.patterns.len - 1
        st = ps_expect(st, TK_EQ)
        st = parse_expr(st)
        let scrutinee = st.arena.exprs.len - 1
        let then_start = st.arena.stmts.len
        st = parse_block(st)
        let then_count = st.arena.stmts.len - then_start
        var else_id = NO_NODE
        if ps_peek(st) == TK_ELSE {
            st = ps_advance(st)
            if ps_peek(st) == TK_IF {
                st = parse_if_expr(st)
                let else_if = st.arena.exprs.len - 1
                st = ps_add_else_branch(st, ElseBranchNode { kind: EB_ELSE_IF, target: else_if, count: 0 })
                else_id = st.arena.else_branches.len - 1
            } else {
                let else_start = st.arena.stmts.len
                st = parse_block(st)
                let else_count = st.arena.stmts.len - else_start
                st = ps_add_else_branch(st, ElseBranchNode { kind: EB_BLOCK, target: else_start, count: else_count })
                else_id = st.arena.else_branches.len - 1
            }
        }
        return ps_add_expr(st, ExprNode { kind: EK_IF_LET, span: sp, int_val: pat, float_val: 0.0, str_val: "", left: scrutinee, right: then_start, extra: else_id, children_start: then_start, children_count: then_count })
    }

    st = parse_expr(st)
    let cond = st.arena.exprs.len - 1
    let then_start = st.arena.stmts.len
    st = parse_block(st)
    let then_count = st.arena.stmts.len - then_start
    var else_id = NO_NODE
    if ps_peek(st) == TK_ELSE {
        st = ps_advance(st)
        if ps_peek(st) == TK_IF {
            st = parse_if_expr(st)
            let else_if = st.arena.exprs.len - 1
            st = ps_add_else_branch(st, ElseBranchNode { kind: EB_ELSE_IF, target: else_if, count: 0 })
            else_id = st.arena.else_branches.len - 1
        } else {
            let else_start = st.arena.stmts.len
            st = parse_block(st)
            let else_count = st.arena.stmts.len - else_start
            st = ps_add_else_branch(st, ElseBranchNode { kind: EB_BLOCK, target: else_start, count: else_count })
            else_id = st.arena.else_branches.len - 1
        }
    }
    ps_add_expr(st, ExprNode { kind: EK_IF, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: cond, right: then_start, extra: else_id, children_start: then_start, children_count: then_count })
}

// ── Match Expression ─────────────────────────────────────────────

fn parse_match_expr(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_MATCH)
    st = parse_expr(st)
    let subject = st.arena.exprs.len - 1
    st = ps_expect(st, TK_LBRACE)
    let arms_start = st.arena.match_arms.len
    st = parse_match_arms(st)
    let arms_count = st.arena.match_arms.len - arms_start
    st = ps_expect(st, TK_RBRACE)
    ps_add_expr(st, ExprNode { kind: EK_MATCH, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: subject, right: NO_NODE, extra: NO_NODE, children_start: arms_start, children_count: arms_count })
}

fn parse_match_arms(s: PS) -> PS {
    var st = s
    while ps_peek(st) != TK_RBRACE && !ps_at_eof(st) {
        let asp = ps_span(st)
        st = parse_pattern(st)
        let pat = st.arena.patterns.len - 1
        st = ps_expect(st, TK_ARROW)
        // Match arm body: block or expression
        if ps_peek(st) == TK_LBRACE {
            let body_start = st.arena.stmts.len
            st = parse_block(st)
            let body_count = st.arena.stmts.len - body_start
            st = ps_add_expr(st, ExprNode { kind: EK_BLOCK, span: asp, int_val: 0, float_val: 0.0, str_val: "", left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: body_start, children_count: body_count })
        } else {
            st = parse_expr(st)
        }
        let body = st.arena.exprs.len - 1
        if ps_peek(st) == TK_COMMA { st = ps_advance(st) }
        st = ps_add_match_arm(st, MatchArmNode { pattern: pat, body: body, span: asp })
    }
    st
}

// ── Patterns ─────────────────────────────────────────────────────

fn parse_pattern(s: PS) -> PS {
    let sp = ps_span(s)
    let kind = ps_peek(s)

    if kind == TK_UNDERSCORE {
        var st = ps_advance(s)
        return ps_add_pattern(st, PatternNode { kind: PK_WILDCARD, span: sp, str_val: "", left: NO_NODE, children_start: 0, children_count: 0 })
    }
    if kind == TK_INT_LIT || kind == TK_FLOAT_LIT || kind == TK_STRING_LIT || kind == TK_TRUE || kind == TK_FALSE || kind == TK_NIL {
        var st = parse_primary(s)
        let lit = st.arena.exprs.len - 1
        return ps_add_pattern(st, PatternNode { kind: PK_LITERAL, span: sp, str_val: "", left: lit, children_start: 0, children_count: 0 })
    }
    if kind == TK_MINUS {
        var st = parse_prefix(s)
        let lit = st.arena.exprs.len - 1
        return ps_add_pattern(st, PatternNode { kind: PK_LITERAL, span: sp, str_val: "", left: lit, children_start: 0, children_count: 0 })
    }
    if kind == TK_IDENT {
        let cur = ps_cur(s)
        var st = ps_advance(s)
        let name = cur.value
        if ps_peek(st) == TK_LPAREN {
            st = ps_advance(st)
            let ch_start = st.arena.children.len
            while ps_peek(st) != TK_RPAREN && !ps_at_eof(st) {
                st = parse_pattern(st)
                st = ps_add_child(st, st.arena.patterns.len - 1)
                if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
            }
            let ch_count = st.arena.children.len - ch_start
            st = ps_expect(st, TK_RPAREN)
            return ps_add_pattern(st, PatternNode { kind: PK_VARIANT, span: sp, str_val: name, left: NO_NODE, children_start: ch_start, children_count: ch_count })
        }
        return ps_add_pattern(st, PatternNode { kind: PK_IDENT, span: sp, str_val: name, left: NO_NODE, children_start: 0, children_count: 0 })
    }
    if kind == TK_LPAREN {
        var st = ps_advance(s)
        let ch_start = st.arena.children.len
        while ps_peek(st) != TK_RPAREN && !ps_at_eof(st) {
            st = parse_pattern(st)
            st = ps_add_child(st, st.arena.patterns.len - 1)
            if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
        }
        let ch_count = st.arena.children.len - ch_start
        st = ps_expect(st, TK_RPAREN)
        return ps_add_pattern(st, PatternNode { kind: PK_TUPLE, span: sp, str_val: "", left: NO_NODE, children_start: ch_start, children_count: ch_count })
    }
    if kind == TK_DOT {
        var st = ps_advance(s)
        st = ps_expect_ident(st)
        let name = ps_last_ident(st)
        return ps_add_pattern(st, PatternNode { kind: PK_VARIANT, span: sp, str_val: name, left: NO_NODE, children_start: 0, children_count: 0 })
    }

    let cur = ps_cur(s)
    let got = token_name(kind)
    var st = ps_error(s, "expected pattern, got {got}", cur.line, cur.col)
    st = ps_advance(st)
    ps_add_pattern(st, PatternNode { kind: PK_WILDCARD, span: sp, str_val: "", left: NO_NODE, children_start: 0, children_count: 0 })
}

// ── Array Literal ────────────────────────────────────────────────

fn parse_array_literal(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_LBRACKET)
    let ch_start = st.arena.children.len
    while ps_peek(st) != TK_RBRACKET && !ps_at_eof(st) {
        st = parse_expr(st)
        st = ps_add_child(st, st.arena.exprs.len - 1)
        if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
    }
    let ch_count = st.arena.children.len - ch_start
    st = ps_expect(st, TK_RBRACKET)
    ps_add_expr(st, ExprNode { kind: EK_ARRAY, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: ch_start, children_count: ch_count })
}

// ── Map Literal ──────────────────────────────────────────────────

fn parse_map_literal(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_LBRACE)
    let ch_start = st.arena.children.len
    while ps_peek(st) != TK_RBRACE && !ps_at_eof(st) {
        st = parse_expr(st)
        st = ps_add_child(st, st.arena.exprs.len - 1)
        st = ps_expect(st, TK_COLON)
        st = parse_expr(st)
        st = ps_add_child(st, st.arena.exprs.len - 1)
        if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
    }
    let ch_count = st.arena.children.len - ch_start
    st = ps_expect(st, TK_RBRACE)
    ps_add_expr(st, ExprNode { kind: EK_MAP_LIT, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: ch_start, children_count: ch_count })
}

// ── Struct Literal ───────────────────────────────────────────────

fn parse_struct_literal(s: PS, name: String) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_LBRACE)
    let ch_start = st.arena.children.len
    var spread_expr = NO_NODE

    while ps_peek(st) != TK_RBRACE && !ps_at_eof(st) {
        if ps_peek(st) == TK_DOT_DOT {
            st = ps_advance(st)
            if ps_peek(st) == TK_DOT {
                st = ps_advance(st)
                st = parse_expr(st)
                spread_expr = st.arena.exprs.len - 1
                if ps_peek(st) == TK_COMMA { st = ps_advance(st) }
                continue
            }
        }
        st = ps_expect_ident(st)
        let fname = ps_last_ident(st)
        st = ps_expect(st, TK_COLON)
        st = parse_expr(st)
        st = ps_add_child(st, st.arena.exprs.len - 1)
        st = ps_add_string(st, fname)
        if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
    }
    let ch_count = st.arena.children.len - ch_start
    st = ps_expect(st, TK_RBRACE)
    ps_add_expr(st, ExprNode { kind: EK_STRUCT_LIT, span: sp, int_val: 0, float_val: 0.0, str_val: name, left: spread_expr, right: NO_NODE, extra: NO_NODE, children_start: ch_start, children_count: ch_count })
}

// ── String Interpolation ─────────────────────────────────────────

fn parse_interp_string(s: PS, first_text: String) -> PS {
    let sp = ps_span(s)
    var st = s
    let parts_start = st.arena.string_parts.len

    if first_text.len > 0 {
        st = ps_add_string_part(st, StringPartNode { kind: SP_LIT, str_val: first_text, expr: NO_NODE })
    }

    while true {
        st = parse_expr(st)
        let expr_id = st.arena.exprs.len - 1
        st = ps_add_string_part(st, StringPartNode { kind: SP_EXPR, str_val: "", expr: expr_id })

        let next = ps_peek(st)
        if next == TK_STRING_MID {
            let cur = ps_cur(st)
            st = ps_advance(st)
            if cur.value.len > 0 {
                st = ps_add_string_part(st, StringPartNode { kind: SP_LIT, str_val: cur.value, expr: NO_NODE })
            }
        } else if next == TK_STRING_END {
            let cur = ps_cur(st)
            st = ps_advance(st)
            if cur.value.len > 0 {
                st = ps_add_string_part(st, StringPartNode { kind: SP_LIT, str_val: cur.value, expr: NO_NODE })
            }
            break
        } else {
            let cur = ps_cur(st)
            st = ps_error(st, "expected string continuation", cur.line, cur.col)
            break
        }
    }

    let parts_count = st.arena.string_parts.len - parts_start
    ps_add_expr(st, ExprNode { kind: EK_INTERPOLATION, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: NO_NODE, right: NO_NODE, extra: NO_NODE, children_start: parts_start, children_count: parts_count })
}

// ── Closure ──────────────────────────────────────────────────────

fn parse_closure(s: PS) -> PS {
    let sp = ps_span(s)
    var st = ps_expect(s, TK_LBRACE)

    let cp_start = st.arena.closure_params.len
    if ps_peek(st) == TK_ARROW {
        st = ps_advance(st)
    } else if ps_peek(st) == TK_IDENT || ps_peek(st) == TK_UNDERSCORE {
        while true {
            var pname = ""
            if ps_peek(st) == TK_UNDERSCORE { st = ps_advance(st); pname = "_" }
            else { st = ps_expect_ident(st); pname = ps_last_ident(st) }
            var ptype = NO_NODE
            if ps_peek(st) == TK_COLON {
                st = ps_advance(st)
                st = parse_type_expr(st)
                ptype = st.arena.types.len - 1
            }
            st = ps_add_closure_param(st, ClosureParamNode { name: pname, type_idx: ptype })
            if ps_peek(st) == TK_COMMA { st = ps_advance(st); continue }
            if ps_peek(st) == TK_ARROW { st = ps_advance(st); break }
            break
        }
    }
    let cp_count = st.arena.closure_params.len - cp_start

    let body_start = st.arena.stmts.len
    while ps_peek(st) != TK_RBRACE && !ps_at_eof(st) {
        st = parse_stmt(st)
    }
    let body_count = st.arena.stmts.len - body_start
    st = ps_expect(st, TK_RBRACE)

    ps_add_expr(st, ExprNode { kind: EK_CLOSURE, span: sp, int_val: 0, float_val: 0.0, str_val: "", left: NO_NODE, right: NO_NODE, extra: cp_start, children_start: body_start, children_count: body_count })
}

// ══════════════════════════════════════════════════════════════════════
//  Type Expression Parsing
// ══════════════════════════════════════════════════════════════════════

fn parse_type_expr(s: PS) -> PS {
    let sp = ps_span(s)

    // Slice: []T
    if ps_peek(s) == TK_LBRACKET {
        var st = ps_advance(s)
        st = ps_expect(st, TK_RBRACKET)
        st = parse_type_expr(st)
        let elem = st.arena.types.len - 1
        st = ps_add_type(st, TypeNode { kind: TEK_SLICE, span: sp, str_val: "", left: elem, children_start: 0, children_count: 0 })
        if ps_peek(st) == TK_QUESTION {
            st = ps_advance(st)
            let inner = st.arena.types.len - 1
            st = ps_add_type(st, TypeNode { kind: TEK_OPTIONAL, span: sp, str_val: "", left: inner, children_start: 0, children_count: 0 })
        }
        return st
    }

    // Tuple: (T, U)
    if ps_peek(s) == TK_LPAREN {
        var st = ps_advance(s)
        let ch_start = st.arena.children.len
        while ps_peek(st) != TK_RPAREN && !ps_at_eof(st) {
            st = parse_type_expr(st)
            st = ps_add_child(st, st.arena.types.len - 1)
            if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
        }
        let ch_count = st.arena.children.len - ch_start
        st = ps_expect(st, TK_RPAREN)
        st = ps_add_type(st, TypeNode { kind: TEK_TUPLE, span: sp, str_val: "", left: NO_NODE, children_start: ch_start, children_count: ch_count })
        if ps_peek(st) == TK_QUESTION {
            st = ps_advance(st)
            let inner = st.arena.types.len - 1
            st = ps_add_type(st, TypeNode { kind: TEK_OPTIONAL, span: sp, str_val: "", left: inner, children_start: 0, children_count: 0 })
        }
        return st
    }

    // Function type: fn(T) -> U
    if ps_peek(s) == TK_FN {
        var st = ps_advance(s)
        st = ps_expect(st, TK_LPAREN)
        let ch_start = st.arena.children.len
        while ps_peek(st) != TK_RPAREN && !ps_at_eof(st) {
            st = parse_type_expr(st)
            st = ps_add_child(st, st.arena.types.len - 1)
            if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
        }
        let ch_count = st.arena.children.len - ch_start
        st = ps_expect(st, TK_RPAREN)
        st = ps_expect(st, TK_ARROW)
        st = parse_type_expr(st)
        let ret = st.arena.types.len - 1
        return ps_add_type(st, TypeNode { kind: TEK_FUNCTION, span: sp, str_val: "", left: ret, children_start: ch_start, children_count: ch_count })
    }

    // Named or generic
    var st = ps_expect_ident(s)
    let name = ps_last_ident(st)

    if ps_peek(st) == TK_LT {
        st = ps_advance(st)
        let ch_start = st.arena.children.len
        while ps_peek(st) != TK_GT && !ps_at_eof(st) {
            st = parse_type_expr(st)
            st = ps_add_child(st, st.arena.types.len - 1)
            if ps_peek(st) == TK_COMMA { st = ps_advance(st) } else { break }
        }
        let ch_count = st.arena.children.len - ch_start
        st = ps_expect(st, TK_GT)
        st = ps_add_type(st, TypeNode { kind: TEK_GENERIC, span: sp, str_val: name, left: NO_NODE, children_start: ch_start, children_count: ch_count })
    } else {
        st = ps_add_type(st, TypeNode { kind: TEK_NAMED, span: sp, str_val: name, left: NO_NODE, children_start: 0, children_count: 0 })
    }

    // Optional: T?
    if ps_peek(st) == TK_QUESTION {
        st = ps_advance(st)
        let inner = st.arena.types.len - 1
        st = ps_add_type(st, TypeNode { kind: TEK_OPTIONAL, span: sp, str_val: "", left: inner, children_start: 0, children_count: 0 })
    }

    st
}

// ══════════════════════════════════════════════════════════════════════
//  Heuristics
// ══════════════════════════════════════════════════════════════════════

fn looks_like_struct_lit(s: PS) -> bool {
    if ps_peek_at(s, 1) == TK_IDENT && ps_peek_at(s, 2) == TK_COLON { return true }
    if ps_peek_at(s, 1) == TK_DOT_DOT { return true }
    false
}

fn looks_like_map_lit(s: PS) -> bool {
    let t1 = ps_peek_at(s, 1)
    if t1 == TK_STRING_LIT && ps_peek_at(s, 2) == TK_COLON { return true }
    if t1 == TK_INT_LIT && ps_peek_at(s, 2) == TK_COLON { return true }
    false
}

fn looks_like_closure(s: PS) -> bool {
    let t1 = ps_peek_at(s, 1)
    if t1 == TK_ARROW { return true }
    if t1 == TK_IDENT || t1 == TK_UNDERSCORE {
        let t2 = ps_peek_at(s, 2)
        if t2 == TK_ARROW { return true }
        if t2 == TK_COLON || t2 == TK_COMMA {
            var i = 3
            while true {
                let tk = ps_peek_at(s, i)
                if tk == TK_ARROW { return true }
                if tk == TK_RBRACE || tk == TK_EOF { return false }
                i = i + 1
            }
        }
    }
    false
}

// ══════════════════════════════════════════════════════════════════════
//  AST Summary
// ══════════════════════════════════════════════════════════════════════

fn print_ast_summary(prog: Program) {
    let arena = prog.arena
    let total_items = arena.items.len
    var fn_count = 0
    var struct_count = 0
    var enum_count = 0
    var impl_count = 0
    var trait_count = 0
    var const_count = 0
    var type_count = 0
    var import_count = 0

    var i = 0
    while i < total_items {
        let item = arena.items[i]
        if item.kind == IK_FN         { fn_count = fn_count + 1 }
        if item.kind == IK_STRUCT     { struct_count = struct_count + 1 }
        if item.kind == IK_ENUM       { enum_count = enum_count + 1 }
        if item.kind == IK_IMPL       { impl_count = impl_count + 1 }
        if item.kind == IK_TRAIT      { trait_count = trait_count + 1 }
        if item.kind == IK_CONST      { const_count = const_count + 1 }
        if item.kind == IK_TYPE_ALIAS { type_count = type_count + 1 }
        if item.kind == IK_IMPORT     { import_count = import_count + 1 }
        i = i + 1
    }

    print("  items: {total_items} ({fn_count} functions, {struct_count} structs, {enum_count} enums, {impl_count} impls, {trait_count} traits, {const_count} consts, {type_count} type aliases, {import_count} imports)")
    print("  arena: {arena.exprs.len} exprs, {arena.stmts.len} stmts, {arena.types.len} types, {arena.patterns.len} patterns")

    i = 0
    while i < total_items {
        let item = arena.items[i]
        var kind_str = "?"
        if item.kind == IK_FN         { kind_str = "fn" }
        if item.kind == IK_STRUCT     { kind_str = "struct" }
        if item.kind == IK_ENUM       { kind_str = "enum" }
        if item.kind == IK_IMPL       { kind_str = "impl" }
        if item.kind == IK_TRAIT      { kind_str = "trait" }
        if item.kind == IK_CONST      { kind_str = "const" }
        if item.kind == IK_TYPE_ALIAS { kind_str = "type" }
        if item.kind == IK_IMPORT     { kind_str = "import" }
        print("    [{i}] {kind_str} {item.str_val}")
        i = i + 1
    }
}

fn get_parse_diagnostics(result: ParseResult) -> Diagnostics {
    result.diags
}
