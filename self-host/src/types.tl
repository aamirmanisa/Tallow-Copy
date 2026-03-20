// types.tl -- Core types for the Tallow self-hosted compiler
//
// Architecture: Arena-based AST using index references.
// All AST nodes (Expr, Stmt, TypeExpr, etc.) live in flat arrays.
// Cross-references use i32 indices rather than pointers.
// This avoids recursive types and matches Tallow's value semantics.

// ── Source Location ──────────────────────────────────

struct Span {
    start: i32,
    end_pos: i32,
}

// ── Token Types ──────────────────────────────────────

// Token kind constants (integer-based for fast switching)
// Using constants grouped by category.

// -- Literals --
const TK_INT_LIT     = 1
const TK_FLOAT_LIT   = 2
const TK_STRING_LIT  = 3
const TK_BOOL_LIT    = 4

// -- String interpolation segments --
const TK_STRING_START = 5
const TK_STRING_MID   = 6
const TK_STRING_END   = 7

// -- Identifiers --
const TK_IDENT       = 10

// -- Keywords --
const TK_FN          = 20
const TK_LET         = 21
const TK_VAR         = 22
const TK_CONST       = 23
const TK_STRUCT      = 24
const TK_ENUM        = 25
const TK_IMPL        = 26
const TK_TRAIT        = 27
const TK_MATCH       = 28
const TK_IF          = 29
const TK_ELSE        = 30
const TK_FOR         = 31
const TK_WHILE       = 32
const TK_IN          = 33
const TK_RETURN      = 34
const TK_IMPORT      = 35
const TK_ASYNC       = 36
const TK_AWAIT       = 37
const TK_TRUE        = 38
const TK_FALSE       = 39
const TK_NIL         = 40
const TK_TYPE        = 41
const TK_SELF        = 42
const TK_PUB         = 43
const TK_MUT         = 44
const TK_AS          = 45
const TK_BAIL        = 46
const TK_BAIL_IF     = 47
const TK_BREAK       = 48
const TK_CONTINUE    = 49
const TK_CATCH       = 50
const TK_LOOP        = 51

// -- Privacy qualifiers --
const TK_PRIVATE     = 55
const TK_SECRET      = 56

// -- Operators --
const TK_PLUS        = 60
const TK_MINUS       = 61
const TK_STAR        = 62
const TK_SLASH       = 63
const TK_PERCENT     = 64
const TK_EQ          = 65
const TK_EQ_EQ       = 66
const TK_BANG_EQ     = 67
const TK_LT          = 68
const TK_GT          = 69
const TK_LT_EQ       = 70
const TK_GT_EQ       = 71
const TK_BANG        = 72
const TK_AMP_AMP     = 73
const TK_PIPE_PIPE   = 74
const TK_AMP         = 75
const TK_PIPE        = 76
const TK_CARET       = 77
const TK_TILDE       = 78
const TK_STAR_STAR   = 79
const TK_SHL         = 80
const TK_SHR         = 81

// -- Compound assignment --
const TK_PLUS_EQ     = 82
const TK_MINUS_EQ    = 83
const TK_STAR_EQ     = 84
const TK_SLASH_EQ    = 85
const TK_PERCENT_EQ  = 86

const TK_STAR_STAR_EQ = 87
const TK_SHL_EQ       = 88
const TK_SHR_EQ       = 89
const TK_AMP_EQ       = 90
const TK_PIPE_EQ      = 91
const TK_CARET_EQ     = 92

// -- Punctuation --
const TK_DOT         = 100
const TK_DOT_DOT     = 101
const TK_COMMA       = 102
const TK_COLON       = 103
const TK_COLON_COLON = 104
const TK_SEMI        = 105
const TK_ARROW       = 106
const TK_FAT_ARROW   = 107
const TK_QUESTION    = 108
const TK_AT          = 109
const TK_HASH        = 110
const TK_UNDERSCORE  = 111

// -- Delimiters --
const TK_LPAREN      = 120
const TK_RPAREN      = 121
const TK_LBRACE      = 122
const TK_RBRACE      = 123
const TK_LBRACKET    = 124
const TK_RBRACKET    = 125

// -- Special --
const TK_EOF         = 130

struct Token {
    kind:  i32,
    value: String,
    line:  i32,
    col:   i32,
    span:  Span,
}

