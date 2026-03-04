//! Agent Safety Pass — L1-L5 autonomy level capability validation.
//!
//! Validates that @agent_task annotated functions do not exceed the capabilities
//! allowed by their declared autonomy level. Each level acts as a ceiling:
//!
//! - L1 (Tool): max 1 external operation, no branching, no write/store/spawn
//! - L2 (Script): fixed sequence, no conditional branching on external results, no write/store/spawn
//! - L3 (Reactive): branching allowed, write/store allowed, no spawning
//! - L4 (Autonomous): spawning allowed, planning, adaptation
//! - L5 (Self-directed): requires constitution reference
//!
//! Error codes: E0600, E0619, E0621, E0622, E0623

use crate::ast::*;
use crate::error::{Diagnostic, Diagnostics};
use crate::typeck::{AgentFunctionInfo, TypeEnv};

// ── Capability Presets ──────────────────────────────────────────────────────

/// What each autonomy level allows as a ceiling.
#[derive(Debug, Clone)]
struct AgentCapabilities {
    can_spawn: bool,
    can_write: bool,
    can_store: bool,
    can_branch_external: bool, // if/match on external operation results
    max_external_ops: Option<u32>, // L1: Some(1), others: None (unlimited)
    requires_constitution: bool,
}

impl AgentLevel {
    fn max_capabilities(&self) -> AgentCapabilities {
        match self {
            AgentLevel::L1 => AgentCapabilities {
                can_spawn: false,
                can_write: false,
                can_store: false,
                can_branch_external: false,
                max_external_ops: Some(1),
                requires_constitution: false,
            },
            AgentLevel::L2 => AgentCapabilities {
                can_spawn: false,
                can_write: false,
                can_store: false,
                can_branch_external: false,
                max_external_ops: None,
                requires_constitution: false,
            },
            AgentLevel::L3 => AgentCapabilities {
                can_spawn: false,
                can_write: true,
                can_store: true,
                can_branch_external: true,
                max_external_ops: None,
                requires_constitution: false,
            },
            AgentLevel::L4 => AgentCapabilities {
                can_spawn: true,
                can_write: true,
                can_store: true,
                can_branch_external: true,
                max_external_ops: None,
                requires_constitution: false,
            },
            AgentLevel::L5 => AgentCapabilities {
                can_spawn: true,
                can_write: true,
                can_store: true,
                can_branch_external: true,
                max_external_ops: None,
                requires_constitution: true,
            },
        }
    }
}

// ── External Operation Detection ────────────────────────────────────────────

/// Functions considered external operations (I/O, network, spawn).
fn is_external_function(name: &str) -> bool {
    matches!(
        name,
        "fetch"
            | "connect"
            | "listen"
            | "bind"
            | "write_file"
            | "create_file"
            | "delete_file"
            | "read_file"
            | "mkdir"
            | "remove_dir"
            | "spawn"
            | "spawn_agent"
            | "parallel_map"
    )
}

/// Methods considered external operations.
fn is_external_method(method: &str) -> bool {
    matches!(
        method,
        "get" | "post"
            | "put"
            | "send"
            | "connect"
            | "write"
            | "insert"
            | "delete"
            | "create"
            | "save"
            | "store"
            | "spawn"
            | "parallel_map"
            | "await_all"
            | "fetch"
            | "query"
    )
}

/// Functions/methods that are spawn operations specifically.
fn is_spawn_function(name: &str) -> bool {
    matches!(name, "spawn" | "spawn_agent" | "parallel_map")
}

fn is_spawn_method(method: &str) -> bool {
    matches!(method, "spawn" | "parallel_map" | "await_all")
}

// ── Agent Safety Pass ───────────────────────────────────────────────────────

pub struct AgentSafetyPass<'a> {
    program: &'a Program,
    env: &'a TypeEnv,
    diags: Diagnostics,
}

impl<'a> AgentSafetyPass<'a> {
    pub fn new(program: &'a Program, env: &'a TypeEnv) -> Self {
        Self {
            program,
            env,
            diags: Diagnostics::new(),
        }
    }

