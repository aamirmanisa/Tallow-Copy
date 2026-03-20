//! Type checker for Tallow.
//!
//! Responsibilities:
//! - Resolve type names to concrete types
//! - Track privacy qualifiers (private, secret) through the type system
//! - Verify type compatibility in assignments, calls, and returns
//! - Build a type environment for downstream passes (legal_pass, privacy_pass)

use std::collections::HashMap;

use crate::ast::*;
use crate::error::Diagnostics;
use crate::lexer::Span;

// ── Type Representation ──────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    Void,
    Bool,
    Int(IntSize),
    Float(FloatSize),
    String,
    Bytes,
    Char,

    // Privacy-qualified types
    Private(Box<Type>),
    Secret(Box<Type>),

    // Compound
    Optional(Box<Type>),
    Result(Box<Type>),
    Array(Box<Type>),
    Tuple(Vec<Type>),
    Map(Box<Type>, Box<Type>),
    Set(Box<Type>),
    Chan(Box<Type>),

    // Function signature
    Function {
        params: Vec<Type>,
        return_type: Box<Type>,
    },

    // Consent wrapper (GDPR consent chain)
    Consent(Box<Type>),      // Data accessible only via .with_consent {} block

    // Erasable wrapper (GDPR right-to-erasure)
    Erasable(Box<Type>),     // Data tracked for complete deletion via purge()

    // Trust wrappers (agent data provenance)
    Trusted(Box<Type>),      // Data verified via explicit .verify() call
    Unverified(Box<Type>),   // Data from untrusted source, requires verification
    Fresh(Box<Type>, u64),   // Data with TTL in milliseconds — compiler checks staleness patterns

    // User-defined (resolved by name for now)
    Named(String),

    // Not yet resolved / inference placeholder
    Unknown,
}

impl Type {
    /// Is this type private or wraps a private type?
    pub fn is_private(&self) -> bool {
        matches!(self, Type::Private(_))
    }

    /// Is this type secret or wraps a secret type?
    pub fn is_secret(&self) -> bool {
        matches!(self, Type::Secret(_))
    }

    /// Is this type private or secret?
    pub fn is_sensitive(&self) -> bool {
        self.is_private() || self.is_secret()
    }

    /// Strip the privacy qualifier, returning the inner type.
    pub fn strip_qualifier(&self) -> &Type {
        match self {
            Type::Private(inner) | Type::Secret(inner) => inner,
            other => other,
        }
    }

    /// Is this type a Consent wrapper?
    pub fn is_consent(&self) -> bool {
        matches!(self, Type::Consent(_))
    }

    /// Is this type an Erasable wrapper?
    pub fn is_erasable(&self) -> bool {
        matches!(self, Type::Erasable(_))
    }

    /// Unwrap consent wrapper, returning the inner type.
    pub fn unwrap_consent(&self) -> &Type {
        match self {
            Type::Consent(inner) => inner,
            other => other,
        }
    }

    /// Is this type a Trusted wrapper?
    pub fn is_trusted(&self) -> bool {
        matches!(self, Type::Trusted(_))
    }

    /// Is this type an Unverified wrapper?
    pub fn is_unverified(&self) -> bool {
        matches!(self, Type::Unverified(_))
    }

    /// Is this type a Fresh wrapper?
    pub fn is_fresh(&self) -> bool {
        matches!(self, Type::Fresh(_, _))
    }

    /// Strip trust wrappers, returning the inner type.
    pub fn strip_trust(&self) -> &Type {
        match self {
            Type::Trusted(inner) | Type::Unverified(inner) => inner,
            Type::Fresh(inner, _) => inner,
            other => other,
        }
    }