// ── Keyword lookup ───────────────────────────────────

fn keyword_kind(word: String) -> i32 {
    if word == "fn"       { return TK_FN }
    if word == "let"      { return TK_LET }
    if word == "var"      { return TK_VAR }
    if word == "const"    { return TK_CONST }
    if word == "struct"   { return TK_STRUCT }
    if word == "enum"     { return TK_ENUM }
    if word == "impl"     { return TK_IMPL }
    if word == "trait"    { return TK_TRAIT }
    if word == "match"    { return TK_MATCH }
    if word == "if"       { return TK_IF }
    if word == "else"     { return TK_ELSE }
    if word == "for"      { return TK_FOR }
    if word == "while"    { return TK_WHILE }
    if word == "in"       { return TK_IN }
    if word == "return"   { return TK_RETURN }
    if word == "import"   { return TK_IMPORT }
    if word == "async"    { return TK_ASYNC }
    if word == "await"    { return TK_AWAIT }
    if word == "true"     { return TK_TRUE }
    if word == "false"    { return TK_FALSE }
    if word == "nil"      { return TK_NIL }
    if word == "type"     { return TK_TYPE }
    if word == "self"     { return TK_SELF }
    if word == "pub"      { return TK_PUB }
    if word == "mut"      { return TK_MUT }
    if word == "as"       { return TK_AS }
    if word == "bail"     { return TK_BAIL }
    if word == "bail_if"  { return TK_BAIL_IF }
    if word == "break"    { return TK_BREAK }
    if word == "continue" { return TK_CONTINUE }
    if word == "catch"    { return TK_CATCH }
    if word == "loop"     { return TK_LOOP }
    if word == "private"  { return TK_PRIVATE }
    if word == "secret"   { return TK_SECRET }
    TK_IDENT
}

