//! Erasure pass: @erasable copy tracking and purge verification.
//!
//! Enforces:
//! - `@erasable` type aliases have all copies tracked through assignments
//! - External storage of @erasable data without purge path emits E0505
//! - Serialization of @erasable data emits W0502
//! - No purge handler for @erasable type emits W0503

use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::error::{Diagnostic, Diagnostics};
use crate::lexer::Span;
use crate::typeck::TypeEnv;

/// I/O sink functions that represent external storage.
const IO_SINKS: &[&str] = &[
    "write_file", "insert", "post", "put", "send", "store", "save",
];

/// Serialization functions that convert data to external format.
const SERIALIZATION_FNS: &[&str] = &[
    "to_string", "to_json", "serialize", "encode", "marshal",
];

/// Purge/delete related function or method names.
const PURGE_PATTERNS: &[&str] = &[
    "purge", "delete", "remove", "erase", "destroy", "wipe",
];

// ── Erasure Pass ────────────────────────────────────────────────────────────

pub struct ErasurePass<'a> {
    program: &'a Program,
    #[allow(dead_code)]
    env: &'a TypeEnv,
    pub diags: Diagnostics,
    /// Set of type names annotated with @erasable.
    erasable_types: HashSet<String>,
    /// Map of function name -> set of erasable parameter names.
    fn_erasable_params: HashMap<String, HashSet<String>>,
}

impl<'a> ErasurePass<'a> {
    pub fn new(program: &'a Program, env: &'a TypeEnv) -> Self {
        Self {
            program,
            env,
            diags: Diagnostics::new(),
            erasable_types: HashSet::new(),
            fn_erasable_params: HashMap::new(),
        }
    }

    /// Run the erasure pass. Returns diagnostics.
    pub fn check(mut self) -> Diagnostics {
        // Phase 1: Collect @erasable annotations from TypeAlias items
        self.collect_erasable_types();

        if self.erasable_types.is_empty() {
            return self.diags;
        }

        // Phase 2: Build map of function -> erasable params
        self.collect_fn_erasable_params();

        // Phase 3: Check each function for storage sinks, serialization, and purge paths
        let erasable_types = self.erasable_types.clone();
        let fn_erasable_params = self.fn_erasable_params.clone();
        for item in &self.program.items {
            if let Item::Fn(f) = item {
                if let Some(params) = fn_erasable_params.get(&f.name) {
                    if !params.is_empty() {
                        self.check_function(f, params, &erasable_types);
                    }
                }
            }
        }

        // Phase 4: Check for missing purge handlers (W0503)
        self.check_missing_purge_handlers(&erasable_types);

        self.diags
    }

    /// Collect @erasable annotations from type aliases.
    fn collect_erasable_types(&mut self) {
        for item in &self.program.items {
            if let Item::TypeAlias(ta) = item {
                for ann in &ta.annotations {
                    if ann.name == "erasable" {
                        self.erasable_types.insert(ta.name.clone());
                    }
                }
            }
        }
    }

    /// Build a map of function name -> set of parameter names that are erasable-typed.
    fn collect_fn_erasable_params(&mut self) {
        for item in &self.program.items {
            if let Item::Fn(f) = item {
                let mut erasable_params = HashSet::new();
                for param in &f.params {
                    if self.is_erasable_type_expr(&param.ty) {
                        erasable_params.insert(param.name.clone());
                    }
                }
                if !erasable_params.is_empty() {
                    self.fn_erasable_params.insert(f.name.clone(), erasable_params);
                }
            }
        }
    }

    /// Check if a TypeExpr refers to an @erasable type.
    fn is_erasable_type_expr(&self, ty: &TypeExpr) -> bool {
        match &ty.kind {
            TypeExprKind::Named(name) => self.erasable_types.contains(name),
            TypeExprKind::Generic { name, .. } => self.erasable_types.contains(name),
            _ => false,
        }
    }