    pub fn check(mut self) -> Diagnostics {
        for item in &self.program.items {
            match item {
                Item::Fn(f) => self.check_function(f),
                Item::Impl(impl_block) => {
                    for method in &impl_block.methods {
                        self.check_function(method);
                    }
                }
                _ => {}
            }
        }
        self.diags
    }

    fn check_function(&mut self, f: &FnDecl) {
        // Only check @agent_task annotated functions that are registered
        let info = match self.env.agent_functions.get(&f.name) {
            Some(info) => info,
            None => return,
        };

        let caps = info.level.max_capabilities();

        // E0600: L5 agent missing constitution
        if caps.requires_constitution && info.constitution.is_none() {
            self.diags.push(
                Diagnostic::error(
                    "E0600",
                    format!(
                        "L5 ({}) agent `{}` requires a `constitution` field in @agent_task",
                        info.level.name(),
                        f.name
                    ),
                    info.span,
                )
                .with_help("Add constitution: \"path/to/constitution.md\" to @agent_task"),
            );
        }

        // E0623: Explicit permissions exceeding level ceiling
        self.check_permission_ceiling(info, &caps);

        // E0619: L1 agent has more than 1 external operation
        if let Some(max_ops) = caps.max_external_ops {
            let count = self.count_external_ops(&f.body);
            if count > max_ops {
                self.diags.push(
                    Diagnostic::error(
                        "E0619",
                        format!(
                            "L1 ({}) agent `{}` allows at most {} external operation(s), found {}",
                            info.level.name(),
                            f.name,
                            max_ops,
                            count
                        ),
                        info.span,
                    )
                    .with_help("L1 agents perform a single I/O action and return immediately"),
                );
            }
        }

        // E0621: L2 agent contains conditional branching on external results
        if !caps.can_branch_external {
            self.check_no_external_branching(&f.body, info);
        }

        // E0622: L3 agent attempts to spawn
        if !caps.can_spawn {
            self.check_no_spawn(&f.body, info);
        }
    }

    /// Check that explicit annotation permissions don't exceed level ceiling.
    fn check_permission_ceiling(&mut self, info: &AgentFunctionInfo, caps: &AgentCapabilities) {
        if info.can_write && !caps.can_write {
            self.diags.push(
                Diagnostic::error(
                    "E0623",
                    format!(
                        "explicit permission `can_write: true` exceeds level {} ({}) capabilities",
                        format!("L{}", info.level as u8 + 1),
                        info.level.name()
                    ),
                    info.span,
                )
                .with_help(format!(
                    "Level {} does not allow write operations; use L3 or higher",
                    format!("L{}", info.level as u8 + 1)
                )),
            );
        }

        if info.can_store && !caps.can_store {
            self.diags.push(
                Diagnostic::error(
                    "E0623",
                    format!(
                        "explicit permission `can_store: true` exceeds level {} ({}) capabilities",
                        format!("L{}", info.level as u8 + 1),
                        info.level.name()
                    ),
                    info.span,
                )
                .with_help(format!(
                    "Level {} does not allow store operations; use L3 or higher",
                    format!("L{}", info.level as u8 + 1)
                )),
            );
        }

        if info.can_spawn && !caps.can_spawn {
            self.diags.push(
                Diagnostic::error(
                    "E0623",
                    format!(
                        "explicit permission `can_spawn: true` exceeds level {} ({}) capabilities",
                        format!("L{}", info.level as u8 + 1),
                        info.level.name()
                    ),
                    info.span,
                )
                .with_help(format!(
                    "Level {} does not allow spawning; use L4 or higher",
                    format!("L{}", info.level as u8 + 1)
                )),
            );
        }
    }

    // ── Count external operations ───────────────────────────────────────────

    fn count_external_ops(&self, block: &Block) -> u32 {
        let mut count = 0u32;
        for stmt in &block.stmts {
            count += self.count_external_ops_stmt(stmt);
        }
        count
    }

