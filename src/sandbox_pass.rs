//! @sandbox and @sandboxed annotation validation compiler pass.
//!
//! Validates @sandbox annotations on functions:
//! - E1100: unknown syscall in allow list
//! - E1101: duplicate @sandbox on same function
//! - W1100: @sandbox without deny_default: true (permissive)
//! - W1101: non-sandboxed function calls sandboxed function
//!
//! Validates @sandboxed annotations (Phase 42: Container & Cloud Security):
//! - E2500: @sandboxed function uses disallowed syscall (call to OS-level fn not in whitelist)
//! - W2500: @sandboxed without syscall whitelist (no allow list specified)
//!
//! This is compile-time validation only. No runtime seccomp-bpf
//! filter installation — that is deferred to codegen.

use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::error::Diagnostics;

// ── Valid syscalls ─────────────────────────────────────────────────────────

const VALID_SYSCALLS: &[&str] = &[
    "read", "write", "open", "close", "openat",
    "mmap", "munmap", "mprotect", "brk",
    "exit", "exit_group", "rt_sigreturn",
    "futex", "clock_gettime", "getrandom",
    "ioctl", "fcntl", "fstat", "stat", "lseek",
    "access", "pipe", "dup", "dup2",
    "socket", "connect", "bind", "listen", "accept",
    "sendto", "recvfrom",
    "epoll_create1", "epoll_ctl", "epoll_wait",
];

// OS-level function names that map to syscalls — if called from @sandboxed
// function body and not in the allow list, emit E2500
const OS_CALL_NAMES: &[&str] = &[
    "exec", "execve", "fork", "clone", "kill", "ptrace",
    "mount", "umount", "chroot", "pivot_root",
    "setuid", "setgid", "seteuid", "setegid",
    "chmod", "chown", "unlink", "rmdir", "rename",
    "socket", "bind", "listen", "connect", "accept",
    "sendto", "recvfrom", "sendmsg", "recvmsg",
    "mmap", "munmap", "mprotect", "mlock",
    "ioctl", "sysctl", "reboot", "shutdown",
];

// ── Pass ───────────────────────────────────────────────────────────────────

pub struct SandboxPass<'a> {
    program: &'a Program,
    pub diags: Diagnostics,
    /// Functions that have @sandbox annotation.
    sandboxed_fns: HashSet<String>,
    /// All function names for call graph checking.
    all_fns: HashMap<String, bool>, // name -> is_sandboxed
}

impl<'a> SandboxPass<'a> {
    pub fn new(program: &'a Program) -> Self {
        Self {
            program,
            diags: Diagnostics::new(),
            sandboxed_fns: HashSet::new(),
            all_fns: HashMap::new(),
        }
    }

    /// Run the sandbox pass. Returns diagnostics.
    pub fn check(mut self) -> Diagnostics {
        // Phase 1: Collect all @sandbox annotations and validate them
        for item in &self.program.items {
            match item {
                Item::Fn(f) => self.validate_fn(f),
                Item::Impl(imp) => {
                    for m in &imp.methods {
                        self.validate_fn(m);
                    }
                }
                _ => {}
            }
        }

        // Phase 2: Check for non-sandboxed callers of sandboxed functions
        let sandboxed = self.sandboxed_fns.clone();
        let all_fns = self.all_fns.clone();
        for item in &self.program.items {
            match item {
                Item::Fn(f) => self.check_caller(f, &sandboxed, &all_fns),
                Item::Impl(imp) => {
                    for m in &imp.methods {
                        self.check_caller(m, &sandboxed, &all_fns);
                    }
                }
                _ => {}
            }
        }

        // Phase 3: Validate @sandboxed annotations (Phase 42)
        for item in &self.program.items {
            match item {
                Item::Fn(f) => self.validate_sandboxed_fn(f),
                Item::Impl(imp) => {
                    for m in &imp.methods {
                        self.validate_sandboxed_fn(m);
                    }
                }
                _ => {}
            }
        }

        self.diags
    }