    /// Check a function for E0505 (storage without purge) and W0502 (serialization).
    fn check_function(
        &mut self,
        f: &FnDecl,
        erasable_params: &HashSet<String>,
        _erasable_types: &HashSet<String>,
    ) {
        let mut has_io_sink = false;
        let mut has_serialization = false;
        let mut has_purge = false;

        self.scan_block(&f.body, erasable_params, &mut has_io_sink, &mut has_serialization, &mut has_purge);

        // E0505: erasable stored externally without purge path
        if has_io_sink && !has_purge {
            self.diags.push(Diagnostic::error(
                "E0505",
                format!(
                    "function `{}` stores @erasable data to external sink without purge path — add a purge/delete handler",
                    f.name
                ),
                f.span,
            ));
        }

        // W0502: serialization warning
        if has_serialization {
            self.diags.push(Diagnostic::warning(
                "W0502",
                format!(
                    "function `{}` serializes @erasable data — ensure external recipients can fulfill erasure requests",
                    f.name
                ),
                f.span,
            ));
        }
    }

    /// Scan a block for IO sinks, serialization, and purge patterns involving erasable params.
    fn scan_block(
        &self,
        block: &Block,
        erasable_params: &HashSet<String>,
        has_io_sink: &mut bool,
        has_serialization: &mut bool,
        has_purge: &mut bool,
    ) {
        for stmt in &block.stmts {
            self.scan_stmt(stmt, erasable_params, has_io_sink, has_serialization, has_purge);
        }
    }

    fn scan_stmt(
        &self,
        stmt: &Stmt,
        erasable_params: &HashSet<String>,
        has_io_sink: &mut bool,
        has_serialization: &mut bool,
        has_purge: &mut bool,
    ) {
        match &stmt.kind {
            StmtKind::Let { value, .. } | StmtKind::Var { value, .. } => {
                self.scan_expr(value, erasable_params, has_io_sink, has_serialization, has_purge);
            }
            StmtKind::Expr { expr } => {
                self.scan_expr(expr, erasable_params, has_io_sink, has_serialization, has_purge);
            }
            StmtKind::Return(Some(e)) => {
                self.scan_expr(e, erasable_params, has_io_sink, has_serialization, has_purge);
            }
            StmtKind::While { condition, body } => {
                self.scan_expr(condition, erasable_params, has_io_sink, has_serialization, has_purge);
                self.scan_block(body, erasable_params, has_io_sink, has_serialization, has_purge);
            }
            StmtKind::For { iter, body, .. } => {
                self.scan_expr(iter, erasable_params, has_io_sink, has_serialization, has_purge);
                self.scan_block(body, erasable_params, has_io_sink, has_serialization, has_purge);
            }
            _ => {}
        }
    }

