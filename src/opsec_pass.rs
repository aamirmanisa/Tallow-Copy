//! Opsec (operational security) compartmentalization pass.
//!
//! Enforces identity isolation at compile time:
//!
//! - `@opsec(profile: "name")` assigns a function to an identity profile
//! - Cross-profile function calls produce E0900 errors
//! - Functions without `@opsec` are unrestricted (callable from any profile)
//! - Same-profile calls are always allowed

use std::collections::HashMap;

use crate::ast::*;
use crate::error::Diagnostics;
use crate::typeck::TypeEnv;

// ── Opsec Pass ──────────────────────────────────────────────────────────────

pub struct OpsecPass<'a> {
    program: &'a Program,
    #[allow(dead_code)]
    env: &'a TypeEnv,
    pub diags: Diagnostics,
    /// Maps function name -> opsec profile name.
    profile_map: HashMap<String, String>,
}

impl<'a> OpsecPass<'a> {
    pub fn new(program: &'a Program, env: &'a TypeEnv) -> Self {
        Self {
            program,
            env,
            diags: Diagnostics::new(),
            profile_map: HashMap::new(),
        }
    }

    /// Run the opsec pass. Returns diagnostics.
    pub fn check(mut self) -> Diagnostics {
        // Phase 1: Collect all @opsec annotations
        for item in &self.program.items {
            match item {
                Item::Fn(f) => self.collect_fn_annotation(f),
                Item::Impl(imp) => {
                    for m in &imp.methods {
                        self.collect_fn_annotation(m);
                    }
                }
                _ => {}
            }
        }

        // Phase 2: Validate cross-profile calls
        let profile_map = self.profile_map.clone();
        for item in &self.program.items {
            match item {
                Item::Fn(f) => self.validate_fn_body(f, &profile_map),
                Item::Impl(imp) => {
                    for m in &imp.methods {
                        self.validate_fn_body(m, &profile_map);
                    }
                }
                _ => {}
            }
        }

        self.diags
    }

    /// Extract @opsec(profile: "name") from a function declaration.
    fn collect_fn_annotation(&mut self, f: &FnDecl) {
        for ann in &f.annotations {
            if ann.name == "opsec" {
                for arg in &ann.args {
                    if arg.name == "profile" {
                        if let ExprKind::StringLit(ref s) = arg.value.kind {
                            self.profile_map.insert(f.name.clone(), s.clone());
                        }
                    }
                }
            }
        }
    }

    /// Walk a function body checking for cross-profile calls.
    fn validate_fn_body(&mut self, f: &FnDecl, profile_map: &HashMap<String, String>) {
        let caller_profile = match profile_map.get(&f.name) {
            Some(p) => p,
            // If caller has no @opsec, it's unrestricted -- skip validation
            None => return,
        };
        self.walk_block(&f.body, &f.name, caller_profile, profile_map);
    }

    fn walk_block(
        &mut self,
        block: &Block,
        caller_name: &str,
        caller_profile: &str,
        profile_map: &HashMap<String, String>,
    ) {
        for stmt in &block.stmts {
            self.walk_stmt(stmt, caller_name, caller_profile, profile_map);
        }
    }

    fn walk_stmt(
        &mut self,
        stmt: &Stmt,
        caller_name: &str,
        caller_profile: &str,
        profile_map: &HashMap<String, String>,
    ) {
        match &stmt.kind {
            StmtKind::Let { value, .. }
            | StmtKind::Var { value, .. }
            | StmtKind::LetDestructure { value, .. }
            | StmtKind::Bail(value) => {
                self.walk_expr(value, caller_name, caller_profile, profile_map);
            }
            StmtKind::Expr { expr } => {
                self.walk_expr(expr, caller_name, caller_profile, profile_map);
            }
            StmtKind::Return(Some(e)) => {
                self.walk_expr(e, caller_name, caller_profile, profile_map);
            }
            StmtKind::While { condition, body } => {
                self.walk_expr(condition, caller_name, caller_profile, profile_map);
                self.walk_block(body, caller_name, caller_profile, profile_map);
            }
            StmtKind::WhileLet { expr, body, .. } => {
                self.walk_expr(expr, caller_name, caller_profile, profile_map);
                self.walk_block(body, caller_name, caller_profile, profile_map);
            }
            StmtKind::For { iter, body, .. } => {
                self.walk_expr(iter, caller_name, caller_profile, profile_map);
                self.walk_block(body, caller_name, caller_profile, profile_map);
            }
            StmtKind::Loop { body } => {
                self.walk_block(body, caller_name, caller_profile, profile_map);
            }
            StmtKind::Return(None) | StmtKind::Break | StmtKind::Continue => {}
            StmtKind::Defer { .. } => {}
        }
    }

