// lexer.tl -- Tallow self-hosted lexer (tokenizer)
//
// Tokenizes Tallow source code into a flat token stream.
// Handles all token types defined in types.tl including:
//   - Keywords, identifiers, number/string literals
//   - Single-char and multi-char operators
//   - Compound assignment operators
//   - String interpolation (TK_STRING_START / TK_STRING_MID / TK_STRING_END)
//   - Line comments (//) and nested block comments (/* */)
//   - Escape sequences in strings (\n \t \r \\ \" \0 \{ \})
//
// NOTE: Tallow's interpreter uses value semantics for struct method calls,
// so `self` mutations do not propagate. This lexer uses a single procedural
// function with all mutable state in local variables, matching the pattern
// used by examples/self_host.tl.

import types

// ── Character Classification ──────────────────────────────

fn is_digit(ch: String) -> bool {
    ch == "0" || ch == "1" || ch == "2" || ch == "3" || ch == "4" ||
    ch == "5" || ch == "6" || ch == "7" || ch == "8" || ch == "9"
}

fn is_alpha(ch: String) -> bool {
    ch == "_" ||
    ch == "a" || ch == "b" || ch == "c" || ch == "d" || ch == "e" ||
    ch == "f" || ch == "g" || ch == "h" || ch == "i" || ch == "j" ||
    ch == "k" || ch == "l" || ch == "m" || ch == "n" || ch == "o" ||
    ch == "p" || ch == "q" || ch == "r" || ch == "s" || ch == "t" ||
    ch == "u" || ch == "v" || ch == "w" || ch == "x" || ch == "y" ||
    ch == "z" ||
    ch == "A" || ch == "B" || ch == "C" || ch == "D" || ch == "E" ||
    ch == "F" || ch == "G" || ch == "H" || ch == "I" || ch == "J" ||
    ch == "K" || ch == "L" || ch == "M" || ch == "N" || ch == "O" ||
    ch == "P" || ch == "Q" || ch == "R" || ch == "S" || ch == "T" ||
    ch == "U" || ch == "V" || ch == "W" || ch == "X" || ch == "Y" ||
    ch == "Z"
}

fn is_alnum(ch: String) -> bool {
    is_digit(ch) || is_alpha(ch)
}

fn is_hex_digit(ch: String) -> bool {
    is_digit(ch) ||
    ch == "a" || ch == "b" || ch == "c" || ch == "d" || ch == "e" || ch == "f" ||
    ch == "A" || ch == "B" || ch == "C" || ch == "D" || ch == "E" || ch == "F"
}

fn is_octal_digit(ch: String) -> bool {
    ch == "0" || ch == "1" || ch == "2" || ch == "3" ||
    ch == "4" || ch == "5" || ch == "6" || ch == "7"
}

// ── Helper: single character at position ──────────────────

fn ch_at(source: String, pos: i32) -> String {
    if pos >= source.len { return "" }
    source.substring(pos, pos + 1)
}

// ── Main Lexer Function ──────────────────────────────────
//
// All mutable state is local. No struct methods are used.
// This avoids Tallow's value-semantics limitation on self.