fn token_name(kind: i32) -> String {
    if kind == TK_INT_LIT     { return "IntLit" }
    if kind == TK_FLOAT_LIT   { return "FloatLit" }
    if kind == TK_STRING_LIT  { return "StringLit" }
    if kind == TK_BOOL_LIT    { return "BoolLit" }
    if kind == TK_STRING_START { return "StringStart" }
    if kind == TK_STRING_MID  { return "StringMid" }
    if kind == TK_STRING_END  { return "StringEnd" }
    if kind == TK_IDENT       { return "Ident" }
    if kind == TK_FN          { return "fn" }
    if kind == TK_LET         { return "let" }
    if kind == TK_VAR         { return "var" }
    if kind == TK_CONST       { return "const" }
    if kind == TK_STRUCT      { return "struct" }
    if kind == TK_ENUM        { return "enum" }
    if kind == TK_IMPL        { return "impl" }
    if kind == TK_TRAIT       { return "trait" }
    if kind == TK_MATCH       { return "match" }
    if kind == TK_IF          { return "if" }
    if kind == TK_ELSE        { return "else" }
    if kind == TK_FOR         { return "for" }
    if kind == TK_WHILE       { return "while" }
    if kind == TK_IN          { return "in" }
    if kind == TK_RETURN      { return "return" }
    if kind == TK_IMPORT      { return "import" }
    if kind == TK_ASYNC       { return "async" }
    if kind == TK_AWAIT       { return "await" }
    if kind == TK_TRUE        { return "true" }
    if kind == TK_FALSE       { return "false" }
    if kind == TK_NIL         { return "nil" }
    if kind == TK_TYPE        { return "type" }
    if kind == TK_SELF        { return "self" }
    if kind == TK_PUB         { return "pub" }
    if kind == TK_MUT         { return "mut" }
    if kind == TK_AS          { return "as" }
    if kind == TK_BAIL        { return "bail" }
    if kind == TK_BAIL_IF     { return "bail_if" }
    if kind == TK_BREAK       { return "break" }
    if kind == TK_CONTINUE    { return "continue" }
    if kind == TK_CATCH       { return "catch" }
    if kind == TK_LOOP        { return "loop" }
    if kind == TK_PRIVATE     { return "private" }
    if kind == TK_SECRET      { return "secret" }
    if kind == TK_PLUS        { return "+" }
    if kind == TK_MINUS       { return "-" }
    if kind == TK_STAR        { return "*" }
    if kind == TK_SLASH       { return "/" }
    if kind == TK_PERCENT     { return "%" }
    if kind == TK_EQ          { return "=" }
    if kind == TK_EQ_EQ       { return "==" }
    if kind == TK_BANG_EQ     { return "!=" }
    if kind == TK_LT          { return "<" }
    if kind == TK_GT          { return ">" }
    if kind == TK_LT_EQ       { return "<=" }
    if kind == TK_GT_EQ       { return ">=" }
    if kind == TK_BANG        { return "!" }
    if kind == TK_AMP_AMP     { return "&&" }
    if kind == TK_PIPE_PIPE   { return "||" }
    if kind == TK_AMP         { return "&" }
    if kind == TK_PIPE        { return "|" }
    if kind == TK_CARET       { return "^" }
    if kind == TK_TILDE       { return "~" }
    if kind == TK_STAR_STAR   { return "**" }
    if kind == TK_SHL         { return "<<" }
    if kind == TK_SHR         { return ">>" }
    if kind == TK_PLUS_EQ     { return "+=" }
    if kind == TK_MINUS_EQ    { return "-=" }
    if kind == TK_STAR_EQ     { return "*=" }
    if kind == TK_SLASH_EQ    { return "/=" }
    if kind == TK_PERCENT_EQ  { return "%=" }
    if kind == TK_STAR_STAR_EQ { return "**=" }
    if kind == TK_SHL_EQ      { return "<<=" }
    if kind == TK_SHR_EQ      { return ">>=" }
    if kind == TK_AMP_EQ      { return "&=" }
    if kind == TK_PIPE_EQ     { return "|=" }
    if kind == TK_CARET_EQ    { return "^=" }
    if kind == TK_DOT         { return "." }
    if kind == TK_DOT_DOT     { return ".." }
    if kind == TK_COMMA       { return "," }
    if kind == TK_COLON       { return ":" }
    if kind == TK_COLON_COLON { return "::" }
    if kind == TK_SEMI        { return ";" }
    if kind == TK_ARROW       { return "->" }
    if kind == TK_FAT_ARROW   { return "=>" }
    if kind == TK_QUESTION    { return "?" }
    if kind == TK_AT          { return "@" }
    if kind == TK_HASH        { return "#" }
    if kind == TK_UNDERSCORE  { return "_" }
    if kind == TK_LPAREN      { return "(" }
    if kind == TK_RPAREN      { return ")" }
    if kind == TK_LBRACE      { return "\{" }
    if kind == TK_RBRACE      { return "\}" }
    if kind == TK_LBRACKET    { return "[" }
    if kind == TK_RBRACKET    { return "]" }
    if kind == TK_EOF         { return "EOF" }
    "???"
}

// ── AST Node Kind Constants ──────────────────────────
//
// AST nodes are stored in the Arena (below). Each node has a `kind`
// integer and several payload fields. Cross-node references use
// indices into the arena arrays.
//
// We use integer constants rather than Tallow enums because:
//  1. The arena stores heterogeneous nodes in flat arrays
//  2. Integer dispatch is how the existing self_host.tl works
//  3. No recursive type limitations

// -- Expression kinds --
const EK_INT_LIT      = 1
const EK_FLOAT_LIT    = 2
const EK_STRING_LIT   = 3
const EK_BOOL_LIT     = 4
const EK_NIL          = 5
const EK_IDENT        = 6
const EK_DOT_IDENT    = 7
const EK_BINARY       = 8
const EK_UNARY        = 9
const EK_CALL         = 10
const EK_METHOD_CALL  = 11
const EK_FIELD_ACCESS = 12
const EK_INDEX        = 13
const EK_IF           = 14
const EK_IF_LET       = 15
const EK_MATCH        = 16
const EK_BLOCK        = 17
const EK_ARRAY        = 18
const EK_MAP_LIT      = 19
const EK_TRY          = 20
const EK_AWAIT        = 21
const EK_ASSIGN       = 22
const EK_STRUCT_LIT   = 23
const EK_CAST         = 24
const EK_INTERPOLATION = 25
const EK_CLOSURE      = 26
const EK_BAIL         = 27
const EK_RANGE        = 28