    fn walk_expr(
        &mut self,
        expr: &Expr,
        caller_name: &str,
        caller_profile: &str,
        profile_map: &HashMap<String, String>,
    ) {
        match &expr.kind {
            ExprKind::Call { callee, args } => {
                // Check the callee for cross-profile violation
                if let Some(callee_name) = Self::extract_fn_name(callee) {
                    if let Some(callee_profile) = profile_map.get(&callee_name) {
                        if callee_profile != caller_profile {
                            self.diags.error(
                                "E0900",
                                format!(
                                    "cross-profile call: function '{}' (profile '{}') calls '{}' (profile '{}')",
                                    caller_name, caller_profile, callee_name, callee_profile
                                ),
                                expr.span,
                            );
                        }
                    }
                    // If callee has no @opsec, it's shared -- allowed
                }
                // Walk callee and args recursively
                self.walk_expr(callee, caller_name, caller_profile, profile_map);
                for arg in args {
                    self.walk_expr(&arg.value, caller_name, caller_profile, profile_map);
                }
            }
            ExprKind::MethodCall { object, args, .. } => {
                self.walk_expr(object, caller_name, caller_profile, profile_map);
                for arg in args {
                    self.walk_expr(&arg.value, caller_name, caller_profile, profile_map);
                }
            }
            ExprKind::Binary { left, right, .. } => {
                self.walk_expr(left, caller_name, caller_profile, profile_map);
                self.walk_expr(right, caller_name, caller_profile, profile_map);
            }
            ExprKind::Unary { operand, .. } => {
                self.walk_expr(operand, caller_name, caller_profile, profile_map);
            }
            ExprKind::Block(b) => {
                self.walk_block(b, caller_name, caller_profile, profile_map);
            }
            ExprKind::If {
                condition,
                then_block,
                else_branch,
                ..
            } => {
                self.walk_expr(condition, caller_name, caller_profile, profile_map);
                self.walk_block(then_block, caller_name, caller_profile, profile_map);
                if let Some(eb) = else_branch {
                    match eb {
                        ElseBranch::Block(b) => {
                            self.walk_block(b, caller_name, caller_profile, profile_map);
                        }
                        ElseBranch::ElseIf(e) => {
                            self.walk_expr(e, caller_name, caller_profile, profile_map);
                        }
                    }
                }
            }
            ExprKind::IfLet {
                expr: scrutinee,
                then_block,
                else_branch,
                ..
            } => {
                self.walk_expr(scrutinee, caller_name, caller_profile, profile_map);
                self.walk_block(then_block, caller_name, caller_profile, profile_map);
                if let Some(eb) = else_branch {
                    match eb {
                        ElseBranch::Block(b) => {
                            self.walk_block(b, caller_name, caller_profile, profile_map);
                        }
                        ElseBranch::ElseIf(e) => {
                            self.walk_expr(e, caller_name, caller_profile, profile_map);
                        }
                    }
                }
            }
            ExprKind::Match { subject, arms } => {
                self.walk_expr(subject, caller_name, caller_profile, profile_map);
                for arm in arms {
                    self.walk_expr(&arm.body, caller_name, caller_profile, profile_map);
                }
            }
            ExprKind::Closure { body, .. } => {
                for s in body {
                    self.walk_stmt(s, caller_name, caller_profile, profile_map);
                }
            }
            ExprKind::Array(elems) => {
                for e in elems {
                    self.walk_expr(e, caller_name, caller_profile, profile_map);
                }
            }
            ExprKind::MapLit(pairs) => {
                for (k, v) in pairs {
                    self.walk_expr(k, caller_name, caller_profile, profile_map);
                    self.walk_expr(v, caller_name, caller_profile, profile_map);
                }
            }
            ExprKind::Index { object, index } => {
                self.walk_expr(object, caller_name, caller_profile, profile_map);
                self.walk_expr(index, caller_name, caller_profile, profile_map);
            }
            ExprKind::FieldAccess { object, .. } => {
                self.walk_expr(object, caller_name, caller_profile, profile_map);
            }
            ExprKind::StructLit { fields, spread, .. } => {
                for f in fields {
                    self.walk_expr(&f.value, caller_name, caller_profile, profile_map);
                }
                if let Some(s) = spread {
                    self.walk_expr(s, caller_name, caller_profile, profile_map);
                }
            }
            ExprKind::Try(inner) | ExprKind::Await(inner) => {
                self.walk_expr(inner, caller_name, caller_profile, profile_map);
            }
            ExprKind::Assign { target, value } => {
                self.walk_expr(target, caller_name, caller_profile, profile_map);
                self.walk_expr(value, caller_name, caller_profile, profile_map);
            }
            ExprKind::Cast { expr: inner, .. } => {
                self.walk_expr(inner, caller_name, caller_profile, profile_map);
            }
            _ => {}
        }
    }