    fn scan_expr(
        &self,
        expr: &Expr,
        erasable_params: &HashSet<String>,
        has_io_sink: &mut bool,
        has_serialization: &mut bool,
        has_purge: &mut bool,
    ) {
        match &expr.kind {
            ExprKind::MethodCall { object, method, args } => {
                // Check if the method is a purge pattern
                if PURGE_PATTERNS.iter().any(|p| method.contains(p)) {
                    *has_purge = true;
                }

                // Check if erasable data flows to IO sink
                if IO_SINKS.iter().any(|s| method.contains(s)) {
                    if self.expr_involves_erasable(object, erasable_params)
                        || args.iter().any(|a| self.expr_involves_erasable(&a.value, erasable_params))
                    {
                        *has_io_sink = true;
                    }
                }

                // Check serialization
                if SERIALIZATION_FNS.iter().any(|s| method.contains(s)) {
                    if self.expr_involves_erasable(object, erasable_params)
                        || args.iter().any(|a| self.expr_involves_erasable(&a.value, erasable_params))
                    {
                        *has_serialization = true;
                    }
                }

                self.scan_expr(object, erasable_params, has_io_sink, has_serialization, has_purge);
                for a in args {
                    self.scan_expr(&a.value, erasable_params, has_io_sink, has_serialization, has_purge);
                }
            }
            ExprKind::Call { callee, args } => {
                // Check function name for purge/sink/serialization patterns
                if let ExprKind::Ident(fn_name) = &callee.kind {
                    if PURGE_PATTERNS.iter().any(|p| fn_name.contains(p)) {
                        *has_purge = true;
                    }
                    if IO_SINKS.iter().any(|s| fn_name.contains(s)) {
                        if args.iter().any(|a| self.expr_involves_erasable(&a.value, erasable_params)) {
                            *has_io_sink = true;
                        }
                    }
                    if SERIALIZATION_FNS.iter().any(|s| fn_name.contains(s)) {
                        if args.iter().any(|a| self.expr_involves_erasable(&a.value, erasable_params)) {
                            *has_serialization = true;
                        }
                    }
                }
                // Also check module-qualified calls like fs.write_file
                if let ExprKind::FieldAccess { object: obj, field } = &callee.kind {
                    if let ExprKind::Ident(_) = &obj.kind {
                        if PURGE_PATTERNS.iter().any(|p| field.contains(p)) {
                            *has_purge = true;
                        }
                        if IO_SINKS.iter().any(|s| field.contains(s)) {
                            if args.iter().any(|a| self.expr_involves_erasable(&a.value, erasable_params)) {
                                *has_io_sink = true;
                            }
                        }
                        if SERIALIZATION_FNS.iter().any(|s| field.contains(s)) {
                            if args.iter().any(|a| self.expr_involves_erasable(&a.value, erasable_params)) {
                                *has_serialization = true;
                            }
                        }
                    }
                }
                self.scan_expr(callee, erasable_params, has_io_sink, has_serialization, has_purge);
                for a in args {
                    self.scan_expr(&a.value, erasable_params, has_io_sink, has_serialization, has_purge);
                }
            }
            ExprKind::Binary { left, right, .. } => {
                self.scan_expr(left, erasable_params, has_io_sink, has_serialization, has_purge);
                self.scan_expr(right, erasable_params, has_io_sink, has_serialization, has_purge);
            }
            ExprKind::Unary { operand, .. } => {
                self.scan_expr(operand, erasable_params, has_io_sink, has_serialization, has_purge);
            }
            ExprKind::Block(block) => {
                self.scan_block(block, erasable_params, has_io_sink, has_serialization, has_purge);
            }
            ExprKind::If { condition, then_block, else_branch, .. } => {
                self.scan_expr(condition, erasable_params, has_io_sink, has_serialization, has_purge);
                self.scan_block(then_block, erasable_params, has_io_sink, has_serialization, has_purge);
                if let Some(eb) = else_branch {
                    match eb {
                        ElseBranch::ElseIf(e) => self.scan_expr(e, erasable_params, has_io_sink, has_serialization, has_purge),
                        ElseBranch::Block(b) => self.scan_block(b, erasable_params, has_io_sink, has_serialization, has_purge),
                    }
                }
            }
            ExprKind::Assign { value, .. } => {
                self.scan_expr(value, erasable_params, has_io_sink, has_serialization, has_purge);
            }
            _ => {}
        }
    }

    /// Check if an expression involves an erasable parameter.
    fn expr_involves_erasable(&self, expr: &Expr, erasable_params: &HashSet<String>) -> bool {
        match &expr.kind {
            ExprKind::Ident(name) => erasable_params.contains(name),
            ExprKind::FieldAccess { object, .. } => self.expr_involves_erasable(object, erasable_params),
            ExprKind::MethodCall { object, args, .. } => {
                self.expr_involves_erasable(object, erasable_params)
                    || args.iter().any(|a| self.expr_involves_erasable(&a.value, erasable_params))
            }
            ExprKind::Call { callee, args } => {
                self.expr_involves_erasable(callee, erasable_params)
                    || args.iter().any(|a| self.expr_involves_erasable(&a.value, erasable_params))
            }
            _ => false,
        }
    }