    fn count_external_ops_stmt(&self, stmt: &Stmt) -> u32 {
        match &stmt.kind {
            StmtKind::Expr { expr } => self.count_external_ops_expr(expr),
            StmtKind::Let { value, .. }
            | StmtKind::Var { value, .. }
            | StmtKind::LetDestructure { value, .. } => self.count_external_ops_expr(value),
            StmtKind::Return(Some(e)) | StmtKind::Bail(e) => self.count_external_ops_expr(e),
            StmtKind::Return(None) => 0,
            StmtKind::For { iter, body, .. } => {
                self.count_external_ops_expr(iter) + self.count_external_ops(body)
            }
            StmtKind::While { condition, body } => {
                self.count_external_ops_expr(condition) + self.count_external_ops(body)
            }
            StmtKind::WhileLet { expr, body, .. } => {
                self.count_external_ops_expr(expr) + self.count_external_ops(body)
            }
            StmtKind::Loop { body } => self.count_external_ops(body),
            StmtKind::Break | StmtKind::Continue => 0,
        }
    }

    fn count_external_ops_expr(&self, expr: &Expr) -> u32 {
        match &expr.kind {
            ExprKind::Call { callee, args } => {
                let mut count = 0u32;
                if let ExprKind::Ident(name) = &callee.kind {
                    if is_external_function(name) {
                        count += 1;
                    }
                }
                for arg in args {
                    count += self.count_external_ops_expr(&arg.value);
                }
                count
            }
            ExprKind::MethodCall {
                object,
                method,
                args,
            } => {
                let mut count = 0u32;
                if is_external_method(method) {
                    count += 1;
                }
                count += self.count_external_ops_expr(object);
                for arg in args {
                    count += self.count_external_ops_expr(&arg.value);
                }
                count
            }
            ExprKind::Binary { left, right, .. } => {
                self.count_external_ops_expr(left) + self.count_external_ops_expr(right)
            }
            ExprKind::If {
                condition,
                then_block,
                else_branch,
            } => {
                let mut count = self.count_external_ops_expr(condition)
                    + self.count_external_ops(then_block);
                if let Some(eb) = else_branch {
                    count += match eb {
                        ElseBranch::Block(b) => self.count_external_ops(b),
                        ElseBranch::ElseIf(e) => self.count_external_ops_expr(e),
                    };
                }
                count
            }
            ExprKind::IfLet {
                expr,
                then_block,
                else_branch,
                ..
            } => {
                let mut count =
                    self.count_external_ops_expr(expr) + self.count_external_ops(then_block);
                if let Some(eb) = else_branch {
                    count += match eb {
                        ElseBranch::Block(b) => self.count_external_ops(b),
                        ElseBranch::ElseIf(e) => self.count_external_ops_expr(e),
                    };
                }
                count
            }
            ExprKind::Match { subject, arms } => {
                let mut count = self.count_external_ops_expr(subject);
                for arm in arms {
                    count += self.count_external_ops_expr(&arm.body);
                }
                count
            }
            ExprKind::Block(b) => self.count_external_ops(b),
            ExprKind::Closure { body, .. } => {
                let mut count = 0u32;
                for s in body {
                    count += self.count_external_ops_stmt(s);
                }
                count
            }
            ExprKind::Try(inner) | ExprKind::Await(inner) => self.count_external_ops_expr(inner),
            _ => 0,
        }
    }

    // ── Check for conditional branching on external results (L1/L2) ─────────

    fn check_no_external_branching(&mut self, block: &Block, info: &AgentFunctionInfo) {
        for stmt in &block.stmts {
            self.check_stmt_no_external_branching(stmt, info);
        }
    }