    fn validate_fn(&mut self, f: &FnDecl) {
        let sandbox_anns: Vec<&Annotation> = f.annotations.iter()
            .filter(|a| a.name == "sandbox")
            .collect();

        let is_sandboxed = !sandbox_anns.is_empty();
        self.all_fns.insert(f.name.clone(), is_sandboxed);

        if is_sandboxed {
            self.sandboxed_fns.insert(f.name.clone());
        }

        // E1101: duplicate @sandbox
        if sandbox_anns.len() > 1 {
            self.diags.error(
                "E1101",
                format!("duplicate @sandbox annotation on function '{}'", f.name),
                sandbox_anns[1].span,
            );
        }

        for ann in &sandbox_anns {
            let mut has_deny_default = false;
            let mut deny_default_true = false;

            for arg in &ann.args {
                if arg.name == "allow" {
                    // Validate syscall names in the allow list
                    self.validate_allow_list(&arg.value, &f.name);
                } else if arg.name == "deny_default" {
                    has_deny_default = true;
                    if let ExprKind::BoolLit(val) = &arg.value.kind {
                        deny_default_true = *val;
                    }
                }
            }

            // W1100: @sandbox without deny_default: true
            if !has_deny_default || !deny_default_true {
                self.diags.warning(
                    "W1100",
                    format!(
                        "@sandbox on '{}' without deny_default: true is permissive",
                        f.name
                    ),
                    ann.span,
                );
            }
        }
    }

    fn validate_allow_list(&mut self, expr: &Expr, fn_name: &str) {
        match &expr.kind {
            ExprKind::Array(items) => {
                for item in items {
                    if let ExprKind::DotIdent(name) = &item.kind {
                        if !VALID_SYSCALLS.contains(&name.as_str()) {
                            self.diags.error(
                                "E1100",
                                format!(
                                    "unknown syscall '.{name}' in @sandbox allow list on '{fn_name}'"
                                ),
                                item.span,
                            );
                        }
                    }
                }
            }
            ExprKind::DotIdent(name) => {
                // Single syscall (not in array)
                if !VALID_SYSCALLS.contains(&name.as_str()) {
                    self.diags.error(
                        "E1100",
                        format!(
                            "unknown syscall '.{name}' in @sandbox allow list on '{fn_name}'"
                        ),
                        expr.span,
                    );
                }
            }
            _ => {}
        }
    }

    // ── @sandboxed validation (Phase 42) ─────────────────────────────────

    fn validate_sandboxed_fn(&mut self, f: &FnDecl) {
        let sandboxed_anns: Vec<&Annotation> = f.annotations.iter()
            .filter(|a| a.name == "sandboxed")
            .collect();

        if sandboxed_anns.is_empty() {
            return;
        }

        for ann in &sandboxed_anns {
            // Collect allowed syscalls from the annotation
            let mut allowed_syscalls: HashSet<String> = HashSet::new();
            let mut has_allow_list = false;

            for arg in &ann.args {
                if arg.name == "allow" || arg.name == "syscalls" {
                    has_allow_list = true;
                    self.collect_allowed_syscalls(&arg.value, &mut allowed_syscalls);
                }
            }

            // W2500: @sandboxed without syscall whitelist
            if !has_allow_list {
                self.diags.warning(
                    "W2500",
                    format!(
                        "@sandboxed on '{}' has no syscall whitelist — all OS calls implicitly blocked",
                        f.name
                    ),
                    ann.span,
                );
            }

            // E2500: Check function body for disallowed OS-level calls
            self.check_body_for_disallowed_calls(&f.body.stmts, &f.name, &allowed_syscalls, ann.span);
        }
    }

    fn collect_allowed_syscalls(&self, expr: &Expr, allowed: &mut HashSet<String>) {
        match &expr.kind {
            ExprKind::Array(items) => {
                for item in items {
                    if let ExprKind::DotIdent(name) = &item.kind {
                        allowed.insert(name.clone());
                    } else if let ExprKind::StringLit(s) = &item.kind {
                        allowed.insert(s.clone());
                    }
                }
            }
            ExprKind::DotIdent(name) => {
                allowed.insert(name.clone());
            }
            ExprKind::StringLit(s) => {
                allowed.insert(s.clone());
            }
            _ => {}
        }
    }

    fn check_body_for_disallowed_calls(
        &mut self,
        stmts: &[Stmt],
        fn_name: &str,
        allowed: &HashSet<String>,
        fn_span: crate::lexer::Span,
    ) {
        for stmt in stmts {
            self.check_stmt_for_disallowed(stmt, fn_name, allowed, fn_span);
        }
    }

    fn check_stmt_for_disallowed(
        &mut self,
        stmt: &Stmt,
        fn_name: &str,
        allowed: &HashSet<String>,
        fn_span: crate::lexer::Span,
    ) {
        match &stmt.kind {
            StmtKind::Let { value, .. } | StmtKind::Var { value, .. } => {
                self.walk_expr_for_disallowed(value, fn_name, allowed, fn_span);
            }
            StmtKind::LetDestructure { value, .. } => {
                self.walk_expr_for_disallowed(value, fn_name, allowed, fn_span);
            }
            StmtKind::Expr { expr } => {
                self.walk_expr_for_disallowed(expr, fn_name, allowed, fn_span);
            }
            StmtKind::Return(Some(expr)) => {
                self.walk_expr_for_disallowed(expr, fn_name, allowed, fn_span);
            }
            _ => {}
        }
    }