fn lex(source: String, filename: String) -> []Token {
    var pos = 0
    var line = 1
    var col = 1
    var tokens: []Token = []
    let slen = source.len

    // String interpolation state:
    // interp_stack is an array of brace-depth counters.
    // Non-empty means we are inside an interpolated expression.
    var interp_stack: []i32 = []
    // When true, the next iteration should resume scanning a string body
    var in_string_resume = false

    while pos < slen || in_string_resume {

        // ── String continuation after interpolation ──
        if in_string_resume {
            in_string_resume = false
            // Scan the rest of the string after `}`
            let cont_line = line
            let cont_col = col
            var cont_val = ""
            var cont_done = false
            while pos < slen && !cont_done {
                let c = ch_at(source, pos)
                if c == "\"" {
                    // End of string
                    pos = pos + 1
                    col = col + 1
                    tokens = tokens + [new_token(TK_STRING_END, cont_val, cont_line, cont_col)]
                    cont_done = true
                } else if c == "\\" {
                    // Escape
                    pos = pos + 1
                    col = col + 1
                    if pos < slen {
                        let esc = ch_at(source, pos)
                        pos = pos + 1
                        col = col + 1
                        if esc == "n" { cont_val = cont_val + "\n" }
                        else if esc == "t" { cont_val = cont_val + "\t" }
                        else if esc == "r" { cont_val = cont_val + "\r" }
                        else if esc == "\\" { cont_val = cont_val + "\\" }
                        else if esc == "\"" { cont_val = cont_val + "\"" }
                        else if esc == "0" { cont_val = cont_val + "\0" }
                        else if esc == "\{" { cont_val = cont_val + "\{" }
                        else if esc == "\}" { cont_val = cont_val + "\}" }
                        else { cont_val = cont_val + esc }
                    }
                } else if c == "\{" {
                    // Another interpolation
                    pos = pos + 1
                    col = col + 1
                    tokens = tokens + [new_token(TK_STRING_MID, cont_val, cont_line, cont_col)]
                    cont_val = ""
                    interp_stack = interp_stack + [0]
                    cont_done = true
                } else {
                    cont_val = cont_val + c
                    pos = pos + 1
                    if c == "\n" { line = line + 1; col = 1 }
                    else { col = col + 1 }
                }
            }
            if !cont_done {
                // Unterminated string
                tokens = tokens + [new_token(TK_STRING_END, cont_val, cont_line, cont_col)]
            }
            continue
        }

        // ── Skip whitespace and comments ──
        var skipping = true
        while skipping && pos < slen {
            let c = ch_at(source, pos)
            if c == " " || c == "\t" || c == "\r" {
                pos = pos + 1
                col = col + 1
            } else if c == "\n" {
                pos = pos + 1
                line = line + 1
                col = 1
            } else if c == "/" && ch_at(source, pos + 1) == "/" {
                // Line comment
                pos = pos + 2
                col = col + 2
                while pos < slen && ch_at(source, pos) != "\n" {
                    pos = pos + 1
                    col = col + 1
                }
            } else if c == "/" && ch_at(source, pos + 1) == "*" {
                // Block comment (nestable)
                pos = pos + 2
                col = col + 2
                var depth = 1
                while pos < slen && depth > 0 {
                    let bc = ch_at(source, pos)
                    if bc == "/" && ch_at(source, pos + 1) == "*" {
                        depth = depth + 1
                        pos = pos + 2
                        col = col + 2
                    } else if bc == "*" && ch_at(source, pos + 1) == "/" {
                        depth = depth - 1
                        pos = pos + 2
                        col = col + 2
                    } else {
                        if bc == "\n" { line = line + 1; col = 1 }
                        else { col = col + 1 }
                        pos = pos + 1
                    }
                }
            } else {
                skipping = false
            }
        }

        if pos >= slen { break }

        let start_line = line
        let start_col = col
        let c0 = ch_at(source, pos)
        let c1 = ch_at(source, pos + 1)

        // ── Numbers ──
        if is_digit(c0) {
            var num = ""
            var is_float = false

            // Check 0x, 0b, 0o prefixes
            if c0 == "0" && (c1 == "x" || c1 == "X") {
                pos = pos + 2
                col = col + 2
                while pos < slen {
                    let hc = ch_at(source, pos)
                    if is_hex_digit(hc) {
                        num = num + hc
                        pos = pos + 1
                        col = col + 1
                    } else if hc == "_" {
                        pos = pos + 1
                        col = col + 1
                    } else { break }
                }
                tokens = tokens + [new_token(TK_INT_LIT, num, start_line, start_col)]
                continue
            }
            if c0 == "0" && (c1 == "b" || c1 == "B") {
                pos = pos + 2
                col = col + 2
                while pos < slen {
                    let bc = ch_at(source, pos)
                    if bc == "0" || bc == "1" {
                        num = num + bc
                        pos = pos + 1
                        col = col + 1
                    } else if bc == "_" {
                        pos = pos + 1
                        col = col + 1
                    } else { break }
                }
                tokens = tokens + [new_token(TK_INT_LIT, num, start_line, start_col)]
                continue
            }
            if c0 == "0" && (c1 == "o" || c1 == "O") {
                pos = pos + 2
                col = col + 2
                while pos < slen {
                    let oc = ch_at(source, pos)
                    if is_octal_digit(oc) {
                        num = num + oc
                        pos = pos + 1
                        col = col + 1
                    } else if oc == "_" {
                        pos = pos + 1
                        col = col + 1
                    } else { break }
                }
                tokens = tokens + [new_token(TK_INT_LIT, num, start_line, start_col)]
                continue
            }

            // Decimal integer or float
            while pos < slen {
                let dc = ch_at(source, pos)
                if is_digit(dc) {
                    num = num + dc
                    pos = pos + 1
                    col = col + 1
                } else if dc == "_" {
                    pos = pos + 1
                    col = col + 1
                } else if dc == "." {
                    // Check for .. range operator
                    if ch_at(source, pos + 1) == "." { break }
                    // Check that next char after dot is a digit
                    if !is_digit(ch_at(source, pos + 1)) { break }
                    if is_float { break }
                    is_float = true
                    num = num + "."
                    pos = pos + 1
                    col = col + 1
                } else { break }
            }

            // Scientific notation
            if pos < slen && is_float {
                let ec = ch_at(source, pos)
                if ec == "e" || ec == "E" {
                    num = num + ec
                    pos = pos + 1
                    col = col + 1
                    if pos < slen {
                        let sc = ch_at(source, pos)
                        if sc == "+" || sc == "-" {
                            num = num + sc
                            pos = pos + 1
                            col = col + 1
                        }
                    }
                    while pos < slen && is_digit(ch_at(source, pos)) {
                        num = num + ch_at(source, pos)
                        pos = pos + 1
                        col = col + 1
                    }
                }
            }

            if is_float {
                tokens = tokens + [new_token(TK_FLOAT_LIT, num, start_line, start_col)]
            } else {
                tokens = tokens + [new_token(TK_INT_LIT, num, start_line, start_col)]
            }
            continue
        }

        // ── Strings ──
        if c0 == "\"" {
            pos = pos + 1   // skip opening "
            col = col + 1
            var str_val = ""
            var str_done = false
            while pos < slen && !str_done {
                let sc = ch_at(source, pos)
                if sc == "\"" {
                    // End of string
                    pos = pos + 1
                    col = col + 1
                    tokens = tokens + [new_token(TK_STRING_LIT, str_val, start_line, start_col)]
                    str_done = true
                } else if sc == "\\" {
                    // Escape
                    pos = pos + 1
                    col = col + 1
                    if pos < slen {
                        let esc = ch_at(source, pos)
                        pos = pos + 1
                        col = col + 1
                        if esc == "n" { str_val = str_val + "\n" }
                        else if esc == "t" { str_val = str_val + "\t" }
                        else if esc == "r" { str_val = str_val + "\r" }
                        else if esc == "\\" { str_val = str_val + "\\" }
                        else if esc == "\"" { str_val = str_val + "\"" }
                        else if esc == "0" { str_val = str_val + "\0" }
                        else if esc == "\{" { str_val = str_val + "\{" }
                        else if esc == "\}" { str_val = str_val + "\}" }
                        else { str_val = str_val + esc }
                    }
                } else if sc == "\{" {
                    // Interpolation start
                    pos = pos + 1
                    col = col + 1
                    tokens = tokens + [new_token(TK_STRING_START, str_val, start_line, start_col)]
                    str_val = ""
                    interp_stack = interp_stack + [0]
                    str_done = true
                } else {
                    str_val = str_val + sc
                    pos = pos + 1
                    if sc == "\n" { line = line + 1; col = 1 }
                    else { col = col + 1 }
                }
            }
            continue
        }

        // ── Identifiers and keywords ──
        if is_alpha(c0) {
            var name = ""
            while pos < slen && is_alnum(ch_at(source, pos)) {
                name = name + ch_at(source, pos)
                pos = pos + 1
                col = col + 1
            }
            if name == "_" {
                tokens = tokens + [new_token(TK_UNDERSCORE, "_", start_line, start_col)]
            } else {
                let kw = keyword_kind(name)
                tokens = tokens + [new_token(kw, name, start_line, start_col)]
            }
            continue
        }

        // ── `}` might close an interpolation expression ──
        if c0 == "\}" && interp_stack.len > 0 {
            let is_len = interp_stack.len
            let top = interp_stack[is_len - 1]
            if top == 0 {
                // This `}` closes the interpolation -- resume string scanning
                pos = pos + 1
                col = col + 1
                // Pop the stack
                var ns: []i32 = []
                var si = 0
                while si < is_len - 1 {
                    ns = ns + [interp_stack[si]]
                    si = si + 1
                }
                interp_stack = ns
                in_string_resume = true
                continue
            } else {
                // Nested `}` inside interpolation expression -- decrement depth
                var ns: []i32 = []
                var si = 0
                while si < is_len - 1 {
                    ns = ns + [interp_stack[si]]
                    si = si + 1
                }
                ns = ns + [top - 1]
                interp_stack = ns
                // Fall through to emit TK_RBRACE
            }
        }

        // ── `{` inside an interpolation expression -- increment depth ──
        if c0 == "\{" && interp_stack.len > 0 {
            let is_len = interp_stack.len
            let top = interp_stack[is_len - 1]
            var ns: []i32 = []
            var si = 0
            while si < is_len - 1 {
                ns = ns + [interp_stack[si]]
                si = si + 1
            }
            ns = ns + [top + 1]
            interp_stack = ns
            // Fall through to emit TK_LBRACE
        }

        // ── Operators and punctuation ──

        // Consume the first character
        pos = pos + 1
        col = col + 1

        // Two/three character operators
        if c0 == "=" {
            if c1 == ">" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_FAT_ARROW, "=>", start_line, start_col)]; continue }
            if c1 == "=" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_EQ_EQ, "==", start_line, start_col)]; continue }
            tokens = tokens + [new_token(TK_EQ, "=", start_line, start_col)]
            continue
        }
        if c0 == "!" {
            if c1 == "=" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_BANG_EQ, "!=", start_line, start_col)]; continue }
            tokens = tokens + [new_token(TK_BANG, "!", start_line, start_col)]
            continue
        }
        if c0 == "<" {
            if c1 == "<" {
                pos = pos + 1; col = col + 1
                if ch_at(source, pos) == "=" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_SHL_EQ, "<<=", start_line, start_col)]; continue }
                tokens = tokens + [new_token(TK_SHL, "<<", start_line, start_col)]; continue
            }
            if c1 == "=" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_LT_EQ, "<=", start_line, start_col)]; continue }
            tokens = tokens + [new_token(TK_LT, "<", start_line, start_col)]
            continue
        }
        if c0 == ">" {
            if c1 == ">" {
                pos = pos + 1; col = col + 1
                if ch_at(source, pos) == "=" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_SHR_EQ, ">>=", start_line, start_col)]; continue }
                tokens = tokens + [new_token(TK_SHR, ">>", start_line, start_col)]; continue
            }
            if c1 == "=" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_GT_EQ, ">=", start_line, start_col)]; continue }
            tokens = tokens + [new_token(TK_GT, ">", start_line, start_col)]
            continue
        }
        if c0 == "-" {
            if c1 == ">" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_ARROW, "->", start_line, start_col)]; continue }
            if c1 == "=" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_MINUS_EQ, "-=", start_line, start_col)]; continue }
            tokens = tokens + [new_token(TK_MINUS, "-", start_line, start_col)]
            continue
        }
        if c0 == "+" {
            if c1 == "=" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_PLUS_EQ, "+=", start_line, start_col)]; continue }
            tokens = tokens + [new_token(TK_PLUS, "+", start_line, start_col)]
            continue
        }
        if c0 == "*" {
            if c1 == "*" {
                pos = pos + 1; col = col + 1
                if ch_at(source, pos) == "=" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_STAR_STAR_EQ, "**=", start_line, start_col)]; continue }
                tokens = tokens + [new_token(TK_STAR_STAR, "**", start_line, start_col)]; continue
            }
            if c1 == "=" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_STAR_EQ, "*=", start_line, start_col)]; continue }
            tokens = tokens + [new_token(TK_STAR, "*", start_line, start_col)]
            continue
        }
        if c0 == "/" {
            // Comments already handled above, so / here is division
            if c1 == "=" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_SLASH_EQ, "/=", start_line, start_col)]; continue }
            tokens = tokens + [new_token(TK_SLASH, "/", start_line, start_col)]
            continue
        }
        if c0 == "%" {
            if c1 == "=" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_PERCENT_EQ, "%=", start_line, start_col)]; continue }
            tokens = tokens + [new_token(TK_PERCENT, "%", start_line, start_col)]
            continue
        }
        if c0 == "&" {
            if c1 == "&" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_AMP_AMP, "&&", start_line, start_col)]; continue }
            if c1 == "=" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_AMP_EQ, "&=", start_line, start_col)]; continue }
            tokens = tokens + [new_token(TK_AMP, "&", start_line, start_col)]
            continue
        }
        if c0 == "|" {
            if c1 == "|" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_PIPE_PIPE, "||", start_line, start_col)]; continue }
            if c1 == "=" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_PIPE_EQ, "|=", start_line, start_col)]; continue }
            tokens = tokens + [new_token(TK_PIPE, "|", start_line, start_col)]
            continue
        }
        if c0 == "^" {
            if c1 == "=" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_CARET_EQ, "^=", start_line, start_col)]; continue }
            tokens = tokens + [new_token(TK_CARET, "^", start_line, start_col)]
            continue
        }
        if c0 == "." {
            if c1 == "." {
                pos = pos + 1; col = col + 1
                tokens = tokens + [new_token(TK_DOT_DOT, "..", start_line, start_col)]
                continue
            }
            tokens = tokens + [new_token(TK_DOT, ".", start_line, start_col)]
            continue
        }
        if c0 == ":" {
            if c1 == ":" { pos = pos + 1; col = col + 1; tokens = tokens + [new_token(TK_COLON_COLON, "::", start_line, start_col)]; continue }
            tokens = tokens + [new_token(TK_COLON, ":", start_line, start_col)]
            continue
        }

        // Single-character tokens
        if c0 == "("  { tokens = tokens + [new_token(TK_LPAREN,    "(", start_line, start_col)]; continue }
        if c0 == ")"  { tokens = tokens + [new_token(TK_RPAREN,    ")", start_line, start_col)]; continue }
        if c0 == "\{" { tokens = tokens + [new_token(TK_LBRACE,   "\{", start_line, start_col)]; continue }
        if c0 == "\}" { tokens = tokens + [new_token(TK_RBRACE,   "\}", start_line, start_col)]; continue }
        if c0 == "["  { tokens = tokens + [new_token(TK_LBRACKET,  "[", start_line, start_col)]; continue }
        if c0 == "]"  { tokens = tokens + [new_token(TK_RBRACKET,  "]", start_line, start_col)]; continue }
        if c0 == ","  { tokens = tokens + [new_token(TK_COMMA,     ",", start_line, start_col)]; continue }
        if c0 == ";"  { tokens = tokens + [new_token(TK_SEMI,      ";", start_line, start_col)]; continue }
        if c0 == "~"  { tokens = tokens + [new_token(TK_TILDE,     "~", start_line, start_col)]; continue }
        if c0 == "?"  { tokens = tokens + [new_token(TK_QUESTION,  "?", start_line, start_col)]; continue }
        if c0 == "@"  { tokens = tokens + [new_token(TK_AT,        "@", start_line, start_col)]; continue }
        if c0 == "#"  { tokens = tokens + [new_token(TK_HASH,      "#", start_line, start_col)]; continue }

        // Unknown character -- already consumed, skip with warning
    }

    // Append EOF
    tokens = tokens + [new_token(TK_EOF, "", line, col)]
    tokens
}
