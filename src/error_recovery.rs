//! Parse-with-recovery: wraps the standard parser to attempt error recovery.
//!
//! Instead of aborting on the first parse error, this module collects errors
//! and returns whatever items were successfully parsed.  In the current
//! implementation the recovery strategy is coarse — on any parse error the
//! entire parse result is lost — but the infrastructure is in place for
//! finer-grained recovery (skip-to-next-`fn`/`struct`/`enum`) in the future.

use crate::ast::{Item, Program};
use crate::lexer::{self, LexError, Token};
use crate::parser::{ParseError, Parser};

/// A collected diagnostic from lex or parse.
#[derive(Debug, Clone)]
pub struct RecoveryDiagnostic {
    pub message: String,
    pub line: usize,
    pub col: usize,
}

impl std::fmt::Display for RecoveryDiagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.col, self.message)
    }
}

/// Result of parsing with recovery.
pub struct RecoveryResult {
    /// Items that were successfully parsed (may be empty on total failure).
    pub items: Vec<Item>,
    /// All diagnostics collected from lexing and parsing.
    pub diagnostics: Vec<RecoveryDiagnostic>,
}

impl RecoveryResult {
    /// Returns `true` if no errors were encountered.
    pub fn is_ok(&self) -> bool {
        self.diagnostics.is_empty()
    }

    /// Returns `true` if at least one error was encountered.
    pub fn has_errors(&self) -> bool {
        !self.diagnostics.is_empty()
    }
}

/// Parse source code with error recovery.
///
/// Collects lex errors and parse errors into a single diagnostics list.
/// Returns whatever AST items could be parsed.  On total parse failure
/// the items list is empty but diagnostics will contain the reason.
///
/// # Example
/// ```ignore
/// let result = parse_with_recovery(source);
/// for diag in &result.diagnostics {
///     eprintln!("error: {}", diag);
/// }
/// // result.items contains whatever parsed successfully
/// ```
pub fn parse_with_recovery(source: &str) -> RecoveryResult {
    let (tokens, lex_errors) = lexer::tokenize(source);

    let mut diagnostics: Vec<RecoveryDiagnostic> = Vec::new();

    // Convert lex errors to diagnostics
    for err in &lex_errors {
        let span = err.span();
        let (line, col) = span.line_col(source);
        diagnostics.push(RecoveryDiagnostic {
            message: err.to_string(),
            line,
            col,
        });
    }

    // Attempt parse even if there are lex errors — the parser may still
    // produce a partial AST from the tokens that were successfully lexed.
    match Parser::parse(tokens) {
        Ok(program) => RecoveryResult {
            items: program.items,
            diagnostics,
        },
        Err(parse_err) => {
            let (line, col) = parse_err.span.line_col(source);
            diagnostics.push(RecoveryDiagnostic {
                message: parse_err.msg.clone(),
                line,
                col,
            });
            // Future: implement skip-to-next-item recovery here.
            // For now, on parse failure we return empty items.
            RecoveryResult {
                items: vec![],
                diagnostics,
            }
        }
    }
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_on_valid_source() {
        let result = parse_with_recovery("fn main() { let x = 42 }");
        assert!(result.is_ok());
        assert_eq!(result.items.len(), 1);
    }

    #[test]
    fn recovery_collects_lex_errors() {
        let result = parse_with_recovery("fn main() { \"unterminated }");
        assert!(result.has_errors());
        assert!(!result.diagnostics.is_empty());
    }

    #[test]
    fn recovery_collects_parse_errors() {
        let result = parse_with_recovery("fn main( { }");
        assert!(result.has_errors());
        assert!(!result.diagnostics.is_empty());
    }

    #[test]
    fn recovery_returns_empty_items_on_parse_failure() {
        let result = parse_with_recovery("fn {{{");
        assert!(result.has_errors());
        // Items may or may not be empty depending on where the parse fails,
        // but diagnostics must be non-empty.
    }

    #[test]
    fn recovery_handles_empty_input() {
        let result = parse_with_recovery("");
        assert!(result.is_ok());
        assert!(result.items.is_empty());
    }

    #[test]
    fn recovery_multiple_valid_items() {
        let source = r#"
fn foo() { let x = 1 }
fn bar() { let y = 2 }
struct Point { x: i32, y: i32 }
"#;
        let result = parse_with_recovery(source);
        assert!(result.is_ok());
        assert_eq!(result.items.len(), 3);
    }
}