    fn walk_expr_for_disallowed(
        &mut self,
        expr: &Expr,
        fn_name: &str,
        allowed: &HashSet<String>,
        fn_span: crate::lexer::Span,
    ) {
        match &expr.kind {
            ExprKind::Call { callee, args, .. } => {
                if let ExprKind::Ident(name) = &callee.kind {
                    // Check if this is an OS-level call not in the allowed list
                    if OS_CALL_NAMES.contains(&name.as_str()) && !allowed.contains(name.as_str()) {
                        self.diags.error(
                            "E2500",
                            format!(
                                "@sandboxed function '{}' uses disallowed syscall '{}' — add to allow list or remove call",
                                fn_name, name
                            ),
                            expr.span,
                        );
                    }
                }
                // Walk args
                for arg in args {
                    self.walk_expr_for_disallowed(&arg.value, fn_name, allowed, fn_span);
                }
            }
            ExprKind::Block(block) => {
                self.check_body_for_disallowed_calls(&block.stmts, fn_name, allowed, fn_span);
            }
            _ => {}
        }
    }

    fn check_caller(
        &mut self,
        f: &FnDecl,
        sandboxed: &HashSet<String>,
        all_fns: &HashMap<String, bool>,
    ) {
        let caller_sandboxed = all_fns.get(&f.name).copied().unwrap_or(false);
        if caller_sandboxed {
            return; // Sandboxed callers are fine
        }

        // Walk function body looking for calls to sandboxed functions
        self.check_stmts_for_calls(&f.body.stmts, &f.name, sandboxed, f.span);
    }

    fn check_stmts_for_calls(
        &mut self,
        stmts: &[Stmt],
        caller_name: &str,
        sandboxed: &HashSet<String>,
        caller_span: crate::lexer::Span,
    ) {
        for stmt in stmts {
            self.check_expr_for_calls(stmt, caller_name, sandboxed, caller_span);
        }
    }

    fn check_expr_for_calls(
        &mut self,
        stmt: &Stmt,
        caller_name: &str,
        sandboxed: &HashSet<String>,
        caller_span: crate::lexer::Span,
    ) {
        // Walk expressions in the statement looking for function calls
        match &stmt.kind {
            StmtKind::Let { value, .. } | StmtKind::Var { value, .. } => {
                self.walk_expr_for_calls(value, caller_name, sandboxed, caller_span);
            }
            StmtKind::LetDestructure { value, .. } => {
                self.walk_expr_for_calls(value, caller_name, sandboxed, caller_span);
            }
            StmtKind::Expr { expr } => {
                self.walk_expr_for_calls(expr, caller_name, sandboxed, caller_span);
            }
            StmtKind::Return(Some(expr)) => {
                self.walk_expr_for_calls(expr, caller_name, sandboxed, caller_span);
            }
            _ => {}
        }
    }

    fn walk_expr_for_calls(
        &mut self,
        expr: &Expr,
        caller_name: &str,
        sandboxed: &HashSet<String>,
        caller_span: crate::lexer::Span,
    ) {
        match &expr.kind {
            ExprKind::Call { callee, args, .. } => {
                if let ExprKind::Ident(name) = &callee.kind {
                    if sandboxed.contains(name.as_str()) {
                        self.diags.warning(
                            "W1101",
                            format!(
                                "non-sandboxed function '{}' calls sandboxed function '{}'",
                                caller_name, name
                            ),
                            expr.span,
                        );
                    }
                }
                // Also walk args
                for arg in args {
                    self.walk_expr_for_calls(&arg.value, caller_name, sandboxed, caller_span);
                }
            }
            ExprKind::Block(block) => {
                self.check_stmts_for_calls(&block.stmts, caller_name, sandboxed, caller_span);
            }
            _ => {}
        }
    }
}

// ── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_and_check(src: &str) -> Diagnostics {
        let (tokens, _) = crate::lexer::tokenize(src);
        let program = crate::parser::Parser::parse(tokens).expect("parse failed");
        SandboxPass::new(&program).check()
    }

    #[test]
    fn test_sandbox_valid_syscalls_accepted() {
        let src = r#"
@sandbox(allow: [.read, .write, .open, .close, .mmap, .brk, .exit, .exit_group, .rt_sigreturn, .futex], deny_default: true)
fn safe_fn() {
    let x = 1
}
"#;
        let diags = parse_and_check(src);
        assert_eq!(diags.error_count(), 0, "valid syscalls should not produce errors");
        assert_eq!(diags.warning_count(), 0, "with deny_default: true should have no warnings");
    }

    #[test]
    fn test_sandbox_unknown_syscall_e1100() {
        let src = r#"
@sandbox(allow: [.read, .invalid_syscall, .write], deny_default: true)
fn bad_fn() {
    let x = 1
}
"#;
        let diags = parse_and_check(src);
        assert_eq!(diags.error_count(), 1);
        let err = &diags.items[0];
        assert_eq!(err.code, "E1100");
        assert!(err.msg.contains("invalid_syscall"));
    }

    #[test]
    fn test_sandbox_deny_default_false_warning_w1100() {
        let src = r#"
@sandbox(allow: [.read], deny_default: false)
fn permissive_fn() {
    let x = 1
}
"#;
        let diags = parse_and_check(src);
        assert_eq!(diags.error_count(), 0);
        let warnings: Vec<_> = diags.items.iter()
            .filter(|d| d.code == "W1100")
            .collect();
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].msg.contains("permissive"));
    }

    #[test]
    fn test_sandbox_missing_deny_default_warning_w1100() {
        let src = r#"
@sandbox(allow: [.read, .write])
fn no_deny_fn() {
    let x = 1
}
"#;
        let diags = parse_and_check(src);
        let warnings: Vec<_> = diags.items.iter()
            .filter(|d| d.code == "W1100")
            .collect();
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn test_sandbox_caller_not_sandboxed_w1101() {
        let src = r#"
@sandbox(allow: [.read], deny_default: true)
fn sandboxed_read() {
    let x = 1
}

fn caller() {
    sandboxed_read()
}
"#;
        let diags = parse_and_check(src);
        let warnings: Vec<_> = diags.items.iter()
            .filter(|d| d.code == "W1101")
            .collect();
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].msg.contains("caller"));
        assert!(warnings[0].msg.contains("sandboxed_read"));
    }

    #[test]
    fn test_sandbox_duplicate_e1101() {
        let src = r#"
@sandbox(allow: [.read], deny_default: true)
@sandbox(allow: [.write], deny_default: true)
fn double_sandbox() {
    let x = 1
}
"#;
        let diags = parse_and_check(src);
        let errors: Vec<_> = diags.items.iter()
            .filter(|d| d.code == "E1101")
            .collect();
        assert_eq!(errors.len(), 1);
        assert!(errors[0].msg.contains("duplicate"));
    }

    // ── Phase 42: @sandboxed tests ──────────────────────────────────────

    #[test]
    fn test_sandboxed_disallowed_syscall_e2500() {
        let src = r#"
@sandboxed(allow: [.read, .write])
fn restricted_fn() {
    exec("ls")
}
"#;
        let diags = parse_and_check(src);
        let errors: Vec<_> = diags.items.iter()
            .filter(|d| d.code == "E2500")
            .collect();
        assert_eq!(errors.len(), 1, "exec is not in allow list");
        assert!(errors[0].msg.contains("exec"));
        assert!(errors[0].msg.contains("restricted_fn"));
    }

    #[test]
    fn test_sandboxed_allowed_syscall_no_error() {
        let src = r#"
@sandboxed(allow: [.read, .write, .socket])
fn network_fn() {
    socket()
}
"#;
        let diags = parse_and_check(src);
        let errors: Vec<_> = diags.items.iter()
            .filter(|d| d.code == "E2500")
            .collect();
        assert_eq!(errors.len(), 0, "socket is in allow list, no E2500");
    }

    #[test]
    fn test_sandboxed_no_whitelist_w2500() {
        let src = r#"
@sandboxed()
fn bare_sandboxed() {
    let x = 1
}
"#;
        let diags = parse_and_check(src);
        let warnings: Vec<_> = diags.items.iter()
            .filter(|d| d.code == "W2500")
            .collect();
        assert_eq!(warnings.len(), 1, "no syscall whitelist should warn");
        assert!(warnings[0].msg.contains("no syscall whitelist"));
    }

    #[test]
    fn test_sandboxed_multiple_disallowed_e2500() {
        let src = r#"
@sandboxed(allow: [.read])
fn multi_bad() {
    exec("cmd")
    fork()
    kill()
}
"#;
        let diags = parse_and_check(src);
        let errors: Vec<_> = diags.items.iter()
            .filter(|d| d.code == "E2500")
            .collect();
        assert_eq!(errors.len(), 3, "exec, fork, kill all disallowed");
    }
}