    fn check_stmt_no_external_branching(&mut self, stmt: &Stmt, info: &AgentFunctionInfo) {
        match &stmt.kind {
            StmtKind::Expr { expr } => self.check_expr_no_external_branching(expr, info),
            StmtKind::Let { value, .. }
            | StmtKind::Var { value, .. }
            | StmtKind::LetDestructure { value, .. } => {
                self.check_expr_no_external_branching(value, info)
            }
            StmtKind::Return(Some(e)) | StmtKind::Bail(e) => {
                self.check_expr_no_external_branching(e, info)
            }
            StmtKind::Return(None) => {}
            StmtKind::For { iter, body, .. } => {
                self.check_expr_no_external_branching(iter, info);
                self.check_no_external_branching(body, info);
            }
            StmtKind::While { condition, body } => {
                self.check_expr_no_external_branching(condition, info);
                self.check_no_external_branching(body, info);
            }
            StmtKind::WhileLet { expr, body, .. } => {
                self.check_expr_no_external_branching(expr, info);
                self.check_no_external_branching(body, info);
            }
            StmtKind::Loop { body } => {
                self.check_no_external_branching(body, info);
            }
            StmtKind::Break | StmtKind::Continue => {}
        }
    }

    fn check_expr_no_external_branching(&mut self, expr: &Expr, info: &AgentFunctionInfo) {
        match &expr.kind {
            ExprKind::If {
                condition,
                then_block,
                else_branch,
            } => {
                // Check if the condition involves an external operation
                if self.expr_has_external_op(condition) {
                    self.diags.push(
                        Diagnostic::error(
                            "E0621",
                            format!(
                                "L{} ({}) agent `{}` cannot branch on external operation results",
                                info.level as u8 + 1,
                                info.level.name(),
                                info.name
                            ),
                            expr.span,
                        )
                        .with_help("L1/L2 agents execute a fixed sequence without conditional branching on external results"),
                    );
                }
                // Still recurse into branches to catch nested violations
                self.check_no_external_branching(then_block, info);
                if let Some(eb) = else_branch {
                    match eb {
                        ElseBranch::Block(b) => self.check_no_external_branching(b, info),
                        ElseBranch::ElseIf(e) => {
                            self.check_expr_no_external_branching(e, info)
                        }
                    }
                }
            }
            ExprKind::IfLet {
                expr: inner_expr,
                then_block,
                else_branch,
                ..
            } => {
                // if let on external results is branching
                if self.expr_has_external_op(inner_expr) {
                    self.diags.push(
                        Diagnostic::error(
                            "E0621",
                            format!(
                                "L{} ({}) agent `{}` cannot branch on external operation results",
                                info.level as u8 + 1,
                                info.level.name(),
                                info.name
                            ),
                            expr.span,
                        )
                        .with_help("L1/L2 agents execute a fixed sequence without conditional branching on external results"),
                    );
                }
                self.check_no_external_branching(then_block, info);
                if let Some(eb) = else_branch {
                    match eb {
                        ElseBranch::Block(b) => self.check_no_external_branching(b, info),
                        ElseBranch::ElseIf(e) => {
                            self.check_expr_no_external_branching(e, info)
                        }
                    }
                }
            }
            ExprKind::Match { subject, arms } => {
                // Match on external result is branching
                if self.expr_has_external_op(subject) {
                    self.diags.push(
                        Diagnostic::error(
                            "E0621",
                            format!(
                                "L{} ({}) agent `{}` cannot branch on external operation results",
                                info.level as u8 + 1,
                                info.level.name(),
                                info.name
                            ),
                            expr.span,
                        )
                        .with_help("L1/L2 agents execute a fixed sequence without conditional branching on external results"),
                    );
                }
                for arm in arms {
                    self.check_expr_no_external_branching(&arm.body, info);
                }
            }
            ExprKind::Call { args, .. } => {
                for arg in args {
                    self.check_expr_no_external_branching(&arg.value, info);
                }
            }
            ExprKind::MethodCall { object, args, .. } => {
                self.check_expr_no_external_branching(object, info);
                for arg in args {
                    self.check_expr_no_external_branching(&arg.value, info);
                }
            }
            ExprKind::Binary { left, right, .. } => {
                self.check_expr_no_external_branching(left, info);
                self.check_expr_no_external_branching(right, info);
            }
            ExprKind::Block(b) => {
                self.check_no_external_branching(b, info);
            }
            ExprKind::Closure { body, .. } => {
                for s in body {
                    self.check_stmt_no_external_branching(s, info);
                }
            }
            ExprKind::Try(inner) | ExprKind::Await(inner) => {
                self.check_expr_no_external_branching(inner, info);
            }
            _ => {}
        }
    }