// -- Statement kinds --
const SK_LET          = 40
const SK_VAR          = 41
const SK_LET_DESTRUCT = 42
const SK_EXPR         = 43
const SK_RETURN       = 44
const SK_FOR          = 45
const SK_WHILE        = 46
const SK_WHILE_LET    = 47
const SK_BAIL         = 48
const SK_BREAK        = 49
const SK_CONTINUE     = 50
const SK_LOOP         = 51

// -- Type expression kinds --
const TEK_NAMED       = 60
const TEK_GENERIC     = 61
const TEK_SLICE       = 62
const TEK_OPTIONAL    = 63
const TEK_TUPLE       = 64
const TEK_FUNCTION    = 65

// -- Item (declaration) kinds --
const IK_FN           = 80
const IK_STRUCT       = 81
const IK_ENUM         = 82
const IK_IMPL         = 83
const IK_TRAIT        = 84
const IK_CONST        = 85
const IK_TYPE_ALIAS   = 86
const IK_IMPORT       = 87

// -- Binary operator kinds --
const BOP_ADD     = 1
const BOP_SUB     = 2
const BOP_MUL     = 3
const BOP_DIV     = 4
const BOP_MOD     = 5
const BOP_EQ      = 6
const BOP_NEQ     = 7
const BOP_LT      = 8
const BOP_GT      = 9
const BOP_LTE     = 10
const BOP_GTE     = 11
const BOP_AND     = 12
const BOP_OR      = 13
const BOP_BIT_AND = 14
const BOP_BIT_OR  = 15
const BOP_BIT_XOR = 16
const BOP_SHL     = 17
const BOP_SHR     = 18
const BOP_POW     = 19
const BOP_RANGE   = 20

// -- Unary operator kinds --
const UOP_NEG     = 1
const UOP_NOT     = 2
const UOP_BIT_NOT = 3

// -- Pattern kinds --
const PK_LITERAL  = 1
const PK_IDENT    = 2
const PK_WILDCARD = 3
const PK_VARIANT  = 4
const PK_TUPLE    = 5

// -- Else branch kinds --
const EB_BLOCK    = 1
const EB_ELSE_IF  = 2

// -- String part kinds --
const SP_LIT      = 1
const SP_EXPR     = 2

// ── AST Arena ────────────────────────────────────────
//
// All AST nodes are stored in a single Arena struct. Each node type
// has its own array. References between nodes use i32 indices.
// An index of -1 means "none" (equivalent to Option::None).
//
// Multi-valued fields (e.g., a call's argument list) use a separate
// index-list array: store start index + count, then look up in the
// shared children array.

// Sentinel for "no node"
const NO_NODE = -1

// ── Expression Node ──────────────────────────────────

struct ExprNode {
    kind:       i32,      // EK_* constant
    span:       Span,
    // Payload fields -- meaning depends on kind:
    //   EK_INT_LIT:      int_val = the integer value
    //   EK_FLOAT_LIT:    float_val = the float value
    //   EK_STRING_LIT:   str_val = the string
    //   EK_BOOL_LIT:     int_val = 1 for true, 0 for false
    //   EK_IDENT:        str_val = identifier name
    //   EK_DOT_IDENT:    str_val = .variant name (without dot)
    //   EK_BINARY:       int_val = BOP_* operator, left = left expr, right = right expr
    //   EK_UNARY:        int_val = UOP_* operator, left = operand expr
    //   EK_CALL:         left = callee expr, children_start/children_count = args
    //   EK_METHOD_CALL:  left = object expr, str_val = method name, children_start/count = args
    //   EK_FIELD_ACCESS: left = object expr, str_val = field name
    //   EK_INDEX:        left = object expr, right = index expr
    //   EK_IF:           left = condition, right = then block start, extra = else branch
    //   EK_MATCH:        left = subject expr, children_start/count = arms
    //   EK_BLOCK:        children_start/count = statements
    //   EK_ARRAY:        children_start/count = elements
    //   EK_MAP_LIT:      children_start/count = key-value pairs (keys at even, values at odd)
    //   EK_TRY:          left = inner expr
    //   EK_AWAIT:        left = inner expr
    //   EK_ASSIGN:       left = target, right = value
    //   EK_STRUCT_LIT:   str_val = struct name, children_start/count = field values
    //   EK_CAST:         left = expr, right = type expr index
    //   EK_INTERPOLATION: children_start/count = string parts
    //   EK_CLOSURE:      children_start/count = body stmts, extra = param_start
    //   EK_BAIL:         left = message expr
    //   EK_RANGE:        left = start, right = end
    int_val:         i64,
    float_val:       f64,
    str_val:         String,
    left:            i32,      // index into exprs[]
    right:           i32,      // index into exprs[]
    extra:           i32,      // kind-specific auxiliary index
    children_start:  i32,      // start index into children[]
    children_count:  i32,      // number of children
}

