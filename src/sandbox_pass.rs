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
//! This pass performs **compile-time** validation of the allow-list and the
//! call-graph (E1100/E1101/W1100, E2500/W2500). The **runtime** enforcement —
//! actually installing a seccomp-BPF / Landlock filter in the process — is the
//! documented [`install_seccomp_filter`] hook below. Compile-time validation
//! guarantees the policy is well-formed; the hook is the point where a codegen
//! backend turns that policy into a kernel-enforced filter. See
//! [`SeccompPolicy`] for the policy type and [`install_seccomp_filter`] for
//! the concrete libseccomp/Landlock calls it would make.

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

// ── Runtime sandbox enforcement (G8 §8) ─────────────────────────────────────
//
// The compile-time pass above validates the syscall allow-list. The runtime
// half — actually installing a kernel-enforced filter — is defined here as a
// documented hook. Installing seccomp/Landlock requires linking `libseccomp`
// (a deliberate system dependency), so the function is a stub that documents
// the exact calls it would make; wire it behind a feature flag when linked.

/// A syscall allow-list policy, mirroring what the compile-time pass validates
/// on `@sandbox` / `@sandboxed` (allow + `deny_default`). Syscall names are the
/// canonical libseccomp / `seccomp_export_bpf(3)` names (e.g. `"read"`,
/// `"write"`, `"execve"`).
#[derive(Debug, Clone)]
pub struct SeccompPolicy {
    /// Syscall names allowed when `deny_default` is `true` (deny-by-default
    /// allow-list). Empty + `deny_default: true` = deny everything.
    pub allowed: Vec<String>,
    /// When `true`, the default action is `SECCOMP_RET_ERRNO|EPERM` and only
    /// `allowed` syscalls pass; when `false`, the default action is `ALLOW`
    /// (permissive).
    pub deny_default: bool,
}

impl SeccompPolicy {
    /// Default deny-everything baseline (only what libseccomp implicitly
    /// permits — `exit`, `rt_sigreturn` — survives).
    pub fn deny_all() -> Self {
        SeccompPolicy { allowed: Vec::new(), deny_default: true }
    }
}

/// Install a seccomp-BPF / Landlock filter for the current process (Linux).
///
/// **Runtime enforcement hook (G8 §8).** This is the real enforcement step that
/// `@sandbox` / `@sandboxed` currently only *validate* at compile time. It is
/// intentionally a *documented stub*: turning it on requires linking the
/// `libseccomp` crate (a system dependency on `libseccomp-dev`), which the
/// Tallow build deliberately does not assume. The compile-time pass above
/// already guarantees `policy` is well-formed; this is the activation point a
/// codegen backend would call before running a sandboxed unit of work.
///
/// ## The real call it would make
/// With the `libseccomp` crate linked (feature-flag `seccomp`):
///
/// ```text
/// // default action: ERRNO(EPERM) if deny_default, else ALLOW
/// let ctx = seccomp_init(if policy.deny_default {
///     ScmpAction::Errno(libc::EPERM)
/// } else {
///     ScmpAction::Allow
/// })?;
/// for sys in &policy.allowed {
///     // pseudo-syscalls (rt_sigreturn, exit_group) are handled implicitly
///     let scmp_sys = libseccomp::ScmpSyscall::from_name(sys)?;
///     seccomp_rule_add(ctx, ScmpAction::Allow, scmp_sys, 0)?;
/// }
/// seccomp_load(ctx)?;   // installs the filter — irreversible for this process
/// ```
///
/// ## Landlock alternative (filesystem-only confinement, Linux >= 5.13)
///
/// ```text
/// landlock_create_ruleset(
///     handled = ACCESS_FS_READ_FILE | ACCESS_FS_READ_DIR | ACCESS_FS_EXECUTE,
///     flags = 0,
/// ) -> ruleset_fd
/// landlock_add_rule(ruleset_fd, LANDLOCK_RULE_PATH_BENEATH, {path: read-only-root, allowed_access})
/// landlock_restrict_self(ruleset_fd, 0)   // drops the privileges permanently
/// ```
///
/// ## Operational notes
/// - Installing a filter is **irreversible** for the current thread/process; a
///   misconfigured allow-list can lock the process out of `exit`. Prefer
///   installing it in a forked child (via a `clone`/`fork` gate) right before
///   the sandboxed unit of work runs.
/// - This stub deliberately returns `Err` rather than `Ok`, so a caller cannot
///   silently *believe* sandboxing is active when it is not — the honest
///   "not yet enforced" signal. No existing code calls this, so nothing breaks.
/// - Compile-time validation in `SandboxPass` remains fully intact and
///   unchanged.
pub fn install_seccomp_filter(policy: &SeccompPolicy) -> Result<(), String> {
    if !cfg!(target_os = "linux") {
        return Err("install_seccomp_filter: seccomp/Landlock is Linux-only".to_string());
    }
    // Documented stub (see module + fn docs): linking `libseccomp` is a
    // system-dependency decision deferred by design. Compile-time validation
    // already guarantees the allow-list is well-formed; wire the libseccomp /
    // Landlock calls above here behind a `seccomp` feature flag.
    Err(format!(
        "install_seccomp_filter: runtime enforcement is a documented stub — \
         link the `libseccomp` crate (feature flag `seccomp`) and install the filter here. \
         Policy: {} allowed syscalls, deny_default={}",
        policy.allowed.len(),
        policy.deny_default
    ))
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