    /// Check if an expression directly involves an external operation call.
    fn expr_has_external_op(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Call { callee, .. } => {
                if let ExprKind::Ident(name) = &callee.kind {
                    if is_external_function(name) {
                        return true;
                    }
                }
                false
            }
            ExprKind::MethodCall { method, .. } => is_external_method(method),
            ExprKind::Try(inner) | ExprKind::Await(inner) => self.expr_has_external_op(inner),
            _ => false,
        }
    }

    // ── Check for spawn operations (L1/L2/L3) ──────────────────────────────

    fn check_no_spawn(&mut self, block: &Block, info: &AgentFunctionInfo) {
        for stmt in &block.stmts {
            self.check_stmt_no_spawn(stmt, info);
        }
    }

    fn check_stmt_no_spawn(&mut self, stmt: &Stmt, info: &AgentFunctionInfo) {
        match &stmt.kind {
            StmtKind::Expr { expr } => self.check_expr_no_spawn(expr, info),
            StmtKind::Let { value, .. }
            | StmtKind::Var { value, .. }
            | StmtKind::LetDestructure { value, .. } => {
                self.check_expr_no_spawn(value, info)
            }
            StmtKind::Return(Some(e)) | StmtKind::Bail(e) => self.check_expr_no_spawn(e, info),
            StmtKind::Return(None) => {}
            StmtKind::For { iter, body, .. } => {
                self.check_expr_no_spawn(iter, info);
                self.check_no_spawn(body, info);
            }
            StmtKind::While { condition, body } => {
                self.check_expr_no_spawn(condition, info);
                self.check_no_spawn(body, info);
            }
            StmtKind::WhileLet { expr, body, .. } => {
                self.check_expr_no_spawn(expr, info);
                self.check_no_spawn(body, info);
            }
            StmtKind::Loop { body } => {
                self.check_no_spawn(body, info);
            }
            StmtKind::Break | StmtKind::Continue => {}
        }
    }

    fn check_expr_no_spawn(&mut self, expr: &Expr, info: &AgentFunctionInfo) {
        match &expr.kind {
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(name) = &callee.kind {
                    if is_spawn_function(name) {
                        self.diags.push(
                            Diagnostic::error(
                                "E0622",
                                format!(
                                    "L{} ({}) agent `{}` cannot spawn child agents",
                                    info.level as u8 + 1,
                                    info.level.name(),
                                    info.name,
                                ),
                                expr.span,
                            )
                            .with_help(format!(
                                "Level {} does not allow spawning; use L4 or higher",
                                format!("L{}", info.level as u8 + 1)
                            )),
                        );
                    }
                }
                for arg in args {
                    self.check_expr_no_spawn(&arg.value, info);
                }
            }
            ExprKind::MethodCall {
                object,
                method,
                args,
            } => {
                if is_spawn_method(method) {
                    self.diags.push(
                        Diagnostic::error(
                            "E0622",
                            format!(
                                "L{} ({}) agent `{}` cannot spawn child agents",
                                info.level as u8 + 1,
                                info.level.name(),
                                info.name,
                            ),
                            expr.span,
                        )
                        .with_help(format!(
                            "Level {} does not allow spawning; use L4 or higher",
                            format!("L{}", info.level as u8 + 1)
                        )),
                    );
                }
                self.check_expr_no_spawn(object, info);
                for arg in args {
                    self.check_expr_no_spawn(&arg.value, info);
                }
            }
            ExprKind::Binary { left, right, .. } => {
                self.check_expr_no_spawn(left, info);
                self.check_expr_no_spawn(right, info);
            }
            ExprKind::If {
                condition,
                then_block,
                else_branch,
            } => {
                self.check_expr_no_spawn(condition, info);
                self.check_no_spawn(then_block, info);
                if let Some(eb) = else_branch {
                    match eb {
                        ElseBranch::Block(b) => self.check_no_spawn(b, info),
                        ElseBranch::ElseIf(e) => self.check_expr_no_spawn(e, info),
                    }
                }
            }
            ExprKind::IfLet {
                expr: inner,
                then_block,
                else_branch,
                ..
            } => {
                self.check_expr_no_spawn(inner, info);
                self.check_no_spawn(then_block, info);
                if let Some(eb) = else_branch {
                    match eb {
                        ElseBranch::Block(b) => self.check_no_spawn(b, info),
                        ElseBranch::ElseIf(e) => self.check_expr_no_spawn(e, info),
                    }
                }
            }
            ExprKind::Match { subject, arms } => {
                self.check_expr_no_spawn(subject, info);
                for arm in arms {
                    self.check_expr_no_spawn(&arm.body, info);
                }
            }
            ExprKind::Block(b) => {
                self.check_no_spawn(b, info);
            }
            ExprKind::Closure { body, .. } => {
                for s in body {
                    self.check_stmt_no_spawn(s, info);
                }
            }
            ExprKind::Try(inner) | ExprKind::Await(inner) => {
                self.check_expr_no_spawn(inner, info);
            }
            _ => {}
        }
    }
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer;
    use crate::parser::Parser;
    use crate::typeck::TypeChecker;

    fn check(source: &str) -> Diagnostics {
        let (tokens, _) = lexer::tokenize(source);
        let program = Parser::parse(tokens).unwrap();
        let (env, _typeck_diags) = TypeChecker::new(&program).check();
        AgentSafetyPass::new(&program, &env).check()
    }

    fn has_error(diags: &Diagnostics, code: &str) -> bool {
        diags.items.iter().any(|d| d.code == code)
    }

    // ── L1 Tests: Tool level ─────────────────────────────────────────────

    #[test]
    fn l1_single_fetch_ok() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 5.seconds, level: .L1)
            fn tool(url: String) -> String {
                fetch(url)
            }
        "#);
        assert_eq!(diags.error_count(), 0, "L1 with single fetch should pass");
    }

    #[test]
    fn l1_two_fetches_e0619() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 5.seconds, level: .L1)
            fn tool(url: String) -> String {
                let a = fetch("https://a.com")
                let b = fetch("https://b.com")
                a
            }
        "#);
        assert!(has_error(&diags, "E0619"), "L1 with 2 fetches should emit E0619");
    }

    #[test]
    fn l1_fetch_and_write_e0619() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 5.seconds, level: .L1)
            fn tool() -> String {
                let data = fetch("https://a.com")
                write_file("out.txt")
                "done"
            }
        "#);
        assert!(has_error(&diags, "E0619"), "L1 with fetch + write_file should emit E0619");
    }

    #[test]
    fn l1_no_external_ops_ok() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 5.seconds, level: .L1)
            fn tool() -> String {
                let x = 42
                "done"
            }
        "#);
        assert_eq!(diags.error_count(), 0, "L1 with no external ops should pass");
    }

    // ── L2 Tests: Script level ───────────────────────────────────────────

    #[test]
    fn l2_sequence_ok() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 10.seconds, level: .L2)
            fn script() -> String {
                let a = fetch("https://a.com")
                let b = fetch("https://b.com")
                let c = fetch("https://c.com")
                "done"
            }
        "#);
        assert_eq!(diags.error_count(), 0, "L2 with sequential fetches should pass");
    }

    #[test]
    fn l2_if_on_fetch_result_e0621() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 10.seconds, level: .L2)
            fn script() -> String {
                if fetch("https://a.com") {
                    "ok"
                } else {
                    "fail"
                }
            }
        "#);
        assert!(has_error(&diags, "E0621"), "L2 with if on fetch result should emit E0621");
    }

    #[test]
    fn l2_match_on_fetch_result_e0621() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 10.seconds, level: .L2)
            fn script() -> String {
                fetch("https://a.com") match {
                    Ok(v) -> v
                    Err(e) -> "error"
                }
            }
        "#);
        assert!(has_error(&diags, "E0621"), "L2 with match on fetch result should emit E0621");
    }

    #[test]
    fn l2_if_on_local_ok() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 10.seconds, level: .L2)
            fn script() -> String {
                let x = 42
                if x > 10 {
                    "big"
                } else {
                    "small"
                }
            }
        "#);
        assert_eq!(diags.error_count(), 0, "L2 with if on local variable should pass");
    }

    #[test]
    fn l2_no_spawn_e0622() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 10.seconds, level: .L2)
            fn script() -> String {
                spawn_agent("child")
                "done"
            }
        "#);
        assert!(has_error(&diags, "E0622"), "L2 with spawn should emit E0622");
    }

    // ── L3 Tests: Reactive level ─────────────────────────────────────────

    #[test]
    fn l3_branching_ok() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 30.seconds, level: .L3)
            fn reactive() -> String {
                if fetch("https://a.com") {
                    "ok"
                } else {
                    "fail"
                }
            }
        "#);
        assert_eq!(diags.error_count(), 0, "L3 with branching on fetch should pass");
    }

    #[test]
    fn l3_spawn_e0622() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 30.seconds, level: .L3)
            fn reactive() -> String {
                spawn_agent("child")
                "done"
            }
        "#);
        assert!(has_error(&diags, "E0622"), "L3 with spawn should emit E0622");
    }

    #[test]
    fn l3_parallel_map_e0622() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 30.seconds, level: .L3)
            fn reactive() -> String {
                tasks.parallel_map()
                "done"
            }
        "#);
        assert!(has_error(&diags, "E0622"), "L3 with parallel_map should emit E0622");
    }

    #[test]
    fn l3_write_ok() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 30.seconds, level: .L3, can_write: true)
            fn reactive() -> String {
                write_file("output.txt")
                "done"
            }
        "#);
        // L3 allows write, and explicit can_write: true doesn't exceed ceiling
        assert!(!has_error(&diags, "E0623"), "L3 with can_write: true should not emit E0623");
    }

    // ── L4 Tests: Autonomous level ───────────────────────────────────────

    #[test]
    fn l4_spawn_ok() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 60.seconds, level: .L4, can_spawn: true)
            fn autonomous() -> String {
                spawn_agent("child")
                "done"
            }
        "#);
        assert_eq!(diags.error_count(), 0, "L4 with spawn should pass");
    }

    #[test]
    fn l4_without_constitution_ok() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 60.seconds, level: .L4)
            fn autonomous() -> String {
                "done"
            }
        "#);
        assert!(!has_error(&diags, "E0600"), "L4 without constitution should pass");
    }

    // ── L5 Tests: Self-directed level ────────────────────────────────────

    #[test]
    fn l5_without_constitution_e0600() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 120.seconds, level: .L5)
            fn self_directed() -> String {
                "done"
            }
        "#);
        assert!(has_error(&diags, "E0600"), "L5 without constitution should emit E0600");
    }

    #[test]
    fn l5_with_constitution_ok() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 120.seconds, level: .L5, constitution: "safety/constitution.md")
            fn self_directed() -> String {
                "done"
            }
        "#);
        assert!(!has_error(&diags, "E0600"), "L5 with constitution should pass");
    }

    #[test]
    fn l5_spawn_ok() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 120.seconds, level: .L5, constitution: "const.md", can_spawn: true)
            fn self_directed() -> String {
                spawn_agent("child")
                "done"
            }
        "#);
        assert_eq!(diags.error_count(), 0, "L5 with constitution and spawn should pass");
    }

    // ── Permission Ceiling Tests (E0623) ─────────────────────────────────

    #[test]
    fn l1_can_write_exceeds_e0623() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 5.seconds, level: .L1, can_write: true)
            fn tool() -> String {
                "done"
            }
        "#);
        assert!(has_error(&diags, "E0623"), "L1 with can_write: true should emit E0623");
    }

    #[test]
    fn l1_can_spawn_exceeds_e0623() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 5.seconds, level: .L1, can_spawn: true)
            fn tool() -> String {
                "done"
            }
        "#);
        assert!(has_error(&diags, "E0623"), "L1 with can_spawn: true should emit E0623");
    }

    #[test]
    fn l2_can_store_exceeds_e0623() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 10.seconds, level: .L2, can_store: true)
            fn script() -> String {
                "done"
            }
        "#);
        assert!(has_error(&diags, "E0623"), "L2 with can_store: true should emit E0623");
    }

    #[test]
    fn l3_can_spawn_exceeds_e0623() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 30.seconds, level: .L3, can_spawn: true)
            fn reactive() -> String {
                "done"
            }
        "#);
        assert!(has_error(&diags, "E0623"), "L3 with can_spawn: true should emit E0623");
    }

    #[test]
    fn l4_can_write_no_e0623() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 60.seconds, level: .L4, can_write: true)
            fn autonomous() -> String {
                "done"
            }
        "#);
        assert!(!has_error(&diags, "E0623"), "L4 with can_write: true should not emit E0623");
    }

    // ── Default Level Tests ──────────────────────────────────────────────

    #[test]
    fn default_level_is_l3() {
        // When no level is specified, default is L3 (Reactive)
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 30.seconds)
            fn agent() -> String {
                if fetch("https://example.com") {
                    "ok"
                } else {
                    "fail"
                }
            }
        "#);
        // L3 allows branching, so this should pass
        assert_eq!(diags.error_count(), 0, "Default level (L3) should allow branching");
    }

    #[test]
    fn default_level_blocks_spawn() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 30.seconds)
            fn agent() -> String {
                spawn_agent("child")
                "done"
            }
        "#);
        // Default L3 blocks spawning
        assert!(has_error(&diags, "E0622"), "Default level (L3) should block spawn");
    }

    // ── Non-agent Function Tests ─────────────────────────────────────────

    #[test]
    fn non_agent_function_ignored() {
        let diags = check(r#"
            fn normal() -> String {
                fetch("https://a.com")
                fetch("https://b.com")
                spawn_agent("child")
                "done"
            }
        "#);
        assert_eq!(diags.error_count(), 0, "Non-agent functions should not be checked");
    }

    // ── Edge Cases ───────────────────────────────────────────────────────

    #[test]
    fn l1_method_call_as_external_op() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 5.seconds, level: .L1)
            fn tool() -> String {
                db.insert("key", "val")
                db.query("SELECT *")
                "done"
            }
        "#);
        assert!(has_error(&diags, "E0619"), "L1 with 2 method external ops should emit E0619");
    }

    #[test]
    fn l2_if_on_try_fetch_e0621() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 10.seconds, level: .L2)
            fn script() -> String {
                if fetch("https://a.com")? {
                    "ok"
                } else {
                    "fail"
                }
            }
        "#);
        assert!(has_error(&diags, "E0621"), "L2 with if on fetch()? should emit E0621");
    }

    #[test]
    fn empty_program_no_errors() {
        let diags = check("");
        assert_eq!(diags.error_count(), 0);
    }

    #[test]
    fn l1_single_write_ok() {
        // L1 allows 1 external op, even if it's a write (the ceiling permission check
        // won't fire because can_write defaults to false in the annotation, and the
        // safety pass doesn't re-check agent_pass permissions — just level capabilities)
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 5.seconds, level: .L1)
            fn tool() -> String {
                read_file("input.txt")
            }
        "#);
        // read_file is 1 external op, L1 allows 1
        assert!(!has_error(&diags, "E0619"), "L1 with single read_file should not emit E0619");
    }

    #[test]
    fn l3_multiple_external_ops_ok() {
        let diags = check(r#"
            @agent_task(id: task_id, timeout: 30.seconds, level: .L3)
            fn reactive() -> String {
                let a = fetch("https://a.com")
                let b = fetch("https://b.com")
                let c = fetch("https://c.com")
                write_file("out.txt")
                "done"
            }
        "#);
        // L3 has no max_external_ops limit
        assert!(!has_error(&diags, "E0619"), "L3 should allow multiple external ops");
    }
}