// ── Statement Node ───────────────────────────────────

struct StmtNode {
    kind:       i32,      // SK_* constant
    span:       Span,
    // Payload fields:
    //   SK_LET:          str_val = name, left = value expr, extra = type expr (-1 if none)
    //   SK_VAR:          str_val = name, left = value expr, extra = type expr (-1 if none)
    //   SK_LET_DESTRUCT: children_start/count = names (in strings[]), left = value expr
    //   SK_EXPR:         left = the expression
    //   SK_RETURN:       left = return value expr (-1 if void)
    //   SK_FOR:          str_val = binding name, left = iterable expr, children_start/count = body stmts
    //   SK_WHILE:        left = condition expr, children_start/count = body stmts
    //   SK_WHILE_LET:    left = scrutinee expr, extra = pattern, children_start/count = body stmts
    //   SK_BAIL:         left = message expr
    //   SK_BREAK:        (no payload)
    //   SK_CONTINUE:     (no payload)
    //   SK_LOOP:         children_start/count = body stmts
    str_val:         String,
    left:            i32,
    extra:           i32,
    children_start:  i32,
    children_count:  i32,
}

// ── Type Expression Node ─────────────────────────────

struct TypeNode {
    kind:       i32,      // TEK_* constant
    span:       Span,
    // Payload fields:
    //   TEK_NAMED:    str_val = type name
    //   TEK_GENERIC:  str_val = base name, children_start/count = type arg indices
    //   TEK_SLICE:    left = element type index
    //   TEK_OPTIONAL: left = inner type index
    //   TEK_TUPLE:    children_start/count = element type indices
    //   TEK_FUNCTION: children_start/count = param types, left = return type index
    str_val:         String,
    left:            i32,
    children_start:  i32,
    children_count:  i32,
}

// ── Pattern Node ─────────────────────────────────────

struct PatternNode {
    kind:       i32,      // PK_* constant
    span:       Span,
    // Payload fields:
    //   PK_LITERAL: left = literal expr index
    //   PK_IDENT:   str_val = name
    //   PK_WILDCARD: (no payload)
    //   PK_VARIANT: str_val = variant name, children_start/count = field patterns
    //   PK_TUPLE:   children_start/count = sub-patterns
    str_val:         String,
    left:            i32,
    children_start:  i32,
    children_count:  i32,
}

// ── Match Arm ────────────────────────────────────────

struct MatchArmNode {
    pattern: i32,     // index into patterns[]
    body:    i32,     // index into exprs[]
    span:    Span,
}

// ── Call Argument ────────────────────────────────────

struct CallArgNode {
    name:  String,    // "" if positional
    value: i32,       // index into exprs[]
    span:  Span,
}

// ── Struct Literal Field ─────────────────────────────

struct StructLitFieldNode {
    name:  String,
    value: i32,       // index into exprs[]
    span:  Span,
}

// ── String Interpolation Part ────────────────────────

struct StringPartNode {
    kind:    i32,     // SP_LIT or SP_EXPR
    str_val: String,  // literal text (for SP_LIT)
    expr:    i32,     // expr index (for SP_EXPR)
}

// ── Closure Parameter ────────────────────────────────

struct ClosureParamNode {
    name:     String,
    type_idx: i32,    // index into types[], -1 if untyped
}

// ── Else Branch ──────────────────────────────────────

struct ElseBranchNode {
    kind:   i32,      // EB_BLOCK or EB_ELSE_IF
    target: i32,      // block stmt range start (for EB_BLOCK) or expr index (for EB_ELSE_IF)
    count:  i32,      // stmt count for EB_BLOCK
}

// ── Item (Top-Level Declaration) ─────────────────────