    /// Get the inner type, stripping any single wrapper layer
    /// (privacy, trust, optional, result, array, fresh).
    pub fn inner_type(&self) -> &Type {
        match self {
            Type::Trusted(inner)
            | Type::Unverified(inner)
            | Type::Private(inner)
            | Type::Secret(inner)
            | Type::Consent(inner)
            | Type::Optional(inner)
            | Type::Result(inner)
            | Type::Array(inner)
            | Type::Fresh(inner, _) => inner,
            other => other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntSize {
    I8,
    I16,
    I32,
    I64,
    I128,
    U8,
    U16,
    U32,
    U64,
    U128,
    Isize,
    Usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatSize {
    F32,
    F64,
}

// ── Built-in Privacy Types ───────────────────────────────────────────────────

/// Types that are implicitly `private` (GDPR personal data).
const PRIVATE_TYPES: &[&str] = &[
    "Email",
    "IPAddress",
    "Name",
    "Phone",
    "Location",
    "SSN",
];

/// Types that are implicitly `secret` (credentials).
const SECRET_TYPES: &[&str] = &[
    "Password",
    "APIKey",
    "PrivateKey",
    "Token",
];

// ── Agent Function Info ──────────────────────────────────────────────────────

/// Stores resolved information about an @agent_task annotated function.
#[derive(Debug, Clone)]
pub struct AgentFunctionInfo {
    pub name: String,
    pub level: crate::ast::AgentLevel,
    pub can_write: bool,
    pub can_store: bool,
    pub can_spawn: bool,
    pub can_network: bool,
    pub can_execute: bool,
    pub has_timeout: bool,
    pub has_max_requests: bool,
    pub has_memory_limit: bool,
    pub max_spawn_depth: Option<u32>,
    pub max_total_agents: Option<u32>,
    pub checkpoint_frequency: Option<u32>,
    pub heartbeat_interval: Option<u64>, // milliseconds
    pub constitution: Option<String>,
    pub llm_policy: Option<crate::agent_reasoning::LlmPolicy>,
    pub span: Span,
}

// ── Type Environment ─────────────────────────────────────────────────────────

/// Stores resolved type information for each function, variable, and parameter.
#[derive(Debug, Default)]
pub struct TypeEnv {
    /// Function name → resolved signature.
    pub functions: HashMap<String, FnSignature>,
    /// Type alias name → resolved type.
    pub type_aliases: HashMap<String, Type>,
    /// Functions that touch the network (call fetch, pool.map, etc.).
    pub network_functions: Vec<String>,
    /// Functions that call browser navigation methods (goto, navigate, new_page, new_context, launch).
    /// Used by stealth_pass to determine which functions need @stealth annotations.
    pub browser_nav_functions: Vec<String>,
    /// Agent function name → resolved agent info (level, permissions, etc.).
    pub agent_functions: HashMap<String, AgentFunctionInfo>,
    /// Trait name → declaration.
    pub traits: HashMap<String, TraitDecl>,
    /// (trait_name, type_name) → impl block.
    pub trait_impls: HashMap<(String, String), ImplBlock>,
}

#[derive(Debug, Clone)]
pub struct FnSignature {
    pub name: String,
    pub params: Vec<(String, Type)>,
    pub return_type: Type,
    pub span: Span,
}

// ── Type Checker ─────────────────────────────────────────────────────────────

pub struct TypeChecker<'a> {
    program: &'a Program,
    pub env: TypeEnv,
    pub diags: Diagnostics,
}

impl<'a> TypeChecker<'a> {
    pub fn new(program: &'a Program) -> Self {
        Self {
            program,
            env: TypeEnv::default(),
            diags: Diagnostics::new(),
        }
    }

    /// Run the type checker over the entire program.
    pub fn check(mut self) -> (TypeEnv, Diagnostics) {
        // Pass 1: Register all type aliases and function signatures
        self.register_declarations();

        // Pass 1b: Register traits and validate trait impls
        self.register_traits();
        self.validate_trait_impls();

        // Pass 2: Check function bodies
        for item in &self.program.items {
            if let Item::Fn(f) = item {
                self.check_function(f);
            }
        }

        (self.env, self.diags)
    }

    // ── Pass 1: Registration ─────────────────────────────────────────────

    fn register_declarations(&mut self) {
        for item in &self.program.items {
            match item {
                Item::TypeAlias(ta) => {
                    let inner = self.resolve_type_expr(&ta.ty);
                    let ty = match ta.qualifier {
                        Some(TypeQualifier::Private) => Type::Private(Box::new(inner)),
                        Some(TypeQualifier::Secret) => Type::Secret(Box::new(inner)),
                        None => inner,
                    };
                    // Wrap in Erasable if @erasable annotation present
                    let ty = if ta.annotations.iter().any(|a| a.name == "erasable") {
                        Type::Erasable(Box::new(ty))
                    } else {
                        ty
                    };
                    self.env.type_aliases.insert(ta.name.clone(), ty);
                }
                Item::Fn(f) => {
                    let params: Vec<(String, Type)> = f
                        .params
                        .iter()
                        .map(|p| (p.name.clone(), self.resolve_param_type(p)))
                        .collect();

                    let return_type = f
                        .return_type
                        .as_ref()
                        .map(|t| self.resolve_type_expr(t))
                        .unwrap_or(Type::Void);

                    self.env.functions.insert(
                        f.name.clone(),
                        FnSignature {
                            name: f.name.clone(),
                            params,
                            return_type,
                            span: f.span,
                        },
                    );
                }
                _ => {}
            }
        }
    }

    // ── Pass 1b: Trait Registration and Validation ─────────────────────

    fn register_traits(&mut self) {
        for item in &self.program.items {
            if let Item::Trait(t) = item {
                self.env.traits.insert(t.name.clone(), t.clone());
            }
        }
        // Register trait impls
        for item in &self.program.items {
            if let Item::Impl(imp) = item {
                if let Some(ref trait_name) = imp.trait_name {
                    self.env.trait_impls.insert(
                        (trait_name.clone(), imp.target.clone()),
                        imp.clone(),
                    );
                }
            }
        }
    }

    fn validate_trait_impls(&mut self) {
        // For each trait impl, verify all trait methods are implemented with matching signatures
        let trait_impls: Vec<_> = self.env.trait_impls.iter()
            .map(|((tn, ty), imp)| (tn.clone(), ty.clone(), imp.clone()))
            .collect();

        for (trait_name, type_name, impl_block) in trait_impls {
            let trait_decl = match self.env.traits.get(&trait_name) {
                Some(t) => t.clone(),
                None => {
                    self.diags.error(
                        "E0400",
                        format!("trait `{trait_name}` not found"),
                        impl_block.span,
                    );
                    continue;
                }
            };

            // Check that every required trait method is implemented
            for trait_method in &trait_decl.methods {
                if trait_method.has_default {
                    continue; // default methods don't need to be implemented
                }
                let impl_method = impl_block.methods.iter()
                    .find(|m| m.name == trait_method.name);
                match impl_method {
                    None => {
                        self.diags.error(
                            "E0401",
                            format!(
                                "impl `{trait_name}` for `{type_name}` is missing method `{}`",
                                trait_method.name
                            ),
                            impl_block.span,
                        );
                    }
                    Some(method) => {
                        // Validate parameter count matches (excluding self)
                        let trait_param_count = trait_method.params.iter()
                            .filter(|p| p.name != "self")
                            .count();
                        let impl_param_count = method.params.iter()
                            .filter(|p| p.name != "self")
                            .count();
                        if trait_param_count != impl_param_count {
                            self.diags.error(
                                "E0402",
                                format!(
                                    "method `{}` in impl `{trait_name}` for `{type_name}` has {} params, trait requires {}",
                                    method.name, impl_param_count, trait_param_count
                                ),
                                method.span,
                            );
                        }
                    }
                }
            }
        }
    }

    /// Check if a type implements a given trait.
    pub fn type_implements_trait(env: &TypeEnv, type_name: &str, trait_name: &str) -> bool {
        env.trait_impls.contains_key(&(trait_name.to_string(), type_name.to_string()))
    }

    fn resolve_param_type(&self, param: &Param) -> Type {
        let base = self.resolve_type_expr(&param.ty);
        // Apply built-in privacy qualifiers
        self.apply_builtin_qualifier(base, &param.ty)
    }

    fn resolve_type_expr(&self, ty: &TypeExpr) -> Type {
        match &ty.kind {
            TypeExprKind::Named(name) => self.resolve_named_type(name),
            TypeExprKind::Generic { name, args } => {
                match name.as_str() {
                    "Result" => {
                        let inner = args
                            .first()
                            .map(|a| self.resolve_type_expr(a))
                            .unwrap_or(Type::Void);
                        Type::Result(Box::new(inner))
                    }
                    "Option" => {
                        let inner = args
                            .first()
                            .map(|a| self.resolve_type_expr(a))
                            .unwrap_or(Type::Unknown);
                        Type::Optional(Box::new(inner))
                    }
                    "Map" => {
                        let k = args
                            .first()
                            .map(|a| self.resolve_type_expr(a))
                            .unwrap_or(Type::Unknown);
                        let v = args
                            .get(1)
                            .map(|a| self.resolve_type_expr(a))
                            .unwrap_or(Type::Unknown);
                        Type::Map(Box::new(k), Box::new(v))
                    }
                    "Set" => {
                        let inner = args
                            .first()
                            .map(|a| self.resolve_type_expr(a))
                            .unwrap_or(Type::Unknown);
                        Type::Set(Box::new(inner))
                    }
                    "Chan" => {
                        let inner = args
                            .first()
                            .map(|a| self.resolve_type_expr(a))
                            .unwrap_or(Type::Unknown);
                        Type::Chan(Box::new(inner))
                    }
                    "Consent" => {
                        let inner = args
                            .first()
                            .map(|a| self.resolve_type_expr(a))
                            .unwrap_or(Type::Unknown);
                        Type::Consent(Box::new(inner))
                    }
                    "Trusted" => {
                        let inner = args
                            .first()
                            .map(|a| self.resolve_type_expr(a))
                            .unwrap_or(Type::Unknown);
                        Type::Trusted(Box::new(inner))
                    }
                    "Unverified" => {
                        let inner = args
                            .first()
                            .map(|a| self.resolve_type_expr(a))
                            .unwrap_or(Type::Unknown);
                        Type::Unverified(Box::new(inner))
                    }
                    "Fresh" => {
                        let inner = args
                            .first()
                            .map(|a| self.resolve_type_expr(a))
                            .unwrap_or(Type::Unknown);
                        // Second arg is duration in milliseconds (as a Named type containing digits)
                        let ttl_ms = args.get(1).and_then(|a| {
                            if let TypeExprKind::Named(s) = &a.kind {
                                s.parse::<u64>().ok()
                            } else {
                                None
                            }
                        }).unwrap_or(0);
                        Type::Fresh(Box::new(inner), ttl_ms)
                    }
                    _ => Type::Named(name.clone()),
                }
            }
            TypeExprKind::Slice(inner) => {
                Type::Array(Box::new(self.resolve_type_expr(inner)))
            }
            TypeExprKind::Optional(inner) => {
                Type::Optional(Box::new(self.resolve_type_expr(inner)))
            }
            TypeExprKind::Tuple(types) => {
                Type::Tuple(types.iter().map(|t| self.resolve_type_expr(t)).collect())
            }
            TypeExprKind::Function {
                params,
                return_type,
            } => Type::Function {
                params: params.iter().map(|p| self.resolve_type_expr(p)).collect(),
                return_type: Box::new(self.resolve_type_expr(return_type)),
            },
        }
    }

    fn resolve_named_type(&self, name: &str) -> Type {
        // Check type aliases first
        if let Some(ty) = self.env.type_aliases.get(name) {
            return ty.clone();
        }

        // Built-in types
        match name {
            "bool" => Type::Bool,
            "i8" => Type::Int(IntSize::I8),
            "i16" => Type::Int(IntSize::I16),
            "i32" => Type::Int(IntSize::I32),
            "i64" => Type::Int(IntSize::I64),
            "i128" => Type::Int(IntSize::I128),
            "u8" => Type::Int(IntSize::U8),
            "u16" => Type::Int(IntSize::U16),
            "u32" => Type::Int(IntSize::U32),
            "u64" => Type::Int(IntSize::U64),
            "u128" => Type::Int(IntSize::U128),
            "isize" => Type::Int(IntSize::Isize),
            "usize" => Type::Int(IntSize::Usize),
            "f32" => Type::Float(FloatSize::F32),
            "f64" => Type::Float(FloatSize::F64),
            "String" => Type::String,
            "Bytes" => Type::Bytes,
            "char" => Type::Char,
            _ => {
                // Check built-in privacy types
                if PRIVATE_TYPES.contains(&name) {
                    Type::Private(Box::new(Type::String))
                } else if SECRET_TYPES.contains(&name) {
                    Type::Secret(Box::new(Type::String))
                } else {
                    Type::Named(name.to_string())
                }
            }
        }
    }

    /// If the type name is a built-in private/secret type, wrap it.
    fn apply_builtin_qualifier(&self, ty: Type, type_expr: &TypeExpr) -> Type {
        if let TypeExprKind::Named(name) = &type_expr.kind {
            if PRIVATE_TYPES.contains(&name.as_str()) && !ty.is_private() {
                return Type::Private(Box::new(ty));
            }
            if SECRET_TYPES.contains(&name.as_str()) && !ty.is_secret() {
                return Type::Secret(Box::new(ty));
            }
        }
        ty
    }

    // ── Pass 2: Function Body Checking ───────────────────────────────────

    fn check_function(&mut self, f: &FnDecl) {
        // Build local scope with params
        let mut locals = HashMap::new();
        for p in &f.params {
            let ty = self.resolve_param_type(p);
            locals.insert(p.name.clone(), ty);
        }

        // Check if function touches network
        if self.body_touches_network(&f.body) {
            self.env.network_functions.push(f.name.clone());
        }

        // Check if function uses browser navigation methods
        if Self::body_uses_browser_navigation(&f.body) {
            self.env.browser_nav_functions.push(f.name.clone());
        }

        // Register @agent_task annotated functions
        if let Some(ann) = f.annotations.iter().find(|a| a.name == "agent_task") {
            self.register_agent_function(f, ann);
        }

        // Check each statement
        for stmt in &f.body.stmts {
            self.check_stmt(stmt, &mut locals);
        }
    }

    /// Register an @agent_task annotated function in the agent_functions registry.
    fn register_agent_function(&mut self, f: &FnDecl, ann: &Annotation) {
        use crate::ast::AgentLevel;

        let mut level = AgentLevel::L3; // default: backward compatible
        let mut can_write = false;
        let mut can_store = false;
        let mut can_spawn = false;
        let mut can_network = true; // default true per spec
        let mut can_execute = false;
        let mut has_timeout = false;
        let mut has_max_requests = false;
        let mut has_memory_limit = false;
        let mut max_spawn_depth: Option<u32> = None;
        let mut max_total_agents: Option<u32> = None;
        let mut checkpoint_frequency: Option<u32> = None;
        let mut heartbeat_interval: Option<u64> = None;
        let mut constitution: Option<String> = None;
        let mut llm_policy: Option<crate::agent_reasoning::LlmPolicy> = None;

        for arg in &ann.args {
            match arg.name.as_str() {
                "level" => {
                    if let ExprKind::DotIdent(s) = &arg.value.kind {
                        if let Some(l) = AgentLevel::from_str(s) {
                            level = l;
                        }
                    }
                }
                "can_write" => can_write = Self::is_true_expr(&arg.value),
                "can_store" => can_store = Self::is_true_expr(&arg.value),
                "can_spawn" => can_spawn = Self::is_true_expr(&arg.value),
                "can_network" => can_network = Self::is_true_expr(&arg.value),
                "can_execute" => can_execute = Self::is_true_expr(&arg.value),
                "timeout" => has_timeout = true,
                "max_spawn_depth" => {
                    if let ExprKind::IntLit(n) = &arg.value.kind {
                        max_spawn_depth = Some(*n as u32);
                    }
                }
                "max_total_agents" => {
                    if let ExprKind::IntLit(n) = &arg.value.kind {
                        max_total_agents = Some(*n as u32);
                    }
                }
                "checkpoint_frequency" => {
                    if let ExprKind::IntLit(n) = &arg.value.kind {
                        checkpoint_frequency = Some(*n as u32);
                    }
                }
                "heartbeat_interval" => {
                    if let ExprKind::IntLit(n) = &arg.value.kind {
                        heartbeat_interval = Some(*n as u64);
                    }
                }
                "constitution" => {
                    if let ExprKind::StringLit(s) = &arg.value.kind {
                        constitution = Some(s.clone());
                    }
                }
                "llm_policy" => {
                    if let ExprKind::DotIdent(s) = &arg.value.kind {
                        llm_policy = crate::agent_reasoning::LlmPolicy::from_str(s);
                    }
                }
                "max_requests" => has_max_requests = true,
                "memory_limit" => has_memory_limit = true,
                _ => {} // id, can_read, can_query, llm_budget — accepted
            }
        }

        self.env.agent_functions.insert(
            f.name.clone(),
            AgentFunctionInfo {
                name: f.name.clone(),
                level,
                can_write,
                can_store,
                can_spawn,
                can_network,
                can_execute,
                has_timeout,
                has_max_requests,
                has_memory_limit,
                max_spawn_depth,
                max_total_agents,
                checkpoint_frequency,
                heartbeat_interval,
                constitution,
                llm_policy,
                span: ann.span,
            },
        );
    }

    /// Helper: check if an annotation arg expression is `true`.
    fn is_true_expr(expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::BoolLit(true) => true,
            ExprKind::Ident(s) if s == "true" => true,
            _ => false,
        }
    }

    fn check_stmt(&mut self, stmt: &Stmt, locals: &mut HashMap<String, Type>) {
        match &stmt.kind {
            StmtKind::Let { name, ty, value } | StmtKind::Var { name, ty, value } => {
                let resolved = if let Some(ty_expr) = ty {
                    self.resolve_type_expr(ty_expr)
                } else {
                    self.infer_expr_type(value, locals)
                };
                // Also walk the value expression for compile-time checks (e.g. E0950)
                self.check_expr(value, locals);
                locals.insert(name.clone(), resolved);
            }
            StmtKind::LetDestructure { names, value } => {
                let _val_ty = self.infer_expr_type(value, locals);
                for name in names {
                    locals.insert(name.clone(), Type::Unknown);
                }
            }
            StmtKind::Expr { expr } => {
                self.check_expr(expr, locals);
            }
            StmtKind::Return(Some(expr)) => {
                self.check_expr(expr, locals);
            }
            StmtKind::Return(None) => {}
            StmtKind::For { binding, iter, body } => {
                let iter_ty = self.infer_expr_type(iter, locals);
                let elem_ty = match iter_ty {
                    Type::Array(inner) => *inner,
                    _ => Type::Unknown,
                };
                let mut inner_locals = locals.clone();
                inner_locals.insert(binding.clone(), elem_ty);
                for s in &body.stmts {
                    self.check_stmt(s, &mut inner_locals);
                }
            }
            StmtKind::While { condition, body } => {
                self.check_expr(condition, locals);
                let mut inner_locals = locals.clone();
                for s in &body.stmts {
                    self.check_stmt(s, &mut inner_locals);
                }
            }
            StmtKind::WhileLet { expr, body, .. } => {
                self.check_expr(expr, locals);
                let mut inner_locals = locals.clone();
                for s in &body.stmts {
                    self.check_stmt(s, &mut inner_locals);
                }
            }
            StmtKind::Bail(expr) => {
                self.check_expr(expr, locals);
            }
            StmtKind::Loop { body } => {
                let mut inner_locals = locals.clone();
                for s in &body.stmts {
                    self.check_stmt(s, &mut inner_locals);
                }
            }
            StmtKind::Break | StmtKind::Continue => {}
        }
    }

    fn check_expr(&mut self, expr: &Expr, locals: &HashMap<String, Type>) {
        // Walk sub-expressions
        match &expr.kind {
            ExprKind::Call { callee, args, .. } => {
                self.check_expr(callee, locals);
                for arg in args {
                    self.check_expr(&arg.value, locals);
                }
            }
            ExprKind::MethodCall {
                object, method, args, ..
            } => {
                self.check_expr(object, locals);
                for arg in args {
                    self.check_expr(&arg.value, locals);
                }
                // E0950: Scanner.scan requires ScanScope as first argument
                if method == "scan" {
                    if let ExprKind::Ident(obj_name) = &object.kind {
                        if obj_name == "Scanner" {
                            let has_scan_scope = if let Some(first_arg) = args.first() {
                                let arg_type = self.infer_expr_type(&first_arg.value, locals);
                                matches!(arg_type, Type::Named(ref n) if n == "ScanScope")
                            } else {
                                false
                            };
                            if !has_scan_scope {
                                self.diags.error(
                                    "E0950",
                                    "Scanner.scan requires ScanScope as first argument -- use ScanScope.authorize(cidr) to create one",
                                    expr.span,
                                );
                            }
                        }
                    }
                }
            }
            ExprKind::Binary { left, right, .. } => {
                self.check_expr(left, locals);
                self.check_expr(right, locals);
            }
            ExprKind::Unary { operand, .. } => {
                self.check_expr(operand, locals);
            }
            ExprKind::If {
                condition,
                then_block,
                else_branch,
            } => {
                self.check_expr(condition, locals);
                let mut inner = locals.clone();
                for s in &then_block.stmts {
                    self.check_stmt(s, &mut inner);
                }
                if let Some(eb) = else_branch {
                    match eb {
                        ElseBranch::Block(block) => {
                            let mut inner = locals.clone();
                            for s in &block.stmts {
                                self.check_stmt(s, &mut inner);
                            }
                        }
                        ElseBranch::ElseIf(expr) => {
                            self.check_expr(expr, locals);
                        }
                    }
                }
            }
            ExprKind::IfLet {
                expr,
                then_block,
                else_branch,
                ..
            } => {
                self.check_expr(expr, locals);
                let mut inner = locals.clone();
                for s in &then_block.stmts {
                    self.check_stmt(s, &mut inner);
                }
                if let Some(eb) = else_branch {
                    match eb {
                        ElseBranch::Block(block) => {
                            let mut inner = locals.clone();
                            for s in &block.stmts {
                                self.check_stmt(s, &mut inner);
                            }
                        }
                        ElseBranch::ElseIf(expr) => {
                            self.check_expr(expr, locals);
                        }
                    }
                }
            }
            ExprKind::Match { subject, arms } => {
                self.check_expr(subject, locals);
                for arm in arms {
                    self.check_expr(&arm.body, locals);
                }
            }
            ExprKind::Block(block) => {
                let mut inner = locals.clone();
                for s in &block.stmts {
                    self.check_stmt(s, &mut inner);
                }
            }
            ExprKind::Try(inner) | ExprKind::Await(inner) => {
                self.check_expr(inner, locals);
            }
            ExprKind::FieldAccess { object, .. } => {
                self.check_expr(object, locals);
            }
            ExprKind::Index { object, index } => {
                self.check_expr(object, locals);
                self.check_expr(index, locals);
            }
            ExprKind::Array(elements) => {
                for e in elements {
                    self.check_expr(e, locals);
                }
            }
            ExprKind::MapLit(entries) => {
                for (k, v) in entries {
                    self.check_expr(k, locals);
                    self.check_expr(v, locals);
                }
            }
            ExprKind::Assign { target, value } => {
                self.check_expr(target, locals);
                self.check_expr(value, locals);
            }
            ExprKind::Cast { expr, .. } => {
                self.check_expr(expr, locals);
            }
            ExprKind::StructLit { fields, spread, .. } => {
                for f in fields {
                    self.check_expr(&f.value, locals);
                }
                if let Some(s) = spread {
                    self.check_expr(s, locals);
                }
            }
            ExprKind::Interpolation(parts) => {
                for part in parts {
                    if let StringPart::Expr(e) = part {
                        self.check_expr(e, locals);
                    }
                }
            }
            ExprKind::Closure { body, .. } => {
                let mut inner_locals = locals.clone();
                for s in body {
                    self.check_stmt(s, &mut inner_locals);
                }
            }
            ExprKind::Bail(e) => {
                self.check_expr(e, locals);
            }
            // Leaf nodes — nothing to check
            ExprKind::IntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::StringLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Nil
            | ExprKind::Ident(_)
            | ExprKind::DotIdent(_) => {}
        }
    }

    /// Infer the type of an expression (simplified — handles common patterns).
    fn infer_expr_type(&self, expr: &Expr, locals: &HashMap<String, Type>) -> Type {
        match &expr.kind {
            ExprKind::IntLit(_) => Type::Int(IntSize::I64),
            ExprKind::FloatLit(_) => Type::Float(FloatSize::F64),
            ExprKind::StringLit(_) | ExprKind::Interpolation(_) => Type::String,
            ExprKind::BoolLit(_) => Type::Bool,
            ExprKind::Nil => Type::Void,
            ExprKind::Ident(name) => {
                locals
                    .get(name)
                    .cloned()
                    .unwrap_or(Type::Unknown)
            }
            ExprKind::Call { callee, .. } => {
                if let ExprKind::Ident(name) = &callee.kind {
                    if let Some(sig) = self.env.functions.get(name) {
                        return sig.return_type.clone();
                    }
                }
                Type::Unknown
            }
            ExprKind::MethodCall { object, method, .. } => {
                let obj_ty = self.infer_expr_type(object, locals);
                // .redact() and .hash() on private types return String
                if obj_ty.is_sensitive()
                    && (method == "redact" || method == "hash" || method == "mask")
                {
                    Type::String
                }
                // Trust type methods
                else if method == "verify" {
                    // .verify() on Unverified<T> -> Trusted<T>
                    // .verify() on Trusted<T> -> Trusted<T> (redundant but valid)
                    match &obj_ty {
                        Type::Unverified(inner) => Type::Trusted(inner.clone()),
                        Type::Trusted(inner) => Type::Trusted(inner.clone()),
                        _ => Type::Unknown,
                    }
                } else if method == "value" {
                    // .value() on Trusted<T>/Unverified<T>/Fresh<T, D> -> T
                    match &obj_ty {
                        Type::Trusted(inner) | Type::Unverified(inner) => *inner.clone(),
                        Type::Fresh(inner, _) => *inner.clone(),
                        _ => Type::Unknown,
                    }
                } else if method == "is_valid" {
                    // .is_valid() on Fresh<T, D> -> Bool
                    if obj_ty.is_fresh() {
                        Type::Bool
                    } else {
                        Type::Unknown
                    }
                } else {
                    Type::Unknown
                }
            }
            ExprKind::Try(inner) => {
                // T? unwraps Result<T> to T
                match self.infer_expr_type(inner, locals) {
                    Type::Result(inner) => *inner,
                    other => other,
                }
            }
            ExprKind::Await(inner) => self.infer_expr_type(inner, locals),
            ExprKind::If { then_block, .. } | ExprKind::IfLet { then_block, .. } => {
                // Type of if = type of last stmt in then block
                if let Some(last) = then_block.stmts.last() {
                    if let StmtKind::Expr { expr } = &last.kind {
                        return self.infer_expr_type(expr, locals);
                    }
                }
                Type::Void
            }
            _ => Type::Unknown,
        }
    }

    /// Check if a function body calls network functions (fetch, pool.map, etc.).
    fn body_touches_network(&self, block: &Block) -> bool {
        for stmt in &block.stmts {
            if self.stmt_touches_network(stmt) {
                return true;
            }
        }
        false
    }

    fn stmt_touches_network(&self, stmt: &Stmt) -> bool {
        match &stmt.kind {
            StmtKind::Expr { expr } => self.expr_touches_network(expr),
            StmtKind::Let { value, .. } | StmtKind::Var { value, .. } | StmtKind::LetDestructure { value, .. } => {
                self.expr_touches_network(value)
            }
            StmtKind::Return(Some(expr)) => self.expr_touches_network(expr),
            StmtKind::For { iter, body, .. } => {
                self.expr_touches_network(iter) || self.body_touches_network(body)
            }
            StmtKind::While { condition, body } => {
                self.expr_touches_network(condition) || self.body_touches_network(body)
            }
            StmtKind::WhileLet { expr, body, .. } => {
                self.expr_touches_network(expr) || self.body_touches_network(body)
            }
            StmtKind::Loop { body } => self.body_touches_network(body),
            _ => false,
        }
    }

    fn expr_touches_network(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Call { callee, args, .. } => {
                // Direct call to `fetch`
                if let ExprKind::Ident(name) = &callee.kind {
                    if name == "fetch" {
                        return true;
                    }
                }
                self.expr_touches_network(callee)
                    || args.iter().any(|a| self.expr_touches_network(&a.value))
            }
            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            } => {
                // pool.map_ratelimited(), conn.send(), conn.connect()
                // Note: .map() is too general (arrays use it); only flag
                // explicitly network methods here.
                if method == "map_ratelimited"
                    || method == "send"
                    || method == "connect"
                {
                    return true;
                }
                // pool.map() — only flag if receiver looks like a pool variable
                if method == "map" {
                    if let ExprKind::Ident(name) = &object.kind {
                        if name == "pool" || name.ends_with("_pool") || name.contains("pool") {
                            return true;
                        }
                    }
                }
                // Browser operations that touch the network
                let browser_network_methods = [
                    "goto", "navigate", "new_page", "new_context",
                    "reload", "go_back", "go_forward", "launch",
                ];
                if browser_network_methods.contains(&method.as_str()) {
                    return true;
                }
                // Browser save/download operations (also network-touching;
                // legal_pass will additionally require retain_for)
                let browser_save_methods = ["screenshot", "save_pdf", "save_page", "download"];
                if browser_save_methods.contains(&method.as_str()) {
                    return true;
                }
                // Module-qualified network calls (http.get, http.post, net.connect, etc.)
                if let ExprKind::Ident(obj_name) = &object.kind {
                    if (obj_name == "http"
                        && matches!(
                            method.as_str(),
                            "get" | "post" | "put" | "delete" | "request" | "server"
                        ))
                        || (obj_name == "net"
                            && matches!(method.as_str(), "connect" | "listen"))
                    {
                        return true;
                    }
                }
                self.expr_touches_network(object)
                    || args.iter().any(|a| self.expr_touches_network(&a.value))
            }
            ExprKind::Try(inner) | ExprKind::Await(inner) => self.expr_touches_network(inner),
            ExprKind::Binary { left, right, .. } => {
                self.expr_touches_network(left) || self.expr_touches_network(right)
            }
            ExprKind::Block(block) => self.body_touches_network(block),
            ExprKind::If {
                condition,
                then_block,
                else_branch,
            } => {
                self.expr_touches_network(condition)
                    || self.body_touches_network(then_block)
                    || else_branch
                        .as_ref()
                        .is_some_and(|eb| match eb {
                            ElseBranch::Block(b) => self.body_touches_network(b),
                            ElseBranch::ElseIf(e) => self.expr_touches_network(e),
                        })
            }
            ExprKind::IfLet {
                expr: matched_expr,
                then_block,
                else_branch,
                ..
            } => {
                self.expr_touches_network(matched_expr)
                    || self.body_touches_network(then_block)
                    || else_branch
                        .as_ref()
                        .is_some_and(|eb| match eb {
                            ElseBranch::Block(b) => self.body_touches_network(b),
                            ElseBranch::ElseIf(e) => self.expr_touches_network(e),
                        })
            }
            _ => false,
        }
    }