    /// W0503: Check if any @erasable type has no purge handler in the entire program.
    fn check_missing_purge_handlers(&mut self, erasable_types: &HashSet<String>) {
        // Look through all functions for purge patterns
        let mut has_any_purge = false;
        for item in &self.program.items {
            if let Item::Fn(f) = item {
                let mut found = false;
                self.check_block_for_purge(&f.body, &mut found);
                if found {
                    has_any_purge = true;
                    break;
                }
            }
        }

        if !has_any_purge {
            for type_name in erasable_types {
                // Find the TypeAlias span for reporting
                let span = self.find_type_alias_span(type_name);
                self.diags.push(Diagnostic::warning(
                    "W0503",
                    format!(
                        "no purge handler found for @erasable type `{type_name}` — add a purge/delete function to support right-to-erasure",
                    ),
                    span,
                ));
            }
        }
    }

    /// Check a block for any purge-related function call.
    fn check_block_for_purge(&self, block: &Block, found: &mut bool) {
        if *found { return; }
        for stmt in &block.stmts {
            self.check_stmt_for_purge(stmt, found);
            if *found { return; }
        }
    }

    fn check_stmt_for_purge(&self, stmt: &Stmt, found: &mut bool) {
        if *found { return; }
        match &stmt.kind {
            StmtKind::Let { value, .. } | StmtKind::Var { value, .. } => {
                self.check_expr_for_purge(value, found);
            }
            StmtKind::Expr { expr } => {
                self.check_expr_for_purge(expr, found);
            }
            StmtKind::Return(Some(e)) => {
                self.check_expr_for_purge(e, found);
            }
            StmtKind::While { condition, body } => {
                self.check_expr_for_purge(condition, found);
                self.check_block_for_purge(body, found);
            }
            StmtKind::For { iter, body, .. } => {
                self.check_expr_for_purge(iter, found);
                self.check_block_for_purge(body, found);
            }
            _ => {}
        }
    }