    /// Extract a function name from a call expression callee.
    fn extract_fn_name(expr: &Expr) -> Option<String> {
        match &expr.kind {
            ExprKind::Ident(name) => Some(name.clone()),
            _ => None,
        }
    }
}

// ── Tests ──────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer;
    use crate::parser::Parser;
    use crate::typeck::TypeChecker;

    fn run_opsec_pass(source: &str) -> Diagnostics {
        let (tokens, _) = lexer::tokenize(source);
        let program = Parser::parse(tokens).unwrap();
        let (env, _) = TypeChecker::new(&program).check();
        OpsecPass::new(&program, &env).check()
    }

    #[test]
    fn opsec_cross_profile_call_e0900() {
        let diags = run_opsec_pass(
            r#"
@opsec(profile: "alpha")
fn alpha_work() -> String { "alpha" }

@opsec(profile: "beta")
fn beta_work() -> String { alpha_work() }

fn main() {
    let x = beta_work()
    print(x)
}
"#,
        );
        assert!(diags.has_errors(), "expected E0900 cross-profile error");
        assert!(
            diags.items.iter().any(|d| d.code == "E0900"),
            "expected E0900 code"
        );
    }

    #[test]
    fn opsec_same_profile_allowed() {
        let diags = run_opsec_pass(
            r#"
@opsec(profile: "alpha")
fn alpha_work() -> String { "alpha" }

@opsec(profile: "alpha")
fn alpha_helper() -> String { alpha_work() }

fn main() {
    let x = alpha_helper()
    print(x)
}
"#,
        );
        assert!(
            !diags.has_errors(),
            "same-profile calls should be allowed, got: {:?}",
            diags.items
        );
    }

    #[test]
    fn opsec_unrestricted_caller_ok() {
        let diags = run_opsec_pass(
            r#"
@opsec(profile: "alpha")
fn alpha_work() -> String { "alpha" }

fn main() {
    let x = alpha_work()
    print(x)
}
"#,
        );
        assert!(
            !diags.has_errors(),
            "unrestricted caller should be able to call opsec functions, got: {:?}",
            diags.items
        );
    }

    #[test]
    fn opsec_annotated_calling_non_opsec_ok() {
        let diags = run_opsec_pass(
            r#"
fn shared_util() -> String { "shared" }

@opsec(profile: "alpha")
fn alpha_work() -> String { shared_util() }

fn main() {
    let x = alpha_work()
    print(x)
}
"#,
        );
        assert!(
            !diags.has_errors(),
            "opsec function calling non-opsec should be allowed, got: {:?}",
            diags.items
        );
    }

    #[test]
    fn opsec_three_profiles_isolated() {
        let diags = run_opsec_pass(
            r#"
@opsec(profile: "alpha")
fn alpha_work() -> String { "alpha" }

@opsec(profile: "beta")
fn beta_work() -> String { "beta" }

@opsec(profile: "gamma")
fn gamma_work() -> String { alpha_work() }

fn main() {
    print("done")
}
"#,
        );
        assert!(diags.has_errors(), "gamma calling alpha should be E0900");
        assert!(
            diags.items.iter().any(|d| d.code == "E0900"),
            "expected E0900"
        );
        let e0900_count = diags.items.iter().filter(|d| d.code == "E0900").count();
        assert_eq!(e0900_count, 1, "expected exactly 1 E0900 error");
    }

    #[test]
    fn opsec_no_annotations_no_errors() {
        let diags = run_opsec_pass(
            r#"
fn helper() -> String { "help" }

fn work() -> String { helper() }

fn main() {
    let x = work()
    print(x)
}
"#,
        );
        assert!(
            !diags.has_errors(),
            "no annotations should produce no errors, got: {:?}",
            diags.items
        );
    }
}