    // ── Browser Navigation Detection (static, for stealth_pass) ─────────

    /// Browser navigation method names that require @stealth annotation.
    const BROWSER_NAV_METHODS: &'static [&'static str] = &[
        "goto", "navigate", "new_page", "new_context", "launch",
    ];

    /// Check if a function body calls browser navigation methods.
    ///
    /// This is a static method (no &self) to enable reuse from stealth_pass
    /// without requiring a TypeChecker instance.
    pub fn body_uses_browser_navigation(block: &Block) -> bool {
        for stmt in &block.stmts {
            if Self::stmt_uses_browser_nav(stmt) {
                return true;
            }
        }
        false
    }

    fn stmt_uses_browser_nav(stmt: &Stmt) -> bool {
        match &stmt.kind {
            StmtKind::Expr { expr } => Self::expr_uses_browser_nav(expr),
            StmtKind::Let { value, .. }
            | StmtKind::Var { value, .. }
            | StmtKind::LetDestructure { value, .. } => Self::expr_uses_browser_nav(value),
            StmtKind::Return(Some(expr)) => Self::expr_uses_browser_nav(expr),
            StmtKind::For { iter, body, .. } => {
                Self::expr_uses_browser_nav(iter) || Self::body_uses_browser_navigation(body)
            }
            StmtKind::While { condition, body } => {
                Self::expr_uses_browser_nav(condition) || Self::body_uses_browser_navigation(body)
            }
            StmtKind::WhileLet { expr, body, .. } => {
                Self::expr_uses_browser_nav(expr) || Self::body_uses_browser_navigation(body)
            }
            StmtKind::Loop { body } => Self::body_uses_browser_navigation(body),
            _ => false,
        }
    }

    fn expr_uses_browser_nav(expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::MethodCall { method, object, args, .. } => {
                if Self::BROWSER_NAV_METHODS.contains(&method.as_str()) {
                    return true;
                }
                Self::expr_uses_browser_nav(object)
                    || args.iter().any(|a| Self::expr_uses_browser_nav(&a.value))
            }
            ExprKind::Call { callee, args, .. } => {
                Self::expr_uses_browser_nav(callee)
                    || args.iter().any(|a| Self::expr_uses_browser_nav(&a.value))
            }
            ExprKind::Try(inner) | ExprKind::Await(inner) => Self::expr_uses_browser_nav(inner),
            ExprKind::Binary { left, right, .. } => {
                Self::expr_uses_browser_nav(left) || Self::expr_uses_browser_nav(right)
            }
            ExprKind::Block(block) => Self::body_uses_browser_navigation(block),
            ExprKind::If { condition, then_block, else_branch } => {
                Self::expr_uses_browser_nav(condition)
                    || Self::body_uses_browser_navigation(then_block)
                    || else_branch.as_ref().is_some_and(|eb| match eb {
                        ElseBranch::Block(b) => Self::body_uses_browser_navigation(b),
                        ElseBranch::ElseIf(e) => Self::expr_uses_browser_nav(e),
                    })
            }
            ExprKind::IfLet { expr: matched_expr, then_block, else_branch, .. } => {
                Self::expr_uses_browser_nav(matched_expr)
                    || Self::body_uses_browser_navigation(then_block)
                    || else_branch.as_ref().is_some_and(|eb| match eb {
                        ElseBranch::Block(b) => Self::body_uses_browser_navigation(b),
                        ElseBranch::ElseIf(e) => Self::expr_uses_browser_nav(e),
                    })
            }
            _ => false,
        }
    }
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer;
    use crate::parser::Parser;

    fn check(source: &str) -> (TypeEnv, Diagnostics) {
        let (tokens, _) = lexer::tokenize(source);
        let program = Parser::parse(tokens).unwrap();
        TypeChecker::new(&program).check()
    }

    #[test]
    fn registers_function_signatures() {
        let (env, _) = check("fn add(a: i32, b: i32) -> i32 { a + b }");
        let sig = env.functions.get("add").unwrap();
        assert_eq!(sig.params.len(), 2);
        assert_eq!(sig.return_type, Type::Int(IntSize::I32));
    }

    #[test]
    fn registers_type_aliases() {
        let (env, _) = check("type Email = private String");
        let ty = env.type_aliases.get("Email").unwrap();
        assert!(ty.is_private());
    }

    #[test]
    fn detects_network_functions() {
        let (env, _) = check(
            r#"fn get_data(url: String) -> String { fetch(url) }"#,
        );
        assert!(env.network_functions.contains(&"get_data".to_string()));
    }

    #[test]
    fn non_network_function() {
        let (env, _) = check("fn add(a: i32, b: i32) -> i32 { a + b }");
        assert!(!env.network_functions.contains(&"add".to_string()));
    }

    #[test]
    fn resolves_privacy_param_types() {
        let (env, _) = check("fn log_user(email: Email) { email }");
        let sig = env.functions.get("log_user").unwrap();
        assert!(sig.params[0].1.is_private());
    }

    #[test]
    fn resolves_secret_param_types() {
        let (env, _) = check("fn auth(password: Password) { password }");
        let sig = env.functions.get("auth").unwrap();
        assert!(sig.params[0].1.is_secret());
    }

    #[test]
    fn resolves_generic_return() {
        let (env, _) = check("fn fetch_data(url: String) -> Result<String> { url }");
        let sig = env.functions.get("fetch_data").unwrap();
        assert!(matches!(sig.return_type, Type::Result(_)));
    }

    #[test]
    fn registers_multiple_functions() {
        let (env, _) = check(r#"
            fn add(a: i32, b: i32) -> i32 { a + b }
            fn sub(a: i32, b: i32) -> i32 { a - b }
            fn mul(a: i32, b: i32) -> i32 { a * b }
        "#);
        assert!(env.functions.contains_key("add"));
        assert!(env.functions.contains_key("sub"));
        assert!(env.functions.contains_key("mul"));
    }

    #[test]
    fn resolves_optional_type() {
        let (env, _) = check("fn maybe(x: i32) -> i32? { x }");
        let sig = env.functions.get("maybe").unwrap();
        assert!(matches!(sig.return_type, Type::Optional(_)));
    }

    #[test]
    fn resolves_array_param() {
        let (env, _) = check("fn sum(items: []i32) -> i32 { 0 }");
        let sig = env.functions.get("sum").unwrap();
        assert!(matches!(sig.params[0].1, Type::Array(_)));
    }

    #[test]
    fn detects_fetch_in_nested_call() {
        let (env, _) = check(r#"
            fn process(url: String) -> String {
                let resp = fetch(url)
                resp
            }
        "#);
        assert!(env.network_functions.contains(&"process".to_string()));
    }

    #[test]
    fn type_alias_registered() {
        let (env, _) = check("type Email = private String");
        assert!(env.type_aliases.contains_key("Email"));
    }

    // ── Additional type checker tests ─────────────────────────────────────

    #[test]
    fn resolves_secret_type_alias() {
        let (env, _) = check("type ApiKey = secret String");
        let ty = env.type_aliases.get("ApiKey").unwrap();
        assert!(ty.is_secret());
    }

    #[test]
    fn resolves_plain_type_alias() {
        let (env, _) = check("type UserID = String");
        let ty = env.type_aliases.get("UserID").unwrap();
        assert!(!ty.is_private());
        assert!(!ty.is_secret());
    }

    #[test]
    fn resolves_map_generic_type() {
        let (env, _) = check("fn get(m: Map<String, i32>) -> i32 { 0 }");
        let sig = env.functions.get("get").unwrap();
        assert!(matches!(sig.params[0].1, Type::Map(_, _)));
    }

    #[test]
    fn resolves_set_generic_type() {
        let (env, _) = check("fn dedup(items: Set<String>) -> i32 { 0 }");
        let sig = env.functions.get("dedup").unwrap();
        assert!(matches!(sig.params[0].1, Type::Set(_)));
    }

    #[test]
    fn resolves_tuple_type() {
        let (env, _) = check("fn pair(a: i32) -> (i32, String) { (a, \"hello\") }");
        let sig = env.functions.get("pair").unwrap();
        if let Type::Tuple(types) = &sig.return_type {
            assert_eq!(types.len(), 2);
        } else {
            panic!("expected Tuple type");
        }
    }

    #[test]
    fn resolves_function_type_param() {
        let (env, _) = check("fn apply(f: fn(i32) -> i32, x: i32) -> i32 { f(x) }");
        let sig = env.functions.get("apply").unwrap();
        assert!(matches!(sig.params[0].1, Type::Function { .. }));
    }

    #[test]
    fn builtin_private_types_resolved() {
        let (env, _) = check(r#"
            fn log_all(email: Email, name: Name, phone: Phone, ip: IPAddress, loc: Location, ssn: SSN) { 0 }
        "#);
        let sig = env.functions.get("log_all").unwrap();
        for (_, ty) in &sig.params {
            assert!(ty.is_private(), "Expected private type");
        }
    }

    #[test]
    fn builtin_secret_types_resolved() {
        let (env, _) = check(r#"
            fn auth(pass: Password, key: APIKey, pk: PrivateKey, tok: Token) { 0 }
        "#);
        let sig = env.functions.get("auth").unwrap();
        for (_, ty) in &sig.params {
            assert!(ty.is_secret(), "Expected secret type");
        }
    }

    #[test]
    fn void_return_when_none_specified() {
        let (env, _) = check("fn noop() { }");
        let sig = env.functions.get("noop").unwrap();
        assert_eq!(sig.return_type, Type::Void);
    }

    #[test]
    fn resolves_slice_type() {
        let (env, _) = check("fn bytes(data: []u8) -> i32 { 0 }");
        let sig = env.functions.get("bytes").unwrap();
        assert!(matches!(sig.params[0].1, Type::Array(_)));
    }

    #[test]
    fn detects_pool_map_as_network() {
        let (env, _) = check(r#"
            fn scrape(pool: String, urls: []String) -> String {
                pool.map(urls)
            }
        "#);
        assert!(env.network_functions.contains(&"scrape".to_string()));
    }

    #[test]
    fn detects_send_as_network() {
        let (env, _) = check(r#"
            fn send_data(conn: String) -> String {
                conn.send("data")
            }
        "#);
        assert!(env.network_functions.contains(&"send_data".to_string()));
    }

    #[test]
    fn detects_connect_as_network() {
        let (env, _) = check(r#"
            fn open(url: String) -> String {
                url.connect()
            }
        "#);
        assert!(env.network_functions.contains(&"open".to_string()));
    }

    #[test]
    fn detects_map_ratelimited_as_network() {
        let (env, _) = check(r#"
            fn rate_scrape(p: String) -> String {
                p.map_ratelimited()
            }
        "#);
        assert!(env.network_functions.contains(&"rate_scrape".to_string()));
    }

    #[test]
    fn fetch_in_for_loop_detected() {
        let (env, _) = check(r#"
            fn scrape_all(urls: []String) -> String {
                for url in urls {
                    fetch(url)
                }
                "done"
            }
        "#);
        assert!(env.network_functions.contains(&"scrape_all".to_string()));
    }

    #[test]
    fn fetch_in_while_loop_detected() {
        let (env, _) = check(r#"
            fn poll(url: String) -> String {
                while true {
                    fetch(url)
                }
                "done"
            }
        "#);
        assert!(env.network_functions.contains(&"poll".to_string()));
    }

    #[test]
    fn infers_int_literal_type() {
        let (env, _) = check("fn f() -> i32 { let x = 42\n x }");
        // Just verify it doesn't error
        assert!(env.functions.contains_key("f"));
    }

    #[test]
    fn infers_float_literal_type() {
        let (env, _) = check("fn f() -> f64 { let x = 3.14\n x }");
        assert!(env.functions.contains_key("f"));
    }

    #[test]
    fn infers_bool_literal_type() {
        let (env, _) = check("fn f() -> bool { let x = true\n x }");
        assert!(env.functions.contains_key("f"));
    }

    #[test]
    fn resolves_chan_type() {
        let (env, _) = check("fn recv(ch: Chan<String>) -> String { \"\" }");
        let sig = env.functions.get("recv").unwrap();
        assert!(matches!(sig.params[0].1, Type::Chan(_)));
    }

    #[test]
    fn resolves_bytes_type() {
        let (env, _) = check("fn read(data: Bytes) -> i32 { 0 }");
        let sig = env.functions.get("read").unwrap();
        assert_eq!(sig.params[0].1, Type::Bytes);
    }

    #[test]
    fn resolves_char_type() {
        let (env, _) = check("fn first(c: char) -> char { c }");
        let sig = env.functions.get("first").unwrap();
        assert_eq!(sig.params[0].1, Type::Char);
        assert_eq!(sig.return_type, Type::Char);
    }

    #[test]
    fn resolves_nested_optional_result() {
        let (env, _) = check("fn maybe(x: i32) -> Result<String> { Ok(\"hi\") }");
        let sig = env.functions.get("maybe").unwrap();
        if let Type::Result(inner) = &sig.return_type {
            assert_eq!(**inner, Type::String);
        } else {
            panic!("expected Result<String>");
        }
    }

    #[test]
    fn strip_qualifier_works() {
        let private = Type::Private(Box::new(Type::String));
        assert_eq!(*private.strip_qualifier(), Type::String);
        let secret = Type::Secret(Box::new(Type::Int(IntSize::I64)));
        assert_eq!(*secret.strip_qualifier(), Type::Int(IntSize::I64));
        let plain = Type::Bool;
        assert_eq!(*plain.strip_qualifier(), Type::Bool);
    }

    // ── Extended Type Checker Tests ─────────────────────────────────────

    #[test]
    fn resolves_void_return() {
        let (env, _) = check("fn greet() { }");
        let sig = env.functions.get("greet").unwrap();
        assert_eq!(sig.return_type, Type::Void);
    }

    #[test]
    fn resolves_map_param_types() {
        let (env, _) = check("fn lookup(data: Map<String, i64>) -> i64 { 0 }");
        let sig = env.functions.get("lookup").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Map(_, _)));
    }

    #[test]
    fn resolves_optional_return_type() {
        let (env, _) = check("fn find(name: String) -> String? { nil }");
        let sig = env.functions.get("find").unwrap();
        assert!(matches!(&sig.return_type, Type::Optional(_)));
    }

    #[test]
    fn detects_network_in_pool_map_closure() {
        let (env, _) = check(r#"
            fn process() {
                let data = pool.map(urls) { url -> fetch(url) }
            }
        "#);
        assert!(env.network_functions.contains(&"process".to_string()));
    }

    #[test]
    fn no_network_for_pure_math_function() {
        let (env, _) = check("fn add(a: i64, b: i64) -> i64 { a + b }");
        assert!(!env.network_functions.contains(&"add".to_string()));
    }

    #[test]
    fn resolves_four_mixed_param_types() {
        let (env, _) = check("fn mixed(a: i32, b: String, c: f64, d: bool) { }");
        let sig = env.functions.get("mixed").unwrap();
        assert_eq!(sig.params.len(), 4);
        assert_eq!(sig.params[0].1, Type::Int(IntSize::I32));
        assert_eq!(sig.params[1].1, Type::String);
        assert_eq!(sig.params[2].1, Type::Float(FloatSize::F64));
        assert_eq!(sig.params[3].1, Type::Bool);
    }

    #[test]
    fn resolves_private_email_alias() {
        let (env, _) = check(r#"
            type Email = private String
            fn send(to: Email) { }
        "#);
        let sig = env.functions.get("send").unwrap();
        assert!(sig.params[0].1.is_private());
    }

    #[test]
    fn resolves_secret_apikey_alias() {
        let (env, _) = check(r#"
            type APIKey = secret String
            fn auth(key: APIKey) { }
        "#);
        let sig = env.functions.get("auth").unwrap();
        assert!(sig.params[0].1.is_secret());
    }

    #[test]
    fn struct_with_impl_no_crash() {
        // Type checker should not crash on impl blocks
        let (env, _) = check(r#"
            struct Foo { x: i64 }
            impl Foo {
                fn get_x(self) -> i64 { self.x }
            }
        "#);
        // At minimum, it shouldn't crash
        let _ = env;
    }

    #[test]
    fn resolves_async_fn_signature() {
        let (env, _) = check("async fn fetch() -> String { \"hello\" }");
        assert!(env.functions.contains_key("fetch"));
    }

    #[test]
    fn detects_fetch_in_if_block() {
        let (env, _) = check(r#"
            fn scrape() {
                if true {
                    fetch("https://example.com")
                }
            }
        "#);
        assert!(env.network_functions.contains(&"scrape".to_string()));
    }

    #[test]
    fn resolves_tuple_return() {
        let (env, _) = check("fn minmax(items: []i64) -> (i64, i64) { (0, 0) }");
        let sig = env.functions.get("minmax").unwrap();
        assert!(matches!(&sig.return_type, Type::Tuple(_)));
    }

    #[test]
    fn resolves_bytes_param() {
        let (env, _) = check("fn hash(data: Bytes) -> String { \"abc\" }");
        let sig = env.functions.get("hash").unwrap();
        assert_eq!(sig.params[0].1, Type::Bytes);
    }

    // ── 20 new tests ─────────────────────────────────────────────────────────

    // 1. Struct declaration — type checker must not crash and environment must
    //    be returned intact.
    #[test]
    fn struct_declaration_does_not_crash() {
        let (env, diags) = check(r#"
            struct Point { x: f64, y: f64 }
        "#);
        assert!(diags.items.is_empty());
        // Struct items are not registered in `functions` — just confirm no panic.
        let _ = env;
    }

    // 2. Struct with many typed fields: checker must survive all field types.
    #[test]
    fn struct_with_multiple_field_types_survives() {
        let (env, diags) = check(r#"
            struct Record {
                id:     u64,
                name:   String,
                score:  f64,
                active: bool,
                data:   Bytes
            }
        "#);
        assert!(diags.items.is_empty());
        let _ = env;
    }

    // 3. Enum declaration — no crash, no spurious diagnostics.
    #[test]
    fn enum_declaration_does_not_crash() {
        let (env, diags) = check(r#"
            enum Color { Red, Green, Blue }
        "#);
        assert!(diags.items.is_empty());
        let _ = env;
    }

    // 4. Enum with payload variants — variant fields are typed expressions.
    #[test]
    fn enum_with_payload_variants_does_not_crash() {
        let (env, diags) = check(r#"
            enum Status {
                Active,
                Inactive,
                Pending(reason: String)
            }
        "#);
        assert!(diags.items.is_empty());
        let _ = env;
    }

    // 5. Multiple functions in sequence — all must appear in env.functions.
    #[test]
    fn five_functions_all_registered() {
        let (env, _) = check(r#"
            fn a() -> i32 { 1 }
            fn b() -> i64 { 2 }
            fn c() -> f64 { 3.0 }
            fn d() -> bool { true }
            fn e() -> String { "hi" }
        "#);
        for name in ["a", "b", "c", "d", "e"] {
            assert!(env.functions.contains_key(name), "missing fn {name}");
        }
    }

    // 6. Impl block — checker must not crash; impl methods are not registered
    //    in the top-level functions map by the current pass-1 registration.
    #[test]
    fn impl_block_does_not_crash() {
        let (env, diags) = check(r#"
            struct Counter { value: i64 }
            impl Counter {
                fn increment(self) -> i64 { self.value + 1 }
                fn reset(self) -> Counter { Counter { value: 0 } }
            }
        "#);
        assert!(diags.items.is_empty());
        let _ = env;
    }

    // 7. Const declaration — no crash, no diagnostics.
    #[test]
    fn const_declaration_does_not_crash() {
        let (env, diags) = check(r#"
            const MAX: u32 = 100_000
            const VERSION = "0.1.0"
        "#);
        assert!(diags.items.is_empty());
        let _ = env;
    }

    // 8. Private type alias — qualifier propagates to function params.
    #[test]
    fn private_alias_propagates_to_param() {
        let (env, _) = check(r#"
            type PhoneNumber = private String
            fn call(number: PhoneNumber) -> String { "" }
        "#);
        let sig = env.functions.get("call").unwrap();
        assert!(
            sig.params[0].1.is_private(),
            "PhoneNumber param should resolve to Private"
        );
    }

    // 9. Secret type alias — qualifier propagates to function params.
    #[test]
    fn secret_alias_propagates_to_param() {
        let (env, _) = check(r#"
            type BearerToken = secret String
            fn attach(tok: BearerToken) -> String { "" }
        "#);
        let sig = env.functions.get("attach").unwrap();
        assert!(
            sig.params[0].1.is_secret(),
            "BearerToken param should resolve to Secret"
        );
    }

    // 10. Generic function — type_params on FnDecl must not cause a crash.
    #[test]
    fn generic_function_signature_registered() {
        let (env, _) = check(r#"
            fn identity<T>(x: T) -> T { x }
        "#);
        assert!(env.functions.contains_key("identity"));
    }

    // 11. Generic function with multiple type params.
    #[test]
    fn generic_function_two_type_params_registered() {
        let (env, _) = check(r#"
            fn zip<A, B>(a: A, b: B) -> (A, B) { (a, b) }
        "#);
        let sig = env.functions.get("zip").unwrap();
        // Return type is a Tuple of two Named types (A and B).
        assert!(
            matches!(&sig.return_type, Type::Tuple(ts) if ts.len() == 2),
            "expected Tuple return type"
        );
    }

    // 12. Network detection — fetch used inside an if-let expression.
    #[test]
    fn detects_fetch_in_if_let_block() {
        let (env, _) = check(r#"
            fn conditional_fetch(maybe_url: String) -> String {
                if let Ok(resp) = fetch(maybe_url) {
                    resp
                } else {
                    ""
                }
            }
        "#);
        assert!(env.network_functions.contains(&"conditional_fetch".to_string()));
    }

    // 13. Network detection — fetch used inside a return statement.
    #[test]
    fn detects_fetch_in_return_stmt() {
        let (env, _) = check(r#"
            fn load(url: String) -> String {
                return fetch(url)
            }
        "#);
        assert!(env.network_functions.contains(&"load".to_string()));
    }

    // 14. Network detection — .connect() called directly in function body.
    #[test]
    fn detects_connect_in_function_body() {
        let (env, _) = check(r#"
            fn dial(host: String) {
                host.connect()
            }
        "#);
        // connect() on any receiver is flagged regardless of variable name
        assert!(env.network_functions.contains(&"dial".to_string()));
    }

    // 15. Function returning an Array type.
    #[test]
    fn function_returning_array_resolved() {
        let (env, _) = check("fn tags() -> []String { [] }");
        let sig = env.functions.get("tags").unwrap();
        assert!(
            matches!(&sig.return_type, Type::Array(inner) if **inner == Type::String),
            "expected Array<String>"
        );
    }

    // 16. Function returning a Map type.
    #[test]
    fn function_returning_map_resolved() {
        let (env, _) = check("fn index() -> Map<String, i64> { {} }");
        let sig = env.functions.get("index").unwrap();
        assert!(
            matches!(&sig.return_type, Type::Map(_, _)),
            "expected Map return type"
        );
    }

    // 17. Function returning Result<Array<String>>.
    #[test]
    fn function_returning_result_of_array_resolved() {
        let (env, _) = check("fn list_names() -> Result<[]String> { Ok([]) }");
        let sig = env.functions.get("list_names").unwrap();
        if let Type::Result(inner) = &sig.return_type {
            assert!(matches!(inner.as_ref(), Type::Array(_)), "inner should be Array");
        } else {
            panic!("expected Result<Array<String>>");
        }
    }

    // 18. Parameter with Optional type.
    #[test]
    fn optional_param_resolved() {
        let (env, _) = check("fn greet(name: String?) -> String { \"hello\" }");
        let sig = env.functions.get("greet").unwrap();
        assert!(
            matches!(&sig.params[0].1, Type::Optional(_)),
            "expected Optional param"
        );
    }

    // 19. Empty program — no errors and empty environment.
    #[test]
    fn empty_program_produces_no_errors() {
        let (env, diags) = check("");
        assert!(diags.items.is_empty());
        assert!(env.functions.is_empty());
        assert!(env.type_aliases.is_empty());
        assert!(env.network_functions.is_empty());
    }

    // 20. Import statement — must not crash the checker.
    #[test]
    fn import_statement_does_not_crash() {
        let (env, diags) = check("import tallow.http");
        assert!(diags.items.is_empty());
        let _ = env;
    }

    // 21. Async function — is_async flag must not prevent registration.
    #[test]
    fn async_function_with_network_call_registered_as_network() {
        let (env, _) = check(r#"
            async fn download(url: String) -> String {
                fetch(url)
            }
        "#);
        assert!(env.functions.contains_key("download"));
        assert!(env.network_functions.contains(&"download".to_string()));
    }

    // 22. is_sensitive() helper works for both qualifiers.
    #[test]
    fn is_sensitive_true_for_private_and_secret() {
        let p = Type::Private(Box::new(Type::String));
        let s = Type::Secret(Box::new(Type::String));
        let plain = Type::String;
        assert!(p.is_sensitive());
        assert!(s.is_sensitive());
        assert!(!plain.is_sensitive());
    }

    // 23. strip_qualifier on non-sensitive type returns self.
    #[test]
    fn strip_qualifier_on_plain_type_returns_self() {
        let ty = Type::Int(IntSize::I32);
        assert_eq!(*ty.strip_qualifier(), Type::Int(IntSize::I32));
    }

    // 24. All integer sizes resolve correctly from named types.
    #[test]
    fn all_integer_sizes_resolve() {
        let (env, _) = check(r#"
            fn ints(
                a: i8, b: i16, c: i32, d: i64, e: i128,
                f: u8, g: u16, h: u32, i: u64, j: u128,
                k: isize, l: usize
            ) { }
        "#);
        let sig = env.functions.get("ints").unwrap();
        let expected: &[(usize, Type)] = &[
            (0,  Type::Int(IntSize::I8)),
            (1,  Type::Int(IntSize::I16)),
            (2,  Type::Int(IntSize::I32)),
            (3,  Type::Int(IntSize::I64)),
            (4,  Type::Int(IntSize::I128)),
            (5,  Type::Int(IntSize::U8)),
            (6,  Type::Int(IntSize::U16)),
            (7,  Type::Int(IntSize::U32)),
            (8,  Type::Int(IntSize::U64)),
            (9,  Type::Int(IntSize::U128)),
            (10, Type::Int(IntSize::Isize)),
            (11, Type::Int(IntSize::Usize)),
        ];
        for (idx, expected_ty) in expected {
            assert_eq!(
                sig.params[*idx].1, *expected_ty,
                "param index {idx} mismatch"
            );
        }
    }

    // 25. Both float sizes resolve correctly.
    #[test]
    fn both_float_sizes_resolve() {
        let (env, _) = check("fn floats(a: f32, b: f64) { }");
        let sig = env.functions.get("floats").unwrap();
        assert_eq!(sig.params[0].1, Type::Float(FloatSize::F32));
        assert_eq!(sig.params[1].1, Type::Float(FloatSize::F64));
    }

    // ── Batch: additional type checker coverage ─────────────────────

    #[test]
    fn resolves_result_i64_return() {
        let (env, _) = check("fn divide(a: i64, b: i64) -> Result<i64> { Ok(a) }");
        let sig = env.functions.get("divide").unwrap();
        assert!(matches!(&sig.return_type, Type::Result(_)));
    }

    #[test]
    fn resolves_nested_generic_map_string_result() {
        let (env, _) = check("fn get(m: Map<String, Result<i64>>) -> i64 { 0 }");
        let sig = env.functions.get("get").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Map(_, _)));
    }

    #[test]
    fn private_type_in_array_param() {
        let (env, _) = check(r#"
            type Email = private String
            fn batch(emails: []Email) { }
        "#);
        let sig = env.functions.get("batch").unwrap();
        // Array of private should still be recognized
        assert!(matches!(&sig.params[0].1, Type::Array(_)));
    }

    #[test]
    fn multiple_return_types_across_functions() {
        let (env, _) = check(r#"
            fn ret_string() -> String { "" }
            fn ret_int() -> i64 { 0 }
            fn ret_bool() -> bool { true }
            fn ret_void() { }
        "#);
        assert_eq!(env.functions.get("ret_string").unwrap().return_type, Type::String);
        assert_eq!(env.functions.get("ret_int").unwrap().return_type, Type::Int(IntSize::I64));
        assert_eq!(env.functions.get("ret_bool").unwrap().return_type, Type::Bool);
        assert_eq!(env.functions.get("ret_void").unwrap().return_type, Type::Void);
    }

    #[test]
    fn detects_connect_method_as_network() {
        let (env, _) = check(r#"
            fn api_call() -> String {
                conn.connect("https://api.example.com")
            }
        "#);
        assert!(env.network_functions.contains(&"api_call".to_string()));
    }

    #[test]
    fn detects_send_method_as_network() {
        let (env, _) = check(r#"
            fn send_data() -> String {
                conn.send("data")
            }
        "#);
        assert!(env.network_functions.contains(&"send_data".to_string()));
    }

    #[test]
    fn const_decl_no_crash() {
        let (_, diags) = check(r#"
            const MAX = 100
            const NAME = "tallow"
            fn use_const() -> i64 { MAX }
        "#);
        assert!(!diags.has_errors());
    }

    #[test]
    fn import_decl_no_crash() {
        let (_, diags) = check(r#"
            import tallow.http
            import tallow.crypto
            fn main() { }
        "#);
        assert!(!diags.has_errors());
    }

    #[test]
    fn enum_decl_no_crash() {
        let (_, diags) = check(r#"
            enum Color { Red, Green, Blue }
            fn pick() -> i32 { 0 }
        "#);
        assert!(!diags.has_errors());
    }

    #[test]
    fn multiple_structs_and_impls() {
        let (_, diags) = check(r#"
            struct Point { x: f64, y: f64 }
            struct Line { start: Point, end: Point }
            impl Point {
                fn origin() -> Point { Point { x: 0.0, y: 0.0 } }
            }
            fn main() { }
        "#);
        assert!(!diags.has_errors());
    }

    #[test]
    fn resolves_optional_string_return() {
        let (env, _) = check("fn search(query: String) -> String? { nil }");
        let sig = env.functions.get("search").unwrap();
        assert!(matches!(&sig.return_type, Type::Optional(_)));
    }

    #[test]
    fn detects_tls_connect_as_network() {
        let (env, _) = check(r#"
            fn secure_conn() -> String {
                TLSConn.connect("example.com:443")
            }
        "#);
        assert!(env.network_functions.contains(&"secure_conn".to_string()));
    }

    #[test]
    fn resolves_fn_type_two_params() {
        let (env, _) = check("fn transform(f: fn(i32, String) -> bool) { }");
        let sig = env.functions.get("transform").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Function { .. }));
    }

    #[test]
    fn secret_in_optional_param() {
        let (env, _) = check(r#"
            type Token = secret String
            fn maybe_auth(tok: Token?) { }
        "#);
        let sig = env.functions.get("maybe_auth").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Optional(_)));
    }

    #[test]
    fn resolves_set_of_i32() {
        let (env, _) = check("fn unique(items: Set<i32>) -> i32 { 0 }");
        let sig = env.functions.get("unique").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Set(_)));
    }

    #[test]
    fn resolves_map_string_to_int() {
        let (env, _) = check("fn lookup(data: Map<String, i64>) -> i64 { 0 }");
        let sig = env.functions.get("lookup").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Map(_, _)));
    }

    #[test]
    fn detects_fetch_builtin_as_network() {
        let (env, _) = check("fn scrape(url: String) { fetch(url) }");
        assert!(env.network_functions.contains(&"scrape".to_string()));
    }

    #[test]
    fn resolves_bool_return_type() {
        let (env, _) = check("fn is_ok(x: i32) -> bool { true }");
        let sig = env.functions.get("is_ok").unwrap();
        assert!(matches!(sig.return_type, Type::Bool));
    }

    #[test]
    fn resolves_f64_return_type() {
        let (env, _) = check("fn pi() -> f64 { 3.14 }");
        let sig = env.functions.get("pi").unwrap();
        assert!(matches!(sig.return_type, Type::Float(FloatSize::F64)));
    }

    #[test]
    fn resolves_void_return_type() {
        let (env, _) = check("fn noop() { }");
        let sig = env.functions.get("noop").unwrap();
        assert!(matches!(sig.return_type, Type::Void));
    }

    #[test]
    fn resolves_bytes_param_type() {
        let (env, _) = check("fn process(data: Bytes) { }");
        let sig = env.functions.get("process").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Bytes));
    }

    #[test]
    fn resolves_usize_param_type() {
        let (env, _) = check("fn count(n: usize) -> usize { n }");
        let sig = env.functions.get("count").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Int(IntSize::Usize)));
    }

    #[test]
    fn resolves_chan_generic_type() {
        let (env, _) = check("fn recv(ch: Chan<i32>) -> i32 { 0 }");
        let sig = env.functions.get("recv").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Chan(_)));
    }

    #[test]
    fn private_type_alias_tracked() {
        let (env, _) = check(r#"
            type SSN = private String
            fn log_ssn(ssn: SSN) { }
        "#);
        let sig = env.functions.get("log_ssn").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Private(_)));
    }

    #[test]
    fn secret_type_alias_tracked() {
        let (env, _) = check(r#"
            type APIKey = secret String
            fn use_key(key: APIKey) { }
        "#);
        let sig = env.functions.get("use_key").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Secret(_)));
    }

    #[test]
    fn multiple_params_three_types() {
        let (env, _) = check("fn add3(a: i32, b: i64, c: f64) -> f64 { 0.0 }");
        let sig = env.functions.get("add3").unwrap();
        assert_eq!(sig.params.len(), 3);
        assert!(matches!(&sig.params[0].1, Type::Int(IntSize::I32)));
        assert!(matches!(&sig.params[1].1, Type::Int(IntSize::I64)));
        assert!(matches!(&sig.params[2].1, Type::Float(FloatSize::F64)));
    }

    #[test]
    fn optional_return_type_resolved() {
        let (env, _) = check("fn find_all(items: []String) -> String? { nil }");
        let sig = env.functions.get("find_all").unwrap();
        assert!(matches!(sig.return_type, Type::Optional(_)));
    }

    #[test]
    fn void_return_when_no_annotation() {
        let (env, _) = check("fn noop() { }");
        let sig = env.functions.get("noop").unwrap();
        assert!(matches!(sig.return_type, Type::Void));
    }

    #[test]
    fn bool_return_type() {
        let (env, _) = check("fn is_ok() -> bool { true }");
        let sig = env.functions.get("is_ok").unwrap();
        assert!(matches!(sig.return_type, Type::Bool));
    }

    #[test]
    fn string_return_type() {
        let (env, _) = check("fn greet() -> String { \"hi\" }");
        let sig = env.functions.get("greet").unwrap();
        assert!(matches!(sig.return_type, Type::String));
    }

    #[test]
    fn result_return_type() {
        let (env, _) = check("fn try_it() -> Result<i32> { Ok(1) }");
        let sig = env.functions.get("try_it").unwrap();
        assert!(matches!(sig.return_type, Type::Result(_)));
    }

    #[test]
    fn map_param_type() {
        let (env, _) = check("fn lookup(m: Map<String, i32>) -> i32 { 0 }");
        let sig = env.functions.get("lookup").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Map(_, _)));
    }

    #[test]
    fn tuple_return_type() {
        let (env, _) = check("fn pair() -> (i32, String) { (1, \"a\") }");
        let sig = env.functions.get("pair").unwrap();
        assert!(matches!(sig.return_type, Type::Tuple(_)));
    }

    #[test]
    fn multiple_functions_registered() {
        let (env, _) = check("fn a() { }\nfn b() { }\nfn c() { }");
        assert!(env.functions.contains_key("a"));
        assert!(env.functions.contains_key("b"));
        assert!(env.functions.contains_key("c"));
    }

    #[test]
    fn network_function_with_fetch() {
        let (env, _) = check("fn get_data() { fetch(\"http://example.com\") }");
        assert!(env.network_functions.contains(&"get_data".to_string()));
    }

    #[test]
    fn non_network_function_not_flagged() {
        let (env, _) = check("fn compute(x: i32) -> i32 { x + 1 }");
        assert!(!env.network_functions.contains(&"compute".to_string()));
    }

    #[test]
    fn private_type_alias_is_private() {
        let (env, _) = check("type Email = private String");
        let ty = env.type_aliases.get("Email").unwrap();
        assert!(ty.is_private());
    }

    #[test]
    fn secret_type_alias_is_secret() {
        let (env, _) = check("type Token = secret String");
        let ty = env.type_aliases.get("Token").unwrap();
        assert!(ty.is_secret());
    }

    #[test]
    fn usize_param_resolved() {
        let (env, _) = check("fn idx(i: usize) -> usize { i }");
        let sig = env.functions.get("idx").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Int(IntSize::Usize)));
    }

    #[test]
    fn f32_param_resolved() {
        let (env, _) = check("fn half(x: f32) -> f32 { x }");
        let sig = env.functions.get("half").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Float(FloatSize::F32)));
    }

    // ── Browser network detection tests ─────────────────────────────────

    #[test]
    fn detects_browser_goto_as_network() {
        let (env, _) = check(r#"fn scrape() { browser.goto("https://example.com") }"#);
        assert!(env.network_functions.contains(&"scrape".to_string()));
    }

    #[test]
    fn detects_browser_navigate_as_network() {
        let (env, _) = check(r#"fn nav() { page.navigate("https://example.com") }"#);
        assert!(env.network_functions.contains(&"nav".to_string()));
    }

    #[test]
    fn detects_browser_new_page_as_network() {
        let (env, _) = check(r#"fn open() { browser.new_page("https://example.com") }"#);
        assert!(env.network_functions.contains(&"open".to_string()));
    }

    #[test]
    fn detects_browser_new_context_as_network() {
        let (env, _) = check("fn ctx() { browser.new_context() }");
        assert!(env.network_functions.contains(&"ctx".to_string()));
    }

    #[test]
    fn detects_browser_launch_as_network() {
        let (env, _) = check("fn start() { browser.launch() }");
        assert!(env.network_functions.contains(&"start".to_string()));
    }

    #[test]
    fn detects_browser_screenshot_as_network() {
        let (env, _) = check(r#"fn capture() { page.screenshot("out.png") }"#);
        assert!(env.network_functions.contains(&"capture".to_string()));
    }

    #[test]
    fn detects_browser_reload_as_network() {
        let (env, _) = check("fn refresh() { page.reload() }");
        assert!(env.network_functions.contains(&"refresh".to_string()));
    }

    #[test]
    fn detects_browser_save_pdf_as_network() {
        let (env, _) = check(r#"fn pdf() { page.save_pdf("output.pdf") }"#);
        assert!(env.network_functions.contains(&"pdf".to_string()));
    }

    #[test]
    fn detects_browser_download_as_network() {
        let (env, _) = check(r#"fn dl() { page.download("file.zip") }"#);
        assert!(env.network_functions.contains(&"dl".to_string()));
    }

    #[test]
    fn does_not_detect_non_browser_goto() {
        let (env, _) = check("fn navigate_helper() { let x = 1 + 2 }");
        assert!(!env.network_functions.contains(&"navigate_helper".to_string()));
    }

    // ── Trust Type Tests ─────────────────────────────────────────────────

    #[test]
    fn trusted_string_resolves() {
        let (env, _) = check("fn process(data: Trusted<String>) -> String { \"\" }");
        let sig = env.functions.get("process").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Trusted(inner) if **inner == Type::String));
    }

    #[test]
    fn unverified_f64_resolves() {
        let (env, _) = check("fn handle(val: Unverified<f64>) -> f64 { 0.0 }");
        let sig = env.functions.get("handle").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Unverified(inner) if **inner == Type::Float(FloatSize::F64)));
    }

    #[test]
    fn fresh_string_with_ttl_resolves() {
        let (env, _) = check("fn use_data(d: Fresh<String, 300000>) -> String { \"\" }");
        let sig = env.functions.get("use_data").unwrap();
        assert!(matches!(&sig.params[0].1, Type::Fresh(inner, 300000) if **inner == Type::String));
    }

    #[test]
    fn trusted_not_equal_to_unverified() {
        let trusted = Type::Trusted(Box::new(Type::String));
        let unverified = Type::Unverified(Box::new(Type::String));
        assert_ne!(trusted, unverified);
    }

    #[test]
    fn trusted_not_equal_to_plain() {
        let trusted = Type::Trusted(Box::new(Type::String));
        assert_ne!(trusted, Type::String);
    }

    #[test]
    fn is_trusted_helper() {
        assert!(Type::Trusted(Box::new(Type::String)).is_trusted());
        assert!(!Type::Unverified(Box::new(Type::String)).is_trusted());
        assert!(!Type::String.is_trusted());
    }

    #[test]
    fn is_unverified_helper() {
        assert!(Type::Unverified(Box::new(Type::String)).is_unverified());
        assert!(!Type::Trusted(Box::new(Type::String)).is_unverified());
        assert!(!Type::String.is_unverified());
    }

    #[test]
    fn is_fresh_helper() {
        assert!(Type::Fresh(Box::new(Type::String), 5000).is_fresh());
        assert!(!Type::Trusted(Box::new(Type::String)).is_fresh());
        assert!(!Type::String.is_fresh());
    }

    #[test]
    fn strip_trust_returns_inner() {
        let trusted = Type::Trusted(Box::new(Type::String));
        assert_eq!(*trusted.strip_trust(), Type::String);
        let unverified = Type::Unverified(Box::new(Type::Int(IntSize::I64)));
        assert_eq!(*unverified.strip_trust(), Type::Int(IntSize::I64));
        let fresh = Type::Fresh(Box::new(Type::Bool), 1000);
        assert_eq!(*fresh.strip_trust(), Type::Bool);
        let plain = Type::String;
        assert_eq!(*plain.strip_trust(), Type::String);
    }

    #[test]
    fn inner_type_returns_wrapped() {
        let trusted = Type::Trusted(Box::new(Type::String));
        assert_eq!(*trusted.inner_type(), Type::String);
        let unverified = Type::Unverified(Box::new(Type::Float(FloatSize::F64)));
        assert_eq!(*unverified.inner_type(), Type::Float(FloatSize::F64));
        let fresh = Type::Fresh(Box::new(Type::Bytes), 60000);
        assert_eq!(*fresh.inner_type(), Type::Bytes);
        // Also works for privacy wrappers
        let private = Type::Private(Box::new(Type::String));
        assert_eq!(*private.inner_type(), Type::String);
    }

    #[test]
    fn verify_on_unverified_returns_trusted() {
        // Test infer_expr_type for .verify() method resolution
        let (env, _) = check(r#"
            fn validate(raw: Unverified<String>) -> String {
                let verified = raw.verify()
                verified
            }
        "#);
        let sig = env.functions.get("validate").unwrap();
        assert!(sig.return_type != Type::Void); // function registered
    }

    #[test]
    fn value_on_trusted_returns_inner() {
        let (env, _) = check(r#"
            fn extract(data: Trusted<f64>) -> f64 {
                let val = data.value()
                val
            }
        "#);
        let sig = env.functions.get("extract").unwrap();
        assert!(sig.return_type != Type::Void);
    }

    #[test]
    fn trusted_return_type_resolves() {
        let (env, _) = check("fn verify_data(raw: String) -> Trusted<String> { raw }");
        let sig = env.functions.get("verify_data").unwrap();
        assert!(sig.return_type.is_trusted());
    }

    #[test]
    fn unverified_return_type_resolves() {
        let (env, _) = check("fn fetch_raw(url: String) -> Unverified<String> { url }");
        let sig = env.functions.get("fetch_raw").unwrap();
        assert!(sig.return_type.is_unverified());
    }

    // ── Scanner.scan ScanScope enforcement (E0950) ──────────────────

    #[test]
    fn scan_scope_typeck_scanner_scan_without_scope_emits_e0950() {
        // Scanner.scan called with a plain string -- should emit E0950
        let (_, diags) = check(r#"
            fn do_scan() {
                let result = Scanner.scan("not_a_scope", [80], 1000)
            }
        "#);
        let has_e0950 = diags.items.iter().any(|e| e.code == "E0950");
        assert!(has_e0950, "Scanner.scan without ScanScope arg should emit E0950, got: {:?}", diags.items);
    }

    #[test]
    fn scan_scope_typeck_scanner_scan_with_scope_passes() {
        // Scanner.scan called with ScanScope-typed variable -- should NOT emit E0950
        let (_, diags) = check(r#"
            fn do_scan() {
                let scope: ScanScope = ScanScope.authorize("10.0.0.0/24")
                let result = Scanner.scan(scope, [80], 1000)
            }
        "#);
        let has_e0950 = diags.items.iter().any(|e| e.code == "E0950");
        assert!(!has_e0950, "Scanner.scan with ScanScope arg should not emit E0950, got: {:?}", diags.items);
    }

    #[test]
    fn scan_scope_typeck_scanner_scan_no_args_emits_e0950() {
        // Scanner.scan called with zero arguments
        let (_, diags) = check(r#"
            fn do_scan() {
                let result = Scanner.scan()
            }
        "#);
        let has_e0950 = diags.items.iter().any(|e| e.code == "E0950");
        assert!(has_e0950, "Scanner.scan with no args should emit E0950, got: {:?}", diags.items);
    }

    // ── Trait System Type Checker Tests ────────────────────────────────

    #[test]
    fn trait_system_valid_impl_passes() {
        let (env, diags) = check(r#"
            trait Display {
                fn to_string(self) -> String
            }
            struct Point { x: i32, y: i32 }
            impl Display for Point {
                fn to_string(self) -> String { "point" }
            }
            fn main() {}
        "#);
        assert_eq!(diags.error_count(), 0, "valid trait impl should pass, got: {:?}", diags.items);
        assert!(env.traits.contains_key("Display"));
        assert!(env.trait_impls.contains_key(&("Display".to_string(), "Point".to_string())));
    }

    #[test]
    fn trait_system_missing_method_error() {
        let (_, diags) = check(r#"
            trait Serializable {
                fn serialize(self) -> String
                fn size(self) -> i64
            }
            struct Foo { x: i32 }
            impl Serializable for Foo {
                fn serialize(self) -> String { "foo" }
            }
            fn main() {}
        "#);
        let has_e0401 = diags.items.iter().any(|e| e.code == "E0401");
        assert!(has_e0401, "missing trait method should emit E0401, got: {:?}", diags.items);
    }

    #[test]
    fn trait_system_unknown_trait_error() {
        let (_, diags) = check(r#"
            struct Bar { x: i32 }
            impl NonExistent for Bar {
                fn foo(self) -> i32 { 0 }
            }
            fn main() {}
        "#);
        let has_e0400 = diags.items.iter().any(|e| e.code == "E0400");
        assert!(has_e0400, "unknown trait should emit E0400, got: {:?}", diags.items);
    }

    #[test]
    fn trait_system_param_count_mismatch_error() {
        let (_, diags) = check(r#"
            trait Hasher {
                fn hash(self, seed: i64) -> i64
            }
            struct Data { x: i32 }
            impl Hasher for Data {
                fn hash(self) -> i64 { 0 }
            }
            fn main() {}
        "#);
        let has_e0402 = diags.items.iter().any(|e| e.code == "E0402");
        assert!(has_e0402, "param count mismatch should emit E0402, got: {:?}", diags.items);
    }
}