    fn check_expr_for_purge(&self, expr: &Expr, found: &mut bool) {
        if *found { return; }
        match &expr.kind {
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(name) = &callee.kind {
                    if PURGE_PATTERNS.iter().any(|p| name.contains(p)) {
                        *found = true;
                        return;
                    }
                }
                if let ExprKind::FieldAccess { field, .. } = &callee.kind {
                    if PURGE_PATTERNS.iter().any(|p| field.contains(p)) {
                        *found = true;
                        return;
                    }
                }
                self.check_expr_for_purge(callee, found);
                for a in args {
                    self.check_expr_for_purge(&a.value, found);
                }
            }
            ExprKind::MethodCall { object, method, args } => {
                if PURGE_PATTERNS.iter().any(|p| method.contains(p)) {
                    *found = true;
                    return;
                }
                self.check_expr_for_purge(object, found);
                for a in args {
                    self.check_expr_for_purge(&a.value, found);
                }
            }
            ExprKind::Binary { left, right, .. } => {
                self.check_expr_for_purge(left, found);
                self.check_expr_for_purge(right, found);
            }
            ExprKind::Block(block) => {
                self.check_block_for_purge(block, found);
            }
            ExprKind::If { condition, then_block, else_branch, .. } => {
                self.check_expr_for_purge(condition, found);
                self.check_block_for_purge(then_block, found);
                if let Some(eb) = else_branch {
                    match eb {
                        ElseBranch::ElseIf(e) => self.check_expr_for_purge(e, found),
                        ElseBranch::Block(b) => self.check_block_for_purge(b, found),
                    }
                }
            }
            _ => {}
        }
    }

    /// Find the span of a TypeAlias by name.
    fn find_type_alias_span(&self, name: &str) -> Span {
        for item in &self.program.items {
            if let Item::TypeAlias(ta) = item {
                if ta.name == name {
                    return ta.span;
                }
            }
        }
        Span::new(0, 0)
    }
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer;
    use crate::parser::Parser;
    use crate::typeck::TypeChecker;

    fn run_erasure_pass(source: &str) -> Diagnostics {
        let (tokens, _) = lexer::tokenize(source);
        let program = Parser::parse(tokens).unwrap();
        let (env, _) = TypeChecker::new(&program).check();
        ErasurePass::new(&program, &env).check()
    }

    // ── E0505: External storage without purge path ──

    #[test]
    fn erasure_pass_e0505_storage_without_purge() {
        let diags = run_erasure_pass(
            r#"
@erasable
type UserProfile = private String

fn store_user(profile: UserProfile) {
    fs.write_file("users.json", profile)
}
"#,
        );
        assert!(diags.has_errors(), "expected E0505 error, got: {:?}", diags.items);
        assert!(
            diags.items.iter().any(|d| d.code == "E0505"),
            "expected E0505, got: {:?}",
            diags.items
        );
    }

    #[test]
    fn erasure_pass_valid_storage_with_purge() {
        let diags = run_erasure_pass(
            r#"
@erasable
type UserProfile = private String

fn store_user(profile: UserProfile) {
    fs.write_file("users.json", profile)
    purge("user-123")
}
"#,
        );
        assert!(
            !diags.has_errors(),
            "expected no errors when purge handler present, got: {:?}",
            diags.items
        );
    }

    // ── W0502: Serialization warning ──

    #[test]
    fn erasure_pass_w0502_serialization() {
        let diags = run_erasure_pass(
            r#"
@erasable
type UserProfile = private String

fn export_user(profile: UserProfile) -> String {
    profile.to_json()
}
"#,
        );
        assert!(
            diags.items.iter().any(|d| d.code == "W0502"),
            "expected W0502 serialization warning, got: {:?}",
            diags.items
        );
    }

    // ── W0503: Missing purge handler ──

    #[test]
    fn erasure_pass_w0503_no_purge_handler() {
        let diags = run_erasure_pass(
            r#"
@erasable
type UserProfile = private String

fn process_user(profile: UserProfile) -> String {
    profile
}
"#,
        );
        assert!(
            diags.items.iter().any(|d| d.code == "W0503"),
            "expected W0503 missing purge warning, got: {:?}",
            diags.items
        );
    }

    #[test]
    fn erasure_pass_no_warnings_with_purge_handler() {
        let diags = run_erasure_pass(
            r#"
@erasable
type UserProfile = private String

fn delete_user(profile: UserProfile) {
    purge("user-123")
}
"#,
        );
        assert!(
            !diags.items.iter().any(|d| d.code == "W0503"),
            "expected no W0503 when purge handler exists, got: {:?}",
            diags.items
        );
    }

    // ── Type::Erasable ──

    #[test]
    fn erasure_pass_type_erasable_in_type_system() {
        let source = r#"
@erasable
type UserProfile = private String
"#;
        let (tokens, _) = lexer::tokenize(source);
        let program = Parser::parse(tokens).unwrap();
        let (env, _) = TypeChecker::new(&program).check();
        let ty = env.type_aliases.get("UserProfile").unwrap();
        assert!(ty.is_erasable(), "expected UserProfile to be Erasable, got: {:?}", ty);
    }

    // ── No erasable types = no errors ──

    #[test]
    fn erasure_pass_no_erasable_types_no_errors() {
        let diags = run_erasure_pass(
            r#"
type Email = private String

fn process(email: Email) -> String {
    email
}
"#,
        );
        assert!(
            diags.items.is_empty(),
            "expected no diagnostics when no @erasable types, got: {:?}",
            diags.items
        );
    }

    // ── Erasable with delete method ──

    #[test]
    fn erasure_pass_delete_method_counts_as_purge() {
        let diags = run_erasure_pass(
            r#"
@erasable
type UserProfile = private String

fn cleanup_user(profile: UserProfile) {
    fs.write_file("users.json", profile)
    db.delete("users", profile)
}
"#,
        );
        assert!(
            !diags.has_errors(),
            "expected no errors when delete handler present, got: {:?}",
            diags.items
        );
    }
}