struct ItemNode {
    kind: i32,        // IK_* constant
    span: Span,
    // Which sub-struct this refers to depends on kind:
    //   IK_FN:         idx = index into fn_decls[]
    //   IK_STRUCT:     idx = index into struct_decls[]
    //   IK_ENUM:       idx = index into enum_decls[]
    //   IK_IMPL:       idx = index into impl_decls[]
    //   IK_TRAIT:      idx = index into trait_decls[]
    //   IK_CONST:      idx = index into const_decls[]
    //   IK_TYPE_ALIAS: idx = index into type_aliases[]
    //   IK_IMPORT:     str_val = import path
    idx:     i32,
    str_val: String,
}

// ── Function Declaration ─────────────────────────────

struct FnDeclNode {
    name:              String,
    is_async:          bool,
    type_params:       []String,
    return_type:       i32,      // index into types[], -1 if void
    params_start:      i32,      // index into params[]
    params_count:      i32,
    body_start:        i32,      // index into stmts[]
    body_count:        i32,
    annotations_start: i32,      // index into annotations[]
    annotations_count: i32,
    span:              Span,
}

// ── Parameter ────────────────────────────────────────

struct ParamNode {
    name:     String,
    type_idx: i32,    // index into types[]
    span:     Span,
}

// ── Struct Declaration ───────────────────────────────

struct StructDeclNode {
    name:         String,
    type_params:  []String,
    fields_start: i32,    // index into fields[]
    fields_count: i32,
    span:         Span,
}

// ── Field Declaration ────────────────────────────────

struct FieldDeclNode {
    name:        String,
    type_idx:    i32,     // index into types[]
    default_val: i32,     // index into exprs[], -1 if no default
    span:        Span,
}

// ── Enum Declaration ─────────────────────────────────

struct EnumDeclNode {
    name:           String,
    type_params:    []String,
    variants_start: i32,  // index into variants[]
    variants_count: i32,
    span:           Span,
}

// ── Enum Variant ─────────────────────────────────────

struct EnumVariantNode {
    name:         String,
    fields_start: i32,    // index into fields[], -1 if unit variant
    fields_count: i32,
    span:         Span,
}

// ── Impl Block ───────────────────────────────────────

struct ImplDeclNode {
    target_name: String,
    trait_name:  String,    // "" if not implementing a trait
    type_params: []String,
    methods_start: i32,     // index into fn_decls[]
    methods_count: i32,
    span:          Span,
}

// ── Trait Declaration ────────────────────────────────

struct TraitDeclNode {
    name:           String,
    type_params:    []String,
    methods_start:  i32,    // index into trait_methods[]
    methods_count:  i32,
    span:           Span,
}

// ── Trait Method ─────────────────────────────────────

struct TraitMethodNode {
    name:        String,
    return_type: i32,       // index into types[], -1 if void
    params_start: i32,
    params_count: i32,
    has_default: bool,
    body_start:  i32,       // -1 if no default body
    body_count:  i32,
    span:        Span,
}

// ── Const Declaration ────────────────────────────────

struct ConstDeclNode {
    name:     String,
    type_idx: i32,          // index into types[], -1 if inferred
    value:    i32,          // index into exprs[]
    span:     Span,
}

// ── Type Alias ───────────────────────────────────────

struct TypeAliasNode {
    name:      String,
    qualifier: i32,         // 0 = none, 1 = private, 2 = secret
    type_idx:  i32,         // index into types[]
    span:      Span,
}

// ── Annotation ───────────────────────────────────────

struct AnnotationNode {
    name:        String,
    args_start:  i32,       // index into annotation_args[]
    args_count:  i32,
    span:        Span,
}

struct AnnotationArgNode {
    name:  String,
    value: i32,             // index into exprs[]
    span:  Span,
}

// ── AST Arena (the central data structure) ───────────
//
// The parser populates this arena. Every add_* method returns
// the index of the newly added node. All cross-references are
// indices into these arrays.

struct Arena {
    // Core node arrays
    exprs:           []ExprNode,
    stmts:           []StmtNode,
    types:           []TypeNode,
    patterns:        []PatternNode,
    items:           []ItemNode,

    // Declaration arrays
    fn_decls:        []FnDeclNode,
    struct_decls:    []StructDeclNode,
    enum_decls:      []EnumDeclNode,
    impl_decls:      []ImplDeclNode,
    trait_decls:     []TraitDeclNode,
    const_decls:     []ConstDeclNode,
    type_aliases:    []TypeAliasNode,

    // Sub-node arrays
    params:          []ParamNode,
    fields:          []FieldDeclNode,
    variants:        []EnumVariantNode,
    match_arms:      []MatchArmNode,
    call_args:       []CallArgNode,
    struct_lit_fields: []StructLitFieldNode,
    string_parts:    []StringPartNode,
    closure_params:  []ClosureParamNode,
    else_branches:   []ElseBranchNode,
    trait_methods:   []TraitMethodNode,
    annotations:     []AnnotationNode,
    annotation_args: []AnnotationArgNode,

    // Generic children array (for variable-length child lists)
    // Stores indices that point into the appropriate node array
    children:        []i32,

    // Auxiliary string storage (for destructured let names, etc.)
    strings:         []String,
}

// ── Program (root) ───────────────────────────────────

struct Program {
    arena:       Arena,
    source_file: String,
    source_text: String,
}

// ── Diagnostic ───────────────────────────────────────

const SEV_ERROR   = 0
const SEV_WARNING = 1
const SEV_INFO    = 2

struct Diagnostic {
    severity: i32,
    code:     String,
    message:  String,
    line:     i32,
    col:      i32,
    file:     String,
}

// ── Diagnostic List ──────────────────────────────────

struct Diagnostics {
    items:      []Diagnostic,
    has_errors: bool,
}

// ── Helper: create empty arena ───────────────────────

fn new_arena() -> Arena {
    Arena {
        exprs:             [],
        stmts:             [],
        types:             [],
        patterns:          [],
        items:             [],
        fn_decls:          [],
        struct_decls:      [],
        enum_decls:        [],
        impl_decls:        [],
        trait_decls:       [],
        const_decls:       [],
        type_aliases:      [],
        params:            [],
        fields:            [],
        variants:          [],
        match_arms:        [],
        call_args:         [],
        struct_lit_fields: [],
        string_parts:      [],
        closure_params:    [],
        else_branches:     [],
        trait_methods:     [],
        annotations:       [],
        annotation_args:   [],
        children:          [],
        strings:           [],
    }
}

// ── Helper: create empty span ────────────────────────

fn new_span(start: i32, end_pos: i32) -> Span {
    Span { start: start, end_pos: end_pos }
}

// ── Helper: create a token ───────────────────────────

fn new_token(kind: i32, value: String, line: i32, col: i32) -> Token {
    Token {
        kind:  kind,
        value: value,
        line:  line,
        col:   col,
        span:  Span { start: 0, end_pos: 0 },
    }
}

// ── Helper: create empty diagnostics ─────────────────

fn new_diagnostics() -> Diagnostics {
    Diagnostics {
        items:      [],
        has_errors: false,
    }
}

// ── Helper: report a diagnostic ──────────────────────

fn report_error(diags: Diagnostics, code: String, msg: String, line: i32, col: i32, file: String) -> Diagnostics {
    let d = Diagnostic {
        severity: SEV_ERROR,
        code:     code,
        message:  msg,
        line:     line,
        col:      col,
        file:     file,
    }
    Diagnostics {
        items:      diags.items + [d],
        has_errors: true,
    }
}

fn report_warning(diags: Diagnostics, code: String, msg: String, line: i32, col: i32, file: String) -> Diagnostics {
    let d = Diagnostic {
        severity: SEV_WARNING,
        code:     code,
        message:  msg,
        line:     line,
        col:      col,
        file:     file,
    }
    Diagnostics {
        items:      diags.items + [d],
        has_errors: diags.has_errors,
    }
}

// ── Helper: print diagnostics ────────────────────────

fn print_diagnostics(diags: Diagnostics) {
    for d in diags.items {
        let sev = "info"
        if d.severity == SEV_ERROR   { sev = "error" }
        if d.severity == SEV_WARNING { sev = "warning" }
        print("{sev}[{d.code}]: {d.message}")
        print("  --> {d.file}:{d.line}:{d.col}")
    }
}

// ── Span utilities ───────────────────────────────────

fn span_text(source: String, sp: Span) -> String {
    source.substring(sp.start, sp.end_pos)
}

fn span_line_col(source: String, sp: Span) -> i32 {
    // Returns line number (1-based) for the start of span
    var line = 1
    var i = 0
    while i < sp.start {
        if source.substring(i, i + 1) == "\n" {
            line = line + 1
        }
        i = i + 1
    }
    line
}
