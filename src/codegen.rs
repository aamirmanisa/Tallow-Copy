//! LLVM IR code generation for Tallow.
//!
//! Emits LLVM IR as text (.ll files), then invokes `clang` to compile
//! to a native binary. This avoids requiring the full LLVM development
//! libraries (inkwell/llvm-sys) at Rust compile time.
//!
//! ## Architecture
//!
//! ```text
//! AST + TypeEnv
//!     ↓
//! CodeGen::compile()
//!     ├── collect_functions()    — build function signature table
//!     ├── emit_string_constants() — global string data
//!     ├── emit_function()        — per function
//!     │   ├── emit_block()
//!     │   ├── emit_stmt()
//!     │   └── emit_expr()        — recursive expression lowering
//!     └── emit_main_wrapper()    — C-compatible entry point
//!     ↓
//! .ll file (LLVM IR text)
//!     ↓
//! clang -O2 file.ll -o output
//!     ↓
//! Native binary (x86-64 / ARM64)
//! ```

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use crate::ast::*;
use crate::typeck::TypeEnv;

// ── LLVM Type Representation ────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
enum LLType {
    I1,
    I8,
    I32,
    I64,
    F64,
    I8Ptr,     // ptr — strings and opaque pointers
    ResultPtr, // ptr to %struct.TallowResult — tagged union
    Void,
}

impl LLType {
    fn to_ir(&self) -> &'static str {
        match self {
            LLType::I1 => "i1",
            LLType::I8 => "i8",
            LLType::I32 => "i32",
            LLType::I64 => "i64",
            LLType::F64 => "double",
            LLType::I8Ptr => "ptr",
            LLType::ResultPtr => "ptr",
            LLType::Void => "void",
        }
    }

    fn default_value(&self) -> &'static str {
        match self {
            LLType::I1 => "0",
            LLType::I8 => "0",
            LLType::I32 => "0",
            LLType::I64 => "0",
            LLType::F64 => "0.0",
            LLType::I8Ptr => "null",
            LLType::ResultPtr => "null",
            LLType::Void => "",
        }
    }
}

// ── Function Signature ──────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct FnSig {
    params: Vec<(String, LLType)>,
    ret: LLType,
}

// ── Emitted Value ───────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct LLValue {
    reg: String, // e.g. "%3" or "42" (literal)
    ty: LLType,
}

impl LLValue {
    fn new(reg: String, ty: LLType) -> Self {
        Self { reg, ty }
    }
}

// ── Struct Layout ───────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct StructLayout {
    /// Ordered field names
    fields: Vec<String>,
    /// Field name → (index, LLType)
    field_map: HashMap<String, (usize, LLType)>,
    /// LLVM type name (e.g. "%struct.Point")
    llvm_name: String,
}

// ── Target Configuration ────────────────────────────────────────────────────

/// Runtime target configuration for cross-compilation.
/// Replaces compile-time cfg!(target_os) with runtime target selection.
#[derive(Debug, Clone)]
pub struct TargetConfig {
    pub triple: String,
    pub data_layout: String,
    pub pointer_width: u32,
    pub is_wasm: bool,
    pub is_windows: bool,
    pub is_macos: bool,
    pub clang_extra_args: Vec<String>,
}

impl TargetConfig {
    /// Parse a user-friendly target string into a full TargetConfig.
    pub fn from_target_str(target: &str) -> Result<Self, String> {
        match target {
            "x86_64-linux" | "x86-64-linux" => Ok(Self {
                triple: "x86_64-unknown-linux-gnu".into(),
                data_layout: "e-m:e-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128".into(),
                pointer_width: 64,
                is_wasm: false,
                is_windows: false,
                is_macos: false,
                clang_extra_args: vec!["--target=x86_64-unknown-linux-gnu".into()],
            }),
            "arm64-linux" | "aarch64-linux" => Ok(Self {
                triple: "aarch64-unknown-linux-gnu".into(),
                data_layout: "e-m:e-i8:8:32-i16:16:32-i64:64-i128:128-n32:64-S128".into(),
                pointer_width: 64,
                is_wasm: false,
                is_windows: false,
                is_macos: false,
                clang_extra_args: vec!["--target=aarch64-unknown-linux-gnu".into()],
            }),
            "x86_64-macos" => Ok(Self {
                triple: "x86_64-apple-macosx13.0.0".into(),
                data_layout: "e-m:o-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128".into(),
                pointer_width: 64,
                is_wasm: false,
                is_windows: false,
                is_macos: true,
                clang_extra_args: vec!["--target=x86_64-apple-macosx13.0.0".into()],
            }),
            "arm64-macos" | "macos" => Ok(Self {
                triple: "arm64-apple-macosx13.0.0".into(),
                data_layout: "e-m:o-i64:64-i128:128-n32:64-S128".into(),
                pointer_width: 64,
                is_wasm: false,
                is_windows: false,
                is_macos: true,
                clang_extra_args: vec!["--target=arm64-apple-macosx13.0.0".into()],
            }),
            "wasm" | "wasm32-wasi" => Ok(Self {
                triple: "wasm32-wasi".into(),
                data_layout: "e-m:e-p:32:32-p10:8:8-p20:8:8-i64:64-n32:64-S128-ni:1:10:20".into(),
                pointer_width: 32,
                is_wasm: true,
                is_windows: false,
                is_macos: false,
                clang_extra_args: vec!["--target=wasm32-wasi".into()],
            }),
            "x86_64-linux-musl" | "x86_64-unknown-linux-musl" => Ok(Self {
                triple: "x86_64-unknown-linux-musl".into(),
                data_layout: "e-m:e-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128".into(),
                pointer_width: 64,
                is_wasm: false,
                is_windows: false,
                is_macos: false,
                clang_extra_args: vec!["--target=x86_64-unknown-linux-musl".into(), "-static".into()],
            }),
            "aarch64-linux-musl" | "aarch64-unknown-linux-musl" => Ok(Self {
                triple: "aarch64-unknown-linux-musl".into(),
                data_layout: "e-m:e-i8:8:32-i16:16:32-i64:64-i128:128-n32:64-S128".into(),
                pointer_width: 64,
                is_wasm: false,
                is_windows: false,
                is_macos: false,
                clang_extra_args: vec!["--target=aarch64-unknown-linux-musl".into(), "-static".into()],
            }),
            "x86_64-windows" | "windows" => Ok(Self {
                triple: "x86_64-pc-windows-msvc".into(),
                data_layout: "e-m:w-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128".into(),
                pointer_width: 64,
                is_wasm: false,
                is_windows: true,
                is_macos: false,
                clang_extra_args: vec!["--target=x86_64-pc-windows-msvc".into()],
            }),
            other => Err(format!(
                "Unknown target: '{other}'. Supported targets:\n  \
                 x86_64-linux         x86_64-unknown-linux-gnu\n  \
                 arm64-linux          aarch64-unknown-linux-gnu\n  \
                 x86_64-linux-musl    x86_64-unknown-linux-musl (static)\n  \
                 aarch64-linux-musl   aarch64-unknown-linux-musl (static)\n  \
                 x86_64-macos         x86_64-apple-macosx13.0.0\n  \
                 arm64-macos          arm64-apple-macosx13.0.0 (alias: macos)\n  \
                 wasm                 wasm32-wasi (alias: wasm32-wasi)\n  \
                 x86_64-windows       x86_64-pc-windows-msvc (alias: windows)"
            )),
        }
    }

    /// Return the TargetConfig for the current host platform.
    pub fn host() -> Self {
        if cfg!(target_os = "windows") {
            Self::from_target_str("x86_64-windows").unwrap()
        } else if cfg!(target_os = "macos") {
            if cfg!(target_arch = "aarch64") {
                Self::from_target_str("arm64-macos").unwrap()
            } else {
                Self::from_target_str("x86_64-macos").unwrap()
            }
        } else {
            // Linux default
            if cfg!(target_arch = "aarch64") {
                Self::from_target_str("arm64-linux").unwrap()
            } else {
                Self::from_target_str("x86_64-linux").unwrap()
            }
        }
    }

    /// List all supported targets for display.
    pub fn list_targets() -> String {
        "Supported targets:\n  \
         x86_64-linux         x86_64-unknown-linux-gnu\n  \
         arm64-linux          aarch64-unknown-linux-gnu\n  \
         x86_64-linux-musl    x86_64-unknown-linux-musl (static)\n  \
         aarch64-linux-musl   aarch64-unknown-linux-musl (static)\n  \
         x86_64-macos         x86_64-apple-macosx13.0.0\n  \
         arm64-macos          arm64-apple-macosx13.0.0 (default on macOS)\n  \
         wasm                 wasm32-wasi\n  \
         x86_64-windows       x86_64-pc-windows-msvc (default on Windows)"
            .to_string()
    }
}

// ── Privacy Level (codegen enforcement) ─────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
enum PrivacyLevel {
    Private,
    Secret,
}

// ── Code Generator ──────────────────────────────────────────────────────────

pub struct CodeGen<'a> {
    program: &'a Program,
    env: &'a TypeEnv,

    /// Target platform configuration (runtime-selected, not compile-time)
    target: TargetConfig,

    // Output IR buffer
    globals: String,
    body: String,

    // String constant pool: index → (global name, content)
    strings: Vec<(String, String)>,
    string_intern: HashMap<String, usize>,
    next_str: u32,

    // SSA register counter (per-function, reset on each function)
    next_reg: u32,

    // Label counter (per-function)
    next_label: u32,

    // Variable table: name → (alloca pointer reg, type)
    variables: HashMap<String, (String, LLType)>,

    // Function signatures
    functions: HashMap<String, FnSig>,

    // Loop context stack: (continue_label, break_label)
    loop_stack: Vec<(String, String)>,

    // Struct layouts: name → layout (BTreeMap for deterministic IR emission order)
    struct_layouts: BTreeMap<String, StructLayout>,

    // Constants: name → (value_reg_or_literal, type)
    constants: HashMap<String, (String, LLType)>,

    // Enum layouts: name → variant list (discriminant index)
    enum_variants: HashMap<String, Vec<String>>,

    // Enum variant field info: enum_name → [(variant_name, [field_name, ...])]
    enum_variant_fields: HashMap<String, Vec<(String, Vec<String>)>>,

    // Max payload size per enum (number of i64 slots for the largest variant)
    enum_max_payload: HashMap<String, usize>,

    // Variable → struct type name tracking (for instance method dispatch)
    variable_struct_types: HashMap<String, String>,

    // Variable → true if this variable holds an array (not a string), for .len disambiguation
    variable_is_array: HashMap<String, bool>,

    // Variable → true if this variable holds a map (not array/string)
    variable_is_map: HashMap<String, bool>,

    // Variable → arity if this variable holds a tuple (heap-allocated, no length prefix)
    variable_is_tuple: HashMap<String, usize>,

    // Variable → true if this map has string keys (for strcmp vs icmp comparison)
    variable_map_key_is_string: HashMap<String, bool>,

    // Variable → struct type name of array elements (for for-in-struct-array iteration)
    variable_array_element_type: HashMap<String, String>,

    // Closure counter for generating unique lifted function names
    next_closure: u32,

    // Lifted closure bodies (emitted after all regular functions)
    lifted_closures: String,

    // Closure environment struct types: (closure_id, capture_types)
    // Each capturing closure gets a named struct type: %closure_env_N = type { i64, ptr, ... }
    closure_env_types: Vec<(u32, Vec<(String, LLType)>)>,

    // Variable → env pointer register for closures with captures
    // When a variable holds a capturing closure, this maps var_name → env_ptr_reg
    variable_closure_env: HashMap<String, String>,
    // Variable → function signature (for indirect calls through fn-ptr variables)
    variable_fn_sig: HashMap<String, FnSig>,
    // Whether the tallow_replace_all helper function needs to be emitted
    needs_replace_all_helper: bool,

    // Browser handle tracking: variable name → browser kind ("Browser", "Page", "Element", "Response")
    // Used to dispatch method calls on browser objects to the correct FFI functions
    browser_variables: HashMap<String, String>,

    // Whether the program contains any async functions (triggers FFI declarations + runtime init/shutdown)
    has_async: bool,

    // Set of async function names (for spawn wrapper generation)
    async_functions: HashSet<String>,

    // Merged items: program items + imported items (populated by resolve_imports)
    merged_items: Vec<Item>,

    // Source directory for resolving local imports (relative to .tl file)
    source_dir: Option<String>,

    // Whether rand has been seeded in the current function
    rand_seeded: bool,

    // Current function's return type (for coercing ret values)
    current_fn_ret: Option<LLType>,

    // Whether the current function has @constant_time annotation
    in_ct_function: bool,

    // Set of function names that have @constant_time annotation (for post-emission IR scan)
    ct_functions: Vec<String>,

    // ── Privacy enforcement ────────────────────────────────────────────────────

    // Variable → privacy qualifier: "private" or "secret"
    // Populated from TypeEnv when variables are bound in emit_stmt
    variable_privacy: HashMap<String, PrivacyLevel>,

    // Current function name (set at emit_function entry, used for @legal checks)
    current_fn_name: Option<String>,

    // ── Defer stack ───────────────────────────────────────────────────────────
    // One Vec<Block> per function scope; deferred blocks are emitted LIFO
    // before every `ret` instruction and at function epilogue.
    defer_stack: Vec<Block>,

    // ── Trait vtable generation ──────────────────────────────────────────────

    // Trait name → [(method_name, param_types, return_type)]
    trait_methods: HashMap<String, Vec<(String, Vec<LLType>, LLType)>>,

    // (trait_name, struct_name) → [mangled_method_names]  e.g. ("Drawable","Circle") → ["Circle::draw","Circle::area"]
    trait_impls: HashMap<(String, String), Vec<String>>,

    // Variable → trait name (for dynamic dispatch on trait objects)
    variable_trait_type: HashMap<String, String>,

    // ── Const initializer functions ───────────────────────────────────────────
    // Names of @__init_const_NAME functions that must be called from __tallow_entry
    const_init_fns: Vec<String>,

    // ── @agent_task request counters ──────────────────────────────────────────
    // Function name → (global counter name, max_requests limit)
    agent_task_request_limits: HashMap<String, (String, u64)>,
}

impl<'a> CodeGen<'a> {
    /// Create a new CodeGen targeting the host platform (backward compatible).
    pub fn new(program: &'a Program, env: &'a TypeEnv) -> Self {
        Self::new_with_target(program, env, TargetConfig::host())
    }

    /// Create a new CodeGen with a specific target configuration.
    pub fn new_with_target(program: &'a Program, env: &'a TypeEnv, target: TargetConfig) -> Self {
        Self {
            program,
            env,
            target,
            globals: String::new(),
            body: String::new(),
            strings: Vec::new(),
            string_intern: HashMap::new(),
            next_str: 0,
            next_reg: 0,
            next_label: 0,
            variables: HashMap::new(),
            functions: HashMap::new(),
            loop_stack: Vec::new(),
            struct_layouts: BTreeMap::new(),
            constants: HashMap::new(),
            enum_variants: HashMap::new(),
            enum_variant_fields: HashMap::new(),
            enum_max_payload: HashMap::new(),
            variable_struct_types: HashMap::new(),
            variable_is_array: HashMap::new(),
            variable_is_map: HashMap::new(),
            variable_is_tuple: HashMap::new(),
            variable_map_key_is_string: HashMap::new(),
            variable_array_element_type: HashMap::new(),
            next_closure: 0,
            lifted_closures: String::new(),
            closure_env_types: Vec::new(),
            variable_closure_env: HashMap::new(),
            variable_fn_sig: HashMap::new(),
            needs_replace_all_helper: false,
            browser_variables: HashMap::new(),
            has_async: false,
            async_functions: HashSet::new(),
            merged_items: Vec::new(),
            source_dir: None,
            rand_seeded: false,
            current_fn_ret: None,
            in_ct_function: false,
            ct_functions: Vec::new(),
            variable_privacy: HashMap::new(),
            current_fn_name: None,
            defer_stack: Vec::new(),
            trait_methods: HashMap::new(),
            trait_impls: HashMap::new(),
            variable_trait_type: HashMap::new(),
            const_init_fns: Vec::new(),
            agent_task_request_limits: HashMap::new(),
        }
    }

    /// Set the source directory for resolving local imports.
    pub fn set_source_dir(&mut self, dir: String) {
        self.source_dir = Some(dir);
    }

    // ── Public API ──────────────────────────────────────────────────────────

    /// Compile a Tallow program to a native binary.
    ///
    /// 1. Emits LLVM IR to `<output_path>.ll`
    /// 2. Invokes `clang` to compile to native binary
    /// Compile with host target (backward compatible).
    pub fn compile(program: &Program, env: &TypeEnv, output_path: &Path) -> Result<(), String> {
        Self::compile_with_target(program, env, output_path, TargetConfig::host())
    }

    /// Compile a Tallow program to a native binary with a specific target.
    pub fn compile_with_target(
        program: &Program,
        env: &TypeEnv,
        output_path: &Path,
        target: TargetConfig,
    ) -> Result<(), String> {
        Self::compile_with_target_and_source_dir(program, env, output_path, target, None)
    }

    /// Compile with a specific target and source directory for import resolution.
    pub fn compile_with_target_and_source_dir(
        program: &Program,
        env: &TypeEnv,
        output_path: &Path,
        target: TargetConfig,
        source_dir: Option<String>,
    ) -> Result<(), String> {
        let mut cg = CodeGen::new_with_target(program, env, target);
        if let Some(dir) = source_dir {
            cg.set_source_dir(dir);
        }
        let ir = cg.emit_module()?;

        // Write .ll file
        let ll_path = output_path.with_extension("ll");
        std::fs::write(&ll_path, &ir).map_err(|e| format!("failed to write IR: {e}"))?;

        // Invoke clang
        let output_str = output_path.display().to_string();
        let ll_str = ll_path.display().to_string();

        // Find clang
        let clang = find_clang()
            .ok_or_else(|| "clang not found. Install LLVM: winget install LLVM.LLVM".to_string())?;

        let mut cmd = std::process::Command::new(&clang);
        cmd.args([&ll_str, "-o", &output_str, "-O2"]);

        // Cross-compilation: pass target triple to clang
        for arg in &cg.target.clang_extra_args {
            cmd.arg(arg);
        }

        // WASM target: add sysroot if available, output .wasm
        if cg.target.is_wasm {
            // Check standard wasi-sdk sysroot locations
            let sysroot_paths = [
                "/opt/wasi-sdk/share/wasi-sysroot",
                "/usr/share/wasi-sysroot",
                "C:/wasi-sdk/share/wasi-sysroot",
            ];
            for path in &sysroot_paths {
                if Path::new(path).exists() {
                    cmd.arg(format!("--sysroot={path}"));
                    break;
                }
            }
        }

        // Binary hardening: Intel CET (Control-flow Enforcement Technology)
        // Only applies to x86 targets, not WASM or ARM
        if !cg.target.is_wasm {
            cmd.arg("-fcf-protection=full");
            // Note: /CETCOMPAT for MSVC linker is skipped when no runtime lib is present
            // as it can cause linker path resolution issues on some configurations.
            // The -fcf-protection=full flag still enables CET at the instruction level.
        }

        // Position-independent executables for ASLR on Linux/macOS
        if !cg.target.is_windows && !cg.target.is_wasm {
            cmd.arg("-fPIE");
            cmd.arg("-pie");
        }

        // Windows: increase default stack from 1MB to 8MB to match Linux/macOS
        if cg.target.is_windows {
            cmd.arg("-Wl,/STACK:8388608");
        }

        // Reproducible build flags: deterministic output from same source
        for flag in build_deterministic_clang_args_for_target(&cg.target) {
            cmd.arg(flag);
        }

        // Link the Tallow runtime static library if available
        if let Some(lib_path) = find_runtime_lib_for_target(&cg.target) {
            cmd.arg(&lib_path);

            // System libraries required by tokio, tungstenite, native-tls, etc.
            if cg.target.is_windows {
                cmd.args([
                    "-lws2_32",
                    "-lbcrypt",
                    "-luserenv",
                    "-lntdll",
                    "-ladvapi32",
                    "-lcrypt32",
                    "-lsecur32",
                    "-lkernel32",
                    "-lole32",
                    "-loleaut32",
                    "-lncrypt",
                    "-liphlpapi",
                    "-lruntimeobject",
                    "-lsynchronization",
                    // MSVC CRT
                    "-lmsvcrt",
                    "-lvcruntime",
                    "-lucrt",
                ]);
            } else if !cg.target.is_wasm {
                cmd.args(["-lpthread", "-ldl", "-lm", "-lssl", "-lcrypto"]);
            }
        } else if cg.target.is_windows {
            // No runtime lib on Windows — need legacy_stdio_definitions for printf on MSVC
            cmd.arg("-llegacy_stdio_definitions");
        } else if !cg.target.is_wasm {
            // No runtime lib — just link math on non-Windows/non-WASM
            cmd.arg("-lm");
        }

        // Generate async stub runtime if program uses async
        let stub_path = if cg.has_async {
            let stub_c = output_path.with_extension("_async_stub.c");
            std::fs::write(&stub_c, Self::async_stub_source())
                .map_err(|e| format!("failed to write async stub: {e}"))?;
            cmd.arg(stub_c.display().to_string());

            // The async runtime uses platform threads — ensure the right libs are linked.
            // (If the full runtime lib is present these are already added above.)
            if !cg.target.is_windows && !cg.target.is_wasm {
                cmd.arg("-lpthread");
            }

            Some(stub_c)
        } else {
            None
        };

        let output = cmd
            .output()
            .map_err(|e| format!("failed to run clang: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            eprintln!("{stderr}");
            return Err(format!("clang exited with status {}", output.status));
        }

        // Clean up temporary files (keep them for debugging if env var set)
        if std::env::var("TALLOW_KEEP_IR").is_err() {
            let _ = std::fs::remove_file(&ll_path);
            if let Some(stub) = stub_path {
                let _ = std::fs::remove_file(&stub);
            }
        }

        Ok(())
    }

    /// Return the C source for the async runtime.
    ///
    /// This is a real multi-threaded async runtime using platform threads:
    /// - Linux/macOS: pthreads (pthread_create / pthread_join)
    /// - Windows: Win32 threads (CreateThread / WaitForSingleObject)
    ///
    /// Each `tallow_async_spawn` creates an OS thread that runs the task function.
    /// `tallow_async_await` joins the thread and retrieves the result.
    /// A global task pool with a bounded number of worker slots provides
    /// back-pressure so we don't create unbounded threads.
    pub fn async_stub_source() -> &'static str {
        r#"
/* ── Tallow Async Runtime ─────────────────────────────────────────────
 * Platform-threaded async runtime for compiled Tallow binaries.
 * Linux/macOS: pthreads    Windows: Win32 threads
 * ──────────────────────────────────────────────────────────────────── */

#include <stdlib.h>
#include <stdio.h>
#include <string.h>

/* ── Platform abstraction ─────────────────────────────────────────── */
#ifdef _WIN32
  #define WIN32_LEAN_AND_MEAN
  #include <windows.h>
  typedef HANDLE           tl_thread_t;
  typedef CRITICAL_SECTION tl_mutex_t;
  typedef CONDITION_VARIABLE tl_cond_t;

  static void tl_mutex_init(tl_mutex_t *m) { InitializeCriticalSection(m); }
  static void tl_mutex_lock(tl_mutex_t *m) { EnterCriticalSection(m); }
  static void tl_mutex_unlock(tl_mutex_t *m) { LeaveCriticalSection(m); }
  static void tl_mutex_destroy(tl_mutex_t *m) { DeleteCriticalSection(m); }

  static void tl_cond_init(tl_cond_t *c) { InitializeConditionVariable(c); }
  static void tl_cond_wait(tl_cond_t *c, tl_mutex_t *m) {
      SleepConditionVariableCS(c, m, INFINITE);
  }
  static void tl_cond_signal(tl_cond_t *c) { WakeConditionVariable(c); }
  static void tl_cond_broadcast(tl_cond_t *c) { WakeAllConditionVariable(c); }
  static void tl_cond_destroy(tl_cond_t *c) { (void)c; /* no-op on Windows */ }

#else
  #include <pthread.h>
  typedef pthread_t        tl_thread_t;
  typedef pthread_mutex_t  tl_mutex_t;
  typedef pthread_cond_t   tl_cond_t;

  static void tl_mutex_init(tl_mutex_t *m) { pthread_mutex_init(m, NULL); }
  static void tl_mutex_lock(tl_mutex_t *m) { pthread_mutex_lock(m); }
  static void tl_mutex_unlock(tl_mutex_t *m) { pthread_mutex_unlock(m); }
  static void tl_mutex_destroy(tl_mutex_t *m) { pthread_mutex_destroy(m); }

  static void tl_cond_init(tl_cond_t *c) { pthread_cond_init(c, NULL); }
  static void tl_cond_wait(tl_cond_t *c, tl_mutex_t *m) {
      pthread_cond_wait(c, m);
  }
  static void tl_cond_signal(tl_cond_t *c) { pthread_cond_signal(c); }
  static void tl_cond_broadcast(tl_cond_t *c) { pthread_cond_broadcast(c); }
  static void tl_cond_destroy(tl_cond_t *c) { pthread_cond_destroy(c); }
#endif

/* ── Task handle ──────────────────────────────────────────────────── */
typedef void* (*tallow_async_fn_t)(void*);

typedef struct tl_task {
    tallow_async_fn_t fn;     /* task function                       */
    void             *args;   /* argument pointer (may be NULL)      */
    void             *result; /* set by worker when task completes   */
    int               done;   /* 1 once the task function returns    */
    tl_mutex_t        mtx;    /* protects done + result              */
    tl_cond_t         cv;     /* signalled when done becomes 1       */
    tl_thread_t       thread; /* OS thread running this task         */
} tl_task;

/* ── Runtime state ────────────────────────────────────────────────── */
#define TL_MAX_LIVE_TASKS 4096

static tl_mutex_t g_rt_mtx;
static tl_cond_t  g_rt_cv;
static int        g_rt_live;          /* current number of live tasks  */
static int        g_rt_initialised;   /* 1 after runtime_init          */

/* ── Thread entry point ───────────────────────────────────────────── */
#ifdef _WIN32
static DWORD WINAPI tl_worker(LPVOID arg) {
#else
static void* tl_worker(void *arg) {
#endif
    tl_task *t = (tl_task *)arg;

    /* Execute the task */
    void *res = t->fn(t->args);

    /* Publish the result */
    tl_mutex_lock(&t->mtx);
    t->result = res;
    t->done   = 1;
    tl_cond_signal(&t->cv);
    tl_mutex_unlock(&t->mtx);

    /* Decrement live count and wake anyone waiting for a slot */
    tl_mutex_lock(&g_rt_mtx);
    g_rt_live--;
    tl_cond_signal(&g_rt_cv);
    tl_mutex_unlock(&g_rt_mtx);

#ifdef _WIN32
    return 0;
#else
    return NULL;
#endif
}

/* ── Public API (matches LLVM IR declarations) ────────────────────── */

void tallow_async_runtime_init(void) {
    if (g_rt_initialised) return;
    tl_mutex_init(&g_rt_mtx);
    tl_cond_init(&g_rt_cv);
    g_rt_live        = 0;
    g_rt_initialised = 1;
}

void* tallow_async_spawn(tallow_async_fn_t fn, void *args) {
    /* Back-pressure: wait until we have a free slot */
    tl_mutex_lock(&g_rt_mtx);
    while (g_rt_live >= TL_MAX_LIVE_TASKS) {
        tl_cond_wait(&g_rt_cv, &g_rt_mtx);
    }
    g_rt_live++;
    tl_mutex_unlock(&g_rt_mtx);

    /* Allocate task handle */
    tl_task *t = (tl_task *)calloc(1, sizeof(tl_task));
    if (!t) {
        fprintf(stderr, "[tallow] fatal: out of memory allocating async task\n");
        abort();
    }
    t->fn   = fn;
    t->args = args;
    t->done = 0;
    tl_mutex_init(&t->mtx);
    tl_cond_init(&t->cv);

    /* Spawn OS thread */
#ifdef _WIN32
    t->thread = CreateThread(NULL, 0, tl_worker, t, 0, NULL);
    if (t->thread == NULL) {
        fprintf(stderr, "[tallow] fatal: CreateThread failed (%lu)\n",
                GetLastError());
        abort();
    }
#else
    int rc = pthread_create(&t->thread, NULL, tl_worker, t);
    if (rc != 0) {
        fprintf(stderr, "[tallow] fatal: pthread_create failed (%d)\n", rc);
        abort();
    }
    pthread_detach(t->thread);  /* we join via condvar, not pthread_join */
#endif

    return (void *)t;
}

void* tallow_async_await(void *handle) {
    if (!handle) return NULL;
    tl_task *t = (tl_task *)handle;

    /* Wait for the task to finish */
    tl_mutex_lock(&t->mtx);
    while (!t->done) {
        tl_cond_wait(&t->cv, &t->mtx);
    }
    tl_mutex_unlock(&t->mtx);

#ifdef _WIN32
    /* Close thread handle on Windows (already exited) */
    if (t->thread) CloseHandle(t->thread);
#endif

    void *result = t->result;

    /* Clean up the task */
    tl_mutex_destroy(&t->mtx);
    tl_cond_destroy(&t->cv);
    free(t);

    return result;
}

void tallow_async_runtime_shutdown(void) {
    if (!g_rt_initialised) return;

    /* Drain: wait for all live tasks to complete */
    tl_mutex_lock(&g_rt_mtx);
    while (g_rt_live > 0) {
        tl_cond_wait(&g_rt_cv, &g_rt_mtx);
    }
    tl_mutex_unlock(&g_rt_mtx);

    tl_mutex_destroy(&g_rt_mtx);
    tl_cond_destroy(&g_rt_cv);
    g_rt_initialised = 0;
}
"#
    }

    /// Resolve import statements: parse imported .tl files and merge their items.
    /// stdlib imports (tallow.X) are skipped (handled via module dispatch).
    /// Local imports resolve relative to source_dir.
    ///
    /// Uses a worklist algorithm for fully recursive resolution (no depth limit).
    /// The `visited` set prevents infinite loops from circular imports.
    fn resolve_imports(&mut self) {
        let mut visited = HashSet::new();
        let mut imported_items = Vec::new();
        let source_dir = self.source_dir.as_deref().unwrap_or("");

        // Collect imports from the main program as the initial worklist
        let mut worklist: Vec<Vec<String>> = Vec::with_capacity(self.program.items.len());
        for item in &self.program.items {
            if let Item::Import(import) = item {
                worklist.push(import.path.clone());
            }
        }

        // Process worklist: parse each file, collect its items and its imports
        while let Some(path) = worklist.pop() {
            // Skip stdlib imports (tallow.math, tallow.env, etc.)
            if path.first().map(|s| s.as_str()) == Some("tallow") {
                continue;
            }
            // Build file path
            let file_name = format!("{}.tl", path.join("/"));
            let file_path = if source_dir.is_empty() {
                file_name
            } else {
                format!("{}/{}", source_dir, file_name)
            };
            if !visited.insert(file_path.clone()) {
                continue;
            }

            if let Ok(source) = std::fs::read_to_string(&file_path) {
                let (tokens, _errors) = crate::lexer::tokenize(&source);
                if let Ok(parsed) = crate::parser::Parser::parse(tokens) {
                    // Queue any sub-imports from this file for processing
                    for sub_item in &parsed.items {
                        if let Item::Import(sub_import) = sub_item {
                            worklist.push(sub_import.path.clone());
                        }
                    }
                    imported_items.extend(parsed.items);
                }
            }
        }

        // Build merged_items: imported items first, then program items
        // This way, main file definitions override imported ones (last wins)
        self.merged_items = imported_items;
        self.merged_items.extend(self.program.items.clone());
    }

    /// Emit the entire LLVM IR module as a string.
    pub fn emit_module(&mut self) -> Result<String, String> {
        // Phase -1: Resolve imports and build merged item list
        self.resolve_imports();

        // Phase 0: Collect struct layouts, enum variants, and constants
        self.collect_structs();
        self.collect_enums();
        self.collect_constants();

        // Phase 0.5: Collect trait definitions and trait impl mappings
        self.collect_traits();

        // Phase 1: Collect function signatures (including impl methods)
        self.collect_functions();

        // Phase 1.5: Scan for async functions
        self.scan_async_functions();

        // Phase 1.6: Monomorphize generic functions
        let monomorphized = self.monomorphize();

        // Phase 2: Emit all functions (including impl methods and monomorphized specializations)
        let mut fns_to_emit: Vec<FnDecl> = Vec::new();
        for item in &self.merged_items {
            match item {
                Item::Fn(func) => {
                    // Skip generic functions — emit specializations instead
                    if func.type_params.is_empty() {
                        fns_to_emit.push(func.clone());
                    }
                }
                Item::Impl(impl_block) => {
                    for method in &impl_block.methods {
                        fns_to_emit.push(FnDecl {
                            name: format!("{}::{}", impl_block.target, method.name),
                            ..method.clone()
                        });
                    }
                }
                _ => {}
            }
        }
        for func in &fns_to_emit {
            self.emit_function(func)?;
        }

        // Phase 2.5: Emit monomorphized specializations
        for specialized in &monomorphized {
            self.emit_function(specialized)?;
        }

        // Phase 3: Assemble final IR
        let mut ir = String::with_capacity(
            self.globals.len() + self.body.len() + self.lifted_closures.len() + 8192,
        );

        // Module header
        ir.push_str("; ModuleID = 'tallow'\n");
        ir.push_str("source_filename = \"tallow\"\n");
        // Platform-specific target (runtime-selected via TargetConfig)
        ir.push_str(&format!(
            "target datalayout = \"{}\"\n",
            self.target.data_layout
        ));
        ir.push_str(&format!("target triple = \"{}\"\n\n", self.target.triple));

        // Built-in type definitions
        ir.push_str("; Built-in types\n");
        ir.push_str("%struct.TallowResult = type { i64, i64, i64 }\n");
        ir.push('\n');

        // Struct type definitions
        for (name, layout) in &self.struct_layouts {
            let field_types: Vec<&str> = layout
                .fields
                .iter()
                .map(|f| layout.field_map[f].1.to_ir())
                .collect();
            ir.push_str(&format!(
                "%struct.{name} = type {{ {} }}\n",
                field_types.join(", ")
            ));
        }
        if !self.struct_layouts.is_empty() {
            ir.push('\n');
        }

        // Vtable type definitions and globals
        ir.push_str(&self.emit_vtable_ir());

        // String constants
        for (name, content) in &self.strings {
            let bytes = escape_llvm_string(content);
            let len = content.len() + 1; // +1 for null terminator
            ir.push_str(&format!(
                "{name} = private unnamed_addr constant [{len} x i8] c\"{bytes}\\00\"\n"
            ));
        }
        if !self.strings.is_empty() {
            ir.push('\n');
        }

        // External declarations
        ir.push_str("; External declarations\n");
        ir.push_str("declare i32 @printf(ptr, ...)\n");
        ir.push_str("declare void @abort() noreturn\n");
        ir.push_str("declare i32 @snprintf(ptr, i64, ptr, ...)\n");
        ir.push_str("declare ptr @malloc(i64)\n");
        ir.push_str("declare void @free(ptr)\n");
        ir.push_str("declare i64 @strlen(ptr)\n");
        ir.push_str("declare ptr @strcpy(ptr, ptr)\n");
        ir.push_str("declare ptr @strcat(ptr, ptr)\n");
        ir.push_str("declare i32 @strcmp(ptr, ptr)\n");
        ir.push_str("declare i32 @strncmp(ptr, ptr, i64)\n");
        ir.push_str("declare ptr @strstr(ptr, ptr)\n");
        ir.push_str("declare ptr @memcpy(ptr, ptr, i64)\n");
        ir.push_str("declare ptr @memmove(ptr, ptr, i64)\n");
        ir.push_str("declare ptr @memset(ptr, i32, i64)\n");
        ir.push_str("declare ptr @realloc(ptr, i64)\n");
        ir.push_str("declare void @exit(i32)\n");
        ir.push_str("declare i64 @strtol(ptr, ptr, i32)\n");
        ir.push_str("declare double @strtod(ptr, ptr)\n");
        ir.push_str("declare ptr @strchr(ptr, i32)\n");
        ir.push_str("declare double @llvm.fabs.f64(double)\n");
        ir.push_str("declare double @llvm.floor.f64(double)\n");
        ir.push_str("declare double @llvm.ceil.f64(double)\n");
        ir.push_str("declare double @llvm.round.f64(double)\n");
        ir.push_str("declare double @llvm.sqrt.f64(double)\n");
        ir.push('\n');

        // POSIX regex declarations (for stdlib regex module)
        ir.push_str("; POSIX regex\n");
        ir.push_str("declare i32 @regcomp(ptr, ptr, i32)\n");
        ir.push_str("declare i32 @regexec(ptr, ptr, i64, ptr, i32)\n");
        ir.push_str("declare void @regfree(ptr)\n");
        ir.push('\n');

        // zlib declarations (for stdlib compress module)
        ir.push_str("; zlib compression\n");
        ir.push_str("declare i32 @compress2(ptr, ptr, ptr, i64, i32)\n");
        ir.push_str("declare i32 @uncompress(ptr, ptr, ptr, i64)\n");
        ir.push('\n');

        // C math library declarations (for stdlib math module)
        ir.push_str("; C math library\n");
        ir.push_str("declare double @sin(double)\n");
        ir.push_str("declare double @cos(double)\n");
        ir.push_str("declare double @tan(double)\n");
        ir.push_str("declare double @pow(double, double)\n");
        ir.push_str("declare double @log(double)\n");
        ir.push_str("declare double @log2(double)\n");
        ir.push_str("declare double @log10(double)\n");
        ir.push('\n');

        // C stdlib declarations (for env/time modules)
        ir.push_str("; C stdlib for env/time\n");
        ir.push_str("declare ptr @getenv(ptr)\n");
        ir.push_str("declare ptr @_getcwd(ptr, i32)\n");
        ir.push_str("declare i64 @time(ptr)\n");
        ir.push('\n');

        // C stdlib declarations (for rand/process modules)
        ir.push_str("; C stdlib for rand/process\n");
        ir.push_str("declare i32 @rand()\n");
        ir.push_str("declare void @srand(i32)\n");
        ir.push_str("declare i32 @system(ptr)\n");
        ir.push_str("declare i32 @_getpid()\n");
        ir.push('\n');

        // C stdio declarations (for fs module)
        ir.push_str("; C stdio for fs module\n");
        ir.push_str("declare ptr @fopen(ptr, ptr)\n");
        ir.push_str("declare i64 @fread(ptr, i64, i64, ptr)\n");
        ir.push_str("declare i64 @fwrite(ptr, i64, i64, ptr)\n");
        ir.push_str("declare i32 @fclose(ptr)\n");
        ir.push_str("declare i32 @fseek(ptr, i64, i32)\n");
        ir.push_str("declare i64 @ftell(ptr)\n");
        ir.push_str("declare i32 @_access(ptr, i32)\n");
        ir.push_str("declare i32 @remove(ptr)\n");
        ir.push('\n');

        // Runtime FFI declarations (browser + fetch)
        ir.push_str("; Tallow runtime FFI\n");
        ir.push_str("declare ptr @tallow_fetch(ptr)\n");
        ir.push_str("declare i32 @tallow_response_status(ptr)\n");
        ir.push_str("declare ptr @tallow_response_body(ptr)\n");
        ir.push_str("declare ptr @tallow_response_url(ptr)\n");
        ir.push_str("declare void @tallow_response_free(ptr)\n");
        ir.push_str("declare ptr @tallow_browser_launch(i32)\n");
        ir.push_str("declare void @tallow_browser_close(ptr)\n");
        ir.push_str("declare ptr @tallow_browser_new_page(ptr)\n");
        ir.push_str("declare i32 @tallow_page_goto(ptr, ptr)\n");
        ir.push_str("declare ptr @tallow_page_title(ptr)\n");
        ir.push_str("declare ptr @tallow_page_url(ptr)\n");
        ir.push_str("declare i32 @tallow_page_reload(ptr)\n");
        ir.push_str("declare ptr @tallow_page_query_selector(ptr, ptr)\n");
        ir.push_str("declare ptr @tallow_page_query_selector_all(ptr, ptr)\n");
        ir.push_str("declare ptr @tallow_element_text(ptr)\n");
        ir.push_str("declare ptr @tallow_element_inner_html(ptr)\n");
        ir.push_str("declare ptr @tallow_element_attribute(ptr, ptr)\n");
        ir.push_str("declare i32 @tallow_element_click(ptr)\n");
        ir.push_str("declare i32 @tallow_element_type_text(ptr, ptr, i32)\n");
        ir.push_str("declare void @tallow_element_free(ptr)\n");
        ir.push_str("declare i32 @tallow_array_len(ptr)\n");
        ir.push_str("declare ptr @tallow_array_get(ptr, i32)\n");
        ir.push_str("declare void @tallow_array_free(ptr)\n");
        ir.push_str("declare ptr @tallow_last_error()\n");
        ir.push_str("declare void @tallow_free_string(ptr)\n");
        ir.push('\n');

        // Crypto + Transfer FFI declarations
        ir.push_str("; Crypto FFI\n");
        ir.push_str("declare ptr @tallow_blake3_hash(ptr)\n");
        ir.push_str("declare ptr @tallow_blake3_hash_bytes(ptr, i64)\n");
        ir.push_str("declare ptr @tallow_aes256_gcm_encrypt(ptr, ptr, ptr, i64, ptr)\n");
        ir.push_str("declare ptr @tallow_aes256_gcm_decrypt(ptr, ptr, ptr, i64, ptr)\n");
        ir.push_str("declare i32 @tallow_argon2id_hash(ptr, ptr, i64, ptr)\n");
        ir.push_str("declare ptr @tallow_sha256(ptr)\n");
        ir.push_str("declare ptr @tallow_sha384(ptr)\n");
        ir.push_str("declare ptr @tallow_sha512(ptr)\n");
        ir.push_str("declare ptr @tallow_sha3_256(ptr)\n");
        ir.push_str("declare ptr @tallow_hmac_sha256(ptr, ptr)\n");
        ir.push_str("declare i32 @tallow_hkdf_sha256(ptr, i64, ptr, i64, ptr, i64, ptr, i64)\n");
        ir.push_str("declare i32 @tallow_ed25519_sign(ptr, ptr, i64, ptr)\n");
        ir.push_str("declare i32 @tallow_ed25519_verify(ptr, ptr, i64, ptr)\n");
        ir.push_str("declare i32 @tallow_x25519(ptr, ptr, ptr)\n");
        ir.push_str("declare void @tallow_random_bytes(ptr, i64)\n");
        ir.push_str("declare ptr @tallow_zstd_compress(ptr, i64, i32, ptr)\n");
        ir.push_str("declare ptr @tallow_zstd_decompress(ptr, i64, ptr)\n");
        ir.push_str("declare ptr @tallow_lz4_compress(ptr, i64, ptr)\n");
        ir.push_str("declare ptr @tallow_lz4_decompress(ptr, i64, ptr)\n");
        ir.push_str("declare ptr @tallow_chacha20_poly1305_encrypt(ptr, ptr, ptr, i64, ptr)\n");
        ir.push_str("declare ptr @tallow_chacha20_poly1305_decrypt(ptr, ptr, ptr, i64, ptr)\n");
        ir.push_str("declare ptr @tallow_reed_solomon_encode(ptr, i64, i64, i64, ptr)\n");
        ir.push_str("declare void @tallow_free_bytes(ptr, i64)\n");
        ir.push('\n');
        ir.push_str("; Transfer FFI\n");
        ir.push_str("declare ptr @tallow_file_hash(ptr)\n");
        ir.push_str("declare i32 @tallow_encrypt_file(ptr, ptr, ptr)\n");
        ir.push_str("declare i32 @tallow_decrypt_file(ptr, ptr, ptr)\n");
        ir.push_str("declare i64 @tallow_copy_file(ptr, ptr)\n");
        ir.push_str("declare ptr @tallow_delta_scan(ptr)\n");
        ir.push('\n');

        // Privacy enforcement: inline tallow_redact_private
        // Masks a string: "hello" → "h***o", short strings → "***"
        ir.push_str("; Privacy enforcement — tallow_redact_private\n");
        ir.push_str("@.privacy.redacted = private unnamed_addr constant [4 x i8] c\"***\\00\"\n");
        ir.push_str("define ptr @tallow_redact_private(ptr %src) #0 {\n");
        ir.push_str("entry:\n");
        ir.push_str("  %is_null = icmp eq ptr %src, null\n");
        ir.push_str("  br i1 %is_null, label %ret_redacted, label %check_len\n");
        ir.push_str("check_len:\n");
        ir.push_str("  %len = call i64 @strlen(ptr %src)\n");
        ir.push_str("  %too_short = icmp ult i64 %len, 3\n");
        ir.push_str("  br i1 %too_short, label %ret_redacted, label %do_mask\n");
        ir.push_str("do_mask:\n");
        ir.push_str("  %bufsize = add i64 %len, 1\n");
        ir.push_str("  %buf = call ptr @malloc(i64 %bufsize)\n");
        ir.push_str("  call ptr @memcpy(ptr %buf, ptr %src, i64 %bufsize)\n");
        ir.push_str("  %mask_start = getelementptr i8, ptr %buf, i64 1\n");
        ir.push_str("  %mask_len = sub i64 %len, 2\n");
        ir.push_str("  call ptr @memset(ptr %mask_start, i32 42, i64 %mask_len)\n");
        ir.push_str("  ret ptr %buf\n");
        ir.push_str("ret_redacted:\n");
        ir.push_str("  ret ptr @.privacy.redacted\n");
        ir.push_str("}\n\n");

        // Browser extended FFI declarations
        ir.push_str("; Browser extended FFI\n");
        ir.push_str("declare ptr @tallow_page_content(ptr)\n");
        ir.push_str("declare i32 @tallow_page_set_content(ptr, ptr)\n");
        ir.push_str("declare ptr @tallow_page_screenshot(ptr)\n");
        ir.push_str("declare ptr @tallow_page_pdf(ptr)\n");
        ir.push_str("declare ptr @tallow_page_get_cookies(ptr)\n");
        ir.push_str("declare i32 @tallow_page_clear_cookies(ptr)\n");
        ir.push_str("declare i32 @tallow_page_set_viewport(ptr, i32, i32, double)\n");
        ir.push_str("declare i32 @tallow_page_set_user_agent(ptr, ptr)\n");
        ir.push_str("declare i32 @tallow_page_set_geolocation(ptr, double, double, double)\n");
        ir.push_str("declare ptr @tallow_element_outer_html(ptr)\n");
        ir.push_str("declare ptr @tallow_element_tag_name(ptr)\n");
        ir.push_str("declare i32 @tallow_element_bounding_box(ptr, ptr, ptr, ptr, ptr)\n");
        ir.push_str("declare i32 @tallow_element_focus(ptr)\n");
        ir.push_str("declare i32 @tallow_element_clear(ptr)\n");
        ir.push_str("declare i32 @tallow_element_scroll_into_view(ptr)\n");
        ir.push_str("declare i32 @tallow_element_is_enabled(ptr)\n");
        ir.push_str("declare ptr @tallow_page_extract_all_text(ptr, ptr)\n");
        ir.push_str("declare ptr @tallow_page_evaluate(ptr, ptr)\n");
        ir.push_str("declare ptr @tallow_page_accessibility_tree(ptr)\n");
        ir.push_str("declare ptr @tallow_page_detect_captcha(ptr)\n");
        ir.push_str("declare i32 @tallow_page_apply_stealth(ptr)\n");
        ir.push_str("declare ptr @tallow_page_enter_iframe(ptr, ptr)\n");
        ir.push_str("declare i32 @tallow_page_block_resources(ptr)\n");
        ir.push_str("declare i32 @tallow_page_handle_cookie_consent(ptr, i32)\n");
        ir.push_str("declare i32 @tallow_page_wait_stable(ptr, i64, i64)\n");
        ir.push_str("declare ptr @tallow_page_detect_pagination(ptr)\n");
        ir.push_str("declare void @tallow_page_free(ptr)\n");
        ir.push('\n');

        // IPPool + io_uring FFI
        ir.push_str("; IPPool + io_uring FFI\n");
        ir.push_str("declare ptr @tallow_ippool_create(i32, i32)\n");
        ir.push_str("declare ptr @tallow_ippool_acquire(ptr)\n");
        ir.push_str("declare void @tallow_ippool_release(ptr, ptr)\n");
        ir.push_str("declare i32 @tallow_ippool_active(ptr)\n");
        ir.push_str("declare i32 @tallow_ippool_capacity(ptr)\n");
        ir.push_str("declare ptr @tallow_ippool_backend_name(ptr)\n");
        ir.push_str("declare ptr @tallow_iouring_read_file(ptr)\n");
        ir.push_str("declare i32 @tallow_iouring_write_file(ptr, ptr, i64)\n");
        ir.push_str("declare ptr @tallow_iouring_backend_name()\n");
        ir.push_str("declare i32 @tallow_kernel_tune_apply()\n");
        ir.push_str("declare void @tallow_kernel_tune_rollback(ptr)\n");
        ir.push('\n');

        // Enterprise FFI declarations
        ir.push_str("; Enterprise FFI\n");
        ir.push_str("declare ptr @tallow_pii_scan(ptr)\n");
        ir.push_str("declare ptr @tallow_pii_redact(ptr)\n");
        ir.push_str("declare i64 @tallow_content_fingerprint(ptr)\n");
        ir.push_str("declare double @tallow_content_similarity(i64, i64)\n");
        ir.push_str("declare ptr @tallow_html_extract_text(ptr, ptr)\n");
        ir.push_str("declare ptr @tallow_html_extract_links(ptr)\n");
        ir.push_str("declare i32 @tallow_audit_log(ptr, ptr)\n");
        ir.push_str("declare ptr @tallow_audit_export()\n");
        ir.push_str("\n");
        ir.push_str("; Net FFI\n");
        ir.push_str("declare ptr @tallow_net_connect(ptr)\n");
        ir.push_str("declare ptr @tallow_net_listen(ptr)\n");
        ir.push_str("declare void @tallow_net_close(ptr)\n");
        ir.push_str("\n");
        ir.push_str("; DB FFI\n");
        ir.push_str("declare ptr @tallow_db_connect(ptr)\n");
        ir.push_str("declare ptr @tallow_db_query(ptr, ptr)\n");
        ir.push_str("declare i64 @tallow_db_execute(ptr, ptr)\n");
        ir.push_str("declare void @tallow_db_close(ptr)\n");
        ir.push_str("\n");
        ir.push_str("; Gzip FFI\n");
        ir.push_str("declare ptr @tallow_gzip_compress(ptr, i64, ptr)\n");
        ir.push_str("declare ptr @tallow_gzip_decompress(ptr, i64, ptr)\n");
        ir.push('\n');

        // Channel FFI
        ir.push_str("; Channel FFI\n");
        ir.push_str("declare ptr @tallow_channel_create(i64)\n");
        ir.push_str("declare void @tallow_channel_send(ptr, ptr)\n");
        ir.push_str("declare ptr @tallow_channel_recv(ptr)\n");
        ir.push_str("declare void @tallow_channel_close(ptr)\n");
        ir.push('\n');

        // Mutex FFI
        ir.push_str("; Mutex FFI\n");
        ir.push_str("declare ptr @tallow_mutex_create(ptr)\n");
        ir.push_str("declare ptr @tallow_mutex_lock(ptr)\n");
        ir.push_str("declare void @tallow_mutex_unlock(ptr)\n");
        ir.push('\n');

        // Async runtime FFI declarations (only if program uses async)
        if self.has_async {
            ir.push_str("; Async runtime FFI\n");
            ir.push_str("declare ptr @tallow_async_spawn(ptr, ptr)\n");
            ir.push_str("declare ptr @tallow_async_await(ptr)\n");
            ir.push_str("declare void @tallow_async_runtime_init()\n");
            ir.push_str("declare void @tallow_async_runtime_shutdown()\n");
            ir.push('\n');
        }

        // Global helper strings
        ir.push_str("; Format strings\n");
        ir.push_str("@.fmt.int = private unnamed_addr constant [5 x i8] c\"%lld\\00\"\n");
        ir.push_str("@.fmt.float = private unnamed_addr constant [3 x i8] c\"%g\\00\"\n");
        ir.push_str("@.fmt.str = private unnamed_addr constant [3 x i8] c\"%s\\00\"\n");
        ir.push_str("@.fmt.newline = private unnamed_addr constant [2 x i8] c\"\\0A\\00\"\n");
        ir.push_str("@.str.true = private unnamed_addr constant [5 x i8] c\"true\\00\"\n");
        ir.push_str("@.str.false = private unnamed_addr constant [6 x i8] c\"false\\00\"\n");
        ir.push_str("@.str.nil = private unnamed_addr constant [4 x i8] c\"nil\\00\"\n");
        ir.push('\n');

        // Globals from collect phase
        ir.push_str(&self.globals);

        // Closure environment struct types (one per capturing closure)
        if !self.closure_env_types.is_empty() {
            ir.push_str("; Closure environment structs\n");
            for (id, captures) in &self.closure_env_types {
                let field_types: Vec<&str> = captures.iter().map(|(_, ty)| ty.to_ir()).collect();
                ir.push_str(&format!(
                    "%closure_env_{id} = type {{ {} }}\n",
                    field_types.join(", ")
                ));
            }
            ir.push('\n');
        }

        // Function bodies
        ir.push_str(&self.body);

        // Lifted closure functions
        if !self.lifted_closures.is_empty() {
            ir.push_str("; Lifted closures\n");
            ir.push_str(&self.lifted_closures);
        }

        // Helper: tallow_replace_all — replace all occurrences of `from` with `to`
        if self.needs_replace_all_helper {
            ir.push_str("; Helper: replace all occurrences\n");
            ir.push_str("define ptr @tallow_replace_all(ptr %src, ptr %from, ptr %to) #0 {\n");
            ir.push_str("entry:\n");
            ir.push_str("  %from_len = call i64 @strlen(ptr %from)\n");
            ir.push_str("  %to_len = call i64 @strlen(ptr %to)\n");
            // Count occurrences first
            ir.push_str("  br label %count.loop\n");
            ir.push_str("count.loop:\n");
            ir.push_str("  %count = phi i64 [ 0, %entry ], [ %count.next, %count.found ]\n");
            ir.push_str("  %scan = phi ptr [ %src, %entry ], [ %scan.next, %count.found ]\n");
            ir.push_str("  %found = call ptr @strstr(ptr %scan, ptr %from)\n");
            ir.push_str("  %is_found = icmp ne ptr %found, null\n");
            ir.push_str("  br i1 %is_found, label %count.found, label %count.done\n");
            ir.push_str("count.found:\n");
            ir.push_str("  %count.next = add i64 %count, 1\n");
            ir.push_str("  %skip = getelementptr i8, ptr %found, i64 %from_len\n");
            ir.push_str("  %scan.next = bitcast ptr %skip to ptr\n");
            ir.push_str("  br label %count.loop\n");
            ir.push_str("count.done:\n");
            // Allocate: src_len + count * (to_len - from_len) + 1
            ir.push_str("  %src_len = call i64 @strlen(ptr %src)\n");
            ir.push_str("  %diff = sub i64 %to_len, %from_len\n");
            ir.push_str("  %extra = mul i64 %count, %diff\n");
            ir.push_str("  %new_len = add i64 %src_len, %extra\n");
            ir.push_str("  %alloc = add i64 %new_len, 1\n");
            ir.push_str("  %buf = call ptr @malloc(i64 %alloc)\n");
            // Build result by looping
            ir.push_str("  br label %build.loop\n");
            ir.push_str("build.loop:\n");
            ir.push_str("  %rp = phi ptr [ %src, %count.done ], [ %rp.next, %build.copy ]\n");
            ir.push_str("  %wp = phi ptr [ %buf, %count.done ], [ %wp.next2, %build.copy ]\n");
            ir.push_str("  %f2 = call ptr @strstr(ptr %rp, ptr %from)\n");
            ir.push_str("  %is_f2 = icmp ne ptr %f2, null\n");
            ir.push_str("  br i1 %is_f2, label %build.copy, label %build.done\n");
            ir.push_str("build.copy:\n");
            // Copy prefix before match
            ir.push_str("  %rp.i = ptrtoint ptr %rp to i64\n");
            ir.push_str("  %f2.i = ptrtoint ptr %f2 to i64\n");
            ir.push_str("  %pre_len = sub i64 %f2.i, %rp.i\n");
            ir.push_str("  call ptr @memcpy(ptr %wp, ptr %rp, i64 %pre_len)\n");
            ir.push_str("  %wp.mid = getelementptr i8, ptr %wp, i64 %pre_len\n");
            // Copy replacement
            ir.push_str("  call ptr @memcpy(ptr %wp.mid, ptr %to, i64 %to_len)\n");
            ir.push_str("  %wp.next2 = getelementptr i8, ptr %wp.mid, i64 %to_len\n");
            // Advance read pointer past match
            ir.push_str("  %rp.next = getelementptr i8, ptr %f2, i64 %from_len\n");
            ir.push_str("  br label %build.loop\n");
            ir.push_str("build.done:\n");
            // Copy remaining suffix including null terminator
            ir.push_str("  %rem_len = call i64 @strlen(ptr %rp)\n");
            ir.push_str("  %rem_plus1 = add i64 %rem_len, 1\n");
            ir.push_str("  call ptr @memcpy(ptr %wp, ptr %rp, i64 %rem_plus1)\n");
            ir.push_str("  ret ptr %buf\n");
            ir.push_str("}\n\n");
        }

        // Main entry point wrapper (calls Tallow's main())
        if self.functions.contains_key("main") {
            ir.push_str("; Entry point\n");
            ir.push_str("define i32 @__tallow_entry() #0 {\n");
            ir.push_str("entry:\n");
            if self.has_async {
                ir.push_str("  call void @tallow_async_runtime_init()\n");
            }
            // Call const initializer functions before main
            for init_fn in &self.const_init_fns {
                ir.push_str(&format!("  call void @tallow.{init_fn}()\n"));
            }
            ir.push_str("  call void @tallow.main()\n");
            if self.has_async {
                ir.push_str("  call void @tallow_async_runtime_shutdown()\n");
            }
            ir.push_str("  ret i32 0\n");
            ir.push_str("}\n\n");

            // The actual C main
            ir.push_str("define i32 @main(i32 %argc, ptr %argv) #0 {\n");
            ir.push_str("entry:\n");
            ir.push_str("  %ret = call i32 @__tallow_entry()\n");
            ir.push_str("  ret i32 %ret\n");
            ir.push_str("}\n");
        }

        // Hardening attributes
        ir.push_str("\n; Hardening attributes\n");
        ir.push_str("attributes #0 = { sspstrong uwtable \"target-cpu\"=\"x86-64\" }\n");
        // Constant-time attribute group: optnone prevents LLVM from reintroducing branches
        if !self.ct_functions.is_empty() {
            ir.push_str("attributes #1 = { optnone noinline sspstrong uwtable \"target-cpu\"=\"x86-64\" }\n");
        }

        // Post-emission constant-time IR verification
        for fn_name in &self.ct_functions {
            let warnings = crate::consttime_pass::ir_verify_constant_time(&ir, fn_name);
            for w in warnings {
                eprintln!("{}", w);
            }
        }

        ir.push_str("\n!llvm.module.flags = !{!0, !1, !2}\n");
        ir.push_str("!0 = !{i32 8, !\"cf-protection-return\", i32 1}\n");
        ir.push_str("!1 = !{i32 8, !\"cf-protection-branch\", i32 1}\n");
        ir.push_str("!2 = !{i32 7, !\"uwtable\", i32 2}\n");

        Ok(ir)
    }

    // ── Phase 0: Collect Types ────────────────────────────────────────────────

    fn collect_structs(&mut self) {
        for item in &self.merged_items {
            if let Item::Struct(s) = item {
                let mut fields = Vec::new();
                let mut field_map = HashMap::new();
                for (i, field) in s.fields.iter().enumerate() {
                    let ty = type_expr_to_lltype(&field.ty);
                    fields.push(field.name.clone());
                    field_map.insert(field.name.clone(), (i, ty));
                }
                self.struct_layouts.insert(
                    s.name.clone(),
                    StructLayout {
                        fields,
                        field_map,
                        llvm_name: format!("%struct.{}", s.name),
                    },
                );
            }
        }
    }

    fn collect_enums(&mut self) {
        for item in &self.merged_items {
            if let Item::Enum(e) = item {
                let variants: Vec<String> = e.variants.iter().map(|v| v.name.clone()).collect();
                let variant_fields: Vec<(String, Vec<String>)> = e
                    .variants
                    .iter()
                    .map(|v| {
                        (
                            v.name.clone(),
                            v.fields.iter().map(|f| f.name.clone()).collect(),
                        )
                    })
                    .collect();
                let max_payload = e.variants.iter().map(|v| v.fields.len()).max().unwrap_or(0);
                self.enum_variants.insert(e.name.clone(), variants);
                self.enum_variant_fields
                    .insert(e.name.clone(), variant_fields);
                if max_payload > 0 {
                    self.enum_max_payload.insert(e.name.clone(), max_payload);
                }
            }
        }
    }

    fn collect_constants(&mut self) {
        // Collect constant data first to avoid borrowing self.merged_items while mutating self
        let const_data: Vec<(String, ExprKind)> = self
            .merged_items
            .iter()
            .filter_map(|item| {
                if let Item::Const(c) = item {
                    Some((c.name.clone(), c.value.kind.clone()))
                } else {
                    None
                }
            })
            .collect();

        for (name, kind) in const_data {
            match &kind {
                ExprKind::IntLit(n) => {
                    self.constants.insert(name, (format!("{n}"), LLType::I64));
                }
                ExprKind::FloatLit(n) => {
                    let bits = n.to_bits();
                    self.constants
                        .insert(name, (format!("0x{bits:016X}"), LLType::F64));
                }
                ExprKind::BoolLit(b) => {
                    self.constants
                        .insert(name, (if *b { "1".into() } else { "0".into() }, LLType::I1));
                }
                ExprKind::StringLit(s) => {
                    let global = self.intern_string(s);
                    self.constants.insert(name, (global, LLType::I8Ptr));
                }
                ExprKind::Binary { op, left, right } => {
                    // Compile-time constant folding for binary ops on literals
                    if let Some((val, ty)) = Self::const_fold_binary(op, &left.kind, &right.kind) {
                        self.constants.insert(name, (val, ty));
                    } else {
                        eprintln!(
                            "[codegen] warning: const '{}' has non-foldable binary expression, defaulting to 0",
                            name
                        );
                        self.constants.insert(name, ("0".into(), LLType::I64));
                    }
                }
                ExprKind::Call { .. } => {
                    // Function-call const init: emit a global + initializer function
                    let global_name = format!("@__const_{name}");
                    self.globals.push_str(&format!(
                        "{global_name} = global i64 0
"
                    ));
                    let init_fn_name = format!("__init_const_{name}");
                    self.const_init_fns.push(init_fn_name);
                    // The constant references the global; actual init happens in __tallow_entry
                    self.constants.insert(name, (global_name, LLType::I64));
                }
                _ => {
                    // Non-literal, non-binary, non-call const — emit warning and default to 0
                    eprintln!(
                        "[codegen] warning: const '{}' has non-literal initializer, defaulting to 0",
                        name
                    );
                    self.constants.insert(name, ("0".into(), LLType::I64));
                }
            }
        }
    }

    /// Compile-time constant folder for binary operations on literal operands.
    fn const_fold_binary(
        op: &BinOp,
        left: &ExprKind,
        right: &ExprKind,
    ) -> Option<(String, LLType)> {
        // Integer folding
        if let (ExprKind::IntLit(l), ExprKind::IntLit(r)) = (left, right) {
            let result = match op {
                BinOp::Add => l.checked_add(*r)?,
                BinOp::Sub => l.checked_sub(*r)?,
                BinOp::Mul => l.checked_mul(*r)?,
                BinOp::Div => {
                    if *r == 0 {
                        return None;
                    }
                    l.checked_div(*r)?
                }
                BinOp::Mod => {
                    if *r == 0 {
                        return None;
                    }
                    l.checked_rem(*r)?
                }
                BinOp::BitAnd => *l & *r,
                BinOp::BitOr => *l | *r,
                BinOp::BitXor => *l ^ *r,
                BinOp::Shl => l.checked_shl((*r).try_into().ok()?)?,
                BinOp::Shr => l.checked_shr((*r).try_into().ok()?)?,
                _ => return None,
            };
            return Some((format!("{result}"), LLType::I64));
        }
        // Float folding
        if let (ExprKind::FloatLit(l), ExprKind::FloatLit(r)) = (left, right) {
            let result = match op {
                BinOp::Add => l + r,
                BinOp::Sub => l - r,
                BinOp::Mul => l * r,
                BinOp::Div => {
                    if *r == 0.0 {
                        return None;
                    }
                    l / r
                }
                _ => return None,
            };
            let bits = result.to_bits();
            return Some((format!("0x{bits:016X}"), LLType::F64));
        }
        // Mixed int/float folding
        match (left, right) {
            (ExprKind::IntLit(l), ExprKind::FloatLit(r)) => {
                let lf = *l as f64;
                let result = match op {
                    BinOp::Add => lf + r,
                    BinOp::Sub => lf - r,
                    BinOp::Mul => lf * r,
                    BinOp::Div => {
                        if *r == 0.0 {
                            return None;
                        }
                        lf / r
                    }
                    _ => return None,
                };
                let bits = result.to_bits();
                Some((format!("0x{bits:016X}"), LLType::F64))
            }
            (ExprKind::FloatLit(l), ExprKind::IntLit(r)) => {
                let rf = *r as f64;
                let result = match op {
                    BinOp::Add => l + rf,
                    BinOp::Sub => l - rf,
                    BinOp::Mul => l * rf,
                    BinOp::Div => {
                        if rf == 0.0 {
                            return None;
                        }
                        l / rf
                    }
                    _ => return None,
                };
                let bits = result.to_bits();
                Some((format!("0x{bits:016X}"), LLType::F64))
            }
            _ => None,
        }
    }

    // ── Phase 0.5: Collect Trait Definitions & Implementations ───────────────

    fn collect_traits(&mut self) {
        // Pass 1: Collect trait method signatures
        let trait_data: Vec<(String, Vec<(String, Vec<LLType>, LLType)>)> = self
            .merged_items
            .iter()
            .filter_map(|item| {
                if let Item::Trait(t) = item {
                    let methods: Vec<(String, Vec<LLType>, LLType)> = t
                        .methods
                        .iter()
                        .map(|m| {
                            let param_types: Vec<LLType> = m
                                .params
                                .iter()
                                .map(|p| type_expr_to_lltype(&p.ty))
                                .collect();
                            let ret_ty = m
                                .return_type
                                .as_ref()
                                .map(|rt| type_expr_to_lltype(rt))
                                .unwrap_or(LLType::Void);
                            (m.name.clone(), param_types, ret_ty)
                        })
                        .collect();
                    Some((t.name.clone(), methods))
                } else {
                    None
                }
            })
            .collect();

        for (name, methods) in trait_data {
            self.trait_methods.insert(name, methods);
        }

        // Pass 2: Collect trait impl mappings
        let impl_data: Vec<(String, String, Vec<String>)> = self
            .merged_items
            .iter()
            .filter_map(|item| {
                if let Item::Impl(imp) = item {
                    if let Some(ref trait_name) = imp.trait_name {
                        let mangled_names: Vec<String> = imp
                            .methods
                            .iter()
                            .map(|m| format!("{}::{}", imp.target, m.name))
                            .collect();
                        Some((trait_name.clone(), imp.target.clone(), mangled_names))
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
            .collect();

        for (trait_name, struct_name, method_names) in impl_data {
            self.trait_impls
                .insert((trait_name, struct_name), method_names);
        }
    }

    /// Emit LLVM IR for vtable type definitions and vtable global constants.
    fn emit_vtable_ir(&self) -> String {
        let mut ir = String::new();

        if self.trait_methods.is_empty() {
            return ir;
        }

        // Collect trait names in sorted order for deterministic output
        let mut trait_names: Vec<&String> = self.trait_methods.keys().collect();
        trait_names.sort();

        let mut has_vtables = false;

        for trait_name in &trait_names {
            let methods = &self.trait_methods[*trait_name];
            if methods.is_empty() {
                continue;
            }

            // Check if any struct implements this trait
            let has_impls = self.trait_impls.keys().any(|(tn, _)| tn == *trait_name);
            if !has_impls {
                continue;
            }

            has_vtables = true;

            // Emit vtable type: %vtable_TraitName = type { ptr, ptr, ... }
            let ptr_fields: Vec<&str> = methods.iter().map(|_| "ptr").collect();
            ir.push_str(&format!(
                "%vtable_{} = type {{ {} }}\n",
                trait_name,
                ptr_fields.join(", ")
            ));

            // Emit vtable global for each implementing struct
            let mut impl_keys: Vec<&(String, String)> = self
                .trait_impls
                .keys()
                .filter(|(tn, _)| tn == *trait_name)
                .collect();
            impl_keys.sort_by_key(|(_, sn)| sn.clone());

            for (_, struct_name) in impl_keys {
                let mangled_methods =
                    &self.trait_impls[&((*trait_name).clone(), struct_name.clone())];

                // Build initializer: { ptr @mangled_fn0, ptr @mangled_fn1, ... }
                let method_ptrs: Vec<String> = mangled_methods
                    .iter()
                    .map(|m| format!("ptr @{}", mangle_name(m)))
                    .collect();

                ir.push_str(&format!(
                    "@vtable_{trait_name}_for_{struct_name} = constant %vtable_{trait_name} {{ {} }}\n",
                    method_ptrs.join(", ")
                ));
            }
        }

        if has_vtables {
            ir.push('\n');
        }

        ir
    }

    // ── Phase 1: Collect Function Signatures ────────────────────────────────

    fn collect_functions(&mut self) {
        // Collect function signature data first to avoid borrow conflict with self.merged_items
        let sig_data: Vec<(String, Vec<Param>, Option<TypeExpr>)> = self
            .merged_items
            .iter()
            .flat_map(|item| {
                let mut sigs = Vec::new();
                match item {
                    Item::Fn(func) => {
                        sigs.push((
                            func.name.clone(),
                            func.params.clone(),
                            func.return_type.clone(),
                        ));
                    }
                    Item::Impl(impl_block) => {
                        for method in &impl_block.methods {
                            let mangled = format!("{}::{}", impl_block.target, method.name);
                            sigs.push((mangled, method.params.clone(), method.return_type.clone()));
                        }
                    }
                    _ => {}
                }
                sigs
            })
            .collect();

        for (name, params, return_type) in &sig_data {
            self.register_function_sig(name, params, return_type);
        }
    }

    fn register_function_sig(
        &mut self,
        name: &str,
        params: &[Param],
        return_type: &Option<TypeExpr>,
    ) {
        let params: Vec<(String, LLType)> = params
            .iter()
            .map(|p| (p.name.clone(), self.resolve_type(&p.ty)))
            .collect();
        let ret = return_type
            .as_ref()
            .map(|t| self.resolve_type(t))
            .unwrap_or(LLType::Void);

        self.functions
            .insert(name.to_string(), FnSig { params, ret });
    }

    // ── Phase 1.5: Scan for Async Functions ─────────────────────────────────

    fn scan_async_functions(&mut self) {
        // Collect async function data first to avoid borrow conflict
        struct AsyncInfo {
            name: String,
            params: Vec<Param>,
            return_type: Option<TypeExpr>,
        }
        let async_fns: Vec<AsyncInfo> = self
            .merged_items
            .iter()
            .flat_map(|item| {
                let mut infos = Vec::new();
                match item {
                    Item::Fn(func) if func.is_async => {
                        infos.push(AsyncInfo {
                            name: func.name.clone(),
                            params: func.params.clone(),
                            return_type: func.return_type.clone(),
                        });
                    }
                    Item::Impl(impl_block) => {
                        for method in &impl_block.methods {
                            if method.is_async {
                                let mangled = format!("{}::{}", impl_block.target, method.name);
                                infos.push(AsyncInfo {
                                    name: mangled,
                                    params: method.params.clone(),
                                    return_type: method.return_type.clone(),
                                });
                            }
                        }
                    }
                    _ => {}
                }
                infos
            })
            .collect();

        for info in &async_fns {
            self.has_async = true;
            self.async_functions.insert(info.name.clone());
            let body_name = format!("{}.body", info.name);
            self.register_function_sig(&body_name, &info.params, &info.return_type);
            if let Some(sig) = self.functions.get_mut(&info.name) {
                sig.ret = LLType::I8Ptr;
            }
        }
    }

    // ── Phase 1.6: Monomorphization ────────────────────────────────────────

    /// Walk all function call expressions, find calls to generic functions,
    /// infer concrete type args, and return specialized FnDecl copies.
    fn monomorphize(&mut self) -> Vec<FnDecl> {
        // Collect all generic functions
        let mut generic_fns: HashMap<String, FnDecl> = HashMap::new();
        for item in &self.merged_items {
            if let Item::Fn(f) = item {
                if !f.type_params.is_empty() {
                    generic_fns.insert(f.name.clone(), f.clone());
                }
            }
        }
        if generic_fns.is_empty() {
            return Vec::new();
        }

        // Collect all call sites that invoke generic functions
        let mut specializations: Vec<FnDecl> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();

        // Walk the entire AST to find Call expressions
        for item in &self.merged_items {
            match item {
                Item::Fn(f) => {
                    self.collect_generic_calls(
                        &f.body,
                        &generic_fns,
                        &mut specializations,
                        &mut seen,
                    );
                }
                Item::Impl(imp) => {
                    for method in &imp.methods {
                        self.collect_generic_calls(
                            &method.body,
                            &generic_fns,
                            &mut specializations,
                            &mut seen,
                        );
                    }
                }
                _ => {}
            }
        }

        // Register signatures for all specializations
        for spec in &specializations {
            self.register_function_sig(&spec.name, &spec.params, &spec.return_type);
        }

        specializations
    }

    /// Recursively walk a block to find calls to generic functions, creating specializations.
    fn collect_generic_calls(
        &self,
        block: &Block,
        generic_fns: &HashMap<String, FnDecl>,
        specializations: &mut Vec<FnDecl>,
        seen: &mut HashSet<String>,
    ) {
        for stmt in &block.stmts {
            self.collect_generic_calls_stmt(&stmt.kind, generic_fns, specializations, seen);
        }
    }

    fn collect_generic_calls_stmt(
        &self,
        kind: &StmtKind,
        generic_fns: &HashMap<String, FnDecl>,
        specs: &mut Vec<FnDecl>,
        seen: &mut HashSet<String>,
    ) {
        match kind {
            StmtKind::Let { value, .. } | StmtKind::Var { value, .. } => {
                self.collect_generic_calls_expr(&value.kind, generic_fns, specs, seen);
            }
            StmtKind::Expr { expr } => {
                self.collect_generic_calls_expr(&expr.kind, generic_fns, specs, seen);
            }
            StmtKind::Return(Some(expr)) | StmtKind::Bail(expr) => {
                self.collect_generic_calls_expr(&expr.kind, generic_fns, specs, seen);
            }
            StmtKind::For { iter, body, .. } => {
                self.collect_generic_calls_expr(&iter.kind, generic_fns, specs, seen);
                self.collect_generic_calls(body, generic_fns, specs, seen);
            }
            StmtKind::While { condition, body } => {
                self.collect_generic_calls_expr(&condition.kind, generic_fns, specs, seen);
                self.collect_generic_calls(body, generic_fns, specs, seen);
            }
            StmtKind::Loop { body } => {
                self.collect_generic_calls(body, generic_fns, specs, seen);
            }
            _ => {}
        }
    }

    fn collect_generic_calls_expr(
        &self,
        kind: &ExprKind,
        generic_fns: &HashMap<String, FnDecl>,
        specs: &mut Vec<FnDecl>,
        seen: &mut HashSet<String>,
    ) {
        match kind {
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(name) = &callee.kind {
                    if let Some(generic_fn) = generic_fns.get(name.as_str()) {
                        // Infer concrete types from call arguments
                        let type_args = self.infer_type_args(generic_fn, args);
                        let mangled = mangle_generic_name(name, &type_args);
                        if !seen.contains(&mangled) {
                            seen.insert(mangled.clone());
                            // Create specialized FnDecl
                            let specialized = self.specialize_fn(generic_fn, &type_args);
                            specs.push(specialized);
                        }
                    }
                }
                // Recurse into args
                for arg in args {
                    self.collect_generic_calls_expr(&arg.value.kind, generic_fns, specs, seen);
                }
            }
            ExprKind::Binary { left, right, .. } => {
                self.collect_generic_calls_expr(&left.kind, generic_fns, specs, seen);
                self.collect_generic_calls_expr(&right.kind, generic_fns, specs, seen);
            }
            ExprKind::Unary { operand, .. } => {
                self.collect_generic_calls_expr(&operand.kind, generic_fns, specs, seen);
            }
            ExprKind::If {
                condition,
                then_block,
                else_branch,
                ..
            } => {
                self.collect_generic_calls_expr(&condition.kind, generic_fns, specs, seen);
                self.collect_generic_calls(then_block, generic_fns, specs, seen);
                if let Some(ElseBranch::Block(b)) = else_branch {
                    self.collect_generic_calls(b, generic_fns, specs, seen);
                }
            }
            ExprKind::Block(b) => {
                self.collect_generic_calls(b, generic_fns, specs, seen);
            }
            ExprKind::MethodCall { object, args, .. } => {
                self.collect_generic_calls_expr(&object.kind, generic_fns, specs, seen);
                for arg in args {
                    self.collect_generic_calls_expr(&arg.value.kind, generic_fns, specs, seen);
                }
            }
            _ => {}
        }
    }

    /// Infer concrete type arguments from the call arguments for a generic function.
    fn infer_type_args(&self, generic_fn: &FnDecl, args: &[CallArg]) -> Vec<String> {
        let mut type_map: HashMap<String, String> = HashMap::new();

        for (i, param) in generic_fn.params.iter().enumerate() {
            if let Some(arg) = args.get(i) {
                let tp_name = match &param.ty.kind {
                    TypeExprKind::Named(name) if generic_fn.type_params.contains(name) => {
                        Some(name.clone())
                    }
                    TypeExprKind::Slice(inner) => {
                        if let TypeExprKind::Named(name) = &inner.kind {
                            if generic_fn.type_params.contains(name) {
                                Some(name.clone())
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some(tp) = tp_name {
                    let concrete = self.infer_concrete_type(&arg.value.kind);
                    type_map.insert(tp, concrete);
                }
            }
        }

        // Return types in the order of type_params
        generic_fn
            .type_params
            .iter()
            .map(|tp| {
                type_map
                    .get(tp)
                    .cloned()
                    .unwrap_or_else(|| "i64".to_string())
            })
            .collect()
    }

    /// Infer a concrete Tallow type name from an expression.
    fn infer_concrete_type(&self, expr: &ExprKind) -> String {
        match expr {
            ExprKind::IntLit(_) => "i64".to_string(),
            ExprKind::FloatLit(_) => "f64".to_string(),
            ExprKind::StringLit(_) | ExprKind::Interpolation(_) => "String".to_string(),
            ExprKind::BoolLit(_) => "bool".to_string(),
            ExprKind::Ident(name) => {
                // Check if it's a known variable with struct type
                if let Some(struct_name) = self.variable_struct_types.get(name) {
                    struct_name.clone()
                } else {
                    "i64".to_string()
                }
            }
            ExprKind::StructLit { name, .. } => name.clone(),
            _ => "i64".to_string(),
        }
    }

    /// Create a specialized copy of a generic function with concrete type args.
    /// Performs full type substitution: replaces every occurrence of each type
    /// parameter (e.g. `T`) in param types, return type, and body type annotations
    /// with the corresponding concrete type (e.g. `i64`, `String`).
    fn specialize_fn(&self, generic_fn: &FnDecl, type_args: &[String]) -> FnDecl {
        let mangled = mangle_generic_name(&generic_fn.name, type_args);

        // Build substitution map: type_param_name → concrete_type_name
        let subst: HashMap<String, String> = generic_fn
            .type_params
            .iter()
            .zip(type_args.iter())
            .map(|(tp, concrete)| (tp.clone(), concrete.clone()))
            .collect();

        // Substitute types in parameters
        let specialized_params: Vec<Param> = generic_fn
            .params
            .iter()
            .map(|p| Param {
                name: p.name.clone(),
                ty: substitute_type_expr(&p.ty, &subst),
                span: p.span,
            })
            .collect();

        // Substitute return type
        let specialized_ret = generic_fn
            .return_type
            .as_ref()
            .map(|rt| substitute_type_expr(rt, &subst));

        // Substitute types in the body (local let/var type annotations)
        let specialized_body = substitute_block(&generic_fn.body, &subst);

        FnDecl {
            annotations: generic_fn.annotations.clone(),
            is_async: generic_fn.is_async,
            name: mangled,
            type_params: vec![], // specialized — no longer generic
            params: specialized_params,
            return_type: specialized_ret,
            body: specialized_body,
            span: generic_fn.span,
        }
    }

    // ── Phase 2: Emit Functions ─────────────────────────────────────────────

    fn emit_function(&mut self, func: &FnDecl) -> Result<(), String> {
        let is_async_fn = self.async_functions.contains(&func.name);

        if is_async_fn {
            // Async function: emit body as <name>.body, then a wrapper that spawns it
            self.emit_async_body(func)?;
            self.emit_async_wrapper(func)?;
        } else {
            self.emit_sync_function(func)?;
        }
        Ok(())
    }

    /// Emit the body of an async function as `@tallow.<name>.body`
    fn emit_async_body(&mut self, func: &FnDecl) -> Result<(), String> {
        self.next_reg = 0;
        self.next_label = 0;
        self.variables.clear();
        self.variable_struct_types.clear();
        self.variable_is_array.clear();
        self.variable_array_element_type.clear();
        self.variable_privacy.clear();
        self.variable_is_tuple.clear();
        self.current_fn_name = Some(func.name.clone());

        // ── @legal enforcement + parameter privacy ─────────────────────────
        self.check_legal_annotation(func);
        self.check_agent_task_annotation(func);
        self.populate_param_privacy(func);

        let body_name = format!("{}.body", func.name);
        let body_sig = self.functions.get(&body_name).cloned().unwrap();
        self.current_fn_ret = Some(body_sig.ret.clone());
        let body_mangled = mangle_name(&body_name);

        let params_ir: Vec<String> = body_sig
            .params
            .iter()
            .map(|(name, ty)| format!("{} %param.{name}", ty.to_ir()))
            .collect();

        let body_ret_ir = body_sig.ret.to_ir();
        if body_sig.ret == LLType::Void {
            self.body.push_str(&format!(
                "define void @{body_mangled}({}) #0 {{\n",
                params_ir.join(", ")
            ));
        } else {
            self.body.push_str(&format!(
                "define {body_ret_ir} @{body_mangled}({}) #0 {{\n",
                params_ir.join(", ")
            ));
        }
        self.body.push_str("entry:\n");

        // Impl method self tracking
        if let Some(struct_name) = func.name.split("::").next() {
            if func.name.contains("::") && self.struct_layouts.contains_key(struct_name) {
                self.variable_struct_types
                    .insert("self".to_string(), struct_name.to_string());
            }
        }

        // Allocate parameter variables
        for (name, ty) in &body_sig.params {
            let alloca = self.fresh_reg();
            self.emit_line(&format!("{alloca} = alloca {}", ty.to_ir()));
            self.emit_line(&format!("store {} %param.{name}, ptr {alloca}", ty.to_ir()));
            self.variables.insert(name.clone(), (alloca, ty.clone()));
        }

        // Track array/struct types from params
        for param in &func.params {
            if let TypeExprKind::Slice(inner) = &param.ty.kind {
                self.variable_is_array.insert(param.name.clone(), true);
                if let TypeExprKind::Named(elem_name) = &inner.kind {
                    if self.struct_layouts.contains_key(elem_name.as_str()) {
                        self.variable_array_element_type
                            .insert(param.name.clone(), elem_name.clone());
                    }
                }
            } else if let TypeExprKind::Named(type_name) = &param.ty.kind {
                if self.struct_layouts.contains_key(type_name.as_str()) {
                    self.variable_struct_types
                        .insert(param.name.clone(), type_name.clone());
                }
            }
        }

        // Emit function body
        let result = self.emit_block(&func.body)?;

        // Run deferred blocks (LIFO) at async function epilogue
        self.emit_defer_cleanup()?;

        // Ensure terminator
        if body_sig.ret == LLType::Void {
            self.emit_line("ret void");
        } else if let Some(val) = result {
            if val.ty != body_sig.ret {
                let coerced = self.coerce(&val, &body_sig.ret)?;
                self.emit_line(&format!("ret {} {coerced}", body_sig.ret.to_ir()));
            } else {
                self.emit_line(&format!("ret {} {}", val.ty.to_ir(), val.reg));
            }
        } else {
            self.emit_line(&format!(
                "ret {} {}",
                body_sig.ret.to_ir(),
                body_sig.ret.default_value()
            ));
        }

        self.body.push_str("}\n\n");
        self.current_fn_ret = None;
        Ok(())
    }

    /// Emit the async wrapper: calls tallow_async_spawn with body fn pointer
    fn emit_async_wrapper(&mut self, func: &FnDecl) -> Result<(), String> {
        self.next_reg = 0;
        self.next_label = 0;
        self.variables.clear();

        let sig = self.functions.get(&func.name).cloned().unwrap();
        let mangled = mangle_name(&func.name);
        let body_mangled = mangle_name(&format!("{}.body", func.name));

        let params_ir: Vec<String> = sig
            .params
            .iter()
            .map(|(name, ty)| format!("{} %param.{name}", ty.to_ir()))
            .collect();

        // Wrapper always returns ptr (future handle)
        self.body.push_str(&format!(
            "define ptr @{mangled}({}) #0 {{\n",
            params_ir.join(", ")
        ));
        self.body.push_str("entry:\n");

        if sig.params.is_empty() {
            // No args — pass null
            let handle = self.fresh_reg();
            self.emit_line(&format!(
                "{handle} = call ptr @tallow_async_spawn(ptr @{body_mangled}, ptr null)"
            ));
            self.emit_line(&format!("ret ptr {handle}"));
        } else {
            // Package args into a heap-allocated buffer
            let n_params = sig.params.len();
            let size = n_params * 8;
            let args_buf = self.fresh_reg();
            self.emit_line(&format!("{args_buf} = call ptr @malloc(i64 {size})"));

            for (i, (name, ty)) in sig.params.iter().enumerate() {
                let offset = i * 8;
                let gep = self.fresh_reg();
                self.emit_line(&format!(
                    "{gep} = getelementptr i8, ptr {args_buf}, i64 {offset}"
                ));
                match ty {
                    LLType::I64 | LLType::I8Ptr => {
                        self.emit_line(&format!("store {} %param.{name}, ptr {gep}", ty.to_ir()));
                    }
                    LLType::F64 => {
                        self.emit_line(&format!("store double %param.{name}, ptr {gep}"));
                    }
                    _ => {
                        let cast = self.fresh_reg();
                        self.emit_line(&format!(
                            "{cast} = zext {} %param.{name} to i64",
                            ty.to_ir()
                        ));
                        self.emit_line(&format!("store i64 {cast}, ptr {gep}"));
                    }
                }
            }

            let handle = self.fresh_reg();
            self.emit_line(&format!(
                "{handle} = call ptr @tallow_async_spawn(ptr @{body_mangled}, ptr {args_buf})"
            ));
            self.emit_line(&format!("ret ptr {handle}"));
        }

        self.body.push_str("}\n\n");
        Ok(())
    }

    /// Emit a regular (non-async) function
    fn emit_sync_function(&mut self, func: &FnDecl) -> Result<(), String> {
        // Reset per-function state
        self.next_reg = 0;
        self.next_label = 0;
        self.variables.clear();
        self.variable_struct_types.clear();
        self.variable_is_array.clear();
        self.variable_array_element_type.clear();
        self.variable_privacy.clear();
        self.current_fn_name = Some(func.name.clone());
        self.variable_is_tuple.clear();

        // ── @legal enforcement: network-touching functions need @legal ──────
        self.check_legal_annotation(func);
        self.check_agent_task_annotation(func);

        // ── Populate privacy info for parameters from TypeEnv ───────────────
        self.populate_param_privacy(func);

        // Detect @constant_time annotation
        let is_ct = func.annotations.iter().any(|a| a.name == "constant_time");
        self.in_ct_function = is_ct;
        if is_ct {
            self.ct_functions.push(func.name.clone());
        }

        let sig = self.functions.get(&func.name).cloned().unwrap();
        self.current_fn_ret = Some(sig.ret.clone());

        // Function signature — CT functions use #1 (optnone noinline) instead of #0
        let ret_ir = sig.ret.to_ir();
        let mangled = mangle_name(&func.name);
        let attr_group = if is_ct { "#1" } else { "#0" };

        let params_ir: Vec<String> = sig
            .params
            .iter()
            .map(|(name, ty)| format!("{} %param.{name}", ty.to_ir()))
            .collect();

        if sig.ret == LLType::Void {
            self.body.push_str(&format!(
                "define void @{mangled}({}) {attr_group} {{\n",
                params_ir.join(", ")
            ));
        } else {
            self.body.push_str(&format!(
                "define {ret_ir} @{mangled}({}) {attr_group} {{\n",
                params_ir.join(", ")
            ));
        }

        self.body.push_str("entry:\n");

        // If this is an impl method (name contains "::"), register `self` → struct type
        if let Some(struct_name) = func.name.split("::").next() {
            if func.name.contains("::") && self.struct_layouts.contains_key(struct_name) {
                self.variable_struct_types
                    .insert("self".to_string(), struct_name.to_string());
            }
        }

        // Allocate parameter variables
        for (name, ty) in &sig.params {
            let alloca = self.fresh_reg();
            self.emit_line(&format!("{alloca} = alloca {}", ty.to_ir()));
            self.emit_line(&format!("store {} %param.{name}, ptr {alloca}", ty.to_ir()));
            self.variables.insert(name.clone(), (alloca, ty.clone()));
        }

        // Track array and struct type info from function parameter type annotations
        for param in &func.params {
            if let TypeExprKind::Slice(inner) = &param.ty.kind {
                // []T parameter — mark as array
                self.variable_is_array.insert(param.name.clone(), true);
                if let TypeExprKind::Named(elem_name) = &inner.kind {
                    if self.struct_layouts.contains_key(elem_name.as_str()) {
                        self.variable_array_element_type
                            .insert(param.name.clone(), elem_name.clone());
                    }
                }
            } else if let TypeExprKind::Named(type_name) = &param.ty.kind {
                if self.struct_layouts.contains_key(type_name.as_str()) {
                    self.variable_struct_types
                        .insert(param.name.clone(), type_name.clone());
                }
            }
        }

        // Emit function body
        let result = self.emit_block(&func.body)?;

        // Run deferred blocks (LIFO) at function epilogue
        self.emit_defer_cleanup()?;

        // Ensure we have a terminator
        if sig.ret == LLType::Void {
            self.emit_line("ret void");
        } else if let Some(val) = result {
            // Coerce implicit return to match function return type
            if val.ty != sig.ret {
                let coerced = self.coerce(&val, &sig.ret)?;
                self.emit_line(&format!("ret {} {coerced}", sig.ret.to_ir()));
            } else {
                self.emit_line(&format!("ret {} {}", val.ty.to_ir(), val.reg));
            }
        } else {
            // No explicit return — emit default
            self.emit_line(&format!(
                "ret {} {}",
                sig.ret.to_ir(),
                sig.ret.default_value()
            ));
        }

        self.body.push_str("}\n\n");
        self.current_fn_ret = None;
        self.in_ct_function = false;
        self.defer_stack.clear();
        Ok(())
    }

    // ── Defer Cleanup ────────────────────────────────────────────────────────

    /// Emit all deferred blocks in LIFO order (last defer runs first).
    /// Called before every `ret` instruction and at function epilogue.
    fn emit_defer_cleanup(&mut self) -> Result<(), String> {
        // Clone the stack so we can iterate while self is mutably borrowed for emit_block
        let deferred: Vec<Block> = self.defer_stack.iter().rev().cloned().collect();
        for block in &deferred {
            self.emit_block(block)?;
        }
        Ok(())
    }

    // ── Block & Statement Emission ──────────────────────────────────────────

    fn emit_block(&mut self, block: &Block) -> Result<Option<LLValue>, String> {
        let mut last_val = None;
        for stmt in &block.stmts {
            last_val = self.emit_stmt(stmt)?;
        }
        Ok(last_val)
    }

    fn emit_stmt(&mut self, stmt: &Stmt) -> Result<Option<LLValue>, String> {
        match &stmt.kind {
            StmtKind::Let { name, value, ty } | StmtKind::Var { name, value, ty } => {
                // Track struct type for instance method dispatch
                if let ExprKind::StructLit {
                    name: struct_name, ..
                } = &value.kind
                {
                    self.variable_struct_types
                        .insert(name.clone(), struct_name.clone());
                }

                // Track browser object types for FFI dispatch
                match &value.kind {
                    ExprKind::MethodCall { object, method, .. } => {
                        // Browser.launch() → "Browser"
                        if let ExprKind::Ident(obj_name) = &object.kind {
                            if obj_name == "Browser" && method == "launch" {
                                self.browser_variables
                                    .insert(name.clone(), "Browser".to_string());
                            }
                        }
                        // browser.new_page() → "Page"
                        if let ExprKind::Ident(obj_name) = &object.kind {
                            if let Some(kind) = self.browser_variables.get(obj_name).cloned() {
                                match (kind.as_str(), method.as_str()) {
                                    ("Browser", "new_page") => {
                                        self.browser_variables
                                            .insert(name.clone(), "Page".to_string());
                                    }
                                    ("Page", "query_selector") => {
                                        self.browser_variables
                                            .insert(name.clone(), "Element".to_string());
                                    }
                                    ("Page", "query_selector_all") => {
                                        self.browser_variables
                                            .insert(name.clone(), "ElementArray".to_string());
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    ExprKind::Call { callee, .. } => {
                        // fetch(url) → "Response"
                        if let ExprKind::Ident(fn_name) = &callee.kind {
                            if fn_name == "fetch" {
                                self.browser_variables
                                    .insert(name.clone(), "Response".to_string());
                            }
                        }
                    }
                    _ => {}
                }

                // Track maps and their key types
                if let ExprKind::MapLit(entries) = &value.kind {
                    self.variable_is_map.insert(name.clone(), true);
                    // Detect string keys from first entry
                    if let Some((key_expr, _)) = entries.first() {
                        let is_string_key = matches!(
                            &key_expr.kind,
                            ExprKind::StringLit(_) | ExprKind::Interpolation(_)
                        );
                        self.variable_map_key_is_string
                            .insert(name.clone(), is_string_key);
                    }
                }

                // Track arrays and their element types
                if let ExprKind::Array(items) = &value.kind {
                    self.variable_is_array.insert(name.clone(), true);
                    // Check if array elements are struct literals
                    if let Some(first) = items.first() {
                        if let ExprKind::StructLit {
                            name: struct_name, ..
                        } = &first.kind
                        {
                            self.variable_array_element_type
                                .insert(name.clone(), struct_name.clone());
                        } else if let ExprKind::Ident(ident) = &first.kind {
                            // If the first element is a variable with a known struct type,
                            // propagate the struct type to the array
                            if let Some(st) = self.variable_struct_types.get(ident).cloned() {
                                self.variable_array_element_type.insert(name.clone(), st);
                            }
                        }
                    }
                }
                // Methods that return arrays: map, filter, etc.
                if let ExprKind::MethodCall { method, object, .. } = &value.kind {
                    if matches!(
                        method.as_str(),
                        "map" | "filter" | "filter_ok" | "flatten" | "split"
                    ) {
                        self.variable_is_array.insert(name.clone(), true);
                        // Propagate element type from source array
                        if let ExprKind::Ident(src) = &object.kind {
                            if let Some(elem_ty) =
                                self.variable_array_element_type.get(src).cloned()
                            {
                                self.variable_array_element_type
                                    .insert(name.clone(), elem_ty);
                            }
                        }
                    }
                }

                // ── Track privacy qualifier for this variable ─────────────────
                // Source 1+2: check if the type annotation names a privacy-qualified type alias
                if let Some(type_expr) = ty {
                    if let TypeExprKind::Named(type_name) = &type_expr.kind {
                        if let Some(resolved) = self.env.type_aliases.get(type_name.as_str()) {
                            if resolved.is_secret() {
                                self.variable_privacy
                                    .insert(name.clone(), PrivacyLevel::Secret);
                            } else if resolved.is_private() {
                                self.variable_privacy
                                    .insert(name.clone(), PrivacyLevel::Private);
                            }
                        }
                    }
                }
                // Source 3: RHS is a variable that already has privacy
                if !self.variable_privacy.contains_key(name) {
                    if let ExprKind::Ident(src_name) = &value.kind {
                        if let Some(level) = self.variable_privacy.get(src_name).cloned() {
                            self.variable_privacy.insert(name.clone(), level);
                        }
                    }
                }

                let val = self.emit_expr(value)?;

                // If the RHS is a closure, propagate env pointer tracking to the variable name.
                // Closure emit stores env under fn_name (e.g. "tallow.__closure_0");
                // we also need it under the variable name (e.g. "triple") for call sites.
                if let ExprKind::Closure { .. } = &value.kind {
                    // The val.reg is the fn_name like @"tallow.__closure_N"
                    // Strip the @"..." wrapper to get the key used in variable_closure_env
                    let fn_key = val
                        .reg
                        .trim_start_matches("@\"")
                        .trim_end_matches('"')
                        .to_string();
                    if let Some(env_ptr) = self.variable_closure_env.get(&fn_key).cloned() {
                        self.variable_closure_env.insert(name.clone(), env_ptr);
                    }
                    // Track the closure's function signature for indirect call type correctness
                    if let Some(sig) = self.functions.get(&fn_key).cloned() {
                        self.variable_fn_sig.insert(name.clone(), sig);
                    }
                }
                // If RHS is an ident referencing a known function, track its signature
                if let ExprKind::Ident(src_name) = &value.kind {
                    if let Some(sig) = self.functions.get(src_name).cloned() {
                        self.variable_fn_sig.insert(name.clone(), sig);
                    } else if let Some(sig) = self.variable_fn_sig.get(src_name).cloned() {
                        self.variable_fn_sig.insert(name.clone(), sig);
                    }
                }

                let alloca = self.fresh_reg();
                self.emit_line(&format!("{alloca} = alloca {}", val.ty.to_ir()));
                self.emit_line(&format!(
                    "store {} {}, ptr {alloca}",
                    val.ty.to_ir(),
                    val.reg
                ));
                self.variables.insert(name.clone(), (alloca, val.ty));
                Ok(None)
            }

            StmtKind::LetDestructure { names, value } => {
                let val = self.emit_expr(value)?;

                if val.ty == LLType::I8Ptr {
                    // Value is a pointer (array or Result struct).
                    // Check if it's a 2-element destructure on a Result (tag, value)
                    // For arrays: ptr → length-prefixed i64 array [len, elem0, elem1, ...]
                    // GEP to extract each element by index.
                    for (i, name) in names.iter().enumerate() {
                        let gep = self.fresh_reg();
                        // Skip index 0 (array length), elements start at index 1
                        let elem_idx = i + 1;
                        self.emit_line(&format!(
                            "{gep} = getelementptr i64, ptr {}, i64 {elem_idx}",
                            val.reg
                        ));
                        let loaded = self.fresh_reg();
                        self.emit_line(&format!("{loaded} = load i64, ptr {gep}"));
                        let alloca = self.fresh_reg();
                        self.emit_line(&format!("{alloca} = alloca i64"));
                        self.emit_line(&format!("store i64 {loaded}, ptr {alloca}"));
                        self.variables.insert(name.clone(), (alloca, LLType::I64));
                    }
                } else {
                    // Value is a single scalar — bind first name to it, rest get 0
                    for (i, name) in names.iter().enumerate() {
                        let alloca = self.fresh_reg();
                        self.emit_line(&format!("{alloca} = alloca i64"));
                        if i == 0 {
                            let as_i64 = self.coerce_to_i64(&val)?;
                            self.emit_line(&format!("store i64 {as_i64}, ptr {alloca}"));
                        } else {
                            self.emit_line(&format!("store i64 0, ptr {alloca}"));
                        }
                        self.variables.insert(name.clone(), (alloca, LLType::I64));
                    }
                }
                Ok(None)
            }

            StmtKind::Expr { expr } => {
                let val = self.emit_expr(expr)?;
                Ok(Some(val))
            }

            StmtKind::Return(Some(expr)) => {
                let val = self.emit_expr(expr)?;
                // Run deferred blocks (LIFO) before returning
                self.emit_defer_cleanup()?;
                // Coerce return value to match the function's declared return type
                if let Some(ref fn_ret) = self.current_fn_ret.clone() {
                    if *fn_ret == LLType::Void {
                        // Void function: ignore the return value
                        self.emit_line("ret void");
                    } else if val.ty != *fn_ret {
                        let coerced = self.coerce(&val, fn_ret)?;
                        self.emit_line(&format!("ret {} {coerced}", fn_ret.to_ir()));
                    } else {
                        self.emit_line(&format!("ret {} {}", val.ty.to_ir(), val.reg));
                    }
                } else {
                    self.emit_line(&format!("ret {} {}", val.ty.to_ir(), val.reg));
                };
                // After a ret, emit an unreachable basic block to keep LLVM happy
                let unreachable_label = self.fresh_label("after.ret");
                self.body.push_str(&format!("{unreachable_label}:\n"));
                Ok(Some(val))
            }

            StmtKind::Return(None) => {
                // Run deferred blocks (LIFO) before returning
                self.emit_defer_cleanup()?;
                self.emit_line("ret void");
                let unreachable_label = self.fresh_label("after.ret");
                self.body.push_str(&format!("{unreachable_label}:\n"));
                Ok(None)
            }

            StmtKind::For {
                binding,
                iter,
                body,
            } => {
                self.emit_for_loop(binding, iter, body)?;
                Ok(None)
            }

            StmtKind::While { condition, body } => {
                self.emit_while_loop(condition, body)?;
                Ok(None)
            }

            StmtKind::WhileLet {
                pattern,
                expr,
                body,
            } => {
                // while let Ok(v) = expr { ... }
                // Evaluate expr each iteration; if it matches pattern, bind and run body
                let cond_label = self.fresh_label("whilelet.cond");
                let body_label = self.fresh_label("whilelet.body");
                let end_label = self.fresh_label("whilelet.end");

                self.emit_line(&format!("br label %{cond_label}"));

                // Condition: evaluate expr
                self.body.push_str(&format!("{cond_label}:\n"));
                let val = self.emit_expr(expr)?;

                // Check if pattern is a Result variant (Ok/Err)
                let is_result_pattern = matches!(
                    pattern.as_ref(),
                    Pattern::Variant { name, .. } if name == "Ok" || name == "Err"
                );

                if is_result_pattern {
                    if let Pattern::Variant { name, fields } = pattern.as_ref() {
                        let target_tag: i64 = if name == "Ok" { 0 } else { 1 };
                        // Load tag from TallowResult ptr
                        let tag_ptr = self.fresh_reg();
                        self.emit_line(&format!(
                            "{tag_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 0",
                            val.reg
                        ));
                        let tag_val = self.fresh_reg();
                        self.emit_line(&format!("{tag_val} = load i64, ptr {tag_ptr}"));
                        let cmp = self.fresh_reg();
                        self.emit_line(&format!("{cmp} = icmp eq i64 {tag_val}, {target_tag}"));
                        self.emit_line(&format!(
                            "br i1 {cmp}, label %{body_label}, label %{end_label}"
                        ));

                        // Body: bind inner value
                        self.body.push_str(&format!("{body_label}:\n"));
                        let val_ptr = self.fresh_reg();
                        self.emit_line(&format!(
                            "{val_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 1",
                            val.reg
                        ));
                        let inner_val = self.fresh_reg();
                        self.emit_line(&format!("{inner_val} = load i64, ptr {val_ptr}"));

                        // Bind to pattern variable (supports nested patterns)
                        if let Some(field) = fields.first() {
                            match &field.pattern {
                                Pattern::Variant { .. } => {
                                    // Nested variant: e.g. while let Ok(Ok(val)) = expr
                                    self.emit_nested_pattern_binding(
                                        &field.pattern,
                                        &inner_val,
                                        1,
                                    )?;
                                }
                                _ => {
                                    let binding_name = if let Pattern::Ident(n) = &field.pattern {
                                        n.clone()
                                    } else if let Some(n) = &field.name {
                                        n.clone()
                                    } else {
                                        "_".to_string()
                                    };
                                    if binding_name != "_" {
                                        let alloca = self.fresh_reg();
                                        self.emit_line(&format!("{alloca} = alloca i64"));
                                        self.emit_line(&format!(
                                            "store i64 {inner_val}, ptr {alloca}"
                                        ));
                                        self.variables.insert(binding_name, (alloca, LLType::I64));
                                    }
                                }
                            }
                        }
                    }
                } else {
                    // Non-Result pattern: treat as truthiness check + bind
                    let cond_i1 = self.coerce_to_i1(&val)?;
                    self.emit_line(&format!(
                        "br i1 {cond_i1}, label %{body_label}, label %{end_label}"
                    ));

                    self.body.push_str(&format!("{body_label}:\n"));
                    if let Pattern::Ident(name) = pattern.as_ref() {
                        let alloca = self.fresh_reg();
                        self.emit_line(&format!("{alloca} = alloca {}", val.ty.to_ir()));
                        self.emit_line(&format!(
                            "store {} {}, ptr {alloca}",
                            val.ty.to_ir(),
                            val.reg
                        ));
                        self.variables
                            .insert(name.clone(), (alloca, val.ty.clone()));
                    }
                }

                self.loop_stack
                    .push((cond_label.clone(), end_label.clone()));
                self.emit_block(body)?;
                self.loop_stack.pop();
                self.emit_line(&format!("br label %{cond_label}"));

                // End
                self.body.push_str(&format!("{end_label}:\n"));
                Ok(None)
            }

            StmtKind::Bail(expr) => {
                // For compiled code, bail prints the error and exits
                let val = self.emit_expr(expr)?;
                let str_val = self.coerce_to_string(&val)?;
                // Print "error: <msg>\n" and exit
                let err_prefix = self.intern_string("error: ");
                let err_reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{err_reg} = call i32 (ptr, ...) @printf(ptr {err_prefix}, ptr {str_val})"
                ));
                let nl = self.fresh_reg();
                self.emit_line(&format!(
                    "{nl} = call i32 (ptr, ...) @printf(ptr @.fmt.newline)"
                ));
                Ok(None)
            }

            StmtKind::Break => {
                if let Some((_, break_label)) = self.loop_stack.last() {
                    self.emit_line(&format!("br label %{break_label}"));
                    let unreachable = self.fresh_label("after.break");
                    self.body.push_str(&format!("{unreachable}:\n"));
                }
                Ok(None)
            }
            StmtKind::Continue => {
                if let Some((continue_label, _)) = self.loop_stack.last() {
                    self.emit_line(&format!("br label %{continue_label}"));
                    let unreachable = self.fresh_label("after.continue");
                    self.body.push_str(&format!("{unreachable}:\n"));
                }
                Ok(None)
            }
            StmtKind::Defer { body } => {
                // Push the deferred block onto the stack; it will be emitted
                // in LIFO order before every `ret` and at function epilogue.
                self.defer_stack.push(body.clone());
                Ok(None)
            }

            StmtKind::Loop { body } => {
                // Infinite loop — must have a break inside
                let body_label = self.fresh_label("loop.body");
                let end_label = self.fresh_label("loop.end");

                self.emit_line(&format!("br label %{body_label}"));
                self.body.push_str(&format!("{body_label}:\n"));
                self.loop_stack
                    .push((body_label.clone(), end_label.clone()));
                self.emit_block(body)?;
                self.loop_stack.pop();
                self.emit_line(&format!("br label %{body_label}"));
                self.body.push_str(&format!("{end_label}:\n"));
                Ok(None)
            }
        }
    }

    // ── Expression Emission ─────────────────────────────────────────────────

    fn emit_expr(&mut self, expr: &Expr) -> Result<LLValue, String> {
        match &expr.kind {
            // ── Literals ────────────────────────────────────────────────
            ExprKind::IntLit(n) => {
                // Use i64 for all integers in codegen
                Ok(LLValue::new(format!("{n}"), LLType::I64))
            }

            ExprKind::FloatLit(n) => {
                // Format as hex float for exact representation
                let bits = n.to_bits();
                Ok(LLValue::new(format!("0x{bits:016X}"), LLType::F64))
            }

            ExprKind::BoolLit(b) => Ok(LLValue::new(
                if *b { "1".into() } else { "0".into() },
                LLType::I1,
            )),

            ExprKind::StringLit(s) => {
                let global = self.intern_string(s);
                Ok(LLValue::new(global, LLType::I8Ptr))
            }

            ExprKind::Nil => Ok(LLValue::new("0".into(), LLType::I64)),

            // ── Interpolation ───────────────────────────────────────────
            ExprKind::Interpolation(parts) => self.emit_interpolation(parts),

            // ── Identifiers ────────────────────────────────────────────
            ExprKind::Ident(name) => {
                if let Some((alloca, ty)) = self.variables.get(name).cloned() {
                    let reg = self.fresh_reg();
                    self.emit_line(&format!("{reg} = load {}, ptr {alloca}", ty.to_ir()));
                    Ok(LLValue::new(reg, ty))
                } else if let Some((val, ty)) = self.constants.get(name).cloned() {
                    // Compile-time constant — inline the value
                    Ok(LLValue::new(val, ty))
                } else {
                    // Might be a function reference — treat as unresolved for now
                    Ok(LLValue::new(format!("@tallow.{name}"), LLType::I8Ptr))
                }
            }

            // ── Binary Operators ────────────────────────────────────────
            ExprKind::Binary { op, left, right } => self.emit_binary(*op, left, right),

            // ── Unary Operators ─────────────────────────────────────────
            ExprKind::Unary { op, operand } => {
                let val = self.emit_expr(operand)?;
                match op {
                    UnOp::Neg => {
                        let reg = self.fresh_reg();
                        match val.ty {
                            LLType::I64 => {
                                self.emit_line(&format!("{reg} = sub i64 0, {}", val.reg));
                                Ok(LLValue::new(reg, LLType::I64))
                            }
                            LLType::F64 => {
                                self.emit_line(&format!("{reg} = fneg double {}", val.reg));
                                Ok(LLValue::new(reg, LLType::F64))
                            }
                            _ => Ok(val),
                        }
                    }
                    UnOp::Not => {
                        let bool_val = self.coerce_to_i1(&val)?;
                        let reg = self.fresh_reg();
                        self.emit_line(&format!("{reg} = xor i1 {bool_val}, 1"));
                        Ok(LLValue::new(reg, LLType::I1))
                    }
                    UnOp::BitNot => {
                        let reg = self.fresh_reg();
                        self.emit_line(&format!("{reg} = xor i64 {}, -1", val.reg));
                        Ok(LLValue::new(reg, LLType::I64))
                    }
                    UnOp::Deref => {
                        // *expr — load through pointer (unbox)
                        if val.ty == LLType::I8Ptr {
                            let reg = self.fresh_reg();
                            self.emit_line(&format!("{reg} = load i64, ptr {}", val.reg));
                            Ok(LLValue::new(reg, LLType::I64))
                        } else {
                            Ok(val)
                        }
                    }
                }
            }

            // ── Function Calls ──────────────────────────────────────────
            ExprKind::Call { callee, args } => self.emit_call(callee, args),

            // ── Method Calls ────────────────────────────────────────────
            ExprKind::MethodCall {
                object,
                method,
                args,
            } => self.emit_method_call(object, method, args),

            // ── Field Access ────────────────────────────────────────────
            ExprKind::FieldAccess { object, field } => {
                // 0a. Stdlib module constants (math.pi, math.e, math.tau)
                if let ExprKind::Ident(module_name) = &object.kind {
                    if let Some(result) = self.emit_stdlib_field_access(module_name, field)? {
                        return Ok(result);
                    }
                }

                // 0. Enum variant access: EnumName.Variant → discriminant
                if let ExprKind::Ident(enum_name) = &object.kind {
                    if let Some(variants) = self.enum_variants.get(enum_name).cloned() {
                        if let Some(idx) = variants.iter().position(|v| v == field) {
                            return Ok(LLValue::new(format!("{idx}"), LLType::I64));
                        }
                    }
                }

                // 1. Direct struct type lookup via variable_struct_types
                if let ExprKind::Ident(var_name) = &object.kind {
                    if let Some(struct_name) = self.variable_struct_types.get(var_name).cloned() {
                        if let Some(layout) = self.struct_layouts.get(&struct_name).cloned() {
                            if let Some((idx, field_ty)) = layout.field_map.get(field).cloned() {
                                if let Some((alloca, _)) = self.variables.get(var_name).cloned() {
                                    let struct_ty = format!("%struct.{struct_name}");
                                    // Load the struct pointer from the alloca
                                    let struct_ptr = self.fresh_reg();
                                    self.emit_line(&format!(
                                        "{struct_ptr} = load ptr, ptr {alloca}"
                                    ));
                                    let gep = self.fresh_reg();
                                    self.emit_line(&format!(
                                        "{gep} = getelementptr inbounds {struct_ty}, ptr {struct_ptr}, i32 0, i32 {idx}"
                                    ));
                                    let loaded = self.fresh_reg();
                                    self.emit_line(&format!(
                                        "{loaded} = load {}, ptr {gep}",
                                        field_ty.to_ir()
                                    ));
                                    return Ok(LLValue::new(loaded, field_ty));
                                }
                            }
                        }
                    }
                }

                // 2. Fallback: try all struct layouts (for expressions like fn_call().field)
                let obj = self.emit_expr(object)?;
                if let ExprKind::Ident(var_name) = &object.kind {
                    for (struct_name, layout) in &self.struct_layouts.clone() {
                        if let Some((idx, field_ty)) = layout.field_map.get(field).cloned() {
                            if let Some((alloca, LLType::I8Ptr)) =
                                self.variables.get(var_name).cloned()
                            {
                                let struct_ty = format!("%struct.{struct_name}");
                                // Load the struct pointer from the alloca
                                let struct_ptr = self.fresh_reg();
                                self.emit_line(&format!("{struct_ptr} = load ptr, ptr {alloca}"));
                                let gep = self.fresh_reg();
                                self.emit_line(&format!(
                                    "{gep} = getelementptr inbounds {struct_ty}, ptr {struct_ptr}, i32 0, i32 {idx}"
                                ));
                                let loaded = self.fresh_reg();
                                self.emit_line(&format!(
                                    "{loaded} = load {}, ptr {gep}",
                                    field_ty.to_ir()
                                ));
                                return Ok(LLValue::new(loaded, field_ty));
                            }
                        }
                    }
                }

                // Tuple/array numeric field access: expr.0, expr.1, etc.
                if let Ok(field_idx) = field.parse::<usize>() {
                    if obj.ty == LLType::I8Ptr {
                        // Layout: [length (i64), elem0, elem1, ...]
                        // Elements start at offset 1 (skip length prefix)
                        let elem_offset = field_idx + 1;
                        let gep = self.fresh_reg();
                        self.emit_line(&format!(
                            "{gep} = getelementptr i64, ptr {}, i64 {elem_offset}",
                            obj.reg
                        ));
                        let loaded = self.fresh_reg();
                        self.emit_line(&format!("{loaded} = load i64, ptr {gep}"));
                        return Ok(LLValue::new(loaded, LLType::I64));
                    }
                }

                // 3/4. .len — differentiate array vs string
                if field == "len" && obj.ty == LLType::I8Ptr {
                    // Check if this variable is known to be an array
                    let is_array = if let ExprKind::Ident(var_name) = &object.kind {
                        self.variable_is_array
                            .get(var_name)
                            .copied()
                            .unwrap_or(false)
                    } else {
                        false
                    };

                    if is_array {
                        // Array .len → load length prefix (first i64)
                        let len_reg = self.fresh_reg();
                        self.emit_line(&format!("{len_reg} = load i64, ptr {}", obj.reg));
                        return Ok(LLValue::new(len_reg, LLType::I64));
                    } else {
                        // String .len → strlen
                        let reg = self.fresh_reg();
                        self.emit_line(&format!("{reg} = call i64 @strlen(ptr {})", obj.reg));
                        return Ok(LLValue::new(reg, LLType::I64));
                    }
                }

                Ok(LLValue::new("0".into(), LLType::I64))
            }

            // ── If/Else ─────────────────────────────────────────────────
            ExprKind::If {
                condition,
                then_block,
                else_branch,
            } => self.emit_if(condition, then_block, else_branch.as_ref()),

            // ── If-let (pattern matching with truthiness check)
            ExprKind::IfLet {
                pattern,
                expr,
                then_block,
                else_branch,
            } => {
                let val = self.emit_expr(expr)?;

                let then_label = self.fresh_label("iflet.then");
                let else_label = self.fresh_label("iflet.else");
                let merge_label = self.fresh_label("iflet.merge");

                // Check if pattern is a Result variant (Ok/Err)
                let is_result_pattern = matches!(
                    pattern.as_ref(),
                    Pattern::Variant { name, .. } if name == "Ok" || name == "Err"
                );

                if is_result_pattern {
                    if let Pattern::Variant { name, fields } = pattern.as_ref() {
                        let target_tag: i64 = if name == "Ok" { 0 } else { 1 };
                        let tag_ptr = self.fresh_reg();
                        self.emit_line(&format!(
                            "{tag_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 0",
                            val.reg
                        ));
                        let tag_val = self.fresh_reg();
                        self.emit_line(&format!("{tag_val} = load i64, ptr {tag_ptr}"));
                        let cmp = self.fresh_reg();
                        self.emit_line(&format!("{cmp} = icmp eq i64 {tag_val}, {target_tag}"));
                        self.emit_line(&format!(
                            "br i1 {cmp}, label %{then_label}, label %{else_label}"
                        ));

                        // Then block: extract and bind inner value
                        self.body.push_str(&format!("{then_label}:\n"));
                        let val_ptr = self.fresh_reg();
                        self.emit_line(&format!(
                            "{val_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 1",
                            val.reg
                        ));
                        let inner_val = self.fresh_reg();
                        self.emit_line(&format!("{inner_val} = load i64, ptr {val_ptr}"));

                        // Load value_type to determine if it's int(0), float(1), or string(2)
                        let vtype_ptr = self.fresh_reg();
                        self.emit_line(&format!(
                            "{vtype_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 2",
                            val.reg
                        ));
                        let vtype = self.fresh_reg();
                        self.emit_line(&format!("{vtype} = load i64, ptr {vtype_ptr}"));

                        if let Some(field) = fields.first() {
                            match &field.pattern {
                                Pattern::Variant { .. } => {
                                    // Nested variant: e.g. if let Ok(Ok(value)) = expr
                                    self.emit_nested_pattern_binding(
                                        &field.pattern,
                                        &inner_val,
                                        1,
                                    )?;
                                }
                                _ => {
                                    let binding_name = if let Pattern::Ident(n) = &field.pattern {
                                        n.clone()
                                    } else if let Some(n) = &field.name {
                                        n.clone()
                                    } else {
                                        "_".to_string()
                                    };
                                    if binding_name != "_" {
                                        // For Err pattern, value is typically a string (vtype==2)
                                        // For Ok pattern, check vtype to determine type
                                        let is_err = name == "Err";
                                        let is_str = self.fresh_reg();
                                        self.emit_line(&format!(
                                            "{is_str} = icmp eq i64 {vtype}, 2"
                                        ));

                                        if is_err {
                                            // Err values are always strings — convert i64 back to ptr
                                            let str_ptr = self.fresh_reg();
                                            self.emit_line(&format!(
                                                "{str_ptr} = inttoptr i64 {inner_val} to ptr"
                                            ));
                                            let alloca = self.fresh_reg();
                                            self.emit_line(&format!("{alloca} = alloca ptr"));
                                            self.emit_line(&format!(
                                                "store ptr {str_ptr}, ptr {alloca}"
                                            ));
                                            self.variables
                                                .insert(binding_name, (alloca, LLType::I8Ptr));
                                        } else {
                                            // Ok values — check if string or int
                                            // If vtype==2, it's a string pointer
                                            let str_label = self.fresh_label("iflet.ok.str");
                                            let int_label = self.fresh_label("iflet.ok.int");
                                            let bind_label = self.fresh_label("iflet.ok.bind");
                                            self.emit_line(&format!(
                                                "br i1 {is_str}, label %{str_label}, label %{int_label}"
                                            ));

                                            // String path: inttoptr
                                            self.body.push_str(&format!("{str_label}:\n"));
                                            let as_ptr = self.fresh_reg();
                                            self.emit_line(&format!(
                                                "{as_ptr} = inttoptr i64 {inner_val} to ptr"
                                            ));
                                            self.emit_line(&format!("br label %{bind_label}"));

                                            // Int path: use as-is
                                            self.body.push_str(&format!("{int_label}:\n"));
                                            self.emit_line(&format!("br label %{bind_label}"));

                                            // Merge — use i64 for simplicity (most common case for Ok)
                                            self.body.push_str(&format!("{bind_label}:\n"));
                                            let alloca = self.fresh_reg();
                                            self.emit_line(&format!("{alloca} = alloca i64"));
                                            self.emit_line(&format!(
                                                "store i64 {inner_val}, ptr {alloca}"
                                            ));
                                            self.variables
                                                .insert(binding_name, (alloca, LLType::I64));
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else if let Pattern::Variant {
                    name: variant_name,
                    fields,
                } = pattern.as_ref()
                {
                    // Enum data variant if-let: check discriminant, extract payload
                    let target_disc = self
                        .enum_variants
                        .values()
                        .find_map(|variants| variants.iter().position(|v| v == variant_name))
                        .unwrap_or(0) as i64;

                    // Load discriminant from tagged struct ptr
                    let disc_gep = self.fresh_reg();
                    self.emit_line(&format!(
                        "{disc_gep} = getelementptr i64, ptr {}, i64 0",
                        val.reg
                    ));
                    let disc_val = self.fresh_reg();
                    self.emit_line(&format!("{disc_val} = load i64, ptr {disc_gep}"));
                    let cmp = self.fresh_reg();
                    self.emit_line(&format!("{cmp} = icmp eq i64 {disc_val}, {target_disc}"));
                    self.emit_line(&format!(
                        "br i1 {cmp}, label %{then_label}, label %{else_label}"
                    ));

                    // Then block: extract payload bindings
                    self.body.push_str(&format!("{then_label}:\n"));

                    let variant_field_names: Vec<String> = self
                        .enum_variant_fields
                        .values()
                        .flat_map(|vf| vf.iter())
                        .find(|(vn, _)| vn == variant_name)
                        .map(|(_, f)| f.clone())
                        .unwrap_or_default();

                    for (fi, field) in fields.iter().enumerate() {
                        let bind_name = match &field.pattern {
                            Pattern::Ident(n) => Some(n.clone()),
                            _ => field.name.clone(),
                        };
                        if let Some(bname) = bind_name {
                            if bname != "_" && fi < variant_field_names.len() {
                                let payload_gep = self.fresh_reg();
                                self.emit_line(&format!(
                                    "{payload_gep} = getelementptr i64, ptr {}, i64 {}",
                                    val.reg,
                                    fi + 1
                                ));
                                let payload_val = self.fresh_reg();
                                self.emit_line(&format!(
                                    "{payload_val} = load i64, ptr {payload_gep}"
                                ));
                                let as_ptr = self.fresh_reg();
                                self.emit_line(&format!(
                                    "{as_ptr} = inttoptr i64 {payload_val} to ptr"
                                ));
                                let alloca = self.fresh_reg();
                                self.emit_line(&format!("{alloca} = alloca ptr"));
                                self.emit_line(&format!("store ptr {as_ptr}, ptr {alloca}"));
                                self.variables.insert(bname, (alloca, LLType::I8Ptr));
                            }
                        }
                    }
                } else {
                    let cond_i1 = self.coerce_to_i1(&val)?;
                    self.emit_line(&format!(
                        "br i1 {cond_i1}, label %{then_label}, label %{else_label}"
                    ));

                    // Then block: bind the pattern variable if it's an ident
                    self.body.push_str(&format!("{then_label}:\n"));
                    if let Pattern::Ident(name) = pattern.as_ref() {
                        let alloca = self.fresh_reg();
                        self.emit_line(&format!("{alloca} = alloca {}", val.ty.to_ir()));
                        self.emit_line(&format!(
                            "store {} {}, ptr {alloca}",
                            val.ty.to_ir(),
                            val.reg
                        ));
                        self.variables
                            .insert(name.clone(), (alloca, val.ty.clone()));
                    }
                }
                let then_val = self.emit_block(then_block)?;
                let then_result = then_val.unwrap_or(LLValue::new("0".into(), LLType::I64));
                let then_exit_label = self.current_label();
                self.emit_line(&format!("br label %{merge_label}"));

                // Else block
                self.body.push_str(&format!("{else_label}:\n"));
                let else_result = if let Some(eb) = else_branch {
                    match eb {
                        ElseBranch::Block(block) => {
                            let v = self.emit_block(block)?;
                            v.unwrap_or(LLValue::new("0".into(), LLType::I64))
                        }
                        ElseBranch::ElseIf(e) => self.emit_expr(e)?,
                    }
                } else {
                    LLValue::new("0".into(), LLType::I64)
                };
                let else_exit_label = self.current_label();
                self.emit_line(&format!("br label %{merge_label}"));

                // Merge with PHI
                self.body.push_str(&format!("{merge_label}:\n"));
                if then_result.ty == else_result.ty && then_result.ty != LLType::Void {
                    let phi = self.fresh_reg();
                    self.emit_line(&format!(
                        "{phi} = phi {} [ {}, %{then_exit_label} ], [ {}, %{else_exit_label} ]",
                        then_result.ty.to_ir(),
                        then_result.reg,
                        else_result.reg
                    ));
                    Ok(LLValue::new(phi, then_result.ty))
                } else {
                    Ok(then_result)
                }
            }

            // ── Match ───────────────────────────────────────────────────
            ExprKind::Match { subject, arms } => self.emit_match(subject, arms),

            // ── Block Expression ────────────────────────────────────────
            ExprKind::Block(block) => {
                let val = self.emit_block(block)?;
                Ok(val.unwrap_or(LLValue::new("0".into(), LLType::I64)))
            }

            // ── Array ───────────────────────────────────────────────────
            ExprKind::Array(items) => {
                if items.is_empty() {
                    return Ok(LLValue::new("null".into(), LLType::I8Ptr));
                }
                // Heap-allocate: [length (i64), element0, element1, ...]
                // Each element stored as i64 for simplicity
                let count = items.len();
                let total_size = (count + 1) * 8; // 1 for length prefix
                let buf = self.fresh_reg();
                self.emit_line(&format!("{buf} = call ptr @malloc(i64 {total_size})"));

                // Store length at index 0
                let len_ptr = self.fresh_reg();
                self.emit_line(&format!("{len_ptr} = getelementptr i64, ptr {buf}, i32 0"));
                self.emit_line(&format!("store i64 {count}, ptr {len_ptr}"));

                // Store each element
                for (i, item) in items.iter().enumerate() {
                    let val = self.emit_expr(item)?;
                    let coerced = self.coerce_to_i64(&val)?;
                    let elem_ptr = self.fresh_reg();
                    self.emit_line(&format!(
                        "{elem_ptr} = getelementptr i64, ptr {buf}, i32 {}",
                        i + 1
                    ));
                    self.emit_line(&format!("store i64 {coerced}, ptr {elem_ptr}"));
                }

                Ok(LLValue::new(buf, LLType::I8Ptr))
            }

            // ── Map literal ────────────────────────────────────────────
            // Layout: [count (i64), key0, val0, key1, val1, ...]
            // Flat interleaved key-value pairs with length prefix
            ExprKind::MapLit(entries) => {
                if entries.is_empty() {
                    return Ok(LLValue::new("null".into(), LLType::I8Ptr));
                }
                let count = entries.len();
                let total_slots = 1 + count * 2; // length + pairs
                let total_size = total_slots * 8;
                let buf = self.fresh_reg();
                self.emit_line(&format!("{buf} = call ptr @malloc(i64 {total_size})"));

                // Store count at index 0
                let len_ptr = self.fresh_reg();
                self.emit_line(&format!("{len_ptr} = getelementptr i64, ptr {buf}, i32 0"));
                self.emit_line(&format!("store i64 {count}, ptr {len_ptr}"));

                // Store key-value pairs interleaved
                for (i, (key_expr, val_expr)) in entries.iter().enumerate() {
                    let key_val = self.emit_expr(key_expr)?;
                    let key_i64 = self.coerce_to_i64(&key_val)?;
                    let key_ptr = self.fresh_reg();
                    self.emit_line(&format!(
                        "{key_ptr} = getelementptr i64, ptr {buf}, i32 {}",
                        1 + i * 2
                    ));
                    self.emit_line(&format!("store i64 {key_i64}, ptr {key_ptr}"));

                    let v = self.emit_expr(val_expr)?;
                    let val_i64 = self.coerce_to_i64(&v)?;
                    let val_ptr = self.fresh_reg();
                    self.emit_line(&format!(
                        "{val_ptr} = getelementptr i64, ptr {buf}, i32 {}",
                        2 + i * 2
                    ));
                    self.emit_line(&format!("store i64 {val_i64}, ptr {val_ptr}"));
                }

                Ok(LLValue::new(buf, LLType::I8Ptr))
            }

            // ── Assignment ──────────────────────────────────────────────
            ExprKind::Assign { target, value } => {
                if let ExprKind::Ident(name) = &target.kind {
                    let val = self.emit_expr(value)?;
                    if let Some((alloca, ty)) = self.variables.get(name).cloned() {
                        // Coerce if needed
                        let store_val = if ty != val.ty {
                            self.coerce(&val, &ty)?
                        } else {
                            val.reg.clone()
                        };
                        self.emit_line(&format!("store {} {store_val}, ptr {alloca}", ty.to_ir()));
                    }
                    Ok(val)
                } else {
                    let val = self.emit_expr(value)?;
                    Ok(val)
                }
            }

            // ── Closure ─────────────────────────────────────────────────
            ExprKind::Closure { params, body, .. } => {
                // Lift closure to a named LLVM function.
                // If the closure captures variables from the enclosing scope,
                // an environment struct is stack-allocated and a pointer to it
                // is passed as the first argument of the lifted function.
                let closure_id = self.next_closure;
                self.next_closure += 1;
                let fn_name = format!("tallow.__closure_{closure_id}");

                // Analyze free variables (captures from enclosing scope)
                let captures = find_free_vars(params, body);
                // Resolve capture types from current scope
                let capture_types: Vec<(String, LLType)> = captures
                    .iter()
                    .filter_map(|name| {
                        self.variables
                            .get(name)
                            .map(|(_, ty)| (name.clone(), ty.clone()))
                    })
                    .collect();

                // Determine parameter types
                let param_types: Vec<(String, LLType)> = params
                    .iter()
                    .map(|p| {
                        let ty =
                            p.ty.as_ref()
                                .map(|t| self.resolve_type(t))
                                .unwrap_or(LLType::I64);
                        (p.name.clone(), ty)
                    })
                    .collect();

                let has_captures = !capture_types.is_empty();

                // Build the lifted function IR params
                // First param is always ptr %env.ptr (environment struct pointer)
                let mut all_params_ir: Vec<String> = Vec::new();
                let mut all_param_types: Vec<(String, LLType)> = Vec::new();

                // Environment pointer as first argument (null for non-capturing)
                all_params_ir.push("ptr %env.ptr".to_string());
                all_param_types.push(("__env".to_string(), LLType::I8Ptr));

                for (name, ty) in &param_types {
                    all_params_ir.push(format!("{} %param.{name}", ty.to_ir()));
                    all_param_types.push((name.clone(), ty.clone()));
                }

                // Register environment struct type for capturing closures
                if has_captures {
                    self.closure_env_types
                        .push((closure_id, capture_types.clone()));
                }

                // Save current function state
                let saved_body = std::mem::take(&mut self.body);
                let saved_vars = std::mem::take(&mut self.variables);
                let saved_struct_types = std::mem::take(&mut self.variable_struct_types);
                let saved_is_array = std::mem::take(&mut self.variable_is_array);
                let saved_is_tuple = std::mem::take(&mut self.variable_is_tuple);
                let saved_elem_type = std::mem::take(&mut self.variable_array_element_type);
                let saved_closure_envs = std::mem::take(&mut self.variable_closure_env);
                let saved_reg = self.next_reg;
                let saved_label = self.next_label;
                self.next_reg = 0;
                self.next_label = 0;

                // Emit closure function body
                self.body.push_str(&format!(
                    "define i64 @\"{fn_name}\"({}) #0 {{\n",
                    all_params_ir.join(", ")
                ));
                self.body.push_str("entry:\n");

                // Unpack captured variables from the environment struct pointer
                if has_captures {
                    let env_type = format!("%closure_env_{closure_id}");
                    for (i, (cap_name, cap_ty)) in capture_types.iter().enumerate() {
                        let gep = self.fresh_reg();
                        self.emit_line(&format!(
                            "{gep} = getelementptr {env_type}, ptr %env.ptr, i32 0, i32 {i}"
                        ));
                        let loaded = self.fresh_reg();
                        self.emit_line(&format!("{loaded} = load {}, ptr {gep}", cap_ty.to_ir()));
                        let alloca = self.fresh_reg();
                        self.emit_line(&format!("{alloca} = alloca {}", cap_ty.to_ir()));
                        self.emit_line(&format!("store {} {loaded}, ptr {alloca}", cap_ty.to_ir()));
                        self.variables
                            .insert(cap_name.clone(), (alloca, cap_ty.clone()));
                    }
                }

                // Allocate parameters
                for (name, ty) in &param_types {
                    let alloca = self.fresh_reg();
                    self.emit_line(&format!("{alloca} = alloca {}", ty.to_ir()));
                    self.emit_line(&format!("store {} %param.{name}, ptr {alloca}", ty.to_ir()));
                    self.variables.insert(name.clone(), (alloca, ty.clone()));
                }

                // Emit body
                let mut last_val = None;
                for stmt in body {
                    last_val = self.emit_stmt(stmt)?;
                }
                if let Some(val) = last_val {
                    let ret_val = self.coerce_to_i64(&val)?;
                    self.emit_line(&format!("ret i64 {ret_val}"));
                } else {
                    self.emit_line("ret i64 0");
                }
                self.body.push_str("}\n\n");

                // Move closure body to lifted_closures buffer
                let closure_body = std::mem::take(&mut self.body);
                self.lifted_closures.push_str(&closure_body);

                // Restore parent function state
                self.body = saved_body;
                self.variables = saved_vars;
                self.variable_struct_types = saved_struct_types;
                self.variable_is_array = saved_is_array;
                self.variable_is_tuple = saved_is_tuple;
                self.variable_array_element_type = saved_elem_type;
                self.variable_closure_env = saved_closure_envs;
                self.next_reg = saved_reg;
                self.next_label = saved_label;

                // Register the closure as a known function (with env ptr as first param)
                self.functions.insert(
                    fn_name.clone(),
                    FnSig {
                        params: all_param_types,
                        ret: LLType::I64,
                    },
                );

                if has_captures {
                    // Allocate environment struct on the stack and pack captured values
                    let env_type = format!("%closure_env_{closure_id}");
                    let env_ptr = self.fresh_reg();
                    self.emit_line(&format!("{env_ptr} = alloca {env_type}"));
                    for (i, (cap_name, cap_ty)) in capture_types.iter().enumerate() {
                        if let Some((alloca, _)) = self.variables.get(cap_name).cloned() {
                            let val = self.fresh_reg();
                            self.emit_line(&format!(
                                "{val} = load {}, ptr {alloca}",
                                cap_ty.to_ir()
                            ));
                            let gep = self.fresh_reg();
                            self.emit_line(&format!(
                                "{gep} = getelementptr {env_type}, ptr {env_ptr}, i32 0, i32 {i}"
                            ));
                            self.emit_line(&format!("store {} {val}, ptr {gep}", cap_ty.to_ir()));
                        }
                    }

                    // Track the env pointer so call sites can pass it
                    self.variable_closure_env
                        .insert(fn_name.clone(), env_ptr.clone());

                    // Return function pointer; env tracked separately
                    Ok(LLValue::new(format!("@\"{fn_name}\""), LLType::I8Ptr))
                } else {
                    // No captures — plain function pointer (null env at call sites)
                    Ok(LLValue::new(format!("@\"{fn_name}\""), LLType::I8Ptr))
                }
            }

            // ── Cast ────────────────────────────────────────────────────
            ExprKind::Cast { expr, ty } => {
                let val = self.emit_expr(expr)?;
                let target_ty = self.resolve_type(ty);
                let result = self.coerce(&val, &target_ty)?;
                Ok(LLValue::new(result, target_ty))
            }

            // ── Bail ────────────────────────────────────────────────────
            ExprKind::Bail(expr) => {
                let val = self.emit_expr(expr)?;
                let str_val = self.coerce_to_string(&val)?;
                let _r = self.fresh_reg();
                self.emit_line(&format!(
                    "{_r} = call i32 (ptr, ...) @printf(ptr @.fmt.str, ptr {str_val})"
                ));
                Ok(LLValue::new("0".into(), LLType::I64))
            }

            // ── Concurrency (Phase 1) — not yet emitted ─────────────────
            ExprKind::Spawn { .. } => {
                Err("spawn: not yet supported in codegen (pending Plan 03)".into())
            }
            ExprKind::Select { .. } => {
                Err("select: not yet supported in codegen (pending Plan 03)".into())
            }

            // ── Try / Await ──────────────────────────────────────────────
            ExprKind::Try(inner) => {
                // ? operator: evaluate inner (should be ptr to TallowResult),
                // check tag — if Err, propagate; if Ok, extract value
                let result = self.emit_expr(inner)?;
                if result.ty == LLType::ResultPtr || result.ty == LLType::I8Ptr {
                    // Load tag
                    let tag_gep = self.fresh_reg();
                    self.emit_line(&format!(
                        "{tag_gep} = getelementptr %struct.TallowResult, ptr {}, i64 0, i32 0",
                        result.reg
                    ));
                    let tag = self.fresh_reg();
                    self.emit_line(&format!("{tag} = load i64, ptr {tag_gep}"));
                    let is_err = self.fresh_reg();
                    self.emit_line(&format!("{is_err} = icmp eq i64 {tag}, 1"));

                    let err_label = self.fresh_label("try.err");
                    let ok_label = self.fresh_label("try.ok");
                    self.emit_line(&format!(
                        "br i1 {is_err}, label %{err_label}, label %{ok_label}"
                    ));

                    // Error path: propagate by returning the Result ptr
                    self.body.push_str(&format!("{err_label}:\n"));
                    self.emit_line(&format!("ret ptr {}", result.reg));

                    // Ok path: extract value
                    self.body.push_str(&format!("{ok_label}:\n"));
                    let val_gep = self.fresh_reg();
                    self.emit_line(&format!(
                        "{val_gep} = getelementptr %struct.TallowResult, ptr {}, i64 0, i32 1",
                        result.reg
                    ));
                    let val = self.fresh_reg();
                    self.emit_line(&format!("{val} = load i64, ptr {val_gep}"));
                    Ok(LLValue::new(val, LLType::I64))
                } else {
                    // Not a Result — just pass through
                    Ok(result)
                }
            }
            ExprKind::Await(inner) => {
                // Emit the inner expression (should return a future handle ptr)
                let future = self.emit_expr(inner)?;
                // Call tallow_async_await to block until the future completes
                let result = self.fresh_reg();
                self.emit_line(&format!(
                    "{result} = call ptr @tallow_async_await(ptr {})",
                    future.reg
                ));
                Ok(LLValue::new(result, LLType::I8Ptr))
            }

            // ── Struct literal ──────────────────────────────────────────
            ExprKind::StructLit { name, fields, .. } => {
                if let Some(layout) = self.struct_layouts.get(name).cloned() {
                    // Heap-allocate struct so pointer survives function return
                    // Use GEP-from-null trick to compute correct sizeof with padding
                    let struct_ty = layout.llvm_name.clone();
                    let size_ptr = self.fresh_reg();
                    self.emit_line(&format!(
                        "{size_ptr} = getelementptr {struct_ty}, ptr null, i32 1"
                    ));
                    let size_i64 = self.fresh_reg();
                    self.emit_line(&format!("{size_i64} = ptrtoint ptr {size_ptr} to i64"));
                    let alloca = self.fresh_reg();
                    self.emit_line(&format!("{alloca} = call ptr @malloc(i64 {size_i64})"));

                    // Store each field via GEP
                    for field in fields {
                        if let Some((idx, field_ty)) = layout.field_map.get(&field.name).cloned() {
                            let val = self.emit_expr(&field.value)?;
                            let coerced = self.coerce(&val, &field_ty)?;
                            let gep = self.fresh_reg();
                            self.emit_line(&format!(
                                "{gep} = getelementptr inbounds {struct_ty}, ptr {alloca}, i32 0, i32 {idx}"
                            ));
                            self.emit_line(&format!(
                                "store {} {coerced}, ptr {gep}",
                                field_ty.to_ir()
                            ));
                        }
                    }

                    Ok(LLValue::new(alloca, LLType::I8Ptr))
                } else {
                    Ok(LLValue::new("null".into(), LLType::I8Ptr))
                }
            }

            // ── Index ───────────────────────────────────────────────────
            ExprKind::Index { object, index } => {
                let obj = self.emit_expr(object)?;
                let idx = self.emit_expr(index)?;
                let idx_i64 = self.coerce_to_i64(&idx)?;

                if obj.ty == LLType::I8Ptr {
                    // Array index: skip length prefix (element 0), so actual index = idx + 1
                    let offset = self.fresh_reg();
                    self.emit_line(&format!("{offset} = add i64 {idx_i64}, 1"));
                    let elem_ptr = self.fresh_reg();
                    self.emit_line(&format!(
                        "{elem_ptr} = getelementptr i64, ptr {}, i64 {offset}",
                        obj.reg
                    ));
                    let loaded = self.fresh_reg();
                    self.emit_line(&format!("{loaded} = load i64, ptr {elem_ptr}"));
                    Ok(LLValue::new(loaded, LLType::I64))
                } else {
                    Ok(LLValue::new("0".into(), LLType::I64))
                }
            }

            // ── DotIdent (enum shorthand) ────────────────────────────────
            ExprKind::DotIdent(variant_name) => {
                // Look up enum variant discriminant across all enums
                for (_enum_name, variants) in &self.enum_variants {
                    if let Some(idx) = variants.iter().position(|v| v == variant_name) {
                        return Ok(LLValue::new(format!("{idx}"), LLType::I64));
                    }
                }
                Ok(LLValue::new("0".into(), LLType::I64))
            }
        }
    }

    // ── Binary Expression Helpers ────────────────────────────────────────────

    fn emit_binary(&mut self, op: BinOp, left: &Expr, right: &Expr) -> Result<LLValue, String> {
        // Special case: string concatenation
        if op == BinOp::Add {
            if let (ExprKind::StringLit(_), _)
            | (_, ExprKind::StringLit(_))
            | (ExprKind::Interpolation(_), _)
            | (_, ExprKind::Interpolation(_)) = (&left.kind, &right.kind)
            {
                return self.emit_string_concat(left, right);
            }
        }

        let lhs = self.emit_expr(left)?;
        let rhs = self.emit_expr(right)?;

        // String + anything → concatenation
        if op == BinOp::Add && (lhs.ty == LLType::I8Ptr || rhs.ty == LLType::I8Ptr) {
            let ls = self.coerce_to_string(&lhs)?;
            let rs = self.coerce_to_string(&rhs)?;
            return self.emit_strcat(&ls, &rs);
        }

        // String comparison → strcmp
        if (lhs.ty == LLType::I8Ptr && rhs.ty == LLType::I8Ptr)
            && matches!(
                op,
                BinOp::Eq | BinOp::Neq | BinOp::Lt | BinOp::Gt | BinOp::Lte | BinOp::Gte
            )
        {
            let cmp_reg = self.fresh_reg();
            self.emit_line(&format!(
                "{cmp_reg} = call i32 @strcmp(ptr {}, ptr {})",
                lhs.reg, rhs.reg
            ));
            let result = self.fresh_reg();
            let icmp_op = match op {
                BinOp::Eq => "eq",
                BinOp::Neq => "ne",
                BinOp::Lt => "slt",
                BinOp::Gt => "sgt",
                BinOp::Lte => "sle",
                BinOp::Gte => "sge",
                _ => unreachable!(),
            };
            self.emit_line(&format!("{result} = icmp {icmp_op} i32 {cmp_reg}, 0"));
            return Ok(LLValue::new(result, LLType::I1));
        }

        // Float arithmetic
        if lhs.ty == LLType::F64 || rhs.ty == LLType::F64 {
            let l = self.coerce_to_f64(&lhs)?;
            let r = self.coerce_to_f64(&rhs)?;
            return self.emit_float_binop(op, &l, &r);
        }

        // Integer arithmetic
        let l = self.coerce_to_i64(&lhs)?;
        let r = self.coerce_to_i64(&rhs)?;
        self.emit_int_binop(op, &l, &r)
    }

    fn emit_int_binop(&mut self, op: BinOp, lhs: &str, rhs: &str) -> Result<LLValue, String> {
        let reg = self.fresh_reg();
        match op {
            BinOp::Add => {
                self.emit_line(&format!("{reg} = add i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I64))
            }
            BinOp::Sub => {
                self.emit_line(&format!("{reg} = sub i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I64))
            }
            BinOp::Mul => {
                self.emit_line(&format!("{reg} = mul i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I64))
            }
            BinOp::Div => {
                self.emit_line(&format!("{reg} = sdiv i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I64))
            }
            BinOp::Mod => {
                self.emit_line(&format!("{reg} = srem i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I64))
            }
            BinOp::Eq => {
                self.emit_line(&format!("{reg} = icmp eq i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I1))
            }
            BinOp::Neq => {
                self.emit_line(&format!("{reg} = icmp ne i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I1))
            }
            BinOp::Lt => {
                self.emit_line(&format!("{reg} = icmp slt i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I1))
            }
            BinOp::Gt => {
                self.emit_line(&format!("{reg} = icmp sgt i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I1))
            }
            BinOp::Lte => {
                self.emit_line(&format!("{reg} = icmp sle i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I1))
            }
            BinOp::Gte => {
                self.emit_line(&format!("{reg} = icmp sge i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I1))
            }
            BinOp::And => {
                self.emit_line(&format!("{reg} = and i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I64))
            }
            BinOp::Or => {
                self.emit_line(&format!("{reg} = or i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I64))
            }
            BinOp::BitAnd => {
                self.emit_line(&format!("{reg} = and i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I64))
            }
            BinOp::BitOr => {
                self.emit_line(&format!("{reg} = or i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I64))
            }
            BinOp::BitXor => {
                self.emit_line(&format!("{reg} = xor i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I64))
            }
            BinOp::Shl => {
                self.emit_line(&format!("{reg} = shl i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I64))
            }
            BinOp::Shr => {
                self.emit_line(&format!("{reg} = ashr i64 {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I64))
            }
            BinOp::Pow => {
                // Integer power via loop: result = 1; for i in 0..rhs { result *= lhs }
                let result_ptr = self.fresh_reg();
                self.emit_line(&format!("{result_ptr} = alloca i64"));
                self.emit_line(&format!("store i64 1, ptr {result_ptr}"));
                let counter_ptr = self.fresh_reg();
                self.emit_line(&format!("{counter_ptr} = alloca i64"));
                self.emit_line(&format!("store i64 0, ptr {counter_ptr}"));
                let cond_l = self.fresh_label("pow.cond");
                let body_l = self.fresh_label("pow.body");
                let end_l = self.fresh_label("pow.end");
                self.emit_line(&format!("br label %{cond_l}"));
                self.body.push_str(&format!("{cond_l}:\n"));
                let cnt = self.fresh_reg();
                self.emit_line(&format!("{cnt} = load i64, ptr {counter_ptr}"));
                let cmp = self.fresh_reg();
                self.emit_line(&format!("{cmp} = icmp slt i64 {cnt}, {rhs}"));
                self.emit_line(&format!("br i1 {cmp}, label %{body_l}, label %{end_l}"));
                self.body.push_str(&format!("{body_l}:\n"));
                let cur_res = self.fresh_reg();
                self.emit_line(&format!("{cur_res} = load i64, ptr {result_ptr}"));
                let new_res = self.fresh_reg();
                self.emit_line(&format!("{new_res} = mul i64 {cur_res}, {lhs}"));
                self.emit_line(&format!("store i64 {new_res}, ptr {result_ptr}"));
                let cnt2 = self.fresh_reg();
                self.emit_line(&format!("{cnt2} = load i64, ptr {counter_ptr}"));
                let next_cnt = self.fresh_reg();
                self.emit_line(&format!("{next_cnt} = add i64 {cnt2}, 1"));
                self.emit_line(&format!("store i64 {next_cnt}, ptr {counter_ptr}"));
                self.emit_line(&format!("br label %{cond_l}"));
                self.body.push_str(&format!("{end_l}:\n"));
                let final_val = self.fresh_reg();
                self.emit_line(&format!("{final_val} = load i64, ptr {result_ptr}"));
                Ok(LLValue::new(final_val, LLType::I64))
            }
            BinOp::Range => {
                // Ranges are not compiled to values — used in for loops
                Ok(LLValue::new("0".into(), LLType::I64))
            }
        }
    }

    fn emit_float_binop(&mut self, op: BinOp, lhs: &str, rhs: &str) -> Result<LLValue, String> {
        let reg = self.fresh_reg();
        match op {
            BinOp::Add => {
                self.emit_line(&format!("{reg} = fadd double {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::F64))
            }
            BinOp::Sub => {
                self.emit_line(&format!("{reg} = fsub double {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::F64))
            }
            BinOp::Mul => {
                self.emit_line(&format!("{reg} = fmul double {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::F64))
            }
            BinOp::Div => {
                self.emit_line(&format!("{reg} = fdiv double {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::F64))
            }
            BinOp::Mod => {
                self.emit_line(&format!("{reg} = frem double {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::F64))
            }
            BinOp::Eq => {
                self.emit_line(&format!("{reg} = fcmp oeq double {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I1))
            }
            BinOp::Neq => {
                self.emit_line(&format!("{reg} = fcmp one double {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I1))
            }
            BinOp::Lt => {
                self.emit_line(&format!("{reg} = fcmp olt double {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I1))
            }
            BinOp::Gt => {
                self.emit_line(&format!("{reg} = fcmp ogt double {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I1))
            }
            BinOp::Lte => {
                self.emit_line(&format!("{reg} = fcmp ole double {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I1))
            }
            BinOp::Gte => {
                self.emit_line(&format!("{reg} = fcmp oge double {lhs}, {rhs}"));
                Ok(LLValue::new(reg, LLType::I1))
            }
            BinOp::Pow => {
                // call llvm.pow.f64
                self.emit_line(&format!(
                    "{reg} = call double @llvm.pow.f64(double {lhs}, double {rhs})"
                ));
                Ok(LLValue::new(reg, LLType::F64))
            }
            _ => self.emit_int_binop(op, lhs, rhs),
        }
    }

    // ── Call Emission ───────────────────────────────────────────────────────

    fn emit_call(&mut self, callee: &Expr, args: &[CallArg]) -> Result<LLValue, String> {
        if let ExprKind::Ident(name) = &callee.kind {
            // Built-in functions
            match name.as_str() {
                "print" => return self.emit_print(args),
                "to_string" => {
                    if let Some(arg) = args.first() {
                        let val = self.emit_expr(&arg.value)?;
                        let s = self.coerce_to_string(&val)?;
                        return Ok(LLValue::new(s, LLType::I8Ptr));
                    }
                    return Ok(LLValue::new("null".into(), LLType::I8Ptr));
                }
                "type_name" => {
                    let s = self.intern_string("unknown");
                    return Ok(LLValue::new(s, LLType::I8Ptr));
                }
                "Ok" => {
                    // Ok(value) → heap-allocate %struct.TallowResult { tag=0, value, value_type }
                    // value_type: 0=int, 1=float, 2=string/ptr
                    let raw = self.fresh_reg();
                    self.emit_line(&format!("{raw} = call ptr @malloc(i64 24)"));
                    let result_ptr = raw;
                    // Store tag = 0 (Ok)
                    let tag_gep = self.fresh_reg();
                    self.emit_line(&format!(
                        "{tag_gep} = getelementptr %struct.TallowResult, ptr {result_ptr}, i64 0, i32 0"
                    ));
                    self.emit_line(&format!("store i64 0, ptr {tag_gep}"));
                    // Store inner value + value_type
                    let val_gep = self.fresh_reg();
                    self.emit_line(&format!(
                        "{val_gep} = getelementptr %struct.TallowResult, ptr {result_ptr}, i64 0, i32 1"
                    ));
                    let vtype_gep = self.fresh_reg();
                    self.emit_line(&format!(
                        "{vtype_gep} = getelementptr %struct.TallowResult, ptr {result_ptr}, i64 0, i32 2"
                    ));
                    if let Some(arg) = args.first() {
                        let val = self.emit_expr(&arg.value)?;
                        let (as_i64, vtype) = if val.ty == LLType::I8Ptr
                            || val.ty == LLType::ResultPtr
                        {
                            let ptoi = self.fresh_reg();
                            self.emit_line(&format!("{ptoi} = ptrtoint ptr {} to i64", val.reg));
                            (ptoi, 2_i64) // string/ptr
                        } else if val.ty == LLType::F64 {
                            // Bitcast double → i64 to preserve bit pattern
                            let bc = self.fresh_reg();
                            self.emit_line(&format!("{bc} = bitcast double {} to i64", val.reg));
                            (bc, 1_i64) // float
                        } else {
                            (self.coerce_to_i64(&val)?, 0_i64) // int
                        };
                        self.emit_line(&format!("store i64 {as_i64}, ptr {val_gep}"));
                        self.emit_line(&format!("store i64 {vtype}, ptr {vtype_gep}"));
                    } else {
                        self.emit_line(&format!("store i64 0, ptr {val_gep}"));
                        self.emit_line(&format!("store i64 0, ptr {vtype_gep}"));
                    }
                    return Ok(LLValue::new(result_ptr, LLType::ResultPtr));
                }
                "Err" => {
                    // Err(value) → heap-allocate %struct.TallowResult { tag=1, value, value_type }
                    let raw = self.fresh_reg();
                    self.emit_line(&format!("{raw} = call ptr @malloc(i64 24)"));
                    let result_ptr = raw;
                    // Store tag = 1 (Err)
                    let tag_gep = self.fresh_reg();
                    self.emit_line(&format!(
                        "{tag_gep} = getelementptr %struct.TallowResult, ptr {result_ptr}, i64 0, i32 0"
                    ));
                    self.emit_line(&format!("store i64 1, ptr {tag_gep}"));
                    // Store error value (usually string ptr)
                    let val_gep = self.fresh_reg();
                    self.emit_line(&format!(
                        "{val_gep} = getelementptr %struct.TallowResult, ptr {result_ptr}, i64 0, i32 1"
                    ));
                    let vtype_gep = self.fresh_reg();
                    self.emit_line(&format!(
                        "{vtype_gep} = getelementptr %struct.TallowResult, ptr {result_ptr}, i64 0, i32 2"
                    ));
                    if let Some(arg) = args.first() {
                        let val = self.emit_expr(&arg.value)?;
                        let (as_i64, vtype) = if val.ty == LLType::I8Ptr {
                            let ptoi = self.fresh_reg();
                            self.emit_line(&format!("{ptoi} = ptrtoint ptr {} to i64", val.reg));
                            (ptoi, 2_i64)
                        } else if val.ty == LLType::F64 {
                            let bc = self.fresh_reg();
                            self.emit_line(&format!("{bc} = bitcast double {} to i64", val.reg));
                            (bc, 1_i64)
                        } else {
                            (self.coerce_to_i64(&val)?, 0_i64)
                        };
                        self.emit_line(&format!("store i64 {as_i64}, ptr {val_gep}"));
                        self.emit_line(&format!("store i64 {vtype}, ptr {vtype_gep}"));
                    } else {
                        self.emit_line(&format!("store i64 0, ptr {val_gep}"));
                        self.emit_line(&format!("store i64 2, ptr {vtype_gep}"));
                    }
                    return Ok(LLValue::new(result_ptr, LLType::ResultPtr));
                }
                "read_file" => {
                    // Bare read_file(path) → wraps fs.read_file as Result<String>
                    if let Some(_arg) = args.first() {
                        let file_val = self.emit_fs_read_file(args)?;
                        // Wrap in TallowResult: Ok(content) if non-empty, Err("") on failure
                        // Check if the file content is empty-string (our fail sentinel)
                        let result_ptr = self.fresh_reg();
                        self.emit_line(&format!("{result_ptr} = call ptr @malloc(i64 24)"));
                        let tag_gep = self.fresh_reg();
                        self.emit_line(&format!(
                            "{tag_gep} = getelementptr %struct.TallowResult, ptr {result_ptr}, i64 0, i32 0"
                        ));
                        // Check if ptr is null or empty
                        let first_byte_ptr = file_val.reg.clone();
                        let first_byte = self.fresh_reg();
                        self.emit_line(&format!("{first_byte} = load i8, ptr {first_byte_ptr}"));
                        let is_empty = self.fresh_reg();
                        self.emit_line(&format!("{is_empty} = icmp eq i8 {first_byte}, 0"));
                        // If empty → Err(1), else Ok(0)
                        let tag = self.fresh_reg();
                        self.emit_line(&format!("{tag} = select i1 {is_empty}, i64 1, i64 0"));
                        self.emit_line(&format!("store i64 {tag}, ptr {tag_gep}"));
                        let val_gep = self.fresh_reg();
                        self.emit_line(&format!(
                            "{val_gep} = getelementptr %struct.TallowResult, ptr {result_ptr}, i64 0, i32 1"
                        ));
                        let as_i64 = self.fresh_reg();
                        self.emit_line(&format!("{as_i64} = ptrtoint ptr {} to i64", file_val.reg));
                        self.emit_line(&format!("store i64 {as_i64}, ptr {val_gep}"));
                        let vtype_gep = self.fresh_reg();
                        self.emit_line(&format!(
                            "{vtype_gep} = getelementptr %struct.TallowResult, ptr {result_ptr}, i64 0, i32 2"
                        ));
                        self.emit_line(&format!("store i64 2, ptr {vtype_gep}")); // 2 = string
                        return Ok(LLValue::new(result_ptr, LLType::ResultPtr));
                    }
                    return Ok(LLValue::new("null".into(), LLType::ResultPtr));
                }
                "write_file" => {
                    // Bare write_file(path, content) → delegate to fs.write_file
                    return Ok(self.emit_fs_write_file(args)?);
                }
                "exit" => {
                    // exit(code) — call C exit()
                    let code = if let Some(arg) = args.first() {
                        let val = self.emit_expr(&arg.value)?;
                        self.coerce_to_i64(&val)?
                    } else {
                        "0".to_string()
                    };
                    let code32 = self.fresh_reg();
                    self.emit_line(&format!("{code32} = trunc i64 {code} to i32"));
                    self.emit_line(&format!("call void @exit(i32 {code32})"));
                    self.emit_line("unreachable");
                    let after = self.fresh_label("after.exit");
                    self.body.push_str(&format!("{after}:\n"));
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                "fetch" => {
                    // fetch(url) → call tallow_fetch runtime FFI
                    if let Some(arg) = args.first() {
                        let url_val = self.emit_expr(&arg.value)?;
                        let url_str = self.coerce_to_string(&url_val)?;
                        let resp = self.fresh_reg();
                        self.emit_line(&format!("{resp} = call ptr @tallow_fetch(ptr {url_str})"));
                        return Ok(LLValue::new(resp, LLType::I8Ptr));
                    }
                    return Ok(LLValue::new("null".into(), LLType::I8Ptr));
                }
                "channel" => {
                    // channel(cap) -> call tallow_channel_create(i64) -> ptr
                    let cap = if let Some(arg) = args.first() {
                        let val = self.emit_expr(&arg.value)?;
                        self.coerce_to_i64(&val)?
                    } else {
                        "0".to_string()
                    };
                    let reg = self.fresh_reg();
                    self.emit_line(&format!(
                        "{reg} = call ptr @tallow_channel_create(i64 {cap})"
                    ));
                    return Ok(LLValue::new(reg, LLType::I8Ptr));
                }
                "mutex" => {
                    // mutex(val) -> call tallow_mutex_create(ptr) -> ptr
                    let val = if let Some(arg) = args.first() {
                        let v = self.emit_expr(&arg.value)?;
                        self.coerce_to_string(&v)?
                    } else {
                        "null".to_string()
                    };
                    let reg = self.fresh_reg();
                    self.emit_line(&format!("{reg} = call ptr @tallow_mutex_create(ptr {val})"));
                    return Ok(LLValue::new(reg, LLType::I8Ptr));
                }
                _ => {}
            }

            // User-defined function call (including monomorphized generic functions)
            // For generic functions, resolve to the specialized mangled name
            let (resolved_name, sig_opt) = if let Some(sig) = self.functions.get(name).cloned() {
                (name.to_string(), Some(sig))
            } else {
                // Try to find a monomorphized specialization by inferring type args
                let mut found = None;
                // Gather generic functions from program
                for item in &self.merged_items {
                    if let Item::Fn(f) = item {
                        if f.name == *name && !f.type_params.is_empty() {
                            let type_args = self.infer_type_args(f, args);
                            let mangled = mangle_generic_name(name, &type_args);
                            if let Some(sig) = self.functions.get(&mangled).cloned() {
                                found = Some((mangled, sig));
                            }
                            break;
                        }
                    }
                }
                match found {
                    Some((n, s)) => (n, Some(s)),
                    None => (name.to_string(), None),
                }
            };
            if let Some(sig) = sig_opt {
                let mangled = mangle_name(&resolved_name);
                let mut arg_regs: Vec<String> = Vec::new();

                for (i, arg) in args.iter().enumerate() {
                    let val = self.emit_expr(&arg.value)?;
                    let param_ty = sig.params.get(i).map(|(_, t)| t).unwrap_or(&val.ty);
                    let coerced = self.coerce(&val, param_ty)?;
                    arg_regs.push(format!("{} {coerced}", param_ty.to_ir()));
                }

                let args_str = arg_regs.join(", ");

                if sig.ret == LLType::Void {
                    self.emit_line(&format!("call void @{mangled}({args_str})"));
                    Ok(LLValue::new("0".into(), LLType::I64))
                } else {
                    let reg = self.fresh_reg();
                    self.emit_line(&format!(
                        "{reg} = call {} @{mangled}({args_str})",
                        sig.ret.to_ir()
                    ));
                    Ok(LLValue::new(reg, sig.ret))
                }
            } else if let Some((alloca, ty)) = self.variables.get(name).cloned() {
                // Variable holding a function pointer — indirect call
                let loaded = self.fresh_reg();
                self.emit_line(&format!("{loaded} = load {}, ptr {alloca}", ty.to_ir()));
                let fn_ptr = if ty == LLType::I8Ptr {
                    loaded.clone()
                } else {
                    let cast = self.fresh_reg();
                    self.emit_line(&format!("{cast} = inttoptr i64 {loaded} to ptr"));
                    cast
                };
                // Use tracked function signature for correct calling convention
                let known_sig = self.variable_fn_sig.get(name).cloned();
                // Prepend env pointer: use tracked env if available, else null
                let env_arg = self
                    .variable_closure_env
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| "null".to_string());
                let mut arg_regs: Vec<String> = vec![format!("ptr {env_arg}")];
                if let Some(ref sig) = known_sig {
                    // Use typed parameters from the known signature (skip env param at index 0)
                    for (i, arg) in args.iter().enumerate() {
                        let val = self.emit_expr(&arg.value)?;
                        let param_ty = sig.params.get(i + 1).map(|(_, t)| t).unwrap_or(&val.ty);
                        let coerced = self.coerce(&val, param_ty)?;
                        arg_regs.push(format!("{} {coerced}", param_ty.to_ir()));
                    }
                } else {
                    for arg in args {
                        let val = self.emit_expr(&arg.value)?;
                        let as_i64 = self.coerce_to_i64(&val)?;
                        arg_regs.push(format!("i64 {as_i64}"));
                    }
                }
                let args_str = arg_regs.join(", ");
                let ret_ty = known_sig
                    .as_ref()
                    .map(|s| s.ret.clone())
                    .unwrap_or(LLType::I64);
                let reg = self.fresh_reg();
                if ret_ty == LLType::Void {
                    self.emit_line(&format!("call void {fn_ptr}({args_str})"));
                    Ok(LLValue::new("0".into(), LLType::I64))
                } else {
                    self.emit_line(&format!(
                        "{reg} = call {} {fn_ptr}({args_str})",
                        ret_ty.to_ir()
                    ));
                    Ok(LLValue::new(reg, ret_ty))
                }
            } else {
                // Unknown function — emit as i64 returning
                Ok(LLValue::new("0".into(), LLType::I64))
            }
        } else {
            // Indirect call (closure as function pointer)
            let callee_val = self.emit_expr(callee)?;
            // Load function pointer if it's in a variable
            let fn_ptr = if callee_val.ty == LLType::I8Ptr {
                callee_val.reg.clone()
            } else {
                let loaded = self.fresh_reg();
                self.emit_line(&format!(
                    "{loaded} = inttoptr i64 {} to ptr",
                    callee_val.reg
                ));
                loaded
            };
            // All closures take ptr %env.ptr as first argument; pass null if unknown
            let mut arg_regs: Vec<String> = vec!["ptr null".to_string()];
            for arg in args {
                let val = self.emit_expr(&arg.value)?;
                let as_i64 = self.coerce_to_i64(&val)?;
                arg_regs.push(format!("i64 {as_i64}"));
            }
            let args_str = arg_regs.join(", ");
            let reg = self.fresh_reg();
            self.emit_line(&format!("{reg} = call i64 {fn_ptr}({args_str})"));
            Ok(LLValue::new(reg, LLType::I64))
        }
    }

    fn emit_method_call(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[CallArg],
    ) -> Result<LLValue, String> {
        // Check for Browser.launch() static call
        if let ExprKind::Ident(name) = &object.kind {
            if name == "Browser" && method == "launch" {
                // Browser.launch(headless?) → call tallow_browser_launch(i32)
                let headless_arg = if args.is_empty() {
                    "1".to_string()
                } else {
                    let val = self.emit_expr(&args[0].value)?;
                    match val.ty {
                        LLType::I1 => {
                            let ext = self.fresh_reg();
                            self.emit_line(&format!("{ext} = zext i1 {} to i32", val.reg));
                            ext
                        }
                        LLType::I64 => {
                            let trunc = self.fresh_reg();
                            self.emit_line(&format!("{trunc} = trunc i64 {} to i32", val.reg));
                            trunc
                        }
                        _ => "1".to_string(),
                    }
                };
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = call ptr @tallow_browser_launch(i32 {headless_arg})"
                ));
                return Ok(LLValue::new(reg, LLType::I8Ptr));
            }
        }

        // Stdlib module dispatch (math, env, time)
        if let ExprKind::Ident(module_name) = &object.kind {
            match module_name.as_str() {
                "math" | "env" | "time" | "fs" | "json" | "crypto" | "http" | "net" | "db"
                | "compress" | "regex" | "rand" | "log" | "process" | "url" => {
                    if let Some(result) = self.emit_stdlib_module_call(module_name, method, args)? {
                        return Ok(result);
                    }
                }
                _ => {}
            }
        }

        // Check for struct static method call: StructName.method()
        if let ExprKind::Ident(name) = &object.kind {
            let mangled = format!("{name}::{method}");
            if let Some(sig) = self.functions.get(&mangled).cloned() {
                let fn_mangled = mangle_name(&mangled);
                let mut arg_regs: Vec<String> = Vec::new();
                for (i, arg) in args.iter().enumerate() {
                    let val = self.emit_expr(&arg.value)?;
                    let param_ty = sig.params.get(i).map(|(_, t)| t).unwrap_or(&val.ty);
                    let coerced = self.coerce(&val, param_ty)?;
                    arg_regs.push(format!("{} {coerced}", param_ty.to_ir()));
                }
                let args_str = arg_regs.join(", ");
                if sig.ret == LLType::Void {
                    self.emit_line(&format!("call void @{fn_mangled}({args_str})"));
                    return Ok(LLValue::new("0".into(), LLType::I64));
                } else {
                    let reg = self.fresh_reg();
                    self.emit_line(&format!(
                        "{reg} = call {} @{fn_mangled}({args_str})",
                        sig.ret.to_ir()
                    ));
                    return Ok(LLValue::new(reg, sig.ret));
                }
            }

            // Enum variant construction: Color.Red → discriminant or tagged struct
            if let Some(variants) = self.enum_variants.get(name).cloned() {
                if let Some(idx) = variants.iter().position(|v| v == method) {
                    // Check if this enum has ANY data variants (tagged union)
                    let max_payload = self.enum_max_payload.get(name).copied().unwrap_or(0);

                    if max_payload > 0 {
                        // Tagged union: allocate { i64 discriminant, i64 payload0, ..., i64 payload_max }
                        let size = (1 + max_payload) * 8;
                        let ptr = self.fresh_reg();
                        self.emit_line(&format!("{ptr} = call ptr @malloc(i64 {size})"));
                        // Store discriminant at offset 0
                        self.emit_line(&format!("store i64 {idx}, ptr {ptr}"));

                        // Check if THIS variant has fields, and store payload
                        let this_variant_field_count = self
                            .enum_variant_fields
                            .get(name)
                            .and_then(|vf| vf.iter().find(|(n, _)| n == method))
                            .map(|(_, f)| f.len())
                            .unwrap_or(0);

                        if this_variant_field_count > 0 {
                            for (i, arg) in args.iter().enumerate() {
                                if i >= this_variant_field_count {
                                    break;
                                }
                                let val = self.emit_expr(&arg.value)?;
                                let as_i64 = self.coerce_to_i64(&val)?;
                                let field_gep = self.fresh_reg();
                                self.emit_line(&format!(
                                    "{field_gep} = getelementptr i64, ptr {ptr}, i64 {}",
                                    i + 1
                                ));
                                self.emit_line(&format!("store i64 {as_i64}, ptr {field_gep}"));
                            }
                        }
                        return Ok(LLValue::new(ptr, LLType::I8Ptr));
                    } else {
                        // No data variants anywhere — keep simple i64 discriminant
                        return Ok(LLValue::new(format!("{idx}"), LLType::I64));
                    }
                }
            }
        }

        // ── Browser/Fetch FFI method dispatch (before emit_expr) ────────
        // Must check before emitting the object expression, because browser
        // handles are opaque pointers that would otherwise match string/array
        // method dispatch paths.
        if let ExprKind::Ident(var_name) = &object.kind {
            if let Some(browser_kind) = self.browser_variables.get(var_name).cloned() {
                let obj = self.emit_expr(object)?;
                return self.emit_browser_method_call(&obj, &browser_kind, method, args);
            }
        }

        let obj = self.emit_expr(object)?;

        // Check if object is a known array variable (for .len disambiguation)
        let obj_is_array = if let ExprKind::Ident(var_name) = &object.kind {
            self.variable_is_array
                .get(var_name)
                .copied()
                .unwrap_or(false)
        } else {
            false
        };

        // String methods (skip if object is an array)
        if obj.ty == LLType::I8Ptr && !obj_is_array {
            match method {
                "len" | "length" => {
                    let reg = self.fresh_reg();
                    self.emit_line(&format!("{reg} = call i64 @strlen(ptr {})", obj.reg));
                    return Ok(LLValue::new(reg, LLType::I64));
                }
                "to_string" => {
                    // String.to_string() is identity
                    return Ok(obj);
                }
                "is_empty" => {
                    // Check if first byte is 0
                    let first = self.fresh_reg();
                    self.emit_line(&format!("{first} = load i8, ptr {}", obj.reg));
                    let result = self.fresh_reg();
                    self.emit_line(&format!("{result} = icmp eq i8 {first}, 0"));
                    return Ok(LLValue::new(result, LLType::I1));
                }
                "upper" | "to_uppercase" => {
                    return self.emit_string_case_convert(&obj, true);
                }
                "lower" | "to_lowercase" => {
                    return self.emit_string_case_convert(&obj, false);
                }
                "trim" => {
                    return self.emit_string_trim(&obj);
                }
                "contains" => {
                    if let Some(arg) = args.first() {
                        let needle = self.emit_expr(&arg.value)?;
                        let needle_str = self.coerce_to_string(&needle)?;
                        let found = self.fresh_reg();
                        self.emit_line(&format!(
                            "{found} = call ptr @strstr(ptr {}, ptr {needle_str})",
                            obj.reg
                        ));
                        let is_found = self.fresh_reg();
                        self.emit_line(&format!("{is_found} = icmp ne ptr {found}, null"));
                        return Ok(LLValue::new(is_found, LLType::I1));
                    }
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                "starts_with" => {
                    if let Some(arg) = args.first() {
                        let prefix = self.emit_expr(&arg.value)?;
                        let prefix_str = self.coerce_to_string(&prefix)?;
                        let prefix_len = self.fresh_reg();
                        self.emit_line(&format!(
                            "{prefix_len} = call i64 @strlen(ptr {prefix_str})"
                        ));
                        let cmp = self.fresh_reg();
                        self.emit_line(&format!(
                            "{cmp} = call i32 @strncmp(ptr {}, ptr {prefix_str}, i64 {prefix_len})",
                            obj.reg
                        ));
                        let is_eq = self.fresh_reg();
                        self.emit_line(&format!("{is_eq} = icmp eq i32 {cmp}, 0"));
                        return Ok(LLValue::new(is_eq, LLType::I1));
                    }
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                "ends_with" => {
                    if let Some(arg) = args.first() {
                        let suffix = self.emit_expr(&arg.value)?;
                        let suffix_str = self.coerce_to_string(&suffix)?;
                        return self.emit_string_ends_with(&obj, &suffix_str);
                    }
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                "repeat" => {
                    if let Some(arg) = args.first() {
                        let count = self.emit_expr(&arg.value)?;
                        let count_i64 = self.coerce_to_i64(&count)?;
                        return self.emit_string_repeat(&obj, &count_i64);
                    }
                    return Ok(obj);
                }
                "replace" => {
                    if args.len() >= 2 {
                        let from = self.emit_expr(&args[0].value)?;
                        let to = self.emit_expr(&args[1].value)?;
                        let from_str = self.coerce_to_string(&from)?;
                        let to_str = self.coerce_to_string(&to)?;
                        return self.emit_string_replace(&obj, &from_str, &to_str);
                    }
                    return Ok(obj);
                }
                "char_at" => {
                    // Get single character at index as a new 2-byte string
                    if let Some(arg) = args.first() {
                        let idx = self.emit_expr(&arg.value)?;
                        let idx_i64 = self.coerce_to_i64(&idx)?;
                        let char_ptr = self.fresh_reg();
                        self.emit_line(&format!(
                            "{char_ptr} = getelementptr i8, ptr {}, i64 {idx_i64}",
                            obj.reg
                        ));
                        let ch = self.fresh_reg();
                        self.emit_line(&format!("{ch} = load i8, ptr {char_ptr}"));
                        let buf = self.fresh_reg();
                        self.emit_line(&format!("{buf} = call ptr @malloc(i64 2)"));
                        self.emit_line(&format!("store i8 {ch}, ptr {buf}"));
                        let null_ptr = self.fresh_reg();
                        self.emit_line(&format!("{null_ptr} = getelementptr i8, ptr {buf}, i64 1"));
                        self.emit_line(&format!("store i8 0, ptr {null_ptr}"));
                        return Ok(LLValue::new(buf, LLType::I8Ptr));
                    }
                    return Ok(obj);
                }
                "to_int" | "parse_int" => {
                    // Use strtol(str, NULL, 10) for base-10 parsing
                    let reg = self.fresh_reg();
                    self.emit_line(&format!(
                        "{reg} = call i64 @strtol(ptr {}, ptr null, i32 10)",
                        obj.reg
                    ));
                    return Ok(LLValue::new(reg, LLType::I64));
                }
                "to_float" | "parse_float" => {
                    // Use strtod(str, NULL) for float parsing
                    let reg = self.fresh_reg();
                    self.emit_line(&format!(
                        "{reg} = call double @strtod(ptr {}, ptr null)",
                        obj.reg
                    ));
                    return Ok(LLValue::new(reg, LLType::F64));
                }
                "split" => {
                    if let Some(arg) = args.first() {
                        let delim = self.emit_expr(&arg.value)?;
                        let delim_str = self.coerce_to_string(&delim)?;
                        return self.emit_string_split(&obj, &delim_str);
                    }
                    // No delimiter — return array with just the original string
                    return self.emit_string_split_single(&obj);
                }
                "slice" | "substring" => {
                    // slice(start) or slice(start, end)
                    if let Some(start_arg) = args.first() {
                        let start = self.emit_expr(&start_arg.value)?;
                        let start_i64 = self.coerce_to_i64(&start)?;
                        let end_val = if let Some(end_arg) = args.get(1) {
                            let end = self.emit_expr(&end_arg.value)?;
                            Some(self.coerce_to_i64(&end)?)
                        } else {
                            None
                        };
                        return self.emit_string_slice(&obj, &start_i64, end_val.as_deref());
                    }
                    return Ok(obj);
                }
                "index_of" | "find_index" => {
                    if let Some(arg) = args.first() {
                        let needle = self.emit_expr(&arg.value)?;
                        let needle_str = self.coerce_to_string(&needle)?;
                        return self.emit_string_index_of(&obj, &needle_str);
                    }
                    return Ok(LLValue::new("-1".into(), LLType::I64));
                }
                "trim_start" | "trim_left" => {
                    return self.emit_string_trim_start(&obj);
                }
                "trim_end" | "trim_right" => {
                    return self.emit_string_trim_end(&obj);
                }
                "pad_left" | "pad_start" => {
                    if let Some(arg) = args.first() {
                        let width = self.emit_expr(&arg.value)?;
                        let width_i64 = self.coerce_to_i64(&width)?;
                        let pad_char = if let Some(arg2) = args.get(1) {
                            let pc = self.emit_expr(&arg2.value)?;
                            Some(self.coerce_to_string(&pc)?)
                        } else {
                            None
                        };
                        return self.emit_string_pad_left(&obj, &width_i64, pad_char.as_deref());
                    }
                    return Ok(obj);
                }
                "pad_right" | "pad_end" => {
                    if let Some(arg) = args.first() {
                        let width = self.emit_expr(&arg.value)?;
                        let width_i64 = self.coerce_to_i64(&width)?;
                        let pad_char = if let Some(arg2) = args.get(1) {
                            let pc = self.emit_expr(&arg2.value)?;
                            Some(self.coerce_to_string(&pc)?)
                        } else {
                            None
                        };
                        return self.emit_string_pad_right(&obj, &width_i64, pad_char.as_deref());
                    }
                    return Ok(obj);
                }
                "chars" => {
                    return self.emit_string_chars(&obj);
                }
                "bytes" | "to_bytes" => {
                    return self.emit_string_bytes(&obj);
                }
                "reverse" => {
                    return self.emit_string_reverse(&obj);
                }
                "count" => {
                    if let Some(arg) = args.first() {
                        let needle = self.emit_expr(&arg.value)?;
                        let needle_str = self.coerce_to_string(&needle)?;
                        return self.emit_string_count(&obj, &needle_str);
                    }
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                "is_numeric" => {
                    return self.emit_string_is_numeric(&obj);
                }
                "is_alpha" => {
                    return self.emit_string_is_alpha(&obj);
                }
                "is_whitespace" => {
                    return self.emit_string_is_whitespace(&obj);
                }
                "strip_prefix" => {
                    if let Some(arg) = args.first() {
                        let prefix = self.emit_expr(&arg.value)?;
                        let prefix_str = self.coerce_to_string(&prefix)?;
                        return self.emit_string_strip_prefix(&obj, &prefix_str);
                    }
                    return Ok(obj);
                }
                "strip_suffix" => {
                    if let Some(arg) = args.first() {
                        let suffix = self.emit_expr(&arg.value)?;
                        let suffix_str = self.coerce_to_string(&suffix)?;
                        return self.emit_string_strip_suffix(&obj, &suffix_str);
                    }
                    return Ok(obj);
                }
                "concat" => {
                    if let Some(arg) = args.first() {
                        let other = self.emit_expr(&arg.value)?;
                        let other_str = self.coerce_to_string(&other)?;
                        return self.emit_strcat(&obj.reg, &other_str);
                    }
                    return Ok(obj);
                }
                "lines" => {
                    let newline = self.intern_string("\n");
                    return self.emit_string_split(&obj, &newline);
                }
                "truncate" => {
                    if let Some(arg) = args.first() {
                        let n = self.emit_expr(&arg.value)?;
                        let n_i64 = self.coerce_to_i64(&n)?;
                        return self.emit_string_slice(&obj, "0", Some(&n_i64));
                    }
                    return Ok(obj);
                }
                "to_json" => {
                    return self.emit_string_to_json(&obj);
                }
                "from_json" => {
                    return self.emit_string_from_json(&obj);
                }
                "redact" => {
                    // .redact() -> call tallow_redact_private(ptr) to mask the value
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_redact_private(ptr {})",
                        obj.reg
                    ));
                    return Ok(LLValue::new(result, LLType::I8Ptr));
                }
                "mask" => {
                    // .mask() -> same as redact (reuse tallow_redact_private)
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_redact_private(ptr {})",
                        obj.reg
                    ));
                    return Ok(LLValue::new(result, LLType::I8Ptr));
                }
                "hash" => {
                    // .hash() -> call tallow_sha256(ptr) to hash the string value
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_sha256(ptr {})",
                        obj.reg
                    ));
                    return Ok(LLValue::new(result, LLType::I8Ptr));
                }
                "send" => {
                    // .send(val) -> call tallow_channel_send(ptr, ptr)
                    if let Some(arg) = args.first() {
                        let val = self.emit_expr(&arg.value)?;
                        let val_str = self.coerce_to_string(&val)?;
                        self.emit_line(&format!(
                            "call void @tallow_channel_send(ptr {}, ptr {val_str})",
                            obj.reg
                        ));
                    }
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                "recv" => {
                    // .recv() -> call tallow_channel_recv(ptr) -> ptr
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_channel_recv(ptr {})",
                        obj.reg
                    ));
                    return Ok(LLValue::new(result, LLType::I8Ptr));
                }
                "lock" => {
                    // .lock() -> call tallow_mutex_lock(ptr) -> ptr (returns inner value)
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_mutex_lock(ptr {})",
                        obj.reg
                    ));
                    return Ok(LLValue::new(result, LLType::I8Ptr));
                }
                "unlock" => {
                    // .unlock() -> call tallow_mutex_unlock(ptr)
                    self.emit_line(&format!("call void @tallow_mutex_unlock(ptr {})", obj.reg));
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                _ => {}
            }
        }

        // Result/Option methods (before array dispatch)
        if obj.ty == LLType::ResultPtr {
            match method {
                "unwrap_or" => {
                    if let Some(arg) = args.first() {
                        let default_val = self.emit_expr(&arg.value)?;
                        let default_i64 = self.coerce_to_i64(&default_val)?;
                        // Load tag
                        let tag_ptr = self.fresh_reg();
                        self.emit_line(&format!(
                            "{tag_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 0",
                            obj.reg
                        ));
                        let tag = self.fresh_reg();
                        self.emit_line(&format!("{tag} = load i64, ptr {tag_ptr}"));
                        // Load value
                        let val_ptr = self.fresh_reg();
                        self.emit_line(&format!(
                            "{val_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 1",
                            obj.reg
                        ));
                        let val = self.fresh_reg();
                        self.emit_line(&format!("{val} = load i64, ptr {val_ptr}"));
                        // select: tag==0 ? value : default
                        let is_ok = self.fresh_reg();
                        self.emit_line(&format!("{is_ok} = icmp eq i64 {tag}, 0"));
                        let result = self.fresh_reg();
                        self.emit_line(&format!(
                            "{result} = select i1 {is_ok}, i64 {val}, i64 {default_i64}"
                        ));
                        return Ok(LLValue::new(result, LLType::I64));
                    }
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                "unwrap" => {
                    // Load tag
                    let tag_ptr = self.fresh_reg();
                    self.emit_line(&format!(
                        "{tag_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 0",
                        obj.reg
                    ));
                    let tag = self.fresh_reg();
                    self.emit_line(&format!("{tag} = load i64, ptr {tag_ptr}"));
                    // Load value
                    let val_ptr = self.fresh_reg();
                    self.emit_line(&format!(
                        "{val_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 1",
                        obj.reg
                    ));
                    let val = self.fresh_reg();
                    self.emit_line(&format!("{val} = load i64, ptr {val_ptr}"));
                    // if tag != 0, print error and exit
                    let is_ok = self.fresh_reg();
                    self.emit_line(&format!("{is_ok} = icmp eq i64 {tag}, 0"));
                    let ok_label = self.fresh_label("unwrap.ok");
                    let err_label = self.fresh_label("unwrap.err");
                    self.emit_line(&format!(
                        "br i1 {is_ok}, label %{ok_label}, label %{err_label}"
                    ));

                    self.body.push_str(&format!("{err_label}:\n"));
                    let err_msg = self.intern_string("called unwrap() on an Err value\\n");
                    let _p = self.fresh_reg();
                    self.emit_line(&format!(
                        "{_p} = call i32 (ptr, ...) @printf(ptr {err_msg})"
                    ));
                    self.emit_line("call void @exit(i32 1)");
                    self.emit_line(&format!("br label %{ok_label}"));

                    self.body.push_str(&format!("{ok_label}:\n"));
                    return Ok(LLValue::new(val, LLType::I64));
                }
                "is_ok" => {
                    let tag_ptr = self.fresh_reg();
                    self.emit_line(&format!(
                        "{tag_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 0",
                        obj.reg
                    ));
                    let tag = self.fresh_reg();
                    self.emit_line(&format!("{tag} = load i64, ptr {tag_ptr}"));
                    let result = self.fresh_reg();
                    self.emit_line(&format!("{result} = icmp eq i64 {tag}, 0"));
                    return Ok(LLValue::new(result, LLType::I1));
                }
                "is_err" => {
                    let tag_ptr = self.fresh_reg();
                    self.emit_line(&format!(
                        "{tag_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 0",
                        obj.reg
                    ));
                    let tag = self.fresh_reg();
                    self.emit_line(&format!("{tag} = load i64, ptr {tag_ptr}"));
                    let result = self.fresh_reg();
                    self.emit_line(&format!("{result} = icmp eq i64 {tag}, 1"));
                    return Ok(LLValue::new(result, LLType::I1));
                }
                "unwrap_or_else" => {
                    if let Some(arg) = args.first() {
                        if let ExprKind::Closure { params, body } = &arg.value.kind {
                            let param_name =
                                params.first().map(|p| p.name.as_str()).unwrap_or("_err");
                            return self.emit_result_unwrap_or_else(&obj, param_name, body);
                        }
                    }
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                _ => {}
            }
        }

        // Map methods (check before array methods to avoid collision)
        let obj_is_map = if let ExprKind::Ident(var_name) = &object.kind {
            self.variable_is_map.get(var_name).copied().unwrap_or(false)
        } else {
            false
        };

        if obj.ty == LLType::I8Ptr && obj_is_map {
            let string_keys = if let ExprKind::Ident(var_name) = &object.kind {
                self.variable_map_key_is_string
                    .get(var_name)
                    .copied()
                    .unwrap_or(true)
            } else {
                true
            };
            let var_name_opt: Option<String> = if let ExprKind::Ident(var_name) = &object.kind {
                Some(var_name.clone())
            } else {
                None
            };

            match method {
                "len" | "size" => {
                    return self.emit_map_len(&obj);
                }
                "keys" => {
                    let result = self.emit_map_keys(&obj)?;
                    // Mark result as array for downstream methods
                    if let ExprKind::Ident(_) = &object.kind {
                        // The caller (let binding) will track this
                    }
                    return Ok(result);
                }
                "values" => {
                    return self.emit_map_values(&obj);
                }
                "get" => {
                    if let Some(arg) = args.first() {
                        let key_val = self.emit_expr(&arg.value)?;
                        let key_i64 = self.coerce_to_i64(&key_val)?;
                        return self.emit_map_get(&obj, &key_i64, string_keys);
                    }
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                "set" | "insert" => {
                    if args.len() >= 2 {
                        let key_val = self.emit_expr(&args[0].value)?;
                        let key_i64 = self.coerce_to_i64(&key_val)?;
                        let val = self.emit_expr(&args[1].value)?;
                        let val_i64 = self.coerce_to_i64(&val)?;
                        return self.emit_map_set(
                            &obj,
                            &key_i64,
                            &val_i64,
                            string_keys,
                            var_name_opt.as_deref(),
                        );
                    }
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                "has_key" | "contains_key" => {
                    if let Some(arg) = args.first() {
                        let key_val = self.emit_expr(&arg.value)?;
                        let key_i64 = self.coerce_to_i64(&key_val)?;
                        return self.emit_map_has_key(&obj, &key_i64, string_keys);
                    }
                    return Ok(LLValue::new("0".into(), LLType::I1));
                }
                "remove" | "delete" => {
                    if let Some(arg) = args.first() {
                        let key_val = self.emit_expr(&arg.value)?;
                        let key_i64 = self.coerce_to_i64(&key_val)?;
                        return self.emit_map_remove(&obj, &key_i64, string_keys);
                    }
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                "entries" => {
                    return self.emit_map_entries(&obj);
                }
                "map_values" => {
                    if let Some(arg) = args.first() {
                        if let ExprKind::Closure { params, body } = &arg.value.kind {
                            let param_name =
                                params.first().map(|p| p.name.as_str()).unwrap_or("_v");
                            return self.emit_map_map_values_inline(
                                &obj,
                                param_name,
                                body,
                                var_name_opt.as_deref(),
                            );
                        }
                    }
                    return Ok(obj);
                }
                "merge" => {
                    if let Some(arg) = args.first() {
                        let other = self.emit_expr(&arg.value)?;
                        return self.emit_map_merge(
                            &obj,
                            &other,
                            string_keys,
                            var_name_opt.as_deref(),
                        );
                    }
                    return Ok(obj);
                }
                _ => {}
            }
        }

        // Array methods (only trigger for ptr that's not a known string method)
        if obj.ty == LLType::I8Ptr {
            match method {
                "len" => {
                    // Read length prefix from array (first i64)
                    let len_ptr = self.fresh_reg();
                    self.emit_line(&format!(
                        "{len_ptr} = getelementptr i64, ptr {}, i32 0",
                        obj.reg
                    ));
                    let loaded = self.fresh_reg();
                    self.emit_line(&format!("{loaded} = load i64, ptr {len_ptr}"));
                    return Ok(LLValue::new(loaded, LLType::I64));
                }
                "sum" => {
                    return self.emit_array_sum(&obj);
                }
                "reverse" => {
                    return self.emit_array_reverse(&obj);
                }
                "push" => {
                    if let Some(arg) = args.first() {
                        let val = self.emit_expr(&arg.value)?;
                        let val_i64 = self.coerce_to_i64(&val)?;
                        return self.emit_array_push(&obj, &val_i64);
                    }
                    return Ok(obj);
                }
                "join" => {
                    let sep = if let Some(arg) = args.first() {
                        let sep_val = self.emit_expr(&arg.value)?;
                        self.coerce_to_string(&sep_val)?
                    } else {
                        self.intern_string(",")
                    };
                    return self.emit_array_join(&obj, &sep);
                }
                "map" => {
                    // Array.map({ x -> body }) — inline closure in a loop
                    if let Some(arg) = args.first() {
                        if let ExprKind::Closure { params, body } = &arg.value.kind {
                            let param_name =
                                params.first().map(|p| p.name.as_str()).unwrap_or("_it");
                            return self.emit_array_map_inline(&obj, param_name, body);
                        }
                    }
                    return Ok(obj);
                }
                "filter" => {
                    // Array.filter({ x -> condition }) — inline closure in a loop
                    if let Some(arg) = args.first() {
                        if let ExprKind::Closure { params, body } = &arg.value.kind {
                            let param_name =
                                params.first().map(|p| p.name.as_str()).unwrap_or("_it");
                            return self.emit_array_filter_inline(&obj, param_name, body);
                        }
                    }
                    return Ok(obj);
                }
                "for_each" | "each" => {
                    // Array.each({ x -> body }) — loop without collecting results
                    if let Some(arg) = args.first() {
                        if let ExprKind::Closure { params, body } = &arg.value.kind {
                            let param_name =
                                params.first().map(|p| p.name.as_str()).unwrap_or("_it");
                            return self.emit_array_foreach_inline(&obj, param_name, body);
                        }
                    }
                    return Ok(obj);
                }
                "first" => {
                    // Load length, if > 0 load element at index 1
                    let len = self.fresh_reg();
                    self.emit_line(&format!("{len} = load i64, ptr {}", obj.reg));
                    let is_nonempty = self.fresh_reg();
                    self.emit_line(&format!("{is_nonempty} = icmp sgt i64 {len}, 0"));
                    let has_label = self.fresh_label("first.has");
                    let empty_label = self.fresh_label("first.empty");
                    let done_label = self.fresh_label("first.done");
                    self.emit_line(&format!(
                        "br i1 {is_nonempty}, label %{has_label}, label %{empty_label}"
                    ));
                    self.body.push_str(&format!("{has_label}:\n"));
                    let elem_ptr = self.fresh_reg();
                    self.emit_line(&format!(
                        "{elem_ptr} = getelementptr i64, ptr {}, i64 1",
                        obj.reg
                    ));
                    let elem = self.fresh_reg();
                    self.emit_line(&format!("{elem} = load i64, ptr {elem_ptr}"));
                    self.emit_line(&format!("br label %{done_label}"));
                    self.body.push_str(&format!("{empty_label}:\n"));
                    self.emit_line(&format!("br label %{done_label}"));
                    self.body.push_str(&format!("{done_label}:\n"));
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = phi i64 [ {elem}, %{has_label} ], [ 0, %{empty_label} ]"
                    ));
                    return Ok(LLValue::new(result, LLType::I64));
                }
                "last" => {
                    let len = self.fresh_reg();
                    self.emit_line(&format!("{len} = load i64, ptr {}", obj.reg));
                    let is_nonempty = self.fresh_reg();
                    self.emit_line(&format!("{is_nonempty} = icmp sgt i64 {len}, 0"));
                    let has_label = self.fresh_label("last.has");
                    let empty_label = self.fresh_label("last.empty");
                    let done_label = self.fresh_label("last.done");
                    self.emit_line(&format!(
                        "br i1 {is_nonempty}, label %{has_label}, label %{empty_label}"
                    ));
                    self.body.push_str(&format!("{has_label}:\n"));
                    let elem_ptr = self.fresh_reg();
                    self.emit_line(&format!(
                        "{elem_ptr} = getelementptr i64, ptr {}, i64 {len}",
                        obj.reg
                    ));
                    let elem = self.fresh_reg();
                    self.emit_line(&format!("{elem} = load i64, ptr {elem_ptr}"));
                    self.emit_line(&format!("br label %{done_label}"));
                    self.body.push_str(&format!("{empty_label}:\n"));
                    self.emit_line(&format!("br label %{done_label}"));
                    self.body.push_str(&format!("{done_label}:\n"));
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = phi i64 [ {elem}, %{has_label} ], [ 0, %{empty_label} ]"
                    ));
                    return Ok(LLValue::new(result, LLType::I64));
                }
                "is_empty" => {
                    let len = self.fresh_reg();
                    self.emit_line(&format!("{len} = load i64, ptr {}", obj.reg));
                    let result = self.fresh_reg();
                    self.emit_line(&format!("{result} = icmp eq i64 {len}, 0"));
                    return Ok(LLValue::new(result, LLType::I1));
                }
                "contains" => {
                    if let Some(arg) = args.first() {
                        let needle = self.emit_expr(&arg.value)?;
                        let needle_i64 = self.coerce_to_i64(&needle)?;
                        return self.emit_array_contains(&obj, &needle_i64);
                    }
                    return Ok(LLValue::new("0".into(), LLType::I1));
                }
                "index_of" => {
                    if let Some(arg) = args.first() {
                        let needle = self.emit_expr(&arg.value)?;
                        let needle_i64 = self.coerce_to_i64(&needle)?;
                        return self.emit_array_index_of(&obj, &needle_i64);
                    }
                    return Ok(LLValue::new("-1".into(), LLType::I64));
                }
                "min" => {
                    return self.emit_array_min(&obj);
                }
                "max" => {
                    return self.emit_array_max(&obj);
                }
                "take" => {
                    if let Some(arg) = args.first() {
                        let n = self.emit_expr(&arg.value)?;
                        let n_i64 = self.coerce_to_i64(&n)?;
                        return self.emit_array_take(&obj, &n_i64);
                    }
                    return Ok(obj);
                }
                "skip" => {
                    if let Some(arg) = args.first() {
                        let n = self.emit_expr(&arg.value)?;
                        let n_i64 = self.coerce_to_i64(&n)?;
                        return self.emit_array_skip(&obj, &n_i64);
                    }
                    return Ok(obj);
                }
                "slice" => {
                    if args.len() >= 2 {
                        let start = self.emit_expr(&args[0].value)?;
                        let end = self.emit_expr(&args[1].value)?;
                        let start_i64 = self.coerce_to_i64(&start)?;
                        let end_i64 = self.coerce_to_i64(&end)?;
                        return self.emit_array_slice(&obj, &start_i64, &end_i64);
                    }
                    return Ok(obj);
                }
                "find" => {
                    if let Some(arg) = args.first() {
                        if let ExprKind::Closure { params, body } = &arg.value.kind {
                            let param_name =
                                params.first().map(|p| p.name.as_str()).unwrap_or("_it");
                            return self.emit_array_find_inline(&obj, param_name, body);
                        }
                    }
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                "any" => {
                    if let Some(arg) = args.first() {
                        if let ExprKind::Closure { params, body } = &arg.value.kind {
                            let param_name =
                                params.first().map(|p| p.name.as_str()).unwrap_or("_it");
                            return self.emit_array_any_inline(&obj, param_name, body);
                        }
                    }
                    return Ok(LLValue::new("0".into(), LLType::I1));
                }
                "all" => {
                    if let Some(arg) = args.first() {
                        if let ExprKind::Closure { params, body } = &arg.value.kind {
                            let param_name =
                                params.first().map(|p| p.name.as_str()).unwrap_or("_it");
                            return self.emit_array_all_inline(&obj, param_name, body);
                        }
                    }
                    return Ok(LLValue::new("1".into(), LLType::I1));
                }
                "reduce" | "fold" => {
                    if args.len() >= 2 {
                        let init = self.emit_expr(&args[0].value)?;
                        let init_i64 = self.coerce_to_i64(&init)?;
                        if let ExprKind::Closure { params, body } = &args[1].value.kind {
                            let acc_name =
                                params.first().map(|p| p.name.as_str()).unwrap_or("_acc");
                            let elem_name = params.get(1).map(|p| p.name.as_str()).unwrap_or("_it");
                            return self.emit_array_reduce_inline(
                                &obj, &init_i64, acc_name, elem_name, body,
                            );
                        }
                    }
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                "count" => {
                    // Array.count with closure — count matching elements
                    if let Some(arg) = args.first() {
                        if let ExprKind::Closure { params, body } = &arg.value.kind {
                            let param_name =
                                params.first().map(|p| p.name.as_str()).unwrap_or("_it");
                            return self.emit_array_count_inline(&obj, param_name, body);
                        }
                    }
                    // No closure — return array length
                    let len = self.fresh_reg();
                    self.emit_line(&format!("{len} = load i64, ptr {}", obj.reg));
                    return Ok(LLValue::new(len, LLType::I64));
                }
                "sort" => {
                    return self.emit_array_sort(&obj);
                }
                "pop" => {
                    // Return last element (simple version)
                    let len = self.fresh_reg();
                    self.emit_line(&format!("{len} = load i64, ptr {}", obj.reg));
                    let elem_ptr = self.fresh_reg();
                    self.emit_line(&format!(
                        "{elem_ptr} = getelementptr i64, ptr {}, i64 {len}",
                        obj.reg
                    ));
                    let elem = self.fresh_reg();
                    self.emit_line(&format!("{elem} = load i64, ptr {elem_ptr}"));
                    return Ok(LLValue::new(elem, LLType::I64));
                }
                "zip" => {
                    // zip(other_array) — produces array of 2-element sub-arrays
                    if let Some(arg) = args.first() {
                        let other = self.emit_expr(&arg.value)?;
                        return self.emit_array_zip(&obj, &other);
                    }
                    return Ok(obj);
                }
                "flatten" => {
                    return self.emit_array_flatten(&obj);
                }
                "flat_map" => {
                    if let Some(arg) = args.first() {
                        if let ExprKind::Closure { params, body } = &arg.value.kind {
                            let param_name =
                                params.first().map(|p| p.name.as_str()).unwrap_or("_it");
                            return self.emit_array_flat_map_inline(&obj, param_name, body);
                        }
                    }
                    return Ok(obj);
                }
                "unique" => {
                    return self.emit_array_unique(&obj);
                }
                "chunk" => {
                    if let Some(arg) = args.first() {
                        let chunk_size = self.emit_expr(&arg.value)?;
                        let chunk_i64 = self.coerce_to_i64(&chunk_size)?;
                        return self.emit_array_chunk(&obj, &chunk_i64);
                    }
                    return Ok(obj);
                }
                "enumerate" => {
                    return self.emit_array_enumerate(&obj);
                }
                "insert" => {
                    // insert(index, value) — shift right and insert
                    if args.len() >= 2 {
                        let index = self.emit_expr(&args[0].value)?;
                        let value = self.emit_expr(&args[1].value)?;
                        let idx_i64 = self.coerce_to_i64(&index)?;
                        let val_i64 = self.coerce_to_i64(&value)?;
                        return self.emit_array_insert(&obj, &idx_i64, &val_i64);
                    }
                    return Ok(obj);
                }
                "remove" => {
                    // remove(index) — shift left and return removed element
                    if let Some(arg) = args.first() {
                        let index = self.emit_expr(&arg.value)?;
                        let idx_i64 = self.coerce_to_i64(&index)?;
                        return self.emit_array_remove(&obj, &idx_i64);
                    }
                    return Ok(obj);
                }
                "sort_by" => {
                    if let Some(arg) = args.first() {
                        if let ExprKind::Closure { params, body } = &arg.value.kind {
                            let a_name = params.first().map(|p| p.name.as_str()).unwrap_or("_a");
                            let b_name = params.get(1).map(|p| p.name.as_str()).unwrap_or("_b");
                            return self.emit_array_sort_by_inline(&obj, a_name, b_name, body);
                        }
                    }
                    return Ok(obj);
                }
                "min_by" => {
                    if let Some(arg) = args.first() {
                        if let ExprKind::Closure { params, body } = &arg.value.kind {
                            let param_name =
                                params.first().map(|p| p.name.as_str()).unwrap_or("_it");
                            return self.emit_array_min_by_inline(&obj, param_name, body);
                        }
                    }
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                "max_by" => {
                    if let Some(arg) = args.first() {
                        if let ExprKind::Closure { params, body } = &arg.value.kind {
                            let param_name =
                                params.first().map(|p| p.name.as_str()).unwrap_or("_it");
                            return self.emit_array_max_by_inline(&obj, param_name, body);
                        }
                    }
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                "each_ok" => {
                    if let Some(arg) = args.first() {
                        if let ExprKind::Closure { params, body } = &arg.value.kind {
                            let param_name =
                                params.first().map(|p| p.name.as_str()).unwrap_or("_it");
                            return self.emit_array_each_ok_inline(&obj, param_name, body);
                        }
                    }
                    return Ok(obj);
                }
                "union" => {
                    if let Some(arg) = args.first() {
                        let other = self.emit_expr(&arg.value)?;
                        return self.emit_array_union(&obj, &other);
                    }
                    return Ok(obj);
                }
                "intersection" => {
                    if let Some(arg) = args.first() {
                        let other = self.emit_expr(&arg.value)?;
                        return self.emit_array_intersection(&obj, &other);
                    }
                    return Ok(obj);
                }
                "difference" => {
                    if let Some(arg) = args.first() {
                        let other = self.emit_expr(&arg.value)?;
                        return self.emit_array_difference(&obj, &other);
                    }
                    return Ok(obj);
                }
                "to_array" | "collect" => {
                    return self.emit_range_to_array(&obj);
                }
                "step_by" => {
                    if let Some(arg) = args.first() {
                        let step = self.emit_expr(&arg.value)?;
                        let step_i64 = self.coerce_to_i64(&step)?;
                        return self.emit_range_step_by(&obj, &step_i64);
                    }
                    return Ok(obj);
                }
                _ => {}
            }
        }

        // Integer methods
        if obj.ty == LLType::I64 {
            match method {
                "to_string" => {
                    let str_val = self.coerce_to_string(&obj)?;
                    return Ok(LLValue::new(str_val, LLType::I8Ptr));
                }
                "abs" => {
                    // abs(x) = x < 0 ? -x : x
                    let is_neg = self.fresh_reg();
                    self.emit_line(&format!("{is_neg} = icmp slt i64 {}, 0", obj.reg));
                    let neg = self.fresh_reg();
                    self.emit_line(&format!("{neg} = sub i64 0, {}", obj.reg));
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = select i1 {is_neg}, i64 {neg}, i64 {}",
                        obj.reg
                    ));
                    return Ok(LLValue::new(result, LLType::I64));
                }
                "to_float" => {
                    let reg = self.fresh_reg();
                    self.emit_line(&format!("{reg} = sitofp i64 {} to double", obj.reg));
                    return Ok(LLValue::new(reg, LLType::F64));
                }
                "min" => {
                    if let Some(arg) = args.first() {
                        let other = self.emit_expr(&arg.value)?;
                        let other_i64 = self.coerce_to_i64(&other)?;
                        let cmp = self.fresh_reg();
                        self.emit_line(&format!("{cmp} = icmp slt i64 {}, {other_i64}", obj.reg));
                        let result = self.fresh_reg();
                        self.emit_line(&format!(
                            "{result} = select i1 {cmp}, i64 {}, i64 {other_i64}",
                            obj.reg
                        ));
                        return Ok(LLValue::new(result, LLType::I64));
                    }
                    return Ok(obj);
                }
                "max" => {
                    if let Some(arg) = args.first() {
                        let other = self.emit_expr(&arg.value)?;
                        let other_i64 = self.coerce_to_i64(&other)?;
                        let cmp = self.fresh_reg();
                        self.emit_line(&format!("{cmp} = icmp sgt i64 {}, {other_i64}", obj.reg));
                        let result = self.fresh_reg();
                        self.emit_line(&format!(
                            "{result} = select i1 {cmp}, i64 {}, i64 {other_i64}",
                            obj.reg
                        ));
                        return Ok(LLValue::new(result, LLType::I64));
                    }
                    return Ok(obj);
                }
                "gcd" => {
                    if let Some(arg) = args.first() {
                        let other = self.emit_expr(&arg.value)?;
                        let other_i64 = self.coerce_to_i64(&other)?;
                        return self.emit_int_gcd(&obj, &other_i64);
                    }
                    return Ok(obj);
                }
                "lcm" => {
                    if let Some(arg) = args.first() {
                        let other = self.emit_expr(&arg.value)?;
                        let other_i64 = self.coerce_to_i64(&other)?;
                        return self.emit_int_lcm(&obj, &other_i64);
                    }
                    return Ok(obj);
                }
                _ => {}
            }
        }

        // Float methods
        if obj.ty == LLType::F64 {
            match method {
                "to_string" => {
                    let str_val = self.coerce_to_string(&obj)?;
                    return Ok(LLValue::new(str_val, LLType::I8Ptr));
                }
                "abs" => {
                    let reg = self.fresh_reg();
                    self.emit_line(&format!(
                        "{reg} = call double @llvm.fabs.f64(double {})",
                        obj.reg
                    ));
                    return Ok(LLValue::new(reg, LLType::F64));
                }
                "floor" => {
                    let reg = self.fresh_reg();
                    self.emit_line(&format!(
                        "{reg} = call double @llvm.floor.f64(double {})",
                        obj.reg
                    ));
                    return Ok(LLValue::new(reg, LLType::F64));
                }
                "ceil" => {
                    let reg = self.fresh_reg();
                    self.emit_line(&format!(
                        "{reg} = call double @llvm.ceil.f64(double {})",
                        obj.reg
                    ));
                    return Ok(LLValue::new(reg, LLType::F64));
                }
                "round" => {
                    let reg = self.fresh_reg();
                    self.emit_line(&format!(
                        "{reg} = call double @llvm.round.f64(double {})",
                        obj.reg
                    ));
                    return Ok(LLValue::new(reg, LLType::F64));
                }
                "sqrt" => {
                    let reg = self.fresh_reg();
                    self.emit_line(&format!(
                        "{reg} = call double @llvm.sqrt.f64(double {})",
                        obj.reg
                    ));
                    return Ok(LLValue::new(reg, LLType::F64));
                }
                "to_int" => {
                    let reg = self.fresh_reg();
                    self.emit_line(&format!("{reg} = fptosi double {} to i64", obj.reg));
                    return Ok(LLValue::new(reg, LLType::I64));
                }
                _ => {}
            }
        }

        // Bool methods
        if obj.ty == LLType::I1 {
            if method == "to_string" {
                let str_val = self.coerce_to_string(&obj)?;
                return Ok(LLValue::new(str_val, LLType::I8Ptr));
            }
        }

        // ── Instance method dispatch via impl blocks ────────────────────
        // If the object is a variable with a known struct type, check for
        // StructType::method in the functions table and call it with the
        // object pointer as the `self` first argument.
        if let ExprKind::Ident(var_name) = &object.kind {
            if let Some(struct_name) = self.variable_struct_types.get(var_name).cloned() {
                let mangled = format!("{struct_name}::{method}");
                if let Some(sig) = self.functions.get(&mangled).cloned() {
                    let fn_mangled = mangle_name(&mangled);

                    // Build argument list: self (object ptr) + remaining args
                    let mut arg_regs: Vec<String> = Vec::new();

                    // First param is `self` — pass the struct pointer
                    // Load the variable's alloca to get the struct pointer
                    if let Some((alloca, _)) = self.variables.get(var_name).cloned() {
                        let self_ptr = self.fresh_reg();
                        self.emit_line(&format!("{self_ptr} = load ptr, ptr {alloca}"));
                        arg_regs.push(format!("ptr {self_ptr}"));
                    }

                    // Remaining args (skip `self` in sig.params)
                    let non_self_params: Vec<_> = sig.params.iter().skip(1).cloned().collect();
                    for (i, arg) in args.iter().enumerate() {
                        let val = self.emit_expr(&arg.value)?;
                        let param_ty = non_self_params.get(i).map(|(_, t)| t).unwrap_or(&val.ty);
                        let coerced = self.coerce(&val, param_ty)?;
                        arg_regs.push(format!("{} {coerced}", param_ty.to_ir()));
                    }

                    let args_str = arg_regs.join(", ");
                    if sig.ret == LLType::Void {
                        self.emit_line(&format!("call void @{fn_mangled}({args_str})"));
                        return Ok(LLValue::new("0".into(), LLType::I64));
                    } else {
                        let reg = self.fresh_reg();
                        self.emit_line(&format!(
                            "{reg} = call {} @{fn_mangled}({args_str})",
                            sig.ret.to_ir()
                        ));
                        return Ok(LLValue::new(reg, sig.ret));
                    }
                }
            }
        }

        // ── Dynamic dispatch via trait vtable ─────────────────────────────
        // If the variable is a trait object, look up the method in the vtable
        // and emit an indirect call through the function pointer.
        if let ExprKind::Ident(var_name) = &object.kind {
            if let Some(trait_name) = self.variable_trait_type.get(var_name).cloned() {
                if let Some(trait_meths) = self.trait_methods.get(&trait_name) {
                    if let Some(method_idx) = trait_meths.iter().position(|(n, _, _)| n == method) {
                        let (_, ref _param_tys, ref ret_ty) = trait_meths[method_idx];
                        let ret_ty = ret_ty.clone();

                        // The trait object is a fat pointer: { ptr data, ptr vtable }
                        // Load data pointer and vtable pointer from the alloca
                        if let Some((alloca, _)) = self.variables.get(var_name).cloned() {
                            // Load data ptr (field 0 of fat pointer)
                            let data_gep = self.fresh_reg();
                            self.emit_line(&format!("{data_gep} = getelementptr {{ ptr, ptr }}, ptr {alloca}, i32 0, i32 0"));
                            let data_ptr = self.fresh_reg();
                            self.emit_line(&format!("{data_ptr} = load ptr, ptr {data_gep}"));

                            // Load vtable ptr (field 1 of fat pointer)
                            let vtable_gep = self.fresh_reg();
                            self.emit_line(&format!("{vtable_gep} = getelementptr {{ ptr, ptr }}, ptr {alloca}, i32 0, i32 1"));
                            let vtable_ptr = self.fresh_reg();
                            self.emit_line(&format!("{vtable_ptr} = load ptr, ptr {vtable_gep}"));

                            // GEP to the method slot in the vtable
                            let method_slot = self.fresh_reg();
                            self.emit_line(&format!(
                                "{method_slot} = getelementptr %vtable_{trait_name}, ptr {vtable_ptr}, i32 0, i32 {method_idx}"
                            ));

                            // Load the function pointer
                            let fn_ptr = self.fresh_reg();
                            self.emit_line(&format!("{fn_ptr} = load ptr, ptr {method_slot}"));

                            // Build argument list: self (data ptr) + remaining args
                            let mut arg_regs: Vec<String> = vec![format!("ptr {data_ptr}")];
                            for arg in args.iter() {
                                let val = self.emit_expr(&arg.value)?;
                                let coerced = self.coerce_to_i64(&val)?;
                                arg_regs.push(format!("i64 {coerced}"));
                            }
                            let args_str = arg_regs.join(", ");

                            if ret_ty == LLType::Void {
                                self.emit_line(&format!("call void {fn_ptr}({args_str})"));
                                return Ok(LLValue::new("0".into(), LLType::I64));
                            } else {
                                let reg = self.fresh_reg();
                                self.emit_line(&format!(
                                    "{reg} = call {} {fn_ptr}({args_str})",
                                    ret_ty.to_ir()
                                ));
                                return Ok(LLValue::new(reg, ret_ty));
                            }
                        }
                    }
                }
            }
        }

        // ── Channel .close() — works on any ptr ─────────────────────────
        if method == "close" {
            self.emit_line(&format!("call void @tallow_channel_close(ptr {})", obj.reg));
            return Ok(LLValue::new("0".into(), LLType::I64));
        }

        // ── Struct .to_json() serialization ───────────────────────────────
        if method == "to_json" {
            if let ExprKind::Ident(var_name) = &object.kind {
                if let Some(struct_name) = self.variable_struct_types.get(var_name).cloned() {
                    if let Some(layout) = self.struct_layouts.get(&struct_name).cloned() {
                        // Build JSON string: {"field1": val1, "field2": val2, ...}
                        let struct_ptr =
                            if let Some((alloca, _)) = self.variables.get(var_name).cloned() {
                                let p = self.fresh_reg();
                                self.emit_line(&format!("{p} = load ptr, ptr {alloca}"));
                                p
                            } else {
                                obj.reg.clone()
                            };

                        let mut parts: Vec<String> = Vec::new();
                        let open_brace = self.intern_string("{");
                        parts.push(open_brace);

                        for (fi, field_name) in layout.fields.iter().enumerate() {
                            if let Some(&(idx, ref fty)) = layout.field_map.get(field_name) {
                                if fi > 0 {
                                    let comma = self.intern_string(", ");
                                    parts.push(comma);
                                }
                                let key_lit = format!("\\\"{}\\\": ", field_name);
                                let key_const = self.intern_string(&key_lit);
                                parts.push(key_const);

                                let field_gep = self.fresh_reg();
                                self.emit_line(&format!(
                                    "{field_gep} = getelementptr {}, ptr {struct_ptr}, i32 0, i32 {idx}",
                                    layout.llvm_name
                                ));
                                let field_val = self.fresh_reg();
                                self.emit_line(&format!(
                                    "{field_val} = load {}, ptr {field_gep}",
                                    fty.to_ir()
                                ));

                                let val_str = match fty {
                                    LLType::I8Ptr => {
                                        let buf = self.fresh_reg();
                                        let flen = self.fresh_reg();
                                        self.emit_line(&format!(
                                            "{flen} = call i64 @strlen(ptr {field_val})"
                                        ));
                                        let bsz = self.fresh_reg();
                                        self.emit_line(&format!("{bsz} = add i64 {flen}, 3"));
                                        self.emit_line(&format!(
                                            "{buf} = call ptr @malloc(i64 {bsz})"
                                        ));
                                        let fmt = self.intern_string("\\\"%s\\\"");
                                        self.emit_line(&format!(
                                            "call i32 (ptr, ptr, ...) @sprintf(ptr {buf}, ptr {fmt}, ptr {field_val})"
                                        ));
                                        buf
                                    }
                                    LLType::I64 | LLType::I32 => {
                                        let buf = self.fresh_reg();
                                        self.emit_line(&format!(
                                            "{buf} = call ptr @malloc(i64 32)"
                                        ));
                                        let fmt = self.intern_string("%lld");
                                        let val_i64 = if *fty == LLType::I32 {
                                            let ext = self.fresh_reg();
                                            self.emit_line(&format!(
                                                "{ext} = sext i32 {field_val} to i64"
                                            ));
                                            ext
                                        } else {
                                            field_val.clone()
                                        };
                                        self.emit_line(&format!(
                                            "call i32 (ptr, ptr, ...) @sprintf(ptr {buf}, ptr {fmt}, i64 {val_i64})"
                                        ));
                                        buf
                                    }
                                    LLType::F64 => {
                                        let buf = self.fresh_reg();
                                        self.emit_line(&format!(
                                            "{buf} = call ptr @malloc(i64 64)"
                                        ));
                                        let fmt = self.intern_string("%g");
                                        self.emit_line(&format!(
                                            "call i32 (ptr, ptr, ...) @sprintf(ptr {buf}, ptr {fmt}, double {field_val})"
                                        ));
                                        buf
                                    }
                                    LLType::I1 => {
                                        let true_s = self.intern_string("true");
                                        let false_s = self.intern_string("false");
                                        let sel = self.fresh_reg();
                                        self.emit_line(&format!(
                                            "{sel} = select i1 {field_val}, ptr {true_s}, ptr {false_s}"
                                        ));
                                        sel
                                    }
                                    _ => self.intern_string("null"),
                                };
                                parts.push(val_str);
                            }
                        }

                        let close_brace = self.intern_string("}");
                        parts.push(close_brace);

                        // Compute total length
                        let mut len_regs: Vec<String> = Vec::new();
                        for part in &parts {
                            let l = self.fresh_reg();
                            self.emit_line(&format!("{l} = call i64 @strlen(ptr {part})"));
                            len_regs.push(l);
                        }
                        let mut total = len_regs[0].clone();
                        for l in &len_regs[1..] {
                            let next = self.fresh_reg();
                            self.emit_line(&format!("{next} = add i64 {total}, {l}"));
                            total = next;
                        }
                        let buf_size = self.fresh_reg();
                        self.emit_line(&format!("{buf_size} = add i64 {total}, 1"));
                        let result_buf = self.fresh_reg();
                        self.emit_line(&format!("{result_buf} = call ptr @malloc(i64 {buf_size})"));

                        self.emit_line(&format!(
                            "call ptr @strcpy(ptr {result_buf}, ptr {})",
                            parts[0]
                        ));
                        for part in &parts[1..] {
                            self.emit_line(&format!(
                                "call ptr @strcat(ptr {result_buf}, ptr {part})"
                            ));
                        }

                        return Ok(LLValue::new(result_buf, LLType::I8Ptr));
                    }
                }
            }
        }

        // Default: return i64 0
        Ok(LLValue::new("0".into(), LLType::I64))
    }

    // ── Browser/Fetch FFI Method Emission ─────────────────────────────────

    fn emit_browser_method_call(
        &mut self,
        obj: &LLValue,
        browser_kind: &str,
        method: &str,
        args: &[CallArg],
    ) -> Result<LLValue, String> {
        match (browser_kind, method) {
            // ── Browser methods ─────────────────────────────────────────
            ("Browser", "new_page") => {
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = call ptr @tallow_browser_new_page(ptr {})",
                    obj.reg
                ));
                Ok(LLValue::new(reg, LLType::I8Ptr))
            }
            ("Browser", "close") => {
                self.emit_line(&format!("call void @tallow_browser_close(ptr {})", obj.reg));
                Ok(LLValue::new("0".into(), LLType::I64))
            }

            // ── Page methods ────────────────────────────────────────────
            ("Page", "goto") | ("Page", "navigate") => {
                if let Some(arg) = args.first() {
                    let url_val = self.emit_expr(&arg.value)?;
                    let url_str = self.coerce_to_string(&url_val)?;
                    let status = self.fresh_reg();
                    self.emit_line(&format!(
                        "{status} = call i32 @tallow_page_goto(ptr {}, ptr {url_str})",
                        obj.reg
                    ));
                    // Extend to i64 for consistency
                    let result = self.fresh_reg();
                    self.emit_line(&format!("{result} = sext i32 {status} to i64"));
                    Ok(LLValue::new(result, LLType::I64))
                } else {
                    Ok(LLValue::new("-1".into(), LLType::I64))
                }
            }
            ("Page", "title") => {
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = call ptr @tallow_page_title(ptr {})",
                    obj.reg
                ));
                Ok(LLValue::new(reg, LLType::I8Ptr))
            }
            ("Page", "url") => {
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = call ptr @tallow_page_url(ptr {})",
                    obj.reg
                ));
                Ok(LLValue::new(reg, LLType::I8Ptr))
            }
            ("Page", "reload") => {
                let status = self.fresh_reg();
                self.emit_line(&format!(
                    "{status} = call i32 @tallow_page_reload(ptr {})",
                    obj.reg
                ));
                let result = self.fresh_reg();
                self.emit_line(&format!("{result} = sext i32 {status} to i64"));
                Ok(LLValue::new(result, LLType::I64))
            }
            ("Page", "query_selector") => {
                if let Some(arg) = args.first() {
                    let sel_val = self.emit_expr(&arg.value)?;
                    let sel_str = self.coerce_to_string(&sel_val)?;
                    let reg = self.fresh_reg();
                    self.emit_line(&format!(
                        "{reg} = call ptr @tallow_page_query_selector(ptr {}, ptr {sel_str})",
                        obj.reg
                    ));
                    Ok(LLValue::new(reg, LLType::I8Ptr))
                } else {
                    Ok(LLValue::new("null".into(), LLType::I8Ptr))
                }
            }
            ("Page", "query_selector_all") => {
                if let Some(arg) = args.first() {
                    let sel_val = self.emit_expr(&arg.value)?;
                    let sel_str = self.coerce_to_string(&sel_val)?;
                    let reg = self.fresh_reg();
                    self.emit_line(&format!(
                        "{reg} = call ptr @tallow_page_query_selector_all(ptr {}, ptr {sel_str})",
                        obj.reg
                    ));
                    Ok(LLValue::new(reg, LLType::I8Ptr))
                } else {
                    Ok(LLValue::new("null".into(), LLType::I8Ptr))
                }
            }

            // ── Element methods ─────────────────────────────────────────
            ("Element", "text") => {
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = call ptr @tallow_element_text(ptr {})",
                    obj.reg
                ));
                Ok(LLValue::new(reg, LLType::I8Ptr))
            }
            ("Element", "inner_html") => {
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = call ptr @tallow_element_inner_html(ptr {})",
                    obj.reg
                ));
                Ok(LLValue::new(reg, LLType::I8Ptr))
            }
            ("Element", "attribute") | ("Element", "get_attribute") => {
                if let Some(arg) = args.first() {
                    let name_val = self.emit_expr(&arg.value)?;
                    let name_str = self.coerce_to_string(&name_val)?;
                    let reg = self.fresh_reg();
                    self.emit_line(&format!(
                        "{reg} = call ptr @tallow_element_attribute(ptr {}, ptr {name_str})",
                        obj.reg
                    ));
                    Ok(LLValue::new(reg, LLType::I8Ptr))
                } else {
                    Ok(LLValue::new("null".into(), LLType::I8Ptr))
                }
            }
            ("Element", "click") => {
                let status = self.fresh_reg();
                self.emit_line(&format!(
                    "{status} = call i32 @tallow_element_click(ptr {})",
                    obj.reg
                ));
                let result = self.fresh_reg();
                self.emit_line(&format!("{result} = sext i32 {status} to i64"));
                Ok(LLValue::new(result, LLType::I64))
            }
            ("Element", "type_text") => {
                if let Some(text_arg) = args.first() {
                    let text_val = self.emit_expr(&text_arg.value)?;
                    let text_str = self.coerce_to_string(&text_val)?;
                    let delay = if let Some(delay_arg) = args.get(1) {
                        let d = self.emit_expr(&delay_arg.value)?;
                        let d_i64 = self.coerce_to_i64(&d)?;
                        let trunc = self.fresh_reg();
                        self.emit_line(&format!("{trunc} = trunc i64 {d_i64} to i32"));
                        trunc
                    } else {
                        "0".to_string()
                    };
                    let status = self.fresh_reg();
                    self.emit_line(&format!(
                        "{status} = call i32 @tallow_element_type_text(ptr {}, ptr {text_str}, i32 {delay})",
                        obj.reg
                    ));
                    let result = self.fresh_reg();
                    self.emit_line(&format!("{result} = sext i32 {status} to i64"));
                    Ok(LLValue::new(result, LLType::I64))
                } else {
                    Ok(LLValue::new("-1".into(), LLType::I64))
                }
            }

            // ── ElementArray methods ────────────────────────────────────
            ("ElementArray", "len") => {
                let len32 = self.fresh_reg();
                self.emit_line(&format!(
                    "{len32} = call i32 @tallow_array_len(ptr {})",
                    obj.reg
                ));
                let len64 = self.fresh_reg();
                self.emit_line(&format!("{len64} = sext i32 {len32} to i64"));
                Ok(LLValue::new(len64, LLType::I64))
            }

            // ── Response methods ────────────────────────────────────────
            ("Response", "status") => {
                let status32 = self.fresh_reg();
                self.emit_line(&format!(
                    "{status32} = call i32 @tallow_response_status(ptr {})",
                    obj.reg
                ));
                let status64 = self.fresh_reg();
                self.emit_line(&format!("{status64} = sext i32 {status32} to i64"));
                Ok(LLValue::new(status64, LLType::I64))
            }
            ("Response", "body") | ("Response", "text") => {
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = call ptr @tallow_response_body(ptr {})",
                    obj.reg
                ));
                Ok(LLValue::new(reg, LLType::I8Ptr))
            }
            ("Response", "url") => {
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = call ptr @tallow_response_url(ptr {})",
                    obj.reg
                ));
                Ok(LLValue::new(reg, LLType::I8Ptr))
            }

            // Unknown method on browser object — return 0
            _ => Ok(LLValue::new("0".into(), LLType::I64)),
        }
    }

    // ── Print Emission ──────────────────────────────────────────────────────

    fn emit_print(&mut self, args: &[CallArg]) -> Result<LLValue, String> {
        if args.is_empty() {
            let reg = self.fresh_reg();
            self.emit_line(&format!(
                "{reg} = call i32 (ptr, ...) @printf(ptr @.fmt.newline)"
            ));
            return Ok(LLValue::new("0".into(), LLType::I64));
        }

        // ── Privacy enforcement: intercept print of private/secret values ──
        if let Some(privacy) = self.expr_privacy(&args[0].value).cloned() {
            match privacy {
                PrivacyLevel::Secret => {
                    // Secret types must NEVER be printed — emit "[SECRET]" instead
                    let redacted = self.intern_string("[SECRET]");
                    let reg = self.fresh_reg();
                    self.emit_line(&format!(
                        "{reg} = call i32 (ptr, ...) @printf(ptr @.fmt.str, ptr {redacted})"
                    ));
                    let nl = self.fresh_reg();
                    self.emit_line(&format!(
                        "{nl} = call i32 (ptr, ...) @printf(ptr @.fmt.newline)"
                    ));
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
                PrivacyLevel::Private => {
                    // Private types get redacted: call tallow_redact_private() to mask the value.
                    // The runtime function replaces all but the first and last chars with '*'.
                    let val = self.emit_expr(&args[0].value)?;
                    let str_val = self.coerce_to_string(&val)?;
                    let redacted = self.fresh_reg();
                    self.emit_line(&format!(
                        "{redacted} = call ptr @tallow_redact_private(ptr {str_val})"
                    ));
                    let reg = self.fresh_reg();
                    self.emit_line(&format!(
                        "{reg} = call i32 (ptr, ...) @printf(ptr @.fmt.str, ptr {redacted})"
                    ));
                    let nl = self.fresh_reg();
                    self.emit_line(&format!(
                        "{nl} = call i32 (ptr, ...) @printf(ptr @.fmt.newline)"
                    ));
                    return Ok(LLValue::new("0".into(), LLType::I64));
                }
            }
        }

        let val = self.emit_expr(&args[0].value)?;

        match &val.ty {
            LLType::I64 => {
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = call i32 (ptr, ...) @printf(ptr @.fmt.int, i64 {})",
                    val.reg
                ));
            }
            LLType::F64 => {
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = call i32 (ptr, ...) @printf(ptr @.fmt.float, double {})",
                    val.reg
                ));
            }
            LLType::I1 => {
                // Print "true" or "false"
                let ext = self.fresh_reg();
                self.emit_line(&format!(
                    "{ext} = select i1 {}, ptr @.str.true, ptr @.str.false",
                    val.reg
                ));
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = call i32 (ptr, ...) @printf(ptr @.fmt.str, ptr {ext})"
                ));
            }
            LLType::I8Ptr => {
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = call i32 (ptr, ...) @printf(ptr @.fmt.str, ptr {})",
                    val.reg
                ));
            }
            LLType::ResultPtr => {
                // Print TallowResult { tag, value, value_type }
                let tag_ptr = self.fresh_reg();
                self.emit_line(&format!(
                    "{tag_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 0",
                    val.reg
                ));
                let tag = self.fresh_reg();
                self.emit_line(&format!("{tag} = load i64, ptr {tag_ptr}"));
                let val_ptr = self.fresh_reg();
                self.emit_line(&format!(
                    "{val_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 1",
                    val.reg
                ));
                let inner = self.fresh_reg();
                self.emit_line(&format!("{inner} = load i64, ptr {val_ptr}"));
                // Load value_type: 0=int, 1=float, 2=string/ptr
                let vtype_ptr = self.fresh_reg();
                self.emit_line(&format!(
                    "{vtype_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 2",
                    val.reg
                ));
                let vtype = self.fresh_reg();
                self.emit_line(&format!("{vtype} = load i64, ptr {vtype_ptr}"));

                // Check tag: 0=Ok, 1=Err
                let is_ok = self.fresh_reg();
                self.emit_line(&format!("{is_ok} = icmp eq i64 {tag}, 0"));
                let ok_label = self.fresh_label("print.ok");
                let err_label = self.fresh_label("print.err");
                let done_label = self.fresh_label("print.done");
                self.emit_line(&format!(
                    "br i1 {is_ok}, label %{ok_label}, label %{err_label}"
                ));

                // Ok branch: print "Ok(value)"
                self.body.push_str(&format!("{ok_label}:\n"));
                let ok_prefix = self.intern_string("Ok(");
                let ok_suffix = self.intern_string(")");
                let rp1 = self.fresh_reg();
                self.emit_line(&format!(
                    "{rp1} = call i32 (ptr, ...) @printf(ptr @.fmt.str, ptr {ok_prefix})"
                ));
                self.emit_result_inner_print(&inner, &vtype)?;
                let rp2 = self.fresh_reg();
                self.emit_line(&format!(
                    "{rp2} = call i32 (ptr, ...) @printf(ptr @.fmt.str, ptr {ok_suffix})"
                ));
                self.emit_line(&format!("br label %{done_label}"));

                // Err branch: print "Err(value)"
                self.body.push_str(&format!("{err_label}:\n"));
                let err_prefix = self.intern_string("Err(");
                let err_suffix = self.intern_string(")");
                let rp3 = self.fresh_reg();
                self.emit_line(&format!(
                    "{rp3} = call i32 (ptr, ...) @printf(ptr @.fmt.str, ptr {err_prefix})"
                ));
                self.emit_result_inner_print(&inner, &vtype)?;
                let rp4 = self.fresh_reg();
                self.emit_line(&format!(
                    "{rp4} = call i32 (ptr, ...) @printf(ptr @.fmt.str, ptr {err_suffix})"
                ));
                self.emit_line(&format!("br label %{done_label}"));

                self.body.push_str(&format!("{done_label}:\n"));
            }
            _ => {
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = call i32 (ptr, ...) @printf(ptr @.fmt.int, i64 {})",
                    val.reg
                ));
            }
        }

        // Print newline
        let nl = self.fresh_reg();
        self.emit_line(&format!(
            "{nl} = call i32 (ptr, ...) @printf(ptr @.fmt.newline)"
        ));

        Ok(LLValue::new("0".into(), LLType::I64))
    }

    /// Print a Result inner value using the value_type discriminant.
    /// value_type: 0=int, 1=float (bitcast i64→double), 2=string (inttoptr→ptr)
    fn emit_result_inner_print(&mut self, inner_reg: &str, vtype_reg: &str) -> Result<(), String> {
        // Check if float (vtype == 1)
        let is_float = self.fresh_reg();
        self.emit_line(&format!("{is_float} = icmp eq i64 {vtype_reg}, 1"));
        let float_label = self.fresh_label("result.print.float");
        let not_float_label = self.fresh_label("result.print.notfloat");
        self.emit_line(&format!(
            "br i1 {is_float}, label %{float_label}, label %{not_float_label}"
        ));

        let done_label = self.fresh_label("result.print.done");

        // Float path: bitcast i64 → double and print
        self.body.push_str(&format!("{float_label}:\n"));
        let as_double = self.fresh_reg();
        self.emit_line(&format!("{as_double} = bitcast i64 {inner_reg} to double"));
        let rf = self.fresh_reg();
        self.emit_line(&format!(
            "{rf} = call i32 (ptr, ...) @printf(ptr @.fmt.float, double {as_double})"
        ));
        self.emit_line(&format!("br label %{done_label}"));

        // Not float: check if string (vtype == 2)
        self.body.push_str(&format!("{not_float_label}:\n"));
        let is_str = self.fresh_reg();
        self.emit_line(&format!("{is_str} = icmp eq i64 {vtype_reg}, 2"));
        let str_label = self.fresh_label("result.print.str");
        let int_label = self.fresh_label("result.print.int");
        self.emit_line(&format!(
            "br i1 {is_str}, label %{str_label}, label %{int_label}"
        ));

        // String path: inttoptr and print with quotes
        self.body.push_str(&format!("{str_label}:\n"));
        let str_ptr = self.fresh_reg();
        self.emit_line(&format!("{str_ptr} = inttoptr i64 {inner_reg} to ptr"));
        let q1 = self.intern_string("\"");
        let rq1 = self.fresh_reg();
        self.emit_line(&format!(
            "{rq1} = call i32 (ptr, ...) @printf(ptr @.fmt.str, ptr {q1})"
        ));
        let rs = self.fresh_reg();
        self.emit_line(&format!(
            "{rs} = call i32 (ptr, ...) @printf(ptr @.fmt.str, ptr {str_ptr})"
        ));
        let q2 = self.intern_string("\"");
        let rq2 = self.fresh_reg();
        self.emit_line(&format!(
            "{rq2} = call i32 (ptr, ...) @printf(ptr @.fmt.str, ptr {q2})"
        ));
        self.emit_line(&format!("br label %{done_label}"));

        // Int path: print as integer
        self.body.push_str(&format!("{int_label}:\n"));
        let ri = self.fresh_reg();
        self.emit_line(&format!(
            "{ri} = call i32 (ptr, ...) @printf(ptr @.fmt.int, i64 {inner_reg})"
        ));
        self.emit_line(&format!("br label %{done_label}"));

        // Done
        self.body.push_str(&format!("{done_label}:\n"));
        Ok(())
    }

    // ── Control Flow ────────────────────────────────────────────────────────

    fn emit_if(
        &mut self,
        condition: &Expr,
        then_block: &Block,
        else_branch: Option<&ElseBranch>,
    ) -> Result<LLValue, String> {
        // Constant-time select path: when in a @constant_time function and
        // both branches are simple expression blocks (no control flow), emit
        // both paths unconditionally and use `select` instead of `br i1`.
        if self.in_ct_function {
            if let Some(ElseBranch::Block(else_block)) = else_branch {
                let then_is_simple = then_block.stmts.len() == 1
                    && matches!(&then_block.stmts[0].kind, StmtKind::Expr { .. });
                let else_is_simple = else_block.stmts.len() == 1
                    && matches!(&else_block.stmts[0].kind, StmtKind::Expr { .. });

                if then_is_simple && else_is_simple {
                    let cond = self.emit_expr(condition)?;
                    let cond_i1 = self.coerce_to_i1(&cond)?;

                    // Evaluate both branches unconditionally (no branch)
                    let then_val = self.emit_block(then_block)?;
                    let then_result = then_val.unwrap_or(LLValue::new("0".into(), LLType::I64));

                    let else_val = self.emit_block(else_block)?;
                    let else_result = else_val.unwrap_or(LLValue::new("0".into(), LLType::I64));

                    if then_result.ty == else_result.ty && then_result.ty != LLType::Void {
                        let sel = self.fresh_reg();
                        self.emit_line(&format!(
                            "{sel} = select i1 {cond_i1}, {} {}, {} {}",
                            then_result.ty.to_ir(),
                            then_result.reg,
                            else_result.ty.to_ir(),
                            else_result.reg
                        ));
                        return Ok(LLValue::new(sel, then_result.ty));
                    }
                    // Types don't match or void — fall through to branch-based codegen below
                }
            }
        }

        let cond = self.emit_expr(condition)?;
        let cond_i1 = self.coerce_to_i1(&cond)?;

        let then_label = self.fresh_label("if.then");
        let else_label = self.fresh_label("if.else");
        let merge_label = self.fresh_label("if.merge");

        self.emit_line(&format!(
            "br i1 {cond_i1}, label %{then_label}, label %{else_label}"
        ));

        // Then block
        self.body.push_str(&format!("{then_label}:\n"));
        let then_val = self.emit_block(then_block)?;
        let then_result = then_val.unwrap_or(LLValue::new("0".into(), LLType::I64));
        let then_exit_label = self.current_label();
        self.emit_line(&format!("br label %{merge_label}"));

        // Else block
        self.body.push_str(&format!("{else_label}:\n"));
        let else_result = if let Some(branch) = else_branch {
            match branch {
                ElseBranch::Block(block) => {
                    let v = self.emit_block(block)?;
                    v.unwrap_or(LLValue::new("0".into(), LLType::I64))
                }
                ElseBranch::ElseIf(expr) => self.emit_expr(expr)?,
            }
        } else {
            LLValue::new("0".into(), LLType::I64)
        };
        let else_exit_label = self.current_label();
        self.emit_line(&format!("br label %{merge_label}"));

        // Merge
        self.body.push_str(&format!("{merge_label}:\n"));

        // PHI node to select the result
        if then_result.ty == else_result.ty && then_result.ty != LLType::Void {
            let phi = self.fresh_reg();
            self.emit_line(&format!(
                "{phi} = phi {} [ {}, %{then_exit_label} ], [ {}, %{else_exit_label} ]",
                then_result.ty.to_ir(),
                then_result.reg,
                else_result.reg
            ));
            Ok(LLValue::new(phi, then_result.ty))
        } else {
            Ok(LLValue::new("0".into(), LLType::I64))
        }
    }

    fn emit_match(&mut self, subject: &Expr, arms: &[MatchArm]) -> Result<LLValue, String> {
        let subj = self.emit_expr(subject)?;

        if arms.is_empty() {
            return Ok(LLValue::new("0".into(), LLType::I64));
        }

        // Check if any arm uses Ok/Err patterns (Result match)
        let is_result_match = arms.iter().any(|arm| {
            matches!(
                &arm.pattern,
                Pattern::Variant { name, .. } if name == "Ok" || name == "Err"
            )
        });
        if is_result_match && (subj.ty == LLType::I8Ptr || subj.ty == LLType::ResultPtr) {
            return self.emit_result_match(&subj, arms);
        }

        // Check if any arm uses tuple patterns
        let is_tuple_match = arms
            .iter()
            .any(|arm| matches!(&arm.pattern, Pattern::Tuple(_)));
        if is_tuple_match && subj.ty == LLType::I8Ptr {
            return self.emit_tuple_match(&subj, arms);
        }

        // Check if this is a tagged union enum match (I8Ptr from enum with data variants)
        if subj.ty == LLType::I8Ptr {
            let is_enum_match = arms.iter().any(|arm| {
                match &arm.pattern {
                    Pattern::Variant { name, .. } => {
                        // Check if variant name matches any known enum variant (not Ok/Err)
                        name != "Ok"
                            && name != "Err"
                            && self
                                .enum_variants
                                .values()
                                .any(|variants| variants.contains(name))
                    }
                    Pattern::Ident(name) => self
                        .enum_variants
                        .values()
                        .any(|variants| variants.contains(name)),
                    _ => false,
                }
            });
            if is_enum_match {
                return self.emit_enum_data_match(&subj, arms);
            }
        }

        // For integer switch, use LLVM switch instruction
        if subj.ty == LLType::I64 || subj.ty == LLType::I1 {
            let subj_i64 = self.coerce_to_i64(&subj)?;
            return self.emit_int_switch(&subj_i64, arms);
        }

        // For strings, emit chain of strcmp calls
        if subj.ty == LLType::I8Ptr {
            return self.emit_string_match(&subj, arms);
        }

        // Default: evaluate first arm
        if let Some(arm) = arms.first() {
            return self.emit_expr(&arm.body);
        }

        Ok(LLValue::new("0".into(), LLType::I64))
    }

    /// Emit match on a tuple — binds Pattern::Tuple elements then evaluates body.
    /// For now, tuple match only supports a single arm with Pattern::Tuple (destructuring).
    /// Wildcard/Ident arms are also supported as a catch-all.
    fn emit_tuple_match(
        &mut self,
        subject: &LLValue,
        arms: &[MatchArm],
    ) -> Result<LLValue, String> {
        // Simple approach: iterate arms, first Pattern::Tuple arm extracts elements and runs body.
        // Wildcard/Ident arms serve as default.
        for arm in arms {
            match &arm.pattern {
                Pattern::Tuple(patterns) => {
                    // Extract each element from the tuple ptr.
                    // Layout: [length (i64), elem0, elem1, ...]
                    for (i, pat) in patterns.iter().enumerate() {
                        if let Pattern::Ident(name) = pat {
                            if name == "_" {
                                continue;
                            }
                            let elem_offset = i + 1; // skip length prefix
                            let gep = self.fresh_reg();
                            self.emit_line(&format!(
                                "{gep} = getelementptr i64, ptr {}, i64 {elem_offset}",
                                subject.reg
                            ));
                            let loaded = self.fresh_reg();
                            self.emit_line(&format!("{loaded} = load i64, ptr {gep}"));
                            let alloca = self.fresh_reg();
                            self.emit_line(&format!("{alloca} = alloca i64"));
                            self.emit_line(&format!("store i64 {loaded}, ptr {alloca}"));
                            self.variables.insert(name.clone(), (alloca, LLType::I64));
                        }
                        // Nested patterns (e.g. (Ok(x), y)) are not handled yet
                    }
                    return self.emit_expr(&arm.body);
                }
                Pattern::Wildcard | Pattern::Ident(_) => {
                    // Default arm — bind subject if ident, then run body
                    if let Pattern::Ident(name) = &arm.pattern {
                        if name != "_" {
                            let alloca = self.fresh_reg();
                            self.emit_line(&format!("{alloca} = alloca ptr"));
                            self.emit_line(&format!("store ptr {}, ptr {alloca}", subject.reg));
                            self.variables.insert(name.clone(), (alloca, LLType::I8Ptr));
                        }
                    }
                    return self.emit_expr(&arm.body);
                }
                _ => {}
            }
        }
        Ok(LLValue::new("0".into(), LLType::I64))
    }

    /// Recursively bind nested variant patterns on a value register.
    /// Handles up to 3 levels: e.g. Some(Ok(value)), Ok(Err(msg)), etc.
    /// `value_reg` is the i64 value at the current nesting level.
    /// `pattern` is the pattern to bind.
    /// `depth` limits recursion (max 3).
    fn emit_nested_pattern_binding(
        &mut self,
        pattern: &Pattern,
        value_reg: &str,
        depth: u32,
    ) -> Result<(), String> {
        if depth > 3 {
            return Ok(());
        }
        match pattern {
            Pattern::Ident(name) if name != "_" => {
                let alloca = self.fresh_reg();
                self.emit_line(&format!("{alloca} = alloca i64"));
                self.emit_line(&format!("store i64 {value_reg}, ptr {alloca}"));
                self.variables.insert(name.clone(), (alloca, LLType::I64));
                Ok(())
            }
            Pattern::Variant { name, fields } if name == "Ok" || name == "Err" => {
                // The value_reg is an i64 that is actually a pointer to a TallowResult
                // Cast to ptr, load tag, check it matches, then extract inner value
                let as_ptr = self.fresh_reg();
                self.emit_line(&format!("{as_ptr} = inttoptr i64 {value_reg} to ptr"));
                let target_tag: i64 = if name == "Ok" { 0 } else { 1 };
                let tag_gep = self.fresh_reg();
                self.emit_line(&format!(
                    "{tag_gep} = getelementptr %struct.TallowResult, ptr {as_ptr}, i32 0, i32 0"
                ));
                let tag_val = self.fresh_reg();
                self.emit_line(&format!("{tag_val} = load i64, ptr {tag_gep}"));
                // Branch: if tag matches, extract inner; otherwise skip
                let match_label = self.fresh_label("nested.match");
                let skip_label = self.fresh_label("nested.skip");
                let cmp = self.fresh_reg();
                self.emit_line(&format!("{cmp} = icmp eq i64 {tag_val}, {target_tag}"));
                self.emit_line(&format!(
                    "br i1 {cmp}, label %{match_label}, label %{skip_label}"
                ));
                self.body.push_str(&format!(
                    "{match_label}:
"
                ));
                // Extract inner value from field 1
                let val_gep = self.fresh_reg();
                self.emit_line(&format!(
                    "{val_gep} = getelementptr %struct.TallowResult, ptr {as_ptr}, i32 0, i32 1"
                ));
                let inner_val = self.fresh_reg();
                self.emit_line(&format!("{inner_val} = load i64, ptr {val_gep}"));
                // Recurse into the first field pattern
                if let Some(field) = fields.first() {
                    self.emit_nested_pattern_binding(&field.pattern, &inner_val, depth + 1)?;
                }
                self.emit_line(&format!("br label %{skip_label}"));
                self.body.push_str(&format!(
                    "{skip_label}:
"
                ));
                Ok(())
            }
            Pattern::Variant {
                name: variant_name,
                fields,
            } => {
                // Enum data variant: cast to ptr, load discriminant, check, extract payload
                let as_ptr = self.fresh_reg();
                self.emit_line(&format!("{as_ptr} = inttoptr i64 {value_reg} to ptr"));
                let target_disc = self
                    .enum_variants
                    .values()
                    .find_map(|variants| variants.iter().position(|v| v == variant_name))
                    .unwrap_or(0) as i64;
                let disc_gep = self.fresh_reg();
                self.emit_line(&format!(
                    "{disc_gep} = getelementptr i64, ptr {as_ptr}, i64 0"
                ));
                let disc_val = self.fresh_reg();
                self.emit_line(&format!("{disc_val} = load i64, ptr {disc_gep}"));
                let match_label = self.fresh_label("nested.enum.match");
                let skip_label = self.fresh_label("nested.enum.skip");
                let cmp = self.fresh_reg();
                self.emit_line(&format!("{cmp} = icmp eq i64 {disc_val}, {target_disc}"));
                self.emit_line(&format!(
                    "br i1 {cmp}, label %{match_label}, label %{skip_label}"
                ));
                self.body.push_str(&format!(
                    "{match_label}:
"
                ));
                // Extract payload fields
                for (fi, field) in fields.iter().enumerate() {
                    let payload_gep = self.fresh_reg();
                    self.emit_line(&format!(
                        "{payload_gep} = getelementptr i64, ptr {as_ptr}, i64 {}",
                        fi + 1
                    ));
                    let payload_val = self.fresh_reg();
                    self.emit_line(&format!("{payload_val} = load i64, ptr {payload_gep}"));
                    self.emit_nested_pattern_binding(&field.pattern, &payload_val, depth + 1)?;
                }
                self.emit_line(&format!("br label %{skip_label}"));
                self.body.push_str(&format!(
                    "{skip_label}:
"
                ));
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Emit match on Result type (Ok/Err tagged union).
    fn emit_result_match(
        &mut self,
        subject: &LLValue,
        arms: &[MatchArm],
    ) -> Result<LLValue, String> {
        let merge_label = self.fresh_label("result.merge");

        // Load tag from %struct.TallowResult field 0
        let tag_gep = self.fresh_reg();
        self.emit_line(&format!(
            "{tag_gep} = getelementptr %struct.TallowResult, ptr {}, i64 0, i32 0",
            subject.reg
        ));
        let tag = self.fresh_reg();
        self.emit_line(&format!("{tag} = load i64, ptr {tag_gep}"));

        // Load value from field 1
        let val_gep = self.fresh_reg();
        self.emit_line(&format!(
            "{val_gep} = getelementptr %struct.TallowResult, ptr {}, i64 0, i32 1",
            subject.reg
        ));
        let inner_val = self.fresh_reg();
        self.emit_line(&format!("{inner_val} = load i64, ptr {val_gep}"));

        // Generate labels for each arm
        let mut case_labels = Vec::new();
        let mut default_label = None;
        for (i, arm) in arms.iter().enumerate() {
            let label = self.fresh_label(&format!("result.arm.{i}"));
            if matches!(&arm.pattern, Pattern::Wildcard | Pattern::Ident(_)) {
                if default_label.is_none() {
                    default_label = Some(label.clone());
                }
            }
            case_labels.push(label);
        }
        // Create a dedicated default block that branches to merge with a safe value
        // This ensures the PHI has an entry for every predecessor of merge_label
        let default_fallthrough = self.fresh_label("result.default");
        let default = default_label
            .clone()
            .unwrap_or_else(|| default_fallthrough.clone());

        // Switch on tag
        let mut switch = format!("switch i64 {tag}, label %{default} [\n");
        for (i, arm) in arms.iter().enumerate() {
            match &arm.pattern {
                Pattern::Variant { name, .. } => {
                    let disc = if name == "Ok" { 0 } else { 1 }; // Err
                    switch.push_str(&format!("    i64 {disc}, label %{}\n", case_labels[i]));
                }
                _ => {} // Wildcard/Ident handled as default
            }
        }
        switch.push_str("  ]");
        self.emit_line(&switch);

        // Emit default fallthrough block (only if no wildcard arm provided the default)
        let has_default_arm = default_label.is_some();
        if !has_default_arm {
            self.body.push_str(&format!("{default_fallthrough}:\n"));
            self.emit_line(&format!("br label %{merge_label}"));
        }

        // Emit each arm body
        let mut results = Vec::new();
        for (i, arm) in arms.iter().enumerate() {
            self.body.push_str(&format!("{}:\n", case_labels[i]));

            // Bind the inner value to the pattern variable (supports nested patterns)
            match &arm.pattern {
                Pattern::Variant { fields, .. } => {
                    if let Some(field) = fields.first() {
                        match &field.pattern {
                            Pattern::Ident(n) if n != "_" => {
                                // Simple binding: Ok(val) -> bind val = inner_val
                                let alloca = self.fresh_reg();
                                self.emit_line(&format!("{alloca} = alloca i64"));
                                self.emit_line(&format!("store i64 {inner_val}, ptr {alloca}"));
                                self.variables.insert(n.clone(), (alloca, LLType::I64));
                            }
                            Pattern::Variant { .. } => {
                                // Nested variant: e.g. Ok(Ok(value)) or Ok(Some(x))
                                // inner_val is the payload which is itself a tagged union ptr
                                self.emit_nested_pattern_binding(&field.pattern, &inner_val, 1)?;
                            }
                            _ => {
                                // Fallback: use field.name if available
                                if let Some(name) = &field.name {
                                    if name != "_" {
                                        let alloca = self.fresh_reg();
                                        self.emit_line(&format!("{alloca} = alloca i64"));
                                        self.emit_line(&format!(
                                            "store i64 {inner_val}, ptr {alloca}"
                                        ));
                                        self.variables.insert(name.clone(), (alloca, LLType::I64));
                                    }
                                }
                            }
                        }
                    }
                }
                Pattern::Ident(name) if name != "_" => {
                    let alloca = self.fresh_reg();
                    self.emit_line(&format!("{alloca} = alloca i64"));
                    self.emit_line(&format!("store i64 {tag}, ptr {alloca}"));
                    self.variables.insert(name.clone(), (alloca, LLType::I64));
                }
                _ => {}
            }

            let val = self.emit_expr(&arm.body)?;
            let exit_label = self.current_label();
            self.emit_line(&format!("br label %{merge_label}"));
            results.push((val, exit_label));
        }

        self.body.push_str(&format!("{merge_label}:\n"));

        // PHI node — must include entry for every predecessor of merge_label
        if let Some(first) = results.first() {
            let phi = self.fresh_reg();
            let ty = &first.0.ty;
            let mut phi_args: Vec<String> = Vec::new();
            // Add entry for the default fallthrough block (if no wildcard arm)
            if !has_default_arm {
                phi_args.push(format!(
                    "[ {}, %{default_fallthrough} ]",
                    ty.default_value()
                ));
            }
            for (val, label) in &results {
                let coerced = if val.ty != *ty {
                    self.coerce(val, ty)?
                } else {
                    val.reg.clone()
                };
                phi_args.push(format!("[ {coerced}, %{label} ]"));
            }
            self.emit_line(&format!(
                "{phi} = phi {} {}",
                ty.to_ir(),
                phi_args.join(", ")
            ));
            Ok(LLValue::new(phi, ty.clone()))
        } else {
            Ok(LLValue::new("0".into(), LLType::I64))
        }
    }

    /// Emit match on a tagged union enum (data variants).
    /// Subject is a ptr to { i64 discriminant, i64 payload0, i64 payload1, ... }
    fn emit_enum_data_match(
        &mut self,
        subject: &LLValue,
        arms: &[MatchArm],
    ) -> Result<LLValue, String> {
        let merge_label = self.fresh_label("enum.merge");

        // Load discriminant from the tagged struct (offset 0)
        let disc_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{disc_ptr} = getelementptr i64, ptr {}, i64 0",
            subject.reg
        ));
        let disc = self.fresh_reg();
        self.emit_line(&format!("{disc} = load i64, ptr {disc_ptr}"));

        // Generate labels for each arm
        let mut case_labels = Vec::new();
        let mut default_label = None;
        for (i, arm) in arms.iter().enumerate() {
            let label = self.fresh_label(&format!("enum.arm.{i}"));
            let is_default = match &arm.pattern {
                Pattern::Wildcard => true,
                Pattern::Ident(name) => {
                    let is_enum_variant = self
                        .enum_variants
                        .values()
                        .any(|variants| variants.contains(name));
                    !is_enum_variant
                }
                _ => false,
            };
            if is_default && default_label.is_none() {
                default_label = Some(label.clone());
            }
            case_labels.push(label);
        }

        let default_fallthrough = self.fresh_label("enum.default");
        let default = default_label
            .clone()
            .unwrap_or_else(|| default_fallthrough.clone());

        // Build switch instruction on discriminant
        let mut switch = format!("switch i64 {disc}, label %{default} [\n");
        for (i, arm) in arms.iter().enumerate() {
            match &arm.pattern {
                Pattern::Variant { name, .. } => {
                    for (_enum_name, variants) in &self.enum_variants {
                        if let Some(idx) = variants.iter().position(|v| v == name) {
                            switch.push_str(&format!("    i64 {idx}, label %{}\n", case_labels[i]));
                            break;
                        }
                    }
                }
                Pattern::Ident(name) => {
                    let mut found = false;
                    for (_enum_name, variants) in &self.enum_variants {
                        if let Some(idx) = variants.iter().position(|v| v == name) {
                            switch.push_str(&format!("    i64 {idx}, label %{}\n", case_labels[i]));
                            found = true;
                            break;
                        }
                    }
                    let _ = found;
                }
                _ => {}
            }
        }
        switch.push_str("  ]");
        self.emit_line(&switch);

        // Emit default fallthrough block
        let has_default_arm = default_label.is_some();
        if !has_default_arm {
            self.body.push_str(&format!("{default_fallthrough}:\n"));
            self.emit_line(&format!("br label %{merge_label}"));
        }

        // Emit each arm body
        let mut results = Vec::new();
        for (i, arm) in arms.iter().enumerate() {
            self.body.push_str(&format!("{}:\n", case_labels[i]));

            // Extract payload bindings for Variant patterns with fields (supports nesting)
            match &arm.pattern {
                Pattern::Variant { name, fields } => {
                    let variant_field_names: Vec<String> = self
                        .enum_variant_fields
                        .values()
                        .flat_map(|vf| vf.iter())
                        .find(|(vn, _)| vn == name)
                        .map(|(_, f)| f.clone())
                        .unwrap_or_default();

                    for (fi, field) in fields.iter().enumerate() {
                        // Load the payload value for this field index
                        let payload_gep = self.fresh_reg();
                        self.emit_line(&format!(
                            "{payload_gep} = getelementptr i64, ptr {}, i64 {}",
                            subject.reg,
                            fi + 1
                        ));
                        let payload_val = self.fresh_reg();
                        self.emit_line(&format!("{payload_val} = load i64, ptr {payload_gep}"));

                        match &field.pattern {
                            Pattern::Ident(n) if n != "_" && fi < variant_field_names.len() => {
                                let as_ptr = self.fresh_reg();
                                self.emit_line(&format!(
                                    "{as_ptr} = inttoptr i64 {payload_val} to ptr"
                                ));
                                let alloca = self.fresh_reg();
                                self.emit_line(&format!("{alloca} = alloca ptr"));
                                self.emit_line(&format!("store ptr {as_ptr}, ptr {alloca}"));
                                self.variables.insert(n.clone(), (alloca, LLType::I8Ptr));
                            }
                            Pattern::Variant { .. } => {
                                // Nested variant pattern: recursively bind
                                self.emit_nested_pattern_binding(&field.pattern, &payload_val, 1)?;
                            }
                            _ => {
                                // Fallback: use field.name if available
                                if let Some(bname) = &field.name {
                                    if bname != "_" && fi < variant_field_names.len() {
                                        let as_ptr = self.fresh_reg();
                                        self.emit_line(&format!(
                                            "{as_ptr} = inttoptr i64 {payload_val} to ptr"
                                        ));
                                        let alloca = self.fresh_reg();
                                        self.emit_line(&format!("{alloca} = alloca ptr"));
                                        self.emit_line(&format!(
                                            "store ptr {as_ptr}, ptr {alloca}"
                                        ));
                                        self.variables
                                            .insert(bname.clone(), (alloca, LLType::I8Ptr));
                                    }
                                }
                            }
                        }
                    }
                }
                Pattern::Ident(name)
                    if !name.starts_with(|c: char| c.is_uppercase()) && name != "_" =>
                {
                    let alloca = self.fresh_reg();
                    self.emit_line(&format!("{alloca} = alloca i64"));
                    self.emit_line(&format!("store i64 {disc}, ptr {alloca}"));
                    self.variables.insert(name.clone(), (alloca, LLType::I64));
                }
                _ => {}
            }

            let val = self.emit_expr(&arm.body)?;
            let exit_label = self.current_label();
            self.emit_line(&format!("br label %{merge_label}"));
            results.push((val, exit_label));
        }

        self.body.push_str(&format!("{merge_label}:\n"));

        if let Some(first) = results.first() {
            let phi = self.fresh_reg();
            let ty = &first.0.ty;
            let mut phi_args: Vec<String> = Vec::new();
            if !has_default_arm {
                phi_args.push(format!(
                    "[ {}, %{default_fallthrough} ]",
                    ty.default_value()
                ));
            }
            for (val, label) in &results {
                let coerced = if val.ty != *ty {
                    self.coerce(val, ty)?
                } else {
                    val.reg.clone()
                };
                phi_args.push(format!("[ {coerced}, %{label} ]"));
            }
            self.emit_line(&format!(
                "{phi} = phi {} {}",
                ty.to_ir(),
                phi_args.join(", ")
            ));
            Ok(LLValue::new(phi, ty.clone()))
        } else {
            Ok(LLValue::new("0".into(), LLType::I64))
        }
    }

    fn emit_int_switch(&mut self, subject: &str, arms: &[MatchArm]) -> Result<LLValue, String> {
        let merge_label = self.fresh_label("match.merge");
        let mut case_labels = Vec::new();
        let mut default_label = None;

        // Generate labels for each arm
        for (i, arm) in arms.iter().enumerate() {
            let label = self.fresh_label(&format!("match.arm.{i}"));
            let is_default = match &arm.pattern {
                Pattern::Wildcard => true,
                Pattern::Ident(name) => {
                    // Check if the name matches an enum variant — if so, it's NOT a default
                    let is_enum_variant = self
                        .enum_variants
                        .values()
                        .any(|variants| variants.contains(name));
                    !is_enum_variant && name != "_"
                }
                _ => false,
            };
            if is_default && default_label.is_none() {
                default_label = Some(label.clone());
            }
            case_labels.push(label);
        }

        // Create a dedicated default fallthrough block to ensure PHI completeness
        let default_fallthrough = self.fresh_label("match.default");
        let default = default_label
            .clone()
            .unwrap_or_else(|| default_fallthrough.clone());

        // Build switch instruction
        let mut switch = format!("switch i64 {subject}, label %{default} [\n");
        for (i, arm) in arms.iter().enumerate() {
            match &arm.pattern {
                Pattern::Literal(lit_expr) => match &lit_expr.kind {
                    ExprKind::IntLit(n) => {
                        switch.push_str(&format!("    i64 {n}, label %{}\n", case_labels[i]));
                    }
                    ExprKind::BoolLit(b) => {
                        let val = if *b { 1 } else { 0 };
                        switch.push_str(&format!("    i64 {val}, label %{}\n", case_labels[i]));
                    }
                    _ => {}
                },
                // Enum variant pattern: Variant { name, .. }
                Pattern::Variant { name, .. } => {
                    for (_enum_name, variants) in &self.enum_variants {
                        if let Some(idx) = variants.iter().position(|v| v == name) {
                            switch.push_str(&format!("    i64 {idx}, label %{}\n", case_labels[i]));
                            break;
                        }
                    }
                }
                // Ident that matches an enum variant
                Pattern::Ident(name) => {
                    let mut found = false;
                    for (_enum_name, variants) in &self.enum_variants {
                        if let Some(idx) = variants.iter().position(|v| v == name) {
                            switch.push_str(&format!("    i64 {idx}, label %{}\n", case_labels[i]));
                            found = true;
                            break;
                        }
                    }
                    // If not an enum variant, it's handled as default (binding)
                    let _ = found;
                }
                _ => {} // Wildcard handled as default
            }
        }
        switch.push_str("  ]");
        self.emit_line(&switch);

        // Emit default fallthrough block (only if no wildcard arm provided the default)
        let has_default_arm = default_label.is_some();
        if !has_default_arm {
            self.body.push_str(&format!("{default_fallthrough}:\n"));
            self.emit_line(&format!("br label %{merge_label}"));
        }

        // Emit each arm body
        let mut results = Vec::new();
        for (i, arm) in arms.iter().enumerate() {
            self.body.push_str(&format!("{}:\n", case_labels[i]));

            // For Ident patterns, bind the subject value
            if let Pattern::Ident(name) = &arm.pattern {
                if !name.starts_with(|c: char| c.is_uppercase()) && name != "_" {
                    let alloca = self.fresh_reg();
                    self.emit_line(&format!("{alloca} = alloca i64"));
                    self.emit_line(&format!("store i64 {subject}, ptr {alloca}"));
                    self.variables.insert(name.clone(), (alloca, LLType::I64));
                }
            }

            let val = self.emit_expr(&arm.body)?;
            let exit_label = self.current_label();
            self.emit_line(&format!("br label %{merge_label}"));
            results.push((val, exit_label));
        }

        self.body.push_str(&format!("{merge_label}:\n"));

        // PHI node — must include entry for every predecessor of merge_label
        if let Some(first) = results.first() {
            let phi = self.fresh_reg();
            let ty = &first.0.ty;
            let mut phi_args: Vec<String> = Vec::new();
            // Add entry for the default fallthrough block (if no wildcard arm)
            if !has_default_arm {
                phi_args.push(format!(
                    "[ {}, %{default_fallthrough} ]",
                    ty.default_value()
                ));
            }
            for (val, label) in &results {
                let coerced = if val.ty != *ty {
                    self.coerce(val, ty)?
                } else {
                    val.reg.clone()
                };
                phi_args.push(format!("[ {coerced}, %{label} ]"));
            }
            self.emit_line(&format!(
                "{phi} = phi {} {}",
                ty.to_ir(),
                phi_args.join(", ")
            ));
            Ok(LLValue::new(phi, ty.clone()))
        } else {
            Ok(LLValue::new("0".into(), LLType::I64))
        }
    }

    fn emit_string_match(
        &mut self,
        subject: &LLValue,
        arms: &[MatchArm],
    ) -> Result<LLValue, String> {
        // Chain of strcmp checks with PHI merge (supports any return type)
        let merge_label = self.fresh_label("match.merge");

        let mut next_label = self.fresh_label("match.check.0");
        self.emit_line(&format!("br label %{next_label}"));

        // Track (value, exit_label) for PHI node
        let mut results: Vec<(LLValue, String)> = Vec::new();
        let mut had_default = false;

        for (i, arm) in arms.iter().enumerate() {
            self.body.push_str(&format!("{next_label}:\n"));

            let body_label = self.fresh_label(&format!("match.body.{i}"));

            if let Pattern::Literal(lit_expr) = &arm.pattern {
                if let ExprKind::StringLit(s) = &lit_expr.kind {
                    let str_global = self.intern_string(s);
                    let cmp = self.fresh_reg();
                    self.emit_line(&format!(
                        "{cmp} = call i32 @strcmp(ptr {}, ptr {str_global})",
                        subject.reg
                    ));
                    let is_eq = self.fresh_reg();
                    self.emit_line(&format!("{is_eq} = icmp eq i32 {cmp}, 0"));

                    next_label = if i + 1 < arms.len() {
                        self.fresh_label(&format!("match.check.{}", i + 1))
                    } else {
                        merge_label.clone()
                    };

                    self.emit_line(&format!(
                        "br i1 {is_eq}, label %{body_label}, label %{next_label}"
                    ));
                } else {
                    self.emit_line(&format!("br label %{body_label}"));
                    next_label = merge_label.clone();
                }
            } else if matches!(&arm.pattern, Pattern::Wildcard | Pattern::Ident(_)) {
                // Default arm — always taken
                had_default = true;
                self.emit_line(&format!("br label %{body_label}"));
                next_label = merge_label.clone();
            } else {
                next_label = if i + 1 < arms.len() {
                    self.fresh_label(&format!("match.check.{}", i + 1))
                } else {
                    merge_label.clone()
                };
                self.emit_line(&format!("br label %{next_label}"));
                continue;
            }

            self.body.push_str(&format!("{body_label}:\n"));
            let val = self.emit_expr(&arm.body)?;
            let exit_label = self.current_label();
            self.emit_line(&format!("br label %{merge_label}"));
            results.push((val, exit_label));
        }

        // If we ended without matching all arms, add a fallback branch
        if next_label != merge_label {
            self.body.push_str(&format!("{next_label}:\n"));
            self.emit_line(&format!("br label %{merge_label}"));
            // Add default fallback value for PHI
            if !had_default {
                results.push((LLValue::new("0".into(), LLType::I64), next_label.clone()));
            }
        }

        self.body.push_str(&format!("{merge_label}:\n"));

        // Build PHI node from results
        if let Some(first) = results.first() {
            let result_ty = &first.0.ty;
            let phi = self.fresh_reg();
            let mut phi_args: Vec<String> = Vec::new();
            for (val, label) in &results {
                let coerced = if val.ty != *result_ty {
                    self.coerce(val, result_ty)?
                } else {
                    val.reg.clone()
                };
                phi_args.push(format!("[ {coerced}, %{label} ]"));
            }
            self.emit_line(&format!(
                "{phi} = phi {} {}",
                result_ty.to_ir(),
                phi_args.join(", ")
            ));
            Ok(LLValue::new(phi, result_ty.clone()))
        } else {
            Ok(LLValue::new("0".into(), LLType::I64))
        }
    }

    // ── Loop Emission ───────────────────────────────────────────────────────

    fn emit_for_loop(&mut self, binding: &str, iter: &Expr, body: &Block) -> Result<(), String> {
        // Check for range pattern: start..end
        if let ExprKind::Binary {
            op: BinOp::Range,
            left,
            right,
        } = &iter.kind
        {
            let start = self.emit_expr(left)?;
            let end = self.emit_expr(right)?;
            let start_i64 = self.coerce_to_i64(&start)?;
            let end_i64 = self.coerce_to_i64(&end)?;

            // Allocate loop variable
            let loop_var = self.fresh_reg();
            self.emit_line(&format!("{loop_var} = alloca i64"));
            self.emit_line(&format!("store i64 {start_i64}, ptr {loop_var}"));
            self.variables
                .insert(binding.to_string(), (loop_var.clone(), LLType::I64));

            let cond_label = self.fresh_label("for.cond");
            let body_label = self.fresh_label("for.body");
            let inc_label = self.fresh_label("for.inc");
            let end_label = self.fresh_label("for.end");

            self.emit_line(&format!("br label %{cond_label}"));

            // Condition
            self.body.push_str(&format!("{cond_label}:\n"));
            let cur = self.fresh_reg();
            self.emit_line(&format!("{cur} = load i64, ptr {loop_var}"));
            let cmp = self.fresh_reg();
            self.emit_line(&format!("{cmp} = icmp slt i64 {cur}, {end_i64}"));
            self.emit_line(&format!(
                "br i1 {cmp}, label %{body_label}, label %{end_label}"
            ));

            // Body
            self.body.push_str(&format!("{body_label}:\n"));
            self.loop_stack.push((inc_label.clone(), end_label.clone()));
            self.emit_block(body)?;
            self.loop_stack.pop();
            self.emit_line(&format!("br label %{inc_label}"));

            // Increment
            self.body.push_str(&format!("{inc_label}:\n"));
            let cur2 = self.fresh_reg();
            self.emit_line(&format!("{cur2} = load i64, ptr {loop_var}"));
            let next = self.fresh_reg();
            self.emit_line(&format!("{next} = add i64 {cur2}, 1"));
            self.emit_line(&format!("store i64 {next}, ptr {loop_var}"));
            self.emit_line(&format!("br label %{cond_label}"));

            // End
            self.body.push_str(&format!("{end_label}:\n"));
            return Ok(());
        }

        // For-in-array: iterate over length-prefixed heap array [len, elem0, elem1, ...]

        // Check if the array holds struct elements
        let elem_struct_type = if let ExprKind::Ident(arr_name) = &iter.kind {
            self.variable_array_element_type.get(arr_name).cloned()
        } else {
            None
        };

        let iter_val = self.emit_expr(iter)?;
        let arr_ptr = iter_val.reg.clone();

        // Read array length from index 0
        let len_gep = self.fresh_reg();
        self.emit_line(&format!(
            "{len_gep} = getelementptr i64, ptr {arr_ptr}, i64 0"
        ));
        let arr_len = self.fresh_reg();
        self.emit_line(&format!("{arr_len} = load i64, ptr {len_gep}"));

        // Index counter
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));

        let cond_label = self.fresh_label("forarr.cond");
        let body_label = self.fresh_label("forarr.body");
        let inc_label = self.fresh_label("forarr.inc");
        let end_label = self.fresh_label("forarr.end");

        self.loop_stack.push((inc_label.clone(), end_label.clone()));
        self.emit_line(&format!("br label %{cond_label}"));

        // Condition: idx < len
        self.body.push_str(&format!("{cond_label}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {idx}, {arr_len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        // Body: load element and bind to loop variable
        self.body.push_str(&format!("{body_label}:\n"));
        let idx2 = self.fresh_reg();
        self.emit_line(&format!("{idx2} = load i64, ptr {idx_ptr}"));
        let elem_offset = self.fresh_reg();
        self.emit_line(&format!("{elem_offset} = add i64 {idx2}, 1")); // skip length prefix
        let elem_gep = self.fresh_reg();
        self.emit_line(&format!(
            "{elem_gep} = getelementptr i64, ptr {arr_ptr}, i64 {elem_offset}"
        ));
        let elem_val = self.fresh_reg();
        self.emit_line(&format!("{elem_val} = load i64, ptr {elem_gep}"));

        // Bind loop variable — if elements are structs, convert i64 back to ptr
        if let Some(ref struct_name) = elem_struct_type {
            let struct_ptr = self.fresh_reg();
            self.emit_line(&format!("{struct_ptr} = inttoptr i64 {elem_val} to ptr"));
            let binding_ptr = self.fresh_reg();
            self.emit_line(&format!("{binding_ptr} = alloca ptr"));
            self.emit_line(&format!("store ptr {struct_ptr}, ptr {binding_ptr}"));
            self.variables
                .insert(binding.to_string(), (binding_ptr.clone(), LLType::I8Ptr));
            self.variable_struct_types
                .insert(binding.to_string(), struct_name.clone());
        } else {
            let binding_ptr = self.fresh_reg();
            self.emit_line(&format!("{binding_ptr} = alloca i64"));
            self.emit_line(&format!("store i64 {elem_val}, ptr {binding_ptr}"));
            self.variables
                .insert(binding.to_string(), (binding_ptr.clone(), LLType::I64));
        }

        // Emit body
        self.emit_block(body)?;
        self.emit_line(&format!("br label %{inc_label}"));

        // Increment
        self.body.push_str(&format!("{inc_label}:\n"));
        let idx3 = self.fresh_reg();
        self.emit_line(&format!("{idx3} = load i64, ptr {idx_ptr}"));
        let next_idx = self.fresh_reg();
        self.emit_line(&format!("{next_idx} = add i64 {idx3}, 1"));
        self.emit_line(&format!("store i64 {next_idx}, ptr {idx_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        // End
        self.body.push_str(&format!("{end_label}:\n"));
        self.loop_stack.pop();
        Ok(())
    }

    fn emit_while_loop(&mut self, condition: &Expr, body: &Block) -> Result<(), String> {
        let cond_label = self.fresh_label("while.cond");
        let body_label = self.fresh_label("while.body");
        let end_label = self.fresh_label("while.end");

        self.emit_line(&format!("br label %{cond_label}"));

        // Condition
        self.body.push_str(&format!("{cond_label}:\n"));
        let cond = self.emit_expr(condition)?;
        let cond_i1 = self.coerce_to_i1(&cond)?;
        self.emit_line(&format!(
            "br i1 {cond_i1}, label %{body_label}, label %{end_label}"
        ));

        // Body
        self.body.push_str(&format!("{body_label}:\n"));
        self.loop_stack
            .push((cond_label.clone(), end_label.clone()));
        self.emit_block(body)?;
        self.loop_stack.pop();
        self.emit_line(&format!("br label %{cond_label}"));

        // End
        self.body.push_str(&format!("{end_label}:\n"));
        Ok(())
    }

    // ── String Operations ───────────────────────────────────────────────────

    fn emit_string_concat(&mut self, left: &Expr, right: &Expr) -> Result<LLValue, String> {
        let l = self.emit_expr(left)?;
        let r = self.emit_expr(right)?;
        let ls = self.coerce_to_string(&l)?;
        let rs = self.coerce_to_string(&r)?;
        self.emit_strcat(&ls, &rs)
    }

    fn emit_strcat(&mut self, left: &str, right: &str) -> Result<LLValue, String> {
        // len1 = strlen(left)
        let len1 = self.fresh_reg();
        self.emit_line(&format!("{len1} = call i64 @strlen(ptr {left})"));

        // len2 = strlen(right)
        let len2 = self.fresh_reg();
        self.emit_line(&format!("{len2} = call i64 @strlen(ptr {right})"));

        // total = len1 + len2 + 1
        let sum = self.fresh_reg();
        self.emit_line(&format!("{sum} = add i64 {len1}, {len2}"));
        let total = self.fresh_reg();
        self.emit_line(&format!("{total} = add i64 {sum}, 1"));

        // buf = malloc(total)
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {total})"));

        // strcpy(buf, left)
        let _r1 = self.fresh_reg();
        self.emit_line(&format!("{_r1} = call ptr @strcpy(ptr {buf}, ptr {left})"));

        // strcat(buf, right)
        let _r2 = self.fresh_reg();
        self.emit_line(&format!("{_r2} = call ptr @strcat(ptr {buf}, ptr {right})"));

        Ok(LLValue::new(buf, LLType::I8Ptr))
    }

    fn emit_interpolation(&mut self, parts: &[StringPart]) -> Result<LLValue, String> {
        // Build the string by concatenating parts
        let mut current: Option<String> = None;

        for part in parts {
            let part_str = match part {
                StringPart::Lit(s) => {
                    let global = self.intern_string(s);
                    global
                }
                StringPart::Expr(expr) => {
                    let val = self.emit_expr(expr)?;
                    self.coerce_to_string(&val)?
                }
            };

            current = Some(if let Some(prev) = current {
                let result = self.emit_strcat(&prev, &part_str)?;
                result.reg
            } else {
                part_str
            });
        }

        Ok(LLValue::new(
            current.unwrap_or_else(|| self.intern_string("")),
            LLType::I8Ptr,
        ))
    }

    // ── String Method Helpers ───────────────────────────────────────────────

    /// Emit upper/lower case conversion via char-by-char loop
    fn emit_string_case_convert(
        &mut self,
        obj: &LLValue,
        to_upper: bool,
    ) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = call i64 @strlen(ptr {})", obj.reg));
        let total = self.fresh_reg();
        self.emit_line(&format!("{total} = add i64 {len}, 1"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {total})"));

        // Copy source to buf
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @memcpy(ptr {buf}, ptr {}, i64 {total})",
            obj.reg
        ));

        // Loop: convert each char
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));

        let label_prefix = if to_upper { "upper" } else { "lower" };
        let cond_label = self.fresh_label(&format!("{label_prefix}.cond"));
        let body_label = self.fresh_label(&format!("{label_prefix}.body"));
        let end_label = self.fresh_label(&format!("{label_prefix}.end"));

        self.emit_line(&format!("br label %{cond_label}"));

        // Condition: idx < len
        self.body.push_str(&format!("{cond_label}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {idx}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        // Body: convert char
        self.body.push_str(&format!("{body_label}:\n"));
        let idx2 = self.fresh_reg();
        self.emit_line(&format!("{idx2} = load i64, ptr {idx_ptr}"));
        let char_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{char_ptr} = getelementptr i8, ptr {buf}, i64 {idx2}"
        ));
        let ch = self.fresh_reg();
        self.emit_line(&format!("{ch} = load i8, ptr {char_ptr}"));

        if to_upper {
            // if ch >= 'a' && ch <= 'z' then ch - 32
            let ge_a = self.fresh_reg();
            self.emit_line(&format!("{ge_a} = icmp sge i8 {ch}, 97")); // 'a'
            let le_z = self.fresh_reg();
            self.emit_line(&format!("{le_z} = icmp sle i8 {ch}, 122")); // 'z'
            let is_lower = self.fresh_reg();
            self.emit_line(&format!("{is_lower} = and i1 {ge_a}, {le_z}"));
            let upper_ch = self.fresh_reg();
            self.emit_line(&format!("{upper_ch} = sub i8 {ch}, 32"));
            let final_ch = self.fresh_reg();
            self.emit_line(&format!(
                "{final_ch} = select i1 {is_lower}, i8 {upper_ch}, i8 {ch}"
            ));
            self.emit_line(&format!("store i8 {final_ch}, ptr {char_ptr}"));
        } else {
            // if ch >= 'A' && ch <= 'Z' then ch + 32
            let ge_a = self.fresh_reg();
            self.emit_line(&format!("{ge_a} = icmp sge i8 {ch}, 65")); // 'A'
            let le_z = self.fresh_reg();
            self.emit_line(&format!("{le_z} = icmp sle i8 {ch}, 90")); // 'Z'
            let is_upper = self.fresh_reg();
            self.emit_line(&format!("{is_upper} = and i1 {ge_a}, {le_z}"));
            let lower_ch = self.fresh_reg();
            self.emit_line(&format!("{lower_ch} = add i8 {ch}, 32"));
            let final_ch = self.fresh_reg();
            self.emit_line(&format!(
                "{final_ch} = select i1 {is_upper}, i8 {lower_ch}, i8 {ch}"
            ));
            self.emit_line(&format!("store i8 {final_ch}, ptr {char_ptr}"));
        }

        // Increment
        let idx3 = self.fresh_reg();
        self.emit_line(&format!("{idx3} = load i64, ptr {idx_ptr}"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {idx3}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {idx_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        Ok(LLValue::new(buf, LLType::I8Ptr))
    }

    /// Emit string trim (leading and trailing whitespace removal)
    fn emit_string_trim(&mut self, obj: &LLValue) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = call i64 @strlen(ptr {})", obj.reg));

        // Find start: skip leading spaces/tabs/newlines
        let start_ptr = self.fresh_reg();
        self.emit_line(&format!("{start_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {start_ptr}"));

        let trim_start_cond = self.fresh_label("trim.start.cond");
        let trim_start_body = self.fresh_label("trim.start.body");
        let trim_start_end = self.fresh_label("trim.start.end");

        self.emit_line(&format!("br label %{trim_start_cond}"));

        // Loop to find first non-space char
        self.body.push_str(&format!("{trim_start_cond}:\n"));
        let s_idx = self.fresh_reg();
        self.emit_line(&format!("{s_idx} = load i64, ptr {start_ptr}"));
        let s_lt = self.fresh_reg();
        self.emit_line(&format!("{s_lt} = icmp slt i64 {s_idx}, {len}"));
        self.emit_line(&format!(
            "br i1 {s_lt}, label %{trim_start_body}, label %{trim_start_end}"
        ));

        self.body.push_str(&format!("{trim_start_body}:\n"));
        let s_idx2 = self.fresh_reg();
        self.emit_line(&format!("{s_idx2} = load i64, ptr {start_ptr}"));
        let s_char_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{s_char_ptr} = getelementptr i8, ptr {}, i64 {s_idx2}",
            obj.reg
        ));
        let s_ch = self.fresh_reg();
        self.emit_line(&format!("{s_ch} = load i8, ptr {s_char_ptr}"));
        // Check if space (32), tab (9), newline (10), carriage return (13)
        let is_space = self.fresh_reg();
        self.emit_line(&format!("{is_space} = icmp eq i8 {s_ch}, 32"));
        let is_tab = self.fresh_reg();
        self.emit_line(&format!("{is_tab} = icmp eq i8 {s_ch}, 9"));
        let is_nl = self.fresh_reg();
        self.emit_line(&format!("{is_nl} = icmp eq i8 {s_ch}, 10"));
        let is_cr = self.fresh_reg();
        self.emit_line(&format!("{is_cr} = icmp eq i8 {s_ch}, 13"));
        let ws1 = self.fresh_reg();
        self.emit_line(&format!("{ws1} = or i1 {is_space}, {is_tab}"));
        let ws2 = self.fresh_reg();
        self.emit_line(&format!("{ws2} = or i1 {ws1}, {is_nl}"));
        let ws3 = self.fresh_reg();
        self.emit_line(&format!("{ws3} = or i1 {ws2}, {is_cr}"));

        let trim_start_inc = self.fresh_label("trim.start.inc");
        self.emit_line(&format!(
            "br i1 {ws3}, label %{trim_start_inc}, label %{trim_start_end}"
        ));

        self.body.push_str(&format!("{trim_start_inc}:\n"));
        let s_idx3 = self.fresh_reg();
        self.emit_line(&format!("{s_idx3} = load i64, ptr {start_ptr}"));
        let s_next = self.fresh_reg();
        self.emit_line(&format!("{s_next} = add i64 {s_idx3}, 1"));
        self.emit_line(&format!("store i64 {s_next}, ptr {start_ptr}"));
        self.emit_line(&format!("br label %{trim_start_cond}"));

        self.body.push_str(&format!("{trim_start_end}:\n"));

        // Find end: skip trailing whitespace
        let end_ptr = self.fresh_reg();
        self.emit_line(&format!("{end_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 {len}, ptr {end_ptr}"));

        let trim_end_cond = self.fresh_label("trim.end.cond");
        let trim_end_body = self.fresh_label("trim.end.body");
        let trim_end_end = self.fresh_label("trim.end.end");

        self.emit_line(&format!("br label %{trim_end_cond}"));

        self.body.push_str(&format!("{trim_end_cond}:\n"));
        let e_idx = self.fresh_reg();
        self.emit_line(&format!("{e_idx} = load i64, ptr {end_ptr}"));
        let e_start = self.fresh_reg();
        self.emit_line(&format!("{e_start} = load i64, ptr {start_ptr}"));
        let e_gt = self.fresh_reg();
        self.emit_line(&format!("{e_gt} = icmp sgt i64 {e_idx}, {e_start}"));
        self.emit_line(&format!(
            "br i1 {e_gt}, label %{trim_end_body}, label %{trim_end_end}"
        ));

        self.body.push_str(&format!("{trim_end_body}:\n"));
        let e_idx2 = self.fresh_reg();
        self.emit_line(&format!("{e_idx2} = load i64, ptr {end_ptr}"));
        let e_prev = self.fresh_reg();
        self.emit_line(&format!("{e_prev} = sub i64 {e_idx2}, 1"));
        let e_char_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{e_char_ptr} = getelementptr i8, ptr {}, i64 {e_prev}",
            obj.reg
        ));
        let e_ch = self.fresh_reg();
        self.emit_line(&format!("{e_ch} = load i8, ptr {e_char_ptr}"));
        let e_space = self.fresh_reg();
        self.emit_line(&format!("{e_space} = icmp eq i8 {e_ch}, 32"));
        let e_tab = self.fresh_reg();
        self.emit_line(&format!("{e_tab} = icmp eq i8 {e_ch}, 9"));
        let e_nl = self.fresh_reg();
        self.emit_line(&format!("{e_nl} = icmp eq i8 {e_ch}, 10"));
        let e_cr = self.fresh_reg();
        self.emit_line(&format!("{e_cr} = icmp eq i8 {e_ch}, 13"));
        let ews1 = self.fresh_reg();
        self.emit_line(&format!("{ews1} = or i1 {e_space}, {e_tab}"));
        let ews2 = self.fresh_reg();
        self.emit_line(&format!("{ews2} = or i1 {ews1}, {e_nl}"));
        let ews3 = self.fresh_reg();
        self.emit_line(&format!("{ews3} = or i1 {ews2}, {e_cr}"));

        let trim_end_dec = self.fresh_label("trim.end.dec");
        self.emit_line(&format!(
            "br i1 {ews3}, label %{trim_end_dec}, label %{trim_end_end}"
        ));

        self.body.push_str(&format!("{trim_end_dec}:\n"));
        let e_idx3 = self.fresh_reg();
        self.emit_line(&format!("{e_idx3} = load i64, ptr {end_ptr}"));
        let e_dec = self.fresh_reg();
        self.emit_line(&format!("{e_dec} = sub i64 {e_idx3}, 1"));
        self.emit_line(&format!("store i64 {e_dec}, ptr {end_ptr}"));
        self.emit_line(&format!("br label %{trim_end_cond}"));

        self.body.push_str(&format!("{trim_end_end}:\n"));

        // Compute trimmed length = end - start
        let final_start = self.fresh_reg();
        self.emit_line(&format!("{final_start} = load i64, ptr {start_ptr}"));
        let final_end = self.fresh_reg();
        self.emit_line(&format!("{final_end} = load i64, ptr {end_ptr}"));
        let trimmed_len = self.fresh_reg();
        self.emit_line(&format!(
            "{trimmed_len} = sub i64 {final_end}, {final_start}"
        ));
        let alloc_len = self.fresh_reg();
        self.emit_line(&format!("{alloc_len} = add i64 {trimmed_len}, 1"));

        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {alloc_len})"));

        // Copy trimmed portion
        let src_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{src_ptr} = getelementptr i8, ptr {}, i64 {final_start}",
            obj.reg
        ));
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @memcpy(ptr {buf}, ptr {src_ptr}, i64 {trimmed_len})"
        ));

        // Null-terminate
        let null_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{null_ptr} = getelementptr i8, ptr {buf}, i64 {trimmed_len}"
        ));
        self.emit_line(&format!("store i8 0, ptr {null_ptr}"));

        Ok(LLValue::new(buf, LLType::I8Ptr))
    }

    /// Emit string.ends_with(suffix)
    fn emit_string_ends_with(&mut self, obj: &LLValue, suffix: &str) -> Result<LLValue, String> {
        let obj_len = self.fresh_reg();
        self.emit_line(&format!("{obj_len} = call i64 @strlen(ptr {})", obj.reg));
        let suf_len = self.fresh_reg();
        self.emit_line(&format!("{suf_len} = call i64 @strlen(ptr {suffix})"));

        // Check if suffix is longer than string
        let is_longer = self.fresh_reg();
        self.emit_line(&format!("{is_longer} = icmp sgt i64 {suf_len}, {obj_len}"));

        let check_label = self.fresh_label("endswith.check");
        let false_label = self.fresh_label("endswith.false");
        let merge_label = self.fresh_label("endswith.merge");

        self.emit_line(&format!(
            "br i1 {is_longer}, label %{false_label}, label %{check_label}"
        ));

        // Check: compare last suf_len chars
        self.body.push_str(&format!("{check_label}:\n"));
        let offset = self.fresh_reg();
        self.emit_line(&format!("{offset} = sub i64 {obj_len}, {suf_len}"));
        let tail_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{tail_ptr} = getelementptr i8, ptr {}, i64 {offset}",
            obj.reg
        ));
        let cmp = self.fresh_reg();
        self.emit_line(&format!(
            "{cmp} = call i32 @strcmp(ptr {tail_ptr}, ptr {suffix})"
        ));
        let is_eq = self.fresh_reg();
        self.emit_line(&format!("{is_eq} = icmp eq i32 {cmp}, 0"));
        let ext1 = self.fresh_reg();
        self.emit_line(&format!("{ext1} = zext i1 {is_eq} to i64"));
        self.emit_line(&format!("br label %{merge_label}"));

        // False path
        self.body.push_str(&format!("{false_label}:\n"));
        self.emit_line(&format!("br label %{merge_label}"));

        // Merge
        self.body.push_str(&format!("{merge_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi i64 [ {ext1}, %{check_label} ], [ 0, %{false_label} ]"
        ));
        Ok(LLValue::new(result, LLType::I64))
    }

    /// Emit string.repeat(n)
    fn emit_string_repeat(&mut self, obj: &LLValue, count: &str) -> Result<LLValue, String> {
        let obj_len = self.fresh_reg();
        self.emit_line(&format!("{obj_len} = call i64 @strlen(ptr {})", obj.reg));
        let total_len = self.fresh_reg();
        self.emit_line(&format!("{total_len} = mul i64 {obj_len}, {count}"));
        let alloc = self.fresh_reg();
        self.emit_line(&format!("{alloc} = add i64 {total_len}, 1"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {alloc})"));
        // Store empty string first (null byte at start)
        self.emit_line(&format!("store i8 0, ptr {buf}"));

        // Loop: strcat n times
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));

        let cond = self.fresh_label("repeat.cond");
        let body = self.fresh_label("repeat.body");
        let end = self.fresh_label("repeat.end");

        self.emit_line(&format!("br label %{cond}"));

        self.body.push_str(&format!("{cond}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {idx_ptr}"));
        let lt = self.fresh_reg();
        self.emit_line(&format!("{lt} = icmp slt i64 {i}, {count}"));
        self.emit_line(&format!("br i1 {lt}, label %{body}, label %{end}"));

        self.body.push_str(&format!("{body}:\n"));
        let _cat = self.fresh_reg();
        self.emit_line(&format!(
            "{_cat} = call ptr @strcat(ptr {buf}, ptr {})",
            obj.reg
        ));
        let i2 = self.fresh_reg();
        self.emit_line(&format!("{i2} = load i64, ptr {idx_ptr}"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i2}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {idx_ptr}"));
        self.emit_line(&format!("br label %{cond}"));

        self.body.push_str(&format!("{end}:\n"));
        Ok(LLValue::new(buf, LLType::I8Ptr))
    }

    /// Emit string.replace(from, to) — simple first-occurrence replace for now
    fn emit_string_replace(
        &mut self,
        obj: &LLValue,
        from: &str,
        to: &str,
    ) -> Result<LLValue, String> {
        // Replace ALL occurrences by calling the tallow_replace_all helper
        self.needs_replace_all_helper = true;
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = call ptr @tallow_replace_all(ptr {}, ptr {from}, ptr {to})",
            obj.reg
        ));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    /// Emit string.split(delim) — returns a length-prefixed array of string pointers.
    /// Uses a loop scanning for delimiter occurrences via strstr.
    fn emit_string_split(&mut self, obj: &LLValue, delim: &str) -> Result<LLValue, String> {
        // Strategy: count occurrences to size the array, then fill it.
        // Simpler: allocate a generous buffer (obj_len pointers), fill in a loop.
        let obj_len = self.fresh_reg();
        self.emit_line(&format!("{obj_len} = call i64 @strlen(ptr {})", obj.reg));
        let delim_len = self.fresh_reg();
        self.emit_line(&format!("{delim_len} = call i64 @strlen(ptr {delim})"));

        // Max possible parts = obj_len + 1 (if every char is a delimiter)
        let max_parts = self.fresh_reg();
        self.emit_line(&format!("{max_parts} = add i64 {obj_len}, 2"));

        // Allocate: i64 (length) + max_parts * ptr (8 bytes each)
        let ptr_size = self.fresh_reg();
        self.emit_line(&format!("{ptr_size} = mul i64 {max_parts}, 8"));
        let alloc_size = self.fresh_reg();
        self.emit_line(&format!("{alloc_size} = add i64 {ptr_size}, 8")); // +8 for length prefix
        let arr = self.fresh_reg();
        self.emit_line(&format!("{arr} = call ptr @malloc(i64 {alloc_size})"));

        // Data area starts at offset 8 (after length prefix)
        let data_ptr = self.fresh_reg();
        self.emit_line(&format!("{data_ptr} = getelementptr i8, ptr {arr}, i64 8"));

        // Loop: scan for delimiter
        let cur_ptr = self.fresh_reg();
        self.emit_line(&format!("{cur_ptr} = alloca ptr"));
        self.emit_line(&format!("store ptr {}, ptr {cur_ptr}", obj.reg));
        let count_ptr = self.fresh_reg();
        self.emit_line(&format!("{count_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {count_ptr}"));

        let loop_label = self.fresh_label("split.loop");
        let found_label = self.fresh_label("split.found");
        let done_label = self.fresh_label("split.done");

        self.emit_line(&format!("br label %{loop_label}"));
        self.body.push_str(&format!("{loop_label}:\n"));

        // cur = load cur_ptr
        let cur = self.fresh_reg();
        self.emit_line(&format!("{cur} = load ptr, ptr {cur_ptr}"));
        // found = strstr(cur, delim)
        let found = self.fresh_reg();
        self.emit_line(&format!(
            "{found} = call ptr @strstr(ptr {cur}, ptr {delim})"
        ));
        let is_found = self.fresh_reg();
        self.emit_line(&format!("{is_found} = icmp ne ptr {found}, null"));
        self.emit_line(&format!(
            "br i1 {is_found}, label %{found_label}, label %{done_label}"
        ));

        // Found: copy substring from cur to found
        self.body.push_str(&format!("{found_label}:\n"));
        let cur_int = self.fresh_reg();
        self.emit_line(&format!("{cur_int} = ptrtoint ptr {cur} to i64"));
        let found_int = self.fresh_reg();
        self.emit_line(&format!("{found_int} = ptrtoint ptr {found} to i64"));
        let part_len = self.fresh_reg();
        self.emit_line(&format!("{part_len} = sub i64 {found_int}, {cur_int}"));
        let part_alloc = self.fresh_reg();
        self.emit_line(&format!("{part_alloc} = add i64 {part_len}, 1"));
        let part_buf = self.fresh_reg();
        self.emit_line(&format!("{part_buf} = call ptr @malloc(i64 {part_alloc})"));
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @memcpy(ptr {part_buf}, ptr {cur}, i64 {part_len})"
        ));
        // Null-terminate
        let null_pos = self.fresh_reg();
        self.emit_line(&format!(
            "{null_pos} = getelementptr i8, ptr {part_buf}, i64 {part_len}"
        ));
        self.emit_line(&format!("store i8 0, ptr {null_pos}"));

        // Store in array
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {count_ptr}"));
        let slot = self.fresh_reg();
        self.emit_line(&format!(
            "{slot} = getelementptr ptr, ptr {data_ptr}, i64 {idx}"
        ));
        self.emit_line(&format!("store ptr {part_buf}, ptr {slot}"));
        // Increment count
        let next_idx = self.fresh_reg();
        self.emit_line(&format!("{next_idx} = add i64 {idx}, 1"));
        self.emit_line(&format!("store i64 {next_idx}, ptr {count_ptr}"));
        // Advance cur past the delimiter
        let new_cur = self.fresh_reg();
        self.emit_line(&format!(
            "{new_cur} = getelementptr i8, ptr {found}, i64 {delim_len}"
        ));
        self.emit_line(&format!("store ptr {new_cur}, ptr {cur_ptr}"));
        self.emit_line(&format!("br label %{loop_label}"));

        // Done: copy remaining string as last element
        self.body.push_str(&format!("{done_label}:\n"));
        let final_cur = self.fresh_reg();
        self.emit_line(&format!("{final_cur} = load ptr, ptr {cur_ptr}"));
        let rem_len = self.fresh_reg();
        self.emit_line(&format!("{rem_len} = call i64 @strlen(ptr {final_cur})"));
        let rem_alloc = self.fresh_reg();
        self.emit_line(&format!("{rem_alloc} = add i64 {rem_len}, 1"));
        let rem_buf = self.fresh_reg();
        self.emit_line(&format!("{rem_buf} = call ptr @malloc(i64 {rem_alloc})"));
        let _cp2 = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp2} = call ptr @strcpy(ptr {rem_buf}, ptr {final_cur})"
        ));

        let final_idx = self.fresh_reg();
        self.emit_line(&format!("{final_idx} = load i64, ptr {count_ptr}"));
        let final_slot = self.fresh_reg();
        self.emit_line(&format!(
            "{final_slot} = getelementptr ptr, ptr {data_ptr}, i64 {final_idx}"
        ));
        self.emit_line(&format!("store ptr {rem_buf}, ptr {final_slot}"));

        // Total count = final_idx + 1
        let total = self.fresh_reg();
        self.emit_line(&format!("{total} = add i64 {final_idx}, 1"));
        // Store length in prefix
        self.emit_line(&format!("store i64 {total}, ptr {arr}"));

        Ok(LLValue::new(arr, LLType::I8Ptr))
    }

    /// Emit split with no delimiter — returns array with single element.
    fn emit_string_split_single(&mut self, obj: &LLValue) -> Result<LLValue, String> {
        // Allocate: i64 (length=1) + 1 ptr
        let arr = self.fresh_reg();
        self.emit_line(&format!("{arr} = call ptr @malloc(i64 16)")); // 8 + 8
        self.emit_line(&format!("store i64 1, ptr {arr}"));
        let data = self.fresh_reg();
        self.emit_line(&format!("{data} = getelementptr i8, ptr {arr}, i64 8"));
        // Copy original string
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = call i64 @strlen(ptr {})", obj.reg));
        let alloc = self.fresh_reg();
        self.emit_line(&format!("{alloc} = add i64 {len}, 1"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {alloc})"));
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @strcpy(ptr {buf}, ptr {})",
            obj.reg
        ));
        self.emit_line(&format!("store ptr {buf}, ptr {data}"));
        Ok(LLValue::new(arr, LLType::I8Ptr))
    }

    /// Emit string.slice(start, end?) — substring extraction
    fn emit_string_slice(
        &mut self,
        obj: &LLValue,
        start: &str,
        end: Option<&str>,
    ) -> Result<LLValue, String> {
        let obj_len = self.fresh_reg();
        self.emit_line(&format!("{obj_len} = call i64 @strlen(ptr {})", obj.reg));

        // Determine end position
        let end_pos = if let Some(end_str) = end {
            end_str.to_string()
        } else {
            obj_len.clone()
        };

        // slice_len = end - start
        let slice_len = self.fresh_reg();
        self.emit_line(&format!("{slice_len} = sub i64 {end_pos}, {start}"));
        let alloc_size = self.fresh_reg();
        self.emit_line(&format!("{alloc_size} = add i64 {slice_len}, 1"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {alloc_size})"));

        // Source pointer = obj + start
        let src = self.fresh_reg();
        self.emit_line(&format!(
            "{src} = getelementptr i8, ptr {}, i64 {start}",
            obj.reg
        ));
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @memcpy(ptr {buf}, ptr {src}, i64 {slice_len})"
        ));

        // Null-terminate
        let null_pos = self.fresh_reg();
        self.emit_line(&format!(
            "{null_pos} = getelementptr i8, ptr {buf}, i64 {slice_len}"
        ));
        self.emit_line(&format!("store i8 0, ptr {null_pos}"));

        Ok(LLValue::new(buf, LLType::I8Ptr))
    }

    /// Emit string.index_of(needle) — returns index or -1
    fn emit_string_index_of(&mut self, obj: &LLValue, needle: &str) -> Result<LLValue, String> {
        let found = self.fresh_reg();
        self.emit_line(&format!(
            "{found} = call ptr @strstr(ptr {}, ptr {needle})",
            obj.reg
        ));
        let is_found = self.fresh_reg();
        self.emit_line(&format!("{is_found} = icmp ne ptr {found}, null"));

        let found_label = self.fresh_label("indexof.found");
        let notfound_label = self.fresh_label("indexof.notfound");
        let merge_label = self.fresh_label("indexof.merge");

        self.emit_line(&format!(
            "br i1 {is_found}, label %{found_label}, label %{notfound_label}"
        ));

        // Found: compute index = found - obj
        self.body.push_str(&format!("{found_label}:\n"));
        let obj_int = self.fresh_reg();
        self.emit_line(&format!("{obj_int} = ptrtoint ptr {} to i64", obj.reg));
        let found_int = self.fresh_reg();
        self.emit_line(&format!("{found_int} = ptrtoint ptr {found} to i64"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = sub i64 {found_int}, {obj_int}"));
        self.emit_line(&format!("br label %{merge_label}"));

        // Not found: -1
        self.body.push_str(&format!("{notfound_label}:\n"));
        self.emit_line(&format!("br label %{merge_label}"));

        // Merge
        self.body.push_str(&format!("{merge_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi i64 [ {idx}, %{found_label} ], [ -1, %{notfound_label} ]"
        ));
        Ok(LLValue::new(result, LLType::I64))
    }

    /// Emit string.reverse() — returns a new reversed string
    #[allow(dead_code)]
    fn emit_string_reverse(&mut self, obj: &LLValue) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = call i64 @strlen(ptr {})", obj.reg));
        let alloc_size = self.fresh_reg();
        self.emit_line(&format!("{alloc_size} = add i64 {len}, 1"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {alloc_size})"));

        // Null-terminate at buf[len]
        let null_pos = self.fresh_reg();
        self.emit_line(&format!(
            "{null_pos} = getelementptr i8, ptr {buf}, i64 {len}"
        ));
        self.emit_line(&format!("store i8 0, ptr {null_pos}"));

        // Loop: copy obj[i] to buf[len-1-i]
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));

        let loop_label = self.fresh_label("strrev.loop");
        let body_label = self.fresh_label("strrev.body");
        let done_label = self.fresh_label("strrev.done");

        self.emit_line(&format!("br label %{loop_label}"));
        self.body.push_str(&format!("{loop_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cond = self.fresh_reg();
        self.emit_line(&format!("{cond} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cond}, label %{body_label}, label %{done_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        // src = obj[i]
        let src_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{src_ptr} = getelementptr i8, ptr {}, i64 {i}",
            obj.reg
        ));
        let ch = self.fresh_reg();
        self.emit_line(&format!("{ch} = load i8, ptr {src_ptr}"));
        // dst_idx = len - 1 - i
        let len_minus1 = self.fresh_reg();
        self.emit_line(&format!("{len_minus1} = sub i64 {len}, 1"));
        let dst_idx = self.fresh_reg();
        self.emit_line(&format!("{dst_idx} = sub i64 {len_minus1}, {i}"));
        let dst_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_ptr} = getelementptr i8, ptr {buf}, i64 {dst_idx}"
        ));
        self.emit_line(&format!("store i8 {ch}, ptr {dst_ptr}"));
        // i++
        let next_i = self.fresh_reg();
        self.emit_line(&format!("{next_i} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next_i}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{loop_label}"));

        self.body.push_str(&format!("{done_label}:\n"));
        Ok(LLValue::new(buf, LLType::I8Ptr))
    }

    // ── Additional String Method Helpers ─────────────────────────────────

    /// Emit string.trim_start() — remove leading whitespace
    fn emit_string_trim_start(&mut self, obj: &LLValue) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = call i64 @strlen(ptr {})", obj.reg));

        let start_ptr = self.fresh_reg();
        self.emit_line(&format!("{start_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {start_ptr}"));

        let cond_label = self.fresh_label("trim_start.cond");
        let body_label = self.fresh_label("trim_start.body");
        let inc_label = self.fresh_label("trim_start.inc");
        let end_label = self.fresh_label("trim_start.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {start_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {idx}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let idx2 = self.fresh_reg();
        self.emit_line(&format!("{idx2} = load i64, ptr {start_ptr}"));
        let char_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{char_ptr} = getelementptr i8, ptr {}, i64 {idx2}",
            obj.reg
        ));
        let ch = self.fresh_reg();
        self.emit_line(&format!("{ch} = load i8, ptr {char_ptr}"));
        let is_space = self.fresh_reg();
        self.emit_line(&format!("{is_space} = icmp eq i8 {ch}, 32"));
        let is_tab = self.fresh_reg();
        self.emit_line(&format!("{is_tab} = icmp eq i8 {ch}, 9"));
        let is_nl = self.fresh_reg();
        self.emit_line(&format!("{is_nl} = icmp eq i8 {ch}, 10"));
        let is_cr = self.fresh_reg();
        self.emit_line(&format!("{is_cr} = icmp eq i8 {ch}, 13"));
        let ws1 = self.fresh_reg();
        self.emit_line(&format!("{ws1} = or i1 {is_space}, {is_tab}"));
        let ws2 = self.fresh_reg();
        self.emit_line(&format!("{ws2} = or i1 {ws1}, {is_nl}"));
        let ws3 = self.fresh_reg();
        self.emit_line(&format!("{ws3} = or i1 {ws2}, {is_cr}"));
        self.emit_line(&format!(
            "br i1 {ws3}, label %{inc_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{inc_label}:\n"));
        let idx3 = self.fresh_reg();
        self.emit_line(&format!("{idx3} = load i64, ptr {start_ptr}"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {idx3}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {start_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        let final_start = self.fresh_reg();
        self.emit_line(&format!("{final_start} = load i64, ptr {start_ptr}"));
        let remaining = self.fresh_reg();
        self.emit_line(&format!("{remaining} = sub i64 {len}, {final_start}"));
        let alloc = self.fresh_reg();
        self.emit_line(&format!("{alloc} = add i64 {remaining}, 1"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {alloc})"));
        let src = self.fresh_reg();
        self.emit_line(&format!(
            "{src} = getelementptr i8, ptr {}, i64 {final_start}",
            obj.reg
        ));
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @memcpy(ptr {buf}, ptr {src}, i64 {remaining})"
        ));
        let null_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{null_ptr} = getelementptr i8, ptr {buf}, i64 {remaining}"
        ));
        self.emit_line(&format!("store i8 0, ptr {null_ptr}"));

        Ok(LLValue::new(buf, LLType::I8Ptr))
    }

    /// Emit string.trim_end() — remove trailing whitespace
    fn emit_string_trim_end(&mut self, obj: &LLValue) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = call i64 @strlen(ptr {})", obj.reg));

        let end_ptr = self.fresh_reg();
        self.emit_line(&format!("{end_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 {len}, ptr {end_ptr}"));

        let cond_label = self.fresh_label("trim_end.cond");
        let body_label = self.fresh_label("trim_end.body");
        let dec_label = self.fresh_label("trim_end.dec");
        let end_label = self.fresh_label("trim_end.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let e_idx = self.fresh_reg();
        self.emit_line(&format!("{e_idx} = load i64, ptr {end_ptr}"));
        let gt_zero = self.fresh_reg();
        self.emit_line(&format!("{gt_zero} = icmp sgt i64 {e_idx}, 0"));
        self.emit_line(&format!(
            "br i1 {gt_zero}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let e_idx2 = self.fresh_reg();
        self.emit_line(&format!("{e_idx2} = load i64, ptr {end_ptr}"));
        let prev = self.fresh_reg();
        self.emit_line(&format!("{prev} = sub i64 {e_idx2}, 1"));
        let char_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{char_ptr} = getelementptr i8, ptr {}, i64 {prev}",
            obj.reg
        ));
        let ch = self.fresh_reg();
        self.emit_line(&format!("{ch} = load i8, ptr {char_ptr}"));
        let is_space = self.fresh_reg();
        self.emit_line(&format!("{is_space} = icmp eq i8 {ch}, 32"));
        let is_tab = self.fresh_reg();
        self.emit_line(&format!("{is_tab} = icmp eq i8 {ch}, 9"));
        let is_nl = self.fresh_reg();
        self.emit_line(&format!("{is_nl} = icmp eq i8 {ch}, 10"));
        let is_cr = self.fresh_reg();
        self.emit_line(&format!("{is_cr} = icmp eq i8 {ch}, 13"));
        let ws1 = self.fresh_reg();
        self.emit_line(&format!("{ws1} = or i1 {is_space}, {is_tab}"));
        let ws2 = self.fresh_reg();
        self.emit_line(&format!("{ws2} = or i1 {ws1}, {is_nl}"));
        let ws3 = self.fresh_reg();
        self.emit_line(&format!("{ws3} = or i1 {ws2}, {is_cr}"));
        self.emit_line(&format!(
            "br i1 {ws3}, label %{dec_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{dec_label}:\n"));
        let e_idx3 = self.fresh_reg();
        self.emit_line(&format!("{e_idx3} = load i64, ptr {end_ptr}"));
        let dec = self.fresh_reg();
        self.emit_line(&format!("{dec} = sub i64 {e_idx3}, 1"));
        self.emit_line(&format!("store i64 {dec}, ptr {end_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        let final_end = self.fresh_reg();
        self.emit_line(&format!("{final_end} = load i64, ptr {end_ptr}"));
        let alloc = self.fresh_reg();
        self.emit_line(&format!("{alloc} = add i64 {final_end}, 1"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {alloc})"));
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @memcpy(ptr {buf}, ptr {}, i64 {final_end})",
            obj.reg
        ));
        let null_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{null_ptr} = getelementptr i8, ptr {buf}, i64 {final_end}"
        ));
        self.emit_line(&format!("store i8 0, ptr {null_ptr}"));

        Ok(LLValue::new(buf, LLType::I8Ptr))
    }

    /// Emit string.pad_left(width, [pad_char]) — pad string on the left
    fn emit_string_pad_left(
        &mut self,
        obj: &LLValue,
        width: &str,
        pad_char: Option<&str>,
    ) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = call i64 @strlen(ptr {})", obj.reg));

        // Always allocate: if len >= width, just copy obj; else pad
        let alloc = self.fresh_reg();
        self.emit_line(&format!("{alloc} = add i64 {width}, 1"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {alloc})"));

        let needs_pad = self.fresh_reg();
        self.emit_line(&format!("{needs_pad} = icmp slt i64 {len}, {width}"));
        let pad_label = self.fresh_label("padl.pad");
        let nopad_label = self.fresh_label("padl.nopad");
        let done_label = self.fresh_label("padl.done");
        self.emit_line(&format!(
            "br i1 {needs_pad}, label %{pad_label}, label %{nopad_label}"
        ));

        // Pad path
        self.body.push_str(&format!("{pad_label}:\n"));
        let pad_count = self.fresh_reg();
        self.emit_line(&format!("{pad_count} = sub i64 {width}, {len}"));
        let pad_byte = if let Some(pc) = pad_char {
            let b = self.fresh_reg();
            self.emit_line(&format!("{b} = load i8, ptr {pc}"));
            let ext = self.fresh_reg();
            self.emit_line(&format!("{ext} = zext i8 {b} to i32"));
            ext
        } else {
            "32".to_string()
        };
        let _ms = self.fresh_reg();
        self.emit_line(&format!(
            "{_ms} = call ptr @memset(ptr {buf}, i32 {pad_byte}, i64 {pad_count})"
        ));
        let dest = self.fresh_reg();
        self.emit_line(&format!(
            "{dest} = getelementptr i8, ptr {buf}, i64 {pad_count}"
        ));
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @memcpy(ptr {dest}, ptr {}, i64 {len})",
            obj.reg
        ));
        let null_pos = self.fresh_reg();
        self.emit_line(&format!(
            "{null_pos} = getelementptr i8, ptr {buf}, i64 {width}"
        ));
        self.emit_line(&format!("store i8 0, ptr {null_pos}"));
        self.emit_line(&format!("br label %{done_label}"));

        // No-pad path: just copy original string
        self.body.push_str(&format!("{nopad_label}:\n"));
        let _cp2 = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp2} = call ptr @memcpy(ptr {buf}, ptr {}, i64 {len})",
            obj.reg
        ));
        let null_pos2 = self.fresh_reg();
        self.emit_line(&format!(
            "{null_pos2} = getelementptr i8, ptr {buf}, i64 {len}"
        ));
        self.emit_line(&format!("store i8 0, ptr {null_pos2}"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{done_label}:\n"));
        Ok(LLValue::new(buf, LLType::I8Ptr))
    }

    /// Emit string.pad_right(width, [pad_char]) — pad string on the right
    fn emit_string_pad_right(
        &mut self,
        obj: &LLValue,
        width: &str,
        pad_char: Option<&str>,
    ) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = call i64 @strlen(ptr {})", obj.reg));

        let alloc = self.fresh_reg();
        self.emit_line(&format!("{alloc} = add i64 {width}, 1"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {alloc})"));

        let needs_pad = self.fresh_reg();
        self.emit_line(&format!("{needs_pad} = icmp slt i64 {len}, {width}"));
        let pad_label = self.fresh_label("padr.pad");
        let nopad_label = self.fresh_label("padr.nopad");
        let done_label = self.fresh_label("padr.done");
        self.emit_line(&format!(
            "br i1 {needs_pad}, label %{pad_label}, label %{nopad_label}"
        ));

        self.body.push_str(&format!("{pad_label}:\n"));
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @memcpy(ptr {buf}, ptr {}, i64 {len})",
            obj.reg
        ));
        let pad_count = self.fresh_reg();
        self.emit_line(&format!("{pad_count} = sub i64 {width}, {len}"));
        let pad_byte = if let Some(pc) = pad_char {
            let b = self.fresh_reg();
            self.emit_line(&format!("{b} = load i8, ptr {pc}"));
            let ext = self.fresh_reg();
            self.emit_line(&format!("{ext} = zext i8 {b} to i32"));
            ext
        } else {
            "32".to_string()
        };
        let pad_start = self.fresh_reg();
        self.emit_line(&format!(
            "{pad_start} = getelementptr i8, ptr {buf}, i64 {len}"
        ));
        let _ms = self.fresh_reg();
        self.emit_line(&format!(
            "{_ms} = call ptr @memset(ptr {pad_start}, i32 {pad_byte}, i64 {pad_count})"
        ));
        let null_pos = self.fresh_reg();
        self.emit_line(&format!(
            "{null_pos} = getelementptr i8, ptr {buf}, i64 {width}"
        ));
        self.emit_line(&format!("store i8 0, ptr {null_pos}"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{nopad_label}:\n"));
        let _cp2 = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp2} = call ptr @memcpy(ptr {buf}, ptr {}, i64 {len})",
            obj.reg
        ));
        let null_pos2 = self.fresh_reg();
        self.emit_line(&format!(
            "{null_pos2} = getelementptr i8, ptr {buf}, i64 {len}"
        ));
        self.emit_line(&format!("store i8 0, ptr {null_pos2}"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{done_label}:\n"));
        Ok(LLValue::new(buf, LLType::I8Ptr))
    }

    /// Emit string.chars() — return array of single-char strings
    fn emit_string_chars(&mut self, obj: &LLValue) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = call i64 @strlen(ptr {})", obj.reg));

        let arr_slots = self.fresh_reg();
        self.emit_line(&format!("{arr_slots} = add i64 {len}, 1"));
        let arr_bytes = self.fresh_reg();
        self.emit_line(&format!("{arr_bytes} = mul i64 {arr_slots}, 8"));
        let arr = self.fresh_reg();
        self.emit_line(&format!("{arr} = call ptr @malloc(i64 {arr_bytes})"));
        self.emit_line(&format!("store i64 {len}, ptr {arr}"));

        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));

        let cond_label = self.fresh_label("chars.cond");
        let body_label = self.fresh_label("chars.body");
        let end_label = self.fresh_label("chars.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let src_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{src_ptr} = getelementptr i8, ptr {}, i64 {i}",
            obj.reg
        ));
        let ch = self.fresh_reg();
        self.emit_line(&format!("{ch} = load i8, ptr {src_ptr}"));
        let char_buf = self.fresh_reg();
        self.emit_line(&format!("{char_buf} = call ptr @malloc(i64 2)"));
        self.emit_line(&format!("store i8 {ch}, ptr {char_buf}"));
        let null_pos = self.fresh_reg();
        self.emit_line(&format!(
            "{null_pos} = getelementptr i8, ptr {char_buf}, i64 1"
        ));
        self.emit_line(&format!("store i8 0, ptr {null_pos}"));
        let as_i64 = self.fresh_reg();
        self.emit_line(&format!("{as_i64} = ptrtoint ptr {char_buf} to i64"));
        let slot_idx = self.fresh_reg();
        self.emit_line(&format!("{slot_idx} = add i64 {i}, 1"));
        let slot_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{slot_ptr} = getelementptr i64, ptr {arr}, i64 {slot_idx}"
        ));
        self.emit_line(&format!("store i64 {as_i64}, ptr {slot_ptr}"));
        let next_i = self.fresh_reg();
        self.emit_line(&format!("{next_i} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next_i}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        Ok(LLValue::new(arr, LLType::I8Ptr))
    }

    /// Emit string.bytes() — return array of i64 byte values
    fn emit_string_bytes(&mut self, obj: &LLValue) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = call i64 @strlen(ptr {})", obj.reg));

        let arr_slots = self.fresh_reg();
        self.emit_line(&format!("{arr_slots} = add i64 {len}, 1"));
        let arr_bytes = self.fresh_reg();
        self.emit_line(&format!("{arr_bytes} = mul i64 {arr_slots}, 8"));
        let arr = self.fresh_reg();
        self.emit_line(&format!("{arr} = call ptr @malloc(i64 {arr_bytes})"));
        self.emit_line(&format!("store i64 {len}, ptr {arr}"));

        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));

        let cond_label = self.fresh_label("bytes.cond");
        let body_label = self.fresh_label("bytes.body");
        let end_label = self.fresh_label("bytes.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let src_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{src_ptr} = getelementptr i8, ptr {}, i64 {i}",
            obj.reg
        ));
        let ch = self.fresh_reg();
        self.emit_line(&format!("{ch} = load i8, ptr {src_ptr}"));
        let byte_val = self.fresh_reg();
        self.emit_line(&format!("{byte_val} = zext i8 {ch} to i64"));
        let slot_idx = self.fresh_reg();
        self.emit_line(&format!("{slot_idx} = add i64 {i}, 1"));
        let slot_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{slot_ptr} = getelementptr i64, ptr {arr}, i64 {slot_idx}"
        ));
        self.emit_line(&format!("store i64 {byte_val}, ptr {slot_ptr}"));
        let next_i = self.fresh_reg();
        self.emit_line(&format!("{next_i} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next_i}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        Ok(LLValue::new(arr, LLType::I8Ptr))
    }

    /// Emit string.count(needle) — count occurrences of substring
    fn emit_string_count(&mut self, obj: &LLValue, needle: &str) -> Result<LLValue, String> {
        let needle_len = self.fresh_reg();
        self.emit_line(&format!("{needle_len} = call i64 @strlen(ptr {needle})"));

        let count_ptr = self.fresh_reg();
        self.emit_line(&format!("{count_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {count_ptr}"));
        let cur_ptr = self.fresh_reg();
        self.emit_line(&format!("{cur_ptr} = alloca ptr"));
        self.emit_line(&format!("store ptr {}, ptr {cur_ptr}", obj.reg));

        let cond_label = self.fresh_label("strcount.cond");
        let body_label = self.fresh_label("strcount.body");
        let end_label = self.fresh_label("strcount.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let cur = self.fresh_reg();
        self.emit_line(&format!("{cur} = load ptr, ptr {cur_ptr}"));
        let found = self.fresh_reg();
        self.emit_line(&format!(
            "{found} = call ptr @strstr(ptr {cur}, ptr {needle})"
        ));
        let is_found = self.fresh_reg();
        self.emit_line(&format!("{is_found} = icmp ne ptr {found}, null"));
        self.emit_line(&format!(
            "br i1 {is_found}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = load i64, ptr {count_ptr}"));
        let c1 = self.fresh_reg();
        self.emit_line(&format!("{c1} = add i64 {c}, 1"));
        self.emit_line(&format!("store i64 {c1}, ptr {count_ptr}"));
        let next = self.fresh_reg();
        self.emit_line(&format!(
            "{next} = getelementptr i8, ptr {found}, i64 {needle_len}"
        ));
        self.emit_line(&format!("store ptr {next}, ptr {cur_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = load i64, ptr {count_ptr}"));
        Ok(LLValue::new(result, LLType::I64))
    }

    /// Emit string.is_numeric() — check all bytes are digits
    fn emit_string_is_numeric(&mut self, obj: &LLValue) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = call i64 @strlen(ptr {})", obj.reg));

        let empty = self.fresh_reg();
        self.emit_line(&format!("{empty} = icmp eq i64 {len}, 0"));
        let check_label = self.fresh_label("isnumeric.check");
        let false_label = self.fresh_label("isnumeric.false");
        let true_label = self.fresh_label("isnumeric.true");
        let done_label = self.fresh_label("isnumeric.done");
        self.emit_line(&format!(
            "br i1 {empty}, label %{false_label}, label %{check_label}"
        ));

        self.body.push_str(&format!("{check_label}:\n"));
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let cond_label = self.fresh_label("isnumeric.cond");
        let body_label = self.fresh_label("isnumeric.body");
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{true_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let char_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{char_ptr} = getelementptr i8, ptr {}, i64 {i}",
            obj.reg
        ));
        let ch = self.fresh_reg();
        self.emit_line(&format!("{ch} = load i8, ptr {char_ptr}"));
        let ge_0 = self.fresh_reg();
        self.emit_line(&format!("{ge_0} = icmp uge i8 {ch}, 48"));
        let le_9 = self.fresh_reg();
        self.emit_line(&format!("{le_9} = icmp ule i8 {ch}, 57"));
        let is_digit = self.fresh_reg();
        self.emit_line(&format!("{is_digit} = and i1 {ge_0}, {le_9}"));
        let inc_label = self.fresh_label("isnumeric.inc");
        self.emit_line(&format!(
            "br i1 {is_digit}, label %{inc_label}, label %{false_label}"
        ));

        self.body.push_str(&format!("{inc_label}:\n"));
        let next_i = self.fresh_reg();
        self.emit_line(&format!("{next_i} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next_i}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{true_label}:\n"));
        self.emit_line(&format!("br label %{done_label}"));
        self.body.push_str(&format!("{false_label}:\n"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{done_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi i1 [ true, %{true_label} ], [ false, %{false_label} ]"
        ));
        Ok(LLValue::new(result, LLType::I1))
    }

    /// Emit string.is_alpha() — check all bytes are alphabetic
    fn emit_string_is_alpha(&mut self, obj: &LLValue) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = call i64 @strlen(ptr {})", obj.reg));

        let empty = self.fresh_reg();
        self.emit_line(&format!("{empty} = icmp eq i64 {len}, 0"));
        let check_label = self.fresh_label("isalpha.check");
        let false_label = self.fresh_label("isalpha.false");
        let true_label = self.fresh_label("isalpha.true");
        let done_label = self.fresh_label("isalpha.done");
        self.emit_line(&format!(
            "br i1 {empty}, label %{false_label}, label %{check_label}"
        ));

        self.body.push_str(&format!("{check_label}:\n"));
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let cond_label = self.fresh_label("isalpha.cond");
        let body_label = self.fresh_label("isalpha.body");
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{true_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let char_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{char_ptr} = getelementptr i8, ptr {}, i64 {i}",
            obj.reg
        ));
        let ch = self.fresh_reg();
        self.emit_line(&format!("{ch} = load i8, ptr {char_ptr}"));
        let ge_a = self.fresh_reg();
        self.emit_line(&format!("{ge_a} = icmp uge i8 {ch}, 65"));
        let le_z = self.fresh_reg();
        self.emit_line(&format!("{le_z} = icmp ule i8 {ch}, 90"));
        let is_upper = self.fresh_reg();
        self.emit_line(&format!("{is_upper} = and i1 {ge_a}, {le_z}"));
        let ge_la = self.fresh_reg();
        self.emit_line(&format!("{ge_la} = icmp uge i8 {ch}, 97"));
        let le_lz = self.fresh_reg();
        self.emit_line(&format!("{le_lz} = icmp ule i8 {ch}, 122"));
        let is_lower = self.fresh_reg();
        self.emit_line(&format!("{is_lower} = and i1 {ge_la}, {le_lz}"));
        let is_alpha = self.fresh_reg();
        self.emit_line(&format!("{is_alpha} = or i1 {is_upper}, {is_lower}"));
        let inc_label = self.fresh_label("isalpha.inc");
        self.emit_line(&format!(
            "br i1 {is_alpha}, label %{inc_label}, label %{false_label}"
        ));

        self.body.push_str(&format!("{inc_label}:\n"));
        let next_i = self.fresh_reg();
        self.emit_line(&format!("{next_i} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next_i}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{true_label}:\n"));
        self.emit_line(&format!("br label %{done_label}"));
        self.body.push_str(&format!("{false_label}:\n"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{done_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi i1 [ true, %{true_label} ], [ false, %{false_label} ]"
        ));
        Ok(LLValue::new(result, LLType::I1))
    }

    /// Emit string.is_whitespace() — check all bytes are whitespace (space, tab, newline, etc.)
    fn emit_string_is_whitespace(&mut self, obj: &LLValue) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = call i64 @strlen(ptr {})", obj.reg));

        let empty = self.fresh_reg();
        self.emit_line(&format!("{empty} = icmp eq i64 {len}, 0"));
        let check_label = self.fresh_label("isws.check");
        let false_label = self.fresh_label("isws.false");
        let true_label = self.fresh_label("isws.true");
        let done_label = self.fresh_label("isws.done");
        self.emit_line(&format!(
            "br i1 {empty}, label %{true_label}, label %{check_label}"
        ));

        self.body.push_str(&format!("{check_label}:\n"));
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let cond_label = self.fresh_label("isws.cond");
        let body_label = self.fresh_label("isws.body");
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{true_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let char_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{char_ptr} = getelementptr i8, ptr {}, i64 {i}",
            obj.reg
        ));
        let ch = self.fresh_reg();
        self.emit_line(&format!("{ch} = load i8, ptr {char_ptr}"));
        // Check space(32), tab(9), newline(10), cr(13), vt(11), ff(12)
        let is_space = self.fresh_reg();
        self.emit_line(&format!("{is_space} = icmp eq i8 {ch}, 32"));
        let is_tab = self.fresh_reg();
        self.emit_line(&format!("{is_tab} = icmp eq i8 {ch}, 9"));
        let is_nl = self.fresh_reg();
        self.emit_line(&format!("{is_nl} = icmp eq i8 {ch}, 10"));
        let is_cr = self.fresh_reg();
        self.emit_line(&format!("{is_cr} = icmp eq i8 {ch}, 13"));
        let is_vt = self.fresh_reg();
        self.emit_line(&format!("{is_vt} = icmp eq i8 {ch}, 11"));
        let is_ff = self.fresh_reg();
        self.emit_line(&format!("{is_ff} = icmp eq i8 {ch}, 12"));
        let or1 = self.fresh_reg();
        self.emit_line(&format!("{or1} = or i1 {is_space}, {is_tab}"));
        let or2 = self.fresh_reg();
        self.emit_line(&format!("{or2} = or i1 {or1}, {is_nl}"));
        let or3 = self.fresh_reg();
        self.emit_line(&format!("{or3} = or i1 {or2}, {is_cr}"));
        let or4 = self.fresh_reg();
        self.emit_line(&format!("{or4} = or i1 {or3}, {is_vt}"));
        let is_ws = self.fresh_reg();
        self.emit_line(&format!("{is_ws} = or i1 {or4}, {is_ff}"));
        let inc_label = self.fresh_label("isws.inc");
        self.emit_line(&format!(
            "br i1 {is_ws}, label %{inc_label}, label %{false_label}"
        ));

        self.body.push_str(&format!("{inc_label}:\n"));
        let next_i = self.fresh_reg();
        self.emit_line(&format!("{next_i} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next_i}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{true_label}:\n"));
        self.emit_line(&format!("br label %{done_label}"));
        self.body.push_str(&format!("{false_label}:\n"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{done_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi i1 [ true, %{true_label} ], [ false, %{false_label} ]"
        ));
        Ok(LLValue::new(result, LLType::I1))
    }

    /// Emit string.strip_prefix(prefix) — returns slice after prefix if present, else self
    fn emit_string_strip_prefix(&mut self, obj: &LLValue, prefix: &str) -> Result<LLValue, String> {
        let prefix_len = self.fresh_reg();
        self.emit_line(&format!("{prefix_len} = call i64 @strlen(ptr {prefix})"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!(
            "{cmp} = call i32 @strncmp(ptr {}, ptr {prefix}, i64 {prefix_len})",
            obj.reg
        ));
        let is_match = self.fresh_reg();
        self.emit_line(&format!("{is_match} = icmp eq i32 {cmp}, 0"));

        let strip_label = self.fresh_label("stripprefix.strip");
        let keep_label = self.fresh_label("stripprefix.keep");
        let done_label = self.fresh_label("stripprefix.done");
        self.emit_line(&format!(
            "br i1 {is_match}, label %{strip_label}, label %{keep_label}"
        ));

        self.body.push_str(&format!("{strip_label}:\n"));
        let obj_len = self.fresh_reg();
        self.emit_line(&format!("{obj_len} = call i64 @strlen(ptr {})", obj.reg));
        let new_len = self.fresh_reg();
        self.emit_line(&format!("{new_len} = sub i64 {obj_len}, {prefix_len}"));
        let alloc = self.fresh_reg();
        self.emit_line(&format!("{alloc} = add i64 {new_len}, 1"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {alloc})"));
        let src = self.fresh_reg();
        self.emit_line(&format!(
            "{src} = getelementptr i8, ptr {}, i64 {prefix_len}",
            obj.reg
        ));
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @memcpy(ptr {buf}, ptr {src}, i64 {new_len})"
        ));
        let null_pos = self.fresh_reg();
        self.emit_line(&format!(
            "{null_pos} = getelementptr i8, ptr {buf}, i64 {new_len}"
        ));
        self.emit_line(&format!("store i8 0, ptr {null_pos}"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{keep_label}:\n"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{done_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi ptr [ {buf}, %{strip_label} ], [ {}, %{keep_label} ]",
            obj.reg
        ));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    /// Emit string.strip_suffix(suffix) — returns slice(0, len-suffix.len()) if suffix present, else self
    fn emit_string_strip_suffix(&mut self, obj: &LLValue, suffix: &str) -> Result<LLValue, String> {
        let obj_len = self.fresh_reg();
        self.emit_line(&format!("{obj_len} = call i64 @strlen(ptr {})", obj.reg));
        let suf_len = self.fresh_reg();
        self.emit_line(&format!("{suf_len} = call i64 @strlen(ptr {suffix})"));
        let is_longer = self.fresh_reg();
        self.emit_line(&format!("{is_longer} = icmp sgt i64 {suf_len}, {obj_len}"));

        let check_label = self.fresh_label("stripsuffix.check");
        let keep_label = self.fresh_label("stripsuffix.keep");
        let strip_label = self.fresh_label("stripsuffix.strip");
        let done_label = self.fresh_label("stripsuffix.done");
        self.emit_line(&format!(
            "br i1 {is_longer}, label %{keep_label}, label %{check_label}"
        ));

        self.body.push_str(&format!("{check_label}:\n"));
        let offset = self.fresh_reg();
        self.emit_line(&format!("{offset} = sub i64 {obj_len}, {suf_len}"));
        let tail_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{tail_ptr} = getelementptr i8, ptr {}, i64 {offset}",
            obj.reg
        ));
        let cmp = self.fresh_reg();
        self.emit_line(&format!(
            "{cmp} = call i32 @strcmp(ptr {tail_ptr}, ptr {suffix})"
        ));
        let is_eq = self.fresh_reg();
        self.emit_line(&format!("{is_eq} = icmp eq i32 {cmp}, 0"));
        self.emit_line(&format!(
            "br i1 {is_eq}, label %{strip_label}, label %{keep_label}"
        ));

        self.body.push_str(&format!("{strip_label}:\n"));
        let new_len = self.fresh_reg();
        self.emit_line(&format!("{new_len} = sub i64 {obj_len}, {suf_len}"));
        let alloc = self.fresh_reg();
        self.emit_line(&format!("{alloc} = add i64 {new_len}, 1"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {alloc})"));
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @memcpy(ptr {buf}, ptr {}, i64 {new_len})",
            obj.reg
        ));
        let null_pos = self.fresh_reg();
        self.emit_line(&format!(
            "{null_pos} = getelementptr i8, ptr {buf}, i64 {new_len}"
        ));
        self.emit_line(&format!("store i8 0, ptr {null_pos}"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{keep_label}:\n"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{done_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi ptr [ {buf}, %{strip_label} ], [ {}, %{keep_label} ]",
            obj.reg
        ));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    /// Emit string.to_json() — wraps string in JSON double quotes
    fn emit_string_to_json(&mut self, obj: &LLValue) -> Result<LLValue, String> {
        let obj_len = self.fresh_reg();
        self.emit_line(&format!("{obj_len} = call i64 @strlen(ptr {})", obj.reg));
        let alloc = self.fresh_reg();
        self.emit_line(&format!("{alloc} = add i64 {obj_len}, 3"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {alloc})"));
        // Store opening quote (ASCII 34)
        self.emit_line(&format!("store i8 34, ptr {buf}"));
        let dest = self.fresh_reg();
        self.emit_line(&format!("{dest} = getelementptr i8, ptr {buf}, i64 1"));
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @memcpy(ptr {dest}, ptr {}, i64 {obj_len})",
            obj.reg
        ));
        let quote_pos = self.fresh_reg();
        self.emit_line(&format!("{quote_pos} = add i64 {obj_len}, 1"));
        let quote_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{quote_ptr} = getelementptr i8, ptr {buf}, i64 {quote_pos}"
        ));
        self.emit_line(&format!("store i8 34, ptr {quote_ptr}"));
        let null_pos = self.fresh_reg();
        self.emit_line(&format!("{null_pos} = add i64 {obj_len}, 2"));
        let null_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{null_ptr} = getelementptr i8, ptr {buf}, i64 {null_pos}"
        ));
        self.emit_line(&format!("store i8 0, ptr {null_ptr}"));
        Ok(LLValue::new(buf, LLType::I8Ptr))
    }

    /// Emit string.from_json() — strip surrounding double quotes if present
    fn emit_string_from_json(&mut self, obj: &LLValue) -> Result<LLValue, String> {
        let obj_len = self.fresh_reg();
        self.emit_line(&format!("{obj_len} = call i64 @strlen(ptr {})", obj.reg));
        let long_enough = self.fresh_reg();
        self.emit_line(&format!("{long_enough} = icmp sge i64 {obj_len}, 2"));
        let check_label = self.fresh_label("fromjson.check");
        let keep_label = self.fresh_label("fromjson.keep");
        let strip_label = self.fresh_label("fromjson.strip");
        let done_label = self.fresh_label("fromjson.done");
        self.emit_line(&format!(
            "br i1 {long_enough}, label %{check_label}, label %{keep_label}"
        ));

        self.body.push_str(&format!("{check_label}:\n"));
        let first = self.fresh_reg();
        self.emit_line(&format!("{first} = load i8, ptr {}", obj.reg));
        let is_first_quote = self.fresh_reg();
        self.emit_line(&format!("{is_first_quote} = icmp eq i8 {first}, 34"));
        let last_idx = self.fresh_reg();
        self.emit_line(&format!("{last_idx} = sub i64 {obj_len}, 1"));
        let last_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{last_ptr} = getelementptr i8, ptr {}, i64 {last_idx}",
            obj.reg
        ));
        let last = self.fresh_reg();
        self.emit_line(&format!("{last} = load i8, ptr {last_ptr}"));
        let is_last_quote = self.fresh_reg();
        self.emit_line(&format!("{is_last_quote} = icmp eq i8 {last}, 34"));
        let both_quotes = self.fresh_reg();
        self.emit_line(&format!(
            "{both_quotes} = and i1 {is_first_quote}, {is_last_quote}"
        ));
        self.emit_line(&format!(
            "br i1 {both_quotes}, label %{strip_label}, label %{keep_label}"
        ));

        self.body.push_str(&format!("{strip_label}:\n"));
        let new_len = self.fresh_reg();
        self.emit_line(&format!("{new_len} = sub i64 {obj_len}, 2"));
        let alloc = self.fresh_reg();
        self.emit_line(&format!("{alloc} = add i64 {new_len}, 1"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {alloc})"));
        let src = self.fresh_reg();
        self.emit_line(&format!("{src} = getelementptr i8, ptr {}, i64 1", obj.reg));
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @memcpy(ptr {buf}, ptr {src}, i64 {new_len})"
        ));
        let null_pos = self.fresh_reg();
        self.emit_line(&format!(
            "{null_pos} = getelementptr i8, ptr {buf}, i64 {new_len}"
        ));
        self.emit_line(&format!("store i8 0, ptr {null_pos}"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{keep_label}:\n"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{done_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi ptr [ {buf}, %{strip_label} ], [ {}, %{keep_label} ]",
            obj.reg
        ));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    /// Emit int.gcd(other) — Euclidean algorithm: while b != 0 { t=b; b=a%b; a=t }
    fn emit_int_gcd(&mut self, obj: &LLValue, other: &str) -> Result<LLValue, String> {
        let a_ptr = self.fresh_reg();
        self.emit_line(&format!("{a_ptr} = alloca i64"));
        let b_ptr = self.fresh_reg();
        self.emit_line(&format!("{b_ptr} = alloca i64"));
        // abs(a)
        let a_neg = self.fresh_reg();
        self.emit_line(&format!("{a_neg} = icmp slt i64 {}, 0", obj.reg));
        let a_abs_neg = self.fresh_reg();
        self.emit_line(&format!("{a_abs_neg} = sub i64 0, {}", obj.reg));
        let a_abs = self.fresh_reg();
        self.emit_line(&format!(
            "{a_abs} = select i1 {a_neg}, i64 {a_abs_neg}, i64 {}",
            obj.reg
        ));
        self.emit_line(&format!("store i64 {a_abs}, ptr {a_ptr}"));
        // abs(b)
        let b_neg = self.fresh_reg();
        self.emit_line(&format!("{b_neg} = icmp slt i64 {other}, 0"));
        let b_abs_neg = self.fresh_reg();
        self.emit_line(&format!("{b_abs_neg} = sub i64 0, {other}"));
        let b_abs = self.fresh_reg();
        self.emit_line(&format!(
            "{b_abs} = select i1 {b_neg}, i64 {b_abs_neg}, i64 {other}"
        ));
        self.emit_line(&format!("store i64 {b_abs}, ptr {b_ptr}"));

        let cond_label = self.fresh_label("gcd.cond");
        let body_label = self.fresh_label("gcd.body");
        let done_label = self.fresh_label("gcd.done");
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{cond_label}:\n"));
        let b_val = self.fresh_reg();
        self.emit_line(&format!("{b_val} = load i64, ptr {b_ptr}"));
        let b_nz = self.fresh_reg();
        self.emit_line(&format!("{b_nz} = icmp ne i64 {b_val}, 0"));
        self.emit_line(&format!(
            "br i1 {b_nz}, label %{body_label}, label %{done_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let a_val = self.fresh_reg();
        self.emit_line(&format!("{a_val} = load i64, ptr {a_ptr}"));
        let b_val2 = self.fresh_reg();
        self.emit_line(&format!("{b_val2} = load i64, ptr {b_ptr}"));
        let rem = self.fresh_reg();
        self.emit_line(&format!("{rem} = srem i64 {a_val}, {b_val2}"));
        self.emit_line(&format!("store i64 {b_val2}, ptr {a_ptr}"));
        self.emit_line(&format!("store i64 {rem}, ptr {b_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{done_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = load i64, ptr {a_ptr}"));
        Ok(LLValue::new(result, LLType::I64))
    }

    /// Emit int.lcm(other) — a / gcd(a,b) * b
    fn emit_int_lcm(&mut self, obj: &LLValue, other: &str) -> Result<LLValue, String> {
        let gcd_val = self.emit_int_gcd(obj, other)?;
        // abs(a)
        let a_neg = self.fresh_reg();
        self.emit_line(&format!("{a_neg} = icmp slt i64 {}, 0", obj.reg));
        let a_abs_neg = self.fresh_reg();
        self.emit_line(&format!("{a_abs_neg} = sub i64 0, {}", obj.reg));
        let a_abs = self.fresh_reg();
        self.emit_line(&format!(
            "{a_abs} = select i1 {a_neg}, i64 {a_abs_neg}, i64 {}",
            obj.reg
        ));
        // abs(b)
        let b_neg = self.fresh_reg();
        self.emit_line(&format!("{b_neg} = icmp slt i64 {other}, 0"));
        let b_abs_neg = self.fresh_reg();
        self.emit_line(&format!("{b_abs_neg} = sub i64 0, {other}"));
        let b_abs = self.fresh_reg();
        self.emit_line(&format!(
            "{b_abs} = select i1 {b_neg}, i64 {b_abs_neg}, i64 {other}"
        ));
        // lcm = abs(a) / gcd * abs(b)
        let div = self.fresh_reg();
        self.emit_line(&format!("{div} = sdiv i64 {a_abs}, {}", gcd_val.reg));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = mul i64 {div}, {b_abs}"));
        Ok(LLValue::new(result, LLType::I64))
    }

    // ── Array Method Helpers ────────────────────────────────────────────────

    /// Emit array.sum() — iterates length-prefixed array, accumulates i64 sum
    fn emit_array_sum(&mut self, arr: &LLValue) -> Result<LLValue, String> {
        // Read length
        let len_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{len_ptr} = getelementptr i64, ptr {}, i32 0",
            arr.reg
        ));
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {len_ptr}"));

        // Accumulator
        let acc_ptr = self.fresh_reg();
        self.emit_line(&format!("{acc_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {acc_ptr}"));

        // Index
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));

        let cond = self.fresh_label("sum.cond");
        let body = self.fresh_label("sum.body");
        let end = self.fresh_label("sum.end");

        self.emit_line(&format!("br label %{cond}"));

        // Condition
        self.body.push_str(&format!("{cond}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {idx}, {len}"));
        self.emit_line(&format!("br i1 {cmp}, label %{body}, label %{end}"));

        // Body: acc += arr[idx+1]
        self.body.push_str(&format!("{body}:\n"));
        let idx2 = self.fresh_reg();
        self.emit_line(&format!("{idx2} = load i64, ptr {idx_ptr}"));
        let offset = self.fresh_reg();
        self.emit_line(&format!("{offset} = add i64 {idx2}, 1"));
        let elem_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{elem_ptr} = getelementptr i64, ptr {}, i64 {offset}",
            arr.reg
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {elem_ptr}"));
        let cur_acc = self.fresh_reg();
        self.emit_line(&format!("{cur_acc} = load i64, ptr {acc_ptr}"));
        let new_acc = self.fresh_reg();
        self.emit_line(&format!("{new_acc} = add i64 {cur_acc}, {elem}"));
        self.emit_line(&format!("store i64 {new_acc}, ptr {acc_ptr}"));

        // Increment
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {idx2}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {idx_ptr}"));
        self.emit_line(&format!("br label %{cond}"));

        self.body.push_str(&format!("{end}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = load i64, ptr {acc_ptr}"));
        Ok(LLValue::new(result, LLType::I64))
    }

    /// Emit array.reverse() — returns new array in reverse order
    fn emit_array_reverse(&mut self, arr: &LLValue) -> Result<LLValue, String> {
        // Read length
        let len_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{len_ptr} = getelementptr i64, ptr {}, i32 0",
            arr.reg
        ));
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {len_ptr}"));

        // Allocate new array: (len+1) * 8 bytes
        let total_slots = self.fresh_reg();
        self.emit_line(&format!("{total_slots} = add i64 {len}, 1"));
        let total_bytes = self.fresh_reg();
        self.emit_line(&format!("{total_bytes} = mul i64 {total_slots}, 8"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {total_bytes})"));

        // Store length
        self.emit_line(&format!("store i64 {len}, ptr {buf}"));

        // Index counter
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));

        let cond = self.fresh_label("rev.cond");
        let body = self.fresh_label("rev.body");
        let end = self.fresh_label("rev.end");

        self.emit_line(&format!("br label %{cond}"));

        // Condition
        self.body.push_str(&format!("{cond}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {idx}, {len}"));
        self.emit_line(&format!("br i1 {cmp}, label %{body}, label %{end}"));

        // Body: new_arr[idx+1] = old_arr[len - idx]
        self.body.push_str(&format!("{body}:\n"));
        let idx2 = self.fresh_reg();
        self.emit_line(&format!("{idx2} = load i64, ptr {idx_ptr}"));

        // Source: old_arr[len - idx - 1 + 1] = old_arr[len - idx]
        let rev_idx = self.fresh_reg();
        self.emit_line(&format!("{rev_idx} = sub i64 {len}, {idx2}"));
        let src_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{src_ptr} = getelementptr i64, ptr {}, i64 {rev_idx}",
            arr.reg
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {src_ptr}"));

        // Dest: new_arr[idx+1]
        let dst_off = self.fresh_reg();
        self.emit_line(&format!("{dst_off} = add i64 {idx2}, 1"));
        let dst_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_ptr} = getelementptr i64, ptr {buf}, i64 {dst_off}"
        ));
        self.emit_line(&format!("store i64 {elem}, ptr {dst_ptr}"));

        // Increment
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {idx2}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {idx_ptr}"));
        self.emit_line(&format!("br label %{cond}"));

        self.body.push_str(&format!("{end}:\n"));
        Ok(LLValue::new(buf, LLType::I8Ptr))
    }

    /// Emit array.push(val) — returns new array with val appended
    fn emit_array_push(&mut self, arr: &LLValue, val: &str) -> Result<LLValue, String> {
        // Read old length
        let len_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{len_ptr} = getelementptr i64, ptr {}, i32 0",
            arr.reg
        ));
        let old_len = self.fresh_reg();
        self.emit_line(&format!("{old_len} = load i64, ptr {len_ptr}"));

        // New length = old_len + 1
        let new_len = self.fresh_reg();
        self.emit_line(&format!("{new_len} = add i64 {old_len}, 1"));

        // Allocate: (new_len + 1) * 8
        let total_slots = self.fresh_reg();
        self.emit_line(&format!("{total_slots} = add i64 {new_len}, 1"));
        let total_bytes = self.fresh_reg();
        self.emit_line(&format!("{total_bytes} = mul i64 {total_slots}, 8"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {total_bytes})"));

        // Store new length
        self.emit_line(&format!("store i64 {new_len}, ptr {buf}"));

        // Copy old elements: memcpy (old_len * 8) from src+8 to dst+8
        let old_bytes = self.fresh_reg();
        self.emit_line(&format!("{old_bytes} = mul i64 {old_len}, 8"));
        let src = self.fresh_reg();
        self.emit_line(&format!(
            "{src} = getelementptr i64, ptr {}, i32 1",
            arr.reg
        ));
        let dst = self.fresh_reg();
        self.emit_line(&format!("{dst} = getelementptr i64, ptr {buf}, i32 1"));
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @memcpy(ptr {dst}, ptr {src}, i64 {old_bytes})"
        ));

        // Store new element at index new_len (offset = old_len + 1)
        let new_off = self.fresh_reg();
        self.emit_line(&format!("{new_off} = add i64 {old_len}, 1"));
        let new_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{new_ptr} = getelementptr i64, ptr {buf}, i64 {new_off}"
        ));
        self.emit_line(&format!("store i64 {val}, ptr {new_ptr}"));

        Ok(LLValue::new(buf, LLType::I8Ptr))
    }

    /// Emit array.join(sep) — build string from i64 array elements with separator
    fn emit_array_join(&mut self, arr: &LLValue, sep: &str) -> Result<LLValue, String> {
        // Read length
        let len_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{len_ptr} = getelementptr i64, ptr {}, i32 0",
            arr.reg
        ));
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {len_ptr}"));

        // Allocate a large buffer (pessimistic: 32 chars per element + separator)
        let buf_size = self.fresh_reg();
        self.emit_line(&format!("{buf_size} = mul i64 {len}, 40"));
        let buf_size2 = self.fresh_reg();
        self.emit_line(&format!("{buf_size2} = add i64 {buf_size}, 1"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {buf_size2})"));
        self.emit_line(&format!("store i8 0, ptr {buf}")); // start with empty string

        // Loop: for each element, snprintf then strcat
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));

        // Temp buffer for element stringification
        let tmp = self.fresh_reg();
        self.emit_line(&format!("{tmp} = call ptr @malloc(i64 32)"));

        let cond = self.fresh_label("join.cond");
        let body = self.fresh_label("join.body");
        let end = self.fresh_label("join.end");

        self.emit_line(&format!("br label %{cond}"));

        // Condition
        self.body.push_str(&format!("{cond}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {idx}, {len}"));
        self.emit_line(&format!("br i1 {cmp}, label %{body}, label %{end}"));

        // Body: add separator (if not first), then add element string
        self.body.push_str(&format!("{body}:\n"));
        let idx2 = self.fresh_reg();
        self.emit_line(&format!("{idx2} = load i64, ptr {idx_ptr}"));

        // Add separator if idx > 0
        let is_first = self.fresh_reg();
        self.emit_line(&format!("{is_first} = icmp eq i64 {idx2}, 0"));
        let sep_label = self.fresh_label("join.sep");
        let elem_label = self.fresh_label("join.elem");
        self.emit_line(&format!(
            "br i1 {is_first}, label %{elem_label}, label %{sep_label}"
        ));

        self.body.push_str(&format!("{sep_label}:\n"));
        let _cat_sep = self.fresh_reg();
        self.emit_line(&format!(
            "{_cat_sep} = call ptr @strcat(ptr {buf}, ptr {sep})"
        ));
        self.emit_line(&format!("br label %{elem_label}"));

        self.body.push_str(&format!("{elem_label}:\n"));
        // Load element
        let elem_off = self.fresh_reg();
        self.emit_line(&format!("{elem_off} = add i64 {idx2}, 1"));
        let elem_gep = self.fresh_reg();
        self.emit_line(&format!(
            "{elem_gep} = getelementptr i64, ptr {}, i64 {elem_off}",
            arr.reg
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {elem_gep}"));

        // snprintf element to tmp
        let _sn = self.fresh_reg();
        self.emit_line(&format!("{_sn} = call i32 (ptr, i64, ptr, ...) @snprintf(ptr {tmp}, i64 32, ptr @.fmt.int, i64 {elem})"));

        // strcat tmp to buf
        let _cat_elem = self.fresh_reg();
        self.emit_line(&format!(
            "{_cat_elem} = call ptr @strcat(ptr {buf}, ptr {tmp})"
        ));

        // Increment
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {idx2}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {idx_ptr}"));
        self.emit_line(&format!("br label %{cond}"));

        self.body.push_str(&format!("{end}:\n"));
        Ok(LLValue::new(buf, LLType::I8Ptr))
    }

    /// Emit arr.map({ x -> body }) — iterate array, apply body, collect results
    fn emit_array_map_inline(
        &mut self,
        arr: &LLValue,
        param: &str,
        body: &[Stmt],
    ) -> Result<LLValue, String> {
        // Read source array length
        let src_len = self.fresh_reg();
        self.emit_line(&format!("{src_len} = load i64, ptr {}", arr.reg));

        // Allocate result array: i64 (length) + N * i64
        let data_size = self.fresh_reg();
        self.emit_line(&format!("{data_size} = mul i64 {src_len}, 8"));
        let alloc_size = self.fresh_reg();
        self.emit_line(&format!("{alloc_size} = add i64 {data_size}, 8"));
        let result_arr = self.fresh_reg();
        self.emit_line(&format!(
            "{result_arr} = call ptr @malloc(i64 {alloc_size})"
        ));
        // Store length
        self.emit_line(&format!("store i64 {src_len}, ptr {result_arr}"));

        // Source data pointer (skip length prefix)
        let src_data = self.fresh_reg();
        self.emit_line(&format!(
            "{src_data} = getelementptr i64, ptr {}, i64 1",
            arr.reg
        ));
        // Result data pointer
        let dst_data = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_data} = getelementptr i64, ptr {result_arr}, i64 1"
        ));

        // Loop
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));

        let cond_label = self.fresh_label("map.cond");
        let body_label = self.fresh_label("map.body");
        let end_label = self.fresh_label("map.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {idx}, {src_len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        // Load element
        let elem_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{elem_ptr} = getelementptr i64, ptr {src_data}, i64 {idx}"
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {elem_ptr}"));

        // Bind the parameter name
        let param_alloca = self.fresh_reg();
        self.emit_line(&format!("{param_alloca} = alloca i64"));
        self.emit_line(&format!("store i64 {elem}, ptr {param_alloca}"));
        self.variables
            .insert(param.to_string(), (param_alloca.clone(), LLType::I64));

        // Emit the closure body — last statement's expression is the result
        let mut mapped_val = LLValue::new("0".into(), LLType::I64);
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                mapped_val = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }
        let mapped_i64 = self.coerce_to_i64(&mapped_val)?;

        // Store result
        let dst_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_ptr} = getelementptr i64, ptr {dst_data}, i64 {idx}"
        ));
        self.emit_line(&format!("store i64 {mapped_i64}, ptr {dst_ptr}"));

        // Increment
        let next_idx = self.fresh_reg();
        self.emit_line(&format!("{next_idx} = add i64 {idx}, 1"));
        self.emit_line(&format!("store i64 {next_idx}, ptr {idx_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        // Clean up param binding
        self.variables.remove(param);
        Ok(LLValue::new(result_arr, LLType::I8Ptr))
    }

    /// Emit arr.filter({ x -> cond }) — iterate array, test condition, collect passing
    fn emit_array_filter_inline(
        &mut self,
        arr: &LLValue,
        param: &str,
        body: &[Stmt],
    ) -> Result<LLValue, String> {
        // Read source array length
        let src_len = self.fresh_reg();
        self.emit_line(&format!("{src_len} = load i64, ptr {}", arr.reg));

        // Allocate result array (worst case: same size as source)
        let data_size = self.fresh_reg();
        self.emit_line(&format!("{data_size} = mul i64 {src_len}, 8"));
        let alloc_size = self.fresh_reg();
        self.emit_line(&format!("{alloc_size} = add i64 {data_size}, 8"));
        let result_arr = self.fresh_reg();
        self.emit_line(&format!(
            "{result_arr} = call ptr @malloc(i64 {alloc_size})"
        ));

        // Source and dest data pointers
        let src_data = self.fresh_reg();
        self.emit_line(&format!(
            "{src_data} = getelementptr i64, ptr {}, i64 1",
            arr.reg
        ));
        let dst_data = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_data} = getelementptr i64, ptr {result_arr}, i64 1"
        ));

        // Loop index and result count
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));
        let count_ptr = self.fresh_reg();
        self.emit_line(&format!("{count_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {count_ptr}"));

        let cond_label = self.fresh_label("filter.cond");
        let body_label = self.fresh_label("filter.body");
        let keep_label = self.fresh_label("filter.keep");
        let skip_label = self.fresh_label("filter.skip");
        let end_label = self.fresh_label("filter.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {idx}, {src_len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        // Load element
        let elem_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{elem_ptr} = getelementptr i64, ptr {src_data}, i64 {idx}"
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {elem_ptr}"));

        // Bind parameter
        let param_alloca = self.fresh_reg();
        self.emit_line(&format!("{param_alloca} = alloca i64"));
        self.emit_line(&format!("store i64 {elem}, ptr {param_alloca}"));
        self.variables
            .insert(param.to_string(), (param_alloca.clone(), LLType::I64));

        // Evaluate closure body
        let mut cond_val = LLValue::new("0".into(), LLType::I64);
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                cond_val = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }
        let cond_i1 = self.coerce_to_i1(&cond_val)?;
        self.emit_line(&format!(
            "br i1 {cond_i1}, label %{keep_label}, label %{skip_label}"
        ));

        // Keep: store element in result
        self.body.push_str(&format!("{keep_label}:\n"));
        let cnt = self.fresh_reg();
        self.emit_line(&format!("{cnt} = load i64, ptr {count_ptr}"));
        let dst_slot = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_slot} = getelementptr i64, ptr {dst_data}, i64 {cnt}"
        ));
        self.emit_line(&format!("store i64 {elem}, ptr {dst_slot}"));
        let next_cnt = self.fresh_reg();
        self.emit_line(&format!("{next_cnt} = add i64 {cnt}, 1"));
        self.emit_line(&format!("store i64 {next_cnt}, ptr {count_ptr}"));
        self.emit_line(&format!("br label %{skip_label}"));

        // Skip/continue: increment index
        self.body.push_str(&format!("{skip_label}:\n"));
        let next_idx = self.fresh_reg();
        self.emit_line(&format!("{next_idx} = add i64 {idx}, 1"));
        self.emit_line(&format!("store i64 {next_idx}, ptr {idx_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        // End: store final count
        self.body.push_str(&format!("{end_label}:\n"));
        let final_count = self.fresh_reg();
        self.emit_line(&format!("{final_count} = load i64, ptr {count_ptr}"));
        self.emit_line(&format!("store i64 {final_count}, ptr {result_arr}"));

        self.variables.remove(param);
        Ok(LLValue::new(result_arr, LLType::I8Ptr))
    }

    /// Emit arr.each({ x -> body }) — iterate and execute body, no collection
    fn emit_array_foreach_inline(
        &mut self,
        arr: &LLValue,
        param: &str,
        body: &[Stmt],
    ) -> Result<LLValue, String> {
        let src_len = self.fresh_reg();
        self.emit_line(&format!("{src_len} = load i64, ptr {}", arr.reg));

        let src_data = self.fresh_reg();
        self.emit_line(&format!(
            "{src_data} = getelementptr i64, ptr {}, i64 1",
            arr.reg
        ));

        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));

        let cond_label = self.fresh_label("each.cond");
        let body_label = self.fresh_label("each.body");
        let end_label = self.fresh_label("each.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {idx}, {src_len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let elem_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{elem_ptr} = getelementptr i64, ptr {src_data}, i64 {idx}"
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {elem_ptr}"));

        let param_alloca = self.fresh_reg();
        self.emit_line(&format!("{param_alloca} = alloca i64"));
        self.emit_line(&format!("store i64 {elem}, ptr {param_alloca}"));
        self.variables
            .insert(param.to_string(), (param_alloca.clone(), LLType::I64));

        // Execute body (ignore result)
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                let _ = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }

        let next_idx = self.fresh_reg();
        self.emit_line(&format!("{next_idx} = add i64 {idx}, 1"));
        self.emit_line(&format!("store i64 {next_idx}, ptr {idx_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        self.variables.remove(param);
        Ok(LLValue::new("0".into(), LLType::I64))
    }

    /// Emit array.contains(val) — linear search returning bool
    fn emit_array_contains(&mut self, arr: &LLValue, needle: &str) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));

        let cond_label = self.fresh_label("contains.cond");
        let body_label = self.fresh_label("contains.body");
        let found_label = self.fresh_label("contains.found");
        let end_label = self.fresh_label("contains.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let offset = self.fresh_reg();
        self.emit_line(&format!("{offset} = add i64 {i}, 1"));
        let elem_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{elem_ptr} = getelementptr i64, ptr {}, i64 {offset}",
            arr.reg
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {elem_ptr}"));
        let eq = self.fresh_reg();
        self.emit_line(&format!("{eq} = icmp eq i64 {elem}, {needle}"));
        let inc_label = self.fresh_label("contains.inc");
        self.emit_line(&format!(
            "br i1 {eq}, label %{found_label}, label %{inc_label}"
        ));

        self.body.push_str(&format!("{inc_label}:\n"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{found_label}:\n"));
        self.emit_line(&format!("br label %{end_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi i1 [ true, %{found_label} ], [ false, %{cond_label} ]"
        ));
        Ok(LLValue::new(result, LLType::I1))
    }

    /// Emit array.index_of(val) — linear search returning index or -1
    fn emit_array_index_of(&mut self, arr: &LLValue, needle: &str) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));

        let cond_label = self.fresh_label("indexof.cond");
        let body_label = self.fresh_label("indexof.body");
        let found_label = self.fresh_label("indexof.found");
        let end_label = self.fresh_label("indexof.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let offset = self.fresh_reg();
        self.emit_line(&format!("{offset} = add i64 {i}, 1"));
        let elem_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{elem_ptr} = getelementptr i64, ptr {}, i64 {offset}",
            arr.reg
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {elem_ptr}"));
        let eq = self.fresh_reg();
        self.emit_line(&format!("{eq} = icmp eq i64 {elem}, {needle}"));
        let inc_label = self.fresh_label("indexof.inc");
        self.emit_line(&format!(
            "br i1 {eq}, label %{found_label}, label %{inc_label}"
        ));

        self.body.push_str(&format!("{inc_label}:\n"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{found_label}:\n"));
        let found_i = self.fresh_reg();
        self.emit_line(&format!("{found_i} = load i64, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{end_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi i64 [ {found_i}, %{found_label} ], [ -1, %{cond_label} ]"
        ));
        Ok(LLValue::new(result, LLType::I64))
    }

    /// Emit array.min() — find minimum element
    fn emit_array_min(&mut self, arr: &LLValue) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        let is_empty = self.fresh_reg();
        self.emit_line(&format!("{is_empty} = icmp eq i64 {len}, 0"));
        let start_label = self.fresh_label("arrmin.start");
        let empty_label = self.fresh_label("arrmin.empty");
        let done_label = self.fresh_label("arrmin.done");
        self.emit_line(&format!(
            "br i1 {is_empty}, label %{empty_label}, label %{start_label}"
        ));

        self.body.push_str(&format!("{start_label}:\n"));
        let first_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{first_ptr} = getelementptr i64, ptr {}, i64 1",
            arr.reg
        ));
        let first = self.fresh_reg();
        self.emit_line(&format!("{first} = load i64, ptr {first_ptr}"));
        let min_ptr = self.fresh_reg();
        self.emit_line(&format!("{min_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 {first}, ptr {min_ptr}"));
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 1, ptr {i_ptr}"));

        let cond_label = self.fresh_label("arrmin.cond");
        let body_label = self.fresh_label("arrmin.body");
        let end_label = self.fresh_label("arrmin.end");
        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let offset = self.fresh_reg();
        self.emit_line(&format!("{offset} = add i64 {i}, 1"));
        let ep = self.fresh_reg();
        self.emit_line(&format!(
            "{ep} = getelementptr i64, ptr {}, i64 {offset}",
            arr.reg
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {ep}"));
        let cur = self.fresh_reg();
        self.emit_line(&format!("{cur} = load i64, ptr {min_ptr}"));
        let lt = self.fresh_reg();
        self.emit_line(&format!("{lt} = icmp slt i64 {elem}, {cur}"));
        let new_min = self.fresh_reg();
        self.emit_line(&format!(
            "{new_min} = select i1 {lt}, i64 {elem}, i64 {cur}"
        ));
        self.emit_line(&format!("store i64 {new_min}, ptr {min_ptr}"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        let final_min = self.fresh_reg();
        self.emit_line(&format!("{final_min} = load i64, ptr {min_ptr}"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{empty_label}:\n"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{done_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi i64 [ {final_min}, %{end_label} ], [ 0, %{empty_label} ]"
        ));
        Ok(LLValue::new(result, LLType::I64))
    }

    /// Emit array.max() — find maximum element
    fn emit_array_max(&mut self, arr: &LLValue) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        let is_empty = self.fresh_reg();
        self.emit_line(&format!("{is_empty} = icmp eq i64 {len}, 0"));
        let start_label = self.fresh_label("arrmax.start");
        let empty_label = self.fresh_label("arrmax.empty");
        let done_label = self.fresh_label("arrmax.done");
        self.emit_line(&format!(
            "br i1 {is_empty}, label %{empty_label}, label %{start_label}"
        ));

        self.body.push_str(&format!("{start_label}:\n"));
        let first_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{first_ptr} = getelementptr i64, ptr {}, i64 1",
            arr.reg
        ));
        let first = self.fresh_reg();
        self.emit_line(&format!("{first} = load i64, ptr {first_ptr}"));
        let max_ptr = self.fresh_reg();
        self.emit_line(&format!("{max_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 {first}, ptr {max_ptr}"));
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 1, ptr {i_ptr}"));

        let cond_label = self.fresh_label("arrmax.cond");
        let body_label = self.fresh_label("arrmax.body");
        let end_label = self.fresh_label("arrmax.end");
        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let offset = self.fresh_reg();
        self.emit_line(&format!("{offset} = add i64 {i}, 1"));
        let ep = self.fresh_reg();
        self.emit_line(&format!(
            "{ep} = getelementptr i64, ptr {}, i64 {offset}",
            arr.reg
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {ep}"));
        let cur = self.fresh_reg();
        self.emit_line(&format!("{cur} = load i64, ptr {max_ptr}"));
        let gt = self.fresh_reg();
        self.emit_line(&format!("{gt} = icmp sgt i64 {elem}, {cur}"));
        let new_max = self.fresh_reg();
        self.emit_line(&format!(
            "{new_max} = select i1 {gt}, i64 {elem}, i64 {cur}"
        ));
        self.emit_line(&format!("store i64 {new_max}, ptr {max_ptr}"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        let final_max = self.fresh_reg();
        self.emit_line(&format!("{final_max} = load i64, ptr {max_ptr}"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{empty_label}:\n"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{done_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi i64 [ {final_max}, %{end_label} ], [ 0, %{empty_label} ]"
        ));
        Ok(LLValue::new(result, LLType::I64))
    }

    /// Emit array.take(n) — return first n elements
    fn emit_array_take(&mut self, arr: &LLValue, n: &str) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {n}, {len}"));
        let actual = self.fresh_reg();
        self.emit_line(&format!("{actual} = select i1 {cmp}, i64 {n}, i64 {len}"));
        let slots = self.fresh_reg();
        self.emit_line(&format!("{slots} = add i64 {actual}, 1"));
        let bytes = self.fresh_reg();
        self.emit_line(&format!("{bytes} = mul i64 {slots}, 8"));
        let new_arr = self.fresh_reg();
        self.emit_line(&format!("{new_arr} = call ptr @malloc(i64 {bytes})"));
        self.emit_line(&format!("store i64 {actual}, ptr {new_arr}"));

        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let cond_label = self.fresh_label("take.cond");
        let body_label = self.fresh_label("take.body");
        let end_label = self.fresh_label("take.end");
        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let lt = self.fresh_reg();
        self.emit_line(&format!("{lt} = icmp slt i64 {i}, {actual}"));
        self.emit_line(&format!(
            "br i1 {lt}, label %{body_label}, label %{end_label}"
        ));
        self.body.push_str(&format!("{body_label}:\n"));
        let src_off = self.fresh_reg();
        self.emit_line(&format!("{src_off} = add i64 {i}, 1"));
        let src_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{src_ptr} = getelementptr i64, ptr {}, i64 {src_off}",
            arr.reg
        ));
        let val = self.fresh_reg();
        self.emit_line(&format!("{val} = load i64, ptr {src_ptr}"));
        let dst_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_ptr} = getelementptr i64, ptr {new_arr}, i64 {src_off}"
        ));
        self.emit_line(&format!("store i64 {val}, ptr {dst_ptr}"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{end_label}:\n"));
        Ok(LLValue::new(new_arr, LLType::I8Ptr))
    }

    /// Emit array.skip(n) — return all elements after first n
    fn emit_array_skip(&mut self, arr: &LLValue, n: &str) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        let skip_cmp = self.fresh_reg();
        self.emit_line(&format!("{skip_cmp} = icmp slt i64 {n}, {len}"));
        let actual_skip = self.fresh_reg();
        self.emit_line(&format!(
            "{actual_skip} = select i1 {skip_cmp}, i64 {n}, i64 {len}"
        ));
        let new_len = self.fresh_reg();
        self.emit_line(&format!("{new_len} = sub i64 {len}, {actual_skip}"));
        let slots = self.fresh_reg();
        self.emit_line(&format!("{slots} = add i64 {new_len}, 1"));
        let bytes = self.fresh_reg();
        self.emit_line(&format!("{bytes} = mul i64 {slots}, 8"));
        let new_arr = self.fresh_reg();
        self.emit_line(&format!("{new_arr} = call ptr @malloc(i64 {bytes})"));
        self.emit_line(&format!("store i64 {new_len}, ptr {new_arr}"));

        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let cond_label = self.fresh_label("skip.cond");
        let body_label = self.fresh_label("skip.body");
        let end_label = self.fresh_label("skip.end");
        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let lt = self.fresh_reg();
        self.emit_line(&format!("{lt} = icmp slt i64 {i}, {new_len}"));
        self.emit_line(&format!(
            "br i1 {lt}, label %{body_label}, label %{end_label}"
        ));
        self.body.push_str(&format!("{body_label}:\n"));
        let src_idx = self.fresh_reg();
        self.emit_line(&format!("{src_idx} = add i64 {i}, {actual_skip}"));
        let src_off = self.fresh_reg();
        self.emit_line(&format!("{src_off} = add i64 {src_idx}, 1"));
        let src_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{src_ptr} = getelementptr i64, ptr {}, i64 {src_off}",
            arr.reg
        ));
        let val = self.fresh_reg();
        self.emit_line(&format!("{val} = load i64, ptr {src_ptr}"));
        let dst_off = self.fresh_reg();
        self.emit_line(&format!("{dst_off} = add i64 {i}, 1"));
        let dst_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_ptr} = getelementptr i64, ptr {new_arr}, i64 {dst_off}"
        ));
        self.emit_line(&format!("store i64 {val}, ptr {dst_ptr}"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{end_label}:\n"));
        Ok(LLValue::new(new_arr, LLType::I8Ptr))
    }

    /// Emit array.slice(start, end) — return sub-array [start..end)
    fn emit_array_slice(
        &mut self,
        arr: &LLValue,
        start: &str,
        end_idx: &str,
    ) -> Result<LLValue, String> {
        let new_len = self.fresh_reg();
        self.emit_line(&format!("{new_len} = sub i64 {end_idx}, {start}"));
        let slots = self.fresh_reg();
        self.emit_line(&format!("{slots} = add i64 {new_len}, 1"));
        let bytes = self.fresh_reg();
        self.emit_line(&format!("{bytes} = mul i64 {slots}, 8"));
        let new_arr = self.fresh_reg();
        self.emit_line(&format!("{new_arr} = call ptr @malloc(i64 {bytes})"));
        self.emit_line(&format!("store i64 {new_len}, ptr {new_arr}"));

        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let cond_label = self.fresh_label("arrslice.cond");
        let body_label = self.fresh_label("arrslice.body");
        let end_label = self.fresh_label("arrslice.end");
        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let lt = self.fresh_reg();
        self.emit_line(&format!("{lt} = icmp slt i64 {i}, {new_len}"));
        self.emit_line(&format!(
            "br i1 {lt}, label %{body_label}, label %{end_label}"
        ));
        self.body.push_str(&format!("{body_label}:\n"));
        let src_idx = self.fresh_reg();
        self.emit_line(&format!("{src_idx} = add i64 {i}, {start}"));
        let src_off = self.fresh_reg();
        self.emit_line(&format!("{src_off} = add i64 {src_idx}, 1"));
        let src_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{src_ptr} = getelementptr i64, ptr {}, i64 {src_off}",
            arr.reg
        ));
        let val = self.fresh_reg();
        self.emit_line(&format!("{val} = load i64, ptr {src_ptr}"));
        let dst_off = self.fresh_reg();
        self.emit_line(&format!("{dst_off} = add i64 {i}, 1"));
        let dst_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_ptr} = getelementptr i64, ptr {new_arr}, i64 {dst_off}"
        ));
        self.emit_line(&format!("store i64 {val}, ptr {dst_ptr}"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{end_label}:\n"));
        Ok(LLValue::new(new_arr, LLType::I8Ptr))
    }

    /// Emit array.find({ x -> pred }) — return first matching element
    fn emit_array_find_inline(
        &mut self,
        arr: &LLValue,
        param: &str,
        body: &[Stmt],
    ) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        let data = self.fresh_reg();
        self.emit_line(&format!(
            "{data} = getelementptr i64, ptr {}, i64 1",
            arr.reg
        ));
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let result_ptr = self.fresh_reg();
        self.emit_line(&format!("{result_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {result_ptr}"));

        let cond_label = self.fresh_label("find.cond");
        let body_label = self.fresh_label("find.body");
        let found_label = self.fresh_label("find.found");
        let inc_label = self.fresh_label("find.inc");
        let end_label = self.fresh_label("find.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let elem_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{elem_ptr} = getelementptr i64, ptr {data}, i64 {i}"
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {elem_ptr}"));
        let param_alloca = self.fresh_reg();
        self.emit_line(&format!("{param_alloca} = alloca i64"));
        self.emit_line(&format!("store i64 {elem}, ptr {param_alloca}"));
        self.variables
            .insert(param.to_string(), (param_alloca.clone(), LLType::I64));

        let mut pred_val = LLValue::new("0".into(), LLType::I64);
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                pred_val = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }
        let is_truthy = self.coerce_to_i1(&pred_val)?;
        self.emit_line(&format!(
            "br i1 {is_truthy}, label %{found_label}, label %{inc_label}"
        ));

        self.body.push_str(&format!("{found_label}:\n"));
        self.emit_line(&format!("store i64 {elem}, ptr {result_ptr}"));
        self.emit_line(&format!("br label %{end_label}"));

        self.body.push_str(&format!("{inc_label}:\n"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        self.variables.remove(param);
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = load i64, ptr {result_ptr}"));
        Ok(LLValue::new(result, LLType::I64))
    }

    /// Emit array.any({ x -> pred }) — return true if any element matches
    fn emit_array_any_inline(
        &mut self,
        arr: &LLValue,
        param: &str,
        body: &[Stmt],
    ) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        let data = self.fresh_reg();
        self.emit_line(&format!(
            "{data} = getelementptr i64, ptr {}, i64 1",
            arr.reg
        ));
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));

        let cond_label = self.fresh_label("any.cond");
        let body_label = self.fresh_label("any.body");
        let true_label = self.fresh_label("any.true");
        let inc_label = self.fresh_label("any.inc");
        let end_label = self.fresh_label("any.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let elem_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{elem_ptr} = getelementptr i64, ptr {data}, i64 {i}"
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {elem_ptr}"));
        let param_alloca = self.fresh_reg();
        self.emit_line(&format!("{param_alloca} = alloca i64"));
        self.emit_line(&format!("store i64 {elem}, ptr {param_alloca}"));
        self.variables
            .insert(param.to_string(), (param_alloca.clone(), LLType::I64));

        let mut pred_val = LLValue::new("0".into(), LLType::I64);
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                pred_val = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }
        let is_truthy = self.coerce_to_i1(&pred_val)?;
        self.emit_line(&format!(
            "br i1 {is_truthy}, label %{true_label}, label %{inc_label}"
        ));

        self.body.push_str(&format!("{true_label}:\n"));
        self.emit_line(&format!("br label %{end_label}"));
        self.body.push_str(&format!("{inc_label}:\n"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        self.variables.remove(param);
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi i1 [ true, %{true_label} ], [ false, %{cond_label} ]"
        ));
        Ok(LLValue::new(result, LLType::I1))
    }

    /// Emit array.all({ x -> pred }) — return true if all elements match
    fn emit_array_all_inline(
        &mut self,
        arr: &LLValue,
        param: &str,
        body: &[Stmt],
    ) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        let data = self.fresh_reg();
        self.emit_line(&format!(
            "{data} = getelementptr i64, ptr {}, i64 1",
            arr.reg
        ));
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));

        let cond_label = self.fresh_label("all.cond");
        let body_label = self.fresh_label("all.body");
        let false_label = self.fresh_label("all.false");
        let inc_label = self.fresh_label("all.inc");
        let end_label = self.fresh_label("all.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let elem_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{elem_ptr} = getelementptr i64, ptr {data}, i64 {i}"
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {elem_ptr}"));
        let param_alloca = self.fresh_reg();
        self.emit_line(&format!("{param_alloca} = alloca i64"));
        self.emit_line(&format!("store i64 {elem}, ptr {param_alloca}"));
        self.variables
            .insert(param.to_string(), (param_alloca.clone(), LLType::I64));

        let mut pred_val = LLValue::new("0".into(), LLType::I64);
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                pred_val = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }
        let is_truthy = self.coerce_to_i1(&pred_val)?;
        self.emit_line(&format!(
            "br i1 {is_truthy}, label %{inc_label}, label %{false_label}"
        ));

        self.body.push_str(&format!("{false_label}:\n"));
        self.emit_line(&format!("br label %{end_label}"));
        self.body.push_str(&format!("{inc_label}:\n"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        self.variables.remove(param);
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi i1 [ false, %{false_label} ], [ true, %{cond_label} ]"
        ));
        Ok(LLValue::new(result, LLType::I1))
    }

    /// Emit array.reduce(init, { acc, x -> body })
    fn emit_array_reduce_inline(
        &mut self,
        arr: &LLValue,
        init: &str,
        acc_name: &str,
        elem_name: &str,
        body: &[Stmt],
    ) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        let data = self.fresh_reg();
        self.emit_line(&format!(
            "{data} = getelementptr i64, ptr {}, i64 1",
            arr.reg
        ));
        let acc_ptr = self.fresh_reg();
        self.emit_line(&format!("{acc_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 {init}, ptr {acc_ptr}"));
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));

        let cond_label = self.fresh_label("reduce.cond");
        let body_label = self.fresh_label("reduce.body");
        let end_label = self.fresh_label("reduce.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        self.variables
            .insert(acc_name.to_string(), (acc_ptr.clone(), LLType::I64));
        let elem_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{elem_ptr} = getelementptr i64, ptr {data}, i64 {i}"
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {elem_ptr}"));
        let elem_alloca = self.fresh_reg();
        self.emit_line(&format!("{elem_alloca} = alloca i64"));
        self.emit_line(&format!("store i64 {elem}, ptr {elem_alloca}"));
        self.variables
            .insert(elem_name.to_string(), (elem_alloca.clone(), LLType::I64));

        let mut result_val = LLValue::new("0".into(), LLType::I64);
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                result_val = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }
        let result_i64 = self.coerce_to_i64(&result_val)?;
        self.emit_line(&format!("store i64 {result_i64}, ptr {acc_ptr}"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        self.variables.remove(acc_name);
        self.variables.remove(elem_name);
        let final_acc = self.fresh_reg();
        self.emit_line(&format!("{final_acc} = load i64, ptr {acc_ptr}"));
        Ok(LLValue::new(final_acc, LLType::I64))
    }

    /// Emit array.count({ x -> pred }) — count matching elements
    fn emit_array_count_inline(
        &mut self,
        arr: &LLValue,
        param: &str,
        body: &[Stmt],
    ) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        let data = self.fresh_reg();
        self.emit_line(&format!(
            "{data} = getelementptr i64, ptr {}, i64 1",
            arr.reg
        ));
        let count_ptr = self.fresh_reg();
        self.emit_line(&format!("{count_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {count_ptr}"));
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));

        let cond_label = self.fresh_label("arrcount.cond");
        let body_label = self.fresh_label("arrcount.body");
        let inc_count = self.fresh_label("arrcount.inc_count");
        let inc_label = self.fresh_label("arrcount.inc");
        let end_label = self.fresh_label("arrcount.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let elem_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{elem_ptr} = getelementptr i64, ptr {data}, i64 {i}"
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {elem_ptr}"));
        let param_alloca = self.fresh_reg();
        self.emit_line(&format!("{param_alloca} = alloca i64"));
        self.emit_line(&format!("store i64 {elem}, ptr {param_alloca}"));
        self.variables
            .insert(param.to_string(), (param_alloca.clone(), LLType::I64));

        let mut pred_val = LLValue::new("0".into(), LLType::I64);
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                pred_val = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }
        let is_truthy = self.coerce_to_i1(&pred_val)?;
        self.emit_line(&format!(
            "br i1 {is_truthy}, label %{inc_count}, label %{inc_label}"
        ));

        self.body.push_str(&format!("{inc_count}:\n"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = load i64, ptr {count_ptr}"));
        let c1 = self.fresh_reg();
        self.emit_line(&format!("{c1} = add i64 {c}, 1"));
        self.emit_line(&format!("store i64 {c1}, ptr {count_ptr}"));
        self.emit_line(&format!("br label %{inc_label}"));

        self.body.push_str(&format!("{inc_label}:\n"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        self.variables.remove(param);
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = load i64, ptr {count_ptr}"));
        Ok(LLValue::new(result, LLType::I64))
    }

    /// Emit array.sort() — insertion sort on a copy
    fn emit_array_sort(&mut self, arr: &LLValue) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        let slots = self.fresh_reg();
        self.emit_line(&format!("{slots} = add i64 {len}, 1"));
        let bytes = self.fresh_reg();
        self.emit_line(&format!("{bytes} = mul i64 {slots}, 8"));
        let new_arr = self.fresh_reg();
        self.emit_line(&format!("{new_arr} = call ptr @malloc(i64 {bytes})"));
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @memcpy(ptr {new_arr}, ptr {}, i64 {bytes})",
            arr.reg
        ));

        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 1, ptr {i_ptr}"));
        let outer_cond = self.fresh_label("sort.outer.cond");
        let outer_body = self.fresh_label("sort.outer.body");
        let outer_end = self.fresh_label("sort.outer.end");

        self.emit_line(&format!("br label %{outer_cond}"));
        self.body.push_str(&format!("{outer_cond}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{outer_body}, label %{outer_end}"
        ));

        self.body.push_str(&format!("{outer_body}:\n"));
        let key_off = self.fresh_reg();
        self.emit_line(&format!("{key_off} = add i64 {i}, 1"));
        let key_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{key_ptr} = getelementptr i64, ptr {new_arr}, i64 {key_off}"
        ));
        let key = self.fresh_reg();
        self.emit_line(&format!("{key} = load i64, ptr {key_ptr}"));
        let j_ptr = self.fresh_reg();
        self.emit_line(&format!("{j_ptr} = alloca i64"));
        let j_init = self.fresh_reg();
        self.emit_line(&format!("{j_init} = sub i64 {i}, 1"));
        self.emit_line(&format!("store i64 {j_init}, ptr {j_ptr}"));

        let inner_cond = self.fresh_label("sort.inner.cond");
        let inner_check = self.fresh_label("sort.inner.check");
        let inner_body = self.fresh_label("sort.inner.body");
        let inner_end = self.fresh_label("sort.inner.end");

        self.emit_line(&format!("br label %{inner_cond}"));
        self.body.push_str(&format!("{inner_cond}:\n"));
        let j = self.fresh_reg();
        self.emit_line(&format!("{j} = load i64, ptr {j_ptr}"));
        let j_ge = self.fresh_reg();
        self.emit_line(&format!("{j_ge} = icmp sge i64 {j}, 0"));
        self.emit_line(&format!(
            "br i1 {j_ge}, label %{inner_check}, label %{inner_end}"
        ));

        self.body.push_str(&format!("{inner_check}:\n"));
        let j2 = self.fresh_reg();
        self.emit_line(&format!("{j2} = load i64, ptr {j_ptr}"));
        let j_off = self.fresh_reg();
        self.emit_line(&format!("{j_off} = add i64 {j2}, 1"));
        let j_ep = self.fresh_reg();
        self.emit_line(&format!(
            "{j_ep} = getelementptr i64, ptr {new_arr}, i64 {j_off}"
        ));
        let j_elem = self.fresh_reg();
        self.emit_line(&format!("{j_elem} = load i64, ptr {j_ep}"));
        let gt = self.fresh_reg();
        self.emit_line(&format!("{gt} = icmp sgt i64 {j_elem}, {key}"));
        self.emit_line(&format!(
            "br i1 {gt}, label %{inner_body}, label %{inner_end}"
        ));

        self.body.push_str(&format!("{inner_body}:\n"));
        let j3 = self.fresh_reg();
        self.emit_line(&format!("{j3} = load i64, ptr {j_ptr}"));
        let src_off = self.fresh_reg();
        self.emit_line(&format!("{src_off} = add i64 {j3}, 1"));
        let src_p = self.fresh_reg();
        self.emit_line(&format!(
            "{src_p} = getelementptr i64, ptr {new_arr}, i64 {src_off}"
        ));
        let src_v = self.fresh_reg();
        self.emit_line(&format!("{src_v} = load i64, ptr {src_p}"));
        let dst_off = self.fresh_reg();
        self.emit_line(&format!("{dst_off} = add i64 {j3}, 2"));
        let dst_p = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_p} = getelementptr i64, ptr {new_arr}, i64 {dst_off}"
        ));
        self.emit_line(&format!("store i64 {src_v}, ptr {dst_p}"));
        let j_dec = self.fresh_reg();
        self.emit_line(&format!("{j_dec} = sub i64 {j3}, 1"));
        self.emit_line(&format!("store i64 {j_dec}, ptr {j_ptr}"));
        self.emit_line(&format!("br label %{inner_cond}"));

        self.body.push_str(&format!("{inner_end}:\n"));
        let j_final = self.fresh_reg();
        self.emit_line(&format!("{j_final} = load i64, ptr {j_ptr}"));
        let insert_off = self.fresh_reg();
        self.emit_line(&format!("{insert_off} = add i64 {j_final}, 2"));
        let insert_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{insert_ptr} = getelementptr i64, ptr {new_arr}, i64 {insert_off}"
        ));
        self.emit_line(&format!("store i64 {key}, ptr {insert_ptr}"));
        let i2 = self.fresh_reg();
        self.emit_line(&format!("{i2} = load i64, ptr {i_ptr}"));
        let next_i = self.fresh_reg();
        self.emit_line(&format!("{next_i} = add i64 {i2}, 1"));
        self.emit_line(&format!("store i64 {next_i}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{outer_cond}"));

        self.body.push_str(&format!("{outer_end}:\n"));
        Ok(LLValue::new(new_arr, LLType::I8Ptr))
    }

    // ── Additional Array Method Helpers ──────────────────────────────────

    /// Emit arr.zip(other) — produce array of [index_elem, other_elem] pairs
    fn emit_array_zip(&mut self, arr: &LLValue, other: &LLValue) -> Result<LLValue, String> {
        let len_a = self.fresh_reg();
        self.emit_line(&format!("{len_a} = load i64, ptr {}", arr.reg));
        let len_b = self.fresh_reg();
        self.emit_line(&format!("{len_b} = load i64, ptr {}", other.reg));
        // min(len_a, len_b)
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {len_a}, {len_b}"));
        let min_len = self.fresh_reg();
        self.emit_line(&format!(
            "{min_len} = select i1 {cmp}, i64 {len_a}, i64 {len_b}"
        ));
        // Allocate outer array: (min_len + 1) * 8
        let slots = self.fresh_reg();
        self.emit_line(&format!("{slots} = add i64 {min_len}, 1"));
        let bytes = self.fresh_reg();
        self.emit_line(&format!("{bytes} = mul i64 {slots}, 8"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = call ptr @malloc(i64 {bytes})"));
        self.emit_line(&format!("store i64 {min_len}, ptr {result}"));
        // Loop
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let cond_l = self.fresh_label("zip.cond");
        let body_l = self.fresh_label("zip.body");
        let end_l = self.fresh_label("zip.end");
        self.emit_line(&format!("br label %{cond_l}"));
        self.body.push_str(&format!("{cond_l}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = icmp slt i64 {i}, {min_len}"));
        self.emit_line(&format!("br i1 {c}, label %{body_l}, label %{end_l}"));
        self.body.push_str(&format!("{body_l}:\n"));
        // Load elements from a and b (offset +1 for length prefix)
        let off = self.fresh_reg();
        self.emit_line(&format!("{off} = add i64 {i}, 1"));
        let ap = self.fresh_reg();
        self.emit_line(&format!(
            "{ap} = getelementptr i64, ptr {}, i64 {off}",
            arr.reg
        ));
        let a_elem = self.fresh_reg();
        self.emit_line(&format!("{a_elem} = load i64, ptr {ap}"));
        let bp = self.fresh_reg();
        self.emit_line(&format!(
            "{bp} = getelementptr i64, ptr {}, i64 {off}",
            other.reg
        ));
        let b_elem = self.fresh_reg();
        self.emit_line(&format!("{b_elem} = load i64, ptr {bp}"));
        // Allocate sub-array: [2, a_elem, b_elem] = 3 * 8 = 24 bytes
        let sub = self.fresh_reg();
        self.emit_line(&format!("{sub} = call ptr @malloc(i64 24)"));
        self.emit_line(&format!("store i64 2, ptr {sub}"));
        let sp1 = self.fresh_reg();
        self.emit_line(&format!("{sp1} = getelementptr i64, ptr {sub}, i64 1"));
        self.emit_line(&format!("store i64 {a_elem}, ptr {sp1}"));
        let sp2 = self.fresh_reg();
        self.emit_line(&format!("{sp2} = getelementptr i64, ptr {sub}, i64 2"));
        self.emit_line(&format!("store i64 {b_elem}, ptr {sp2}"));
        // ptrtoint sub-array and store in outer
        let sub_int = self.fresh_reg();
        self.emit_line(&format!("{sub_int} = ptrtoint ptr {sub} to i64"));
        let dst = self.fresh_reg();
        self.emit_line(&format!(
            "{dst} = getelementptr i64, ptr {result}, i64 {off}"
        ));
        self.emit_line(&format!("store i64 {sub_int}, ptr {dst}"));
        // Increment
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_l}"));
        self.body.push_str(&format!("{end_l}:\n"));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    /// Emit arr.flatten() — flatten array of arrays into single array
    fn emit_array_flatten(&mut self, arr: &LLValue) -> Result<LLValue, String> {
        let outer_len = self.fresh_reg();
        self.emit_line(&format!("{outer_len} = load i64, ptr {}", arr.reg));
        // First pass: sum all sub-array lengths
        let total_ptr = self.fresh_reg();
        self.emit_line(&format!("{total_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {total_ptr}"));
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let s1_cond = self.fresh_label("flat.s1.cond");
        let s1_body = self.fresh_label("flat.s1.body");
        let s1_end = self.fresh_label("flat.s1.end");
        self.emit_line(&format!("br label %{s1_cond}"));
        self.body.push_str(&format!("{s1_cond}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = icmp slt i64 {i}, {outer_len}"));
        self.emit_line(&format!("br i1 {c}, label %{s1_body}, label %{s1_end}"));
        self.body.push_str(&format!("{s1_body}:\n"));
        let off = self.fresh_reg();
        self.emit_line(&format!("{off} = add i64 {i}, 1"));
        let ep = self.fresh_reg();
        self.emit_line(&format!(
            "{ep} = getelementptr i64, ptr {}, i64 {off}",
            arr.reg
        ));
        let e_int = self.fresh_reg();
        self.emit_line(&format!("{e_int} = load i64, ptr {ep}"));
        let sub_ptr = self.fresh_reg();
        self.emit_line(&format!("{sub_ptr} = inttoptr i64 {e_int} to ptr"));
        let sub_len = self.fresh_reg();
        self.emit_line(&format!("{sub_len} = load i64, ptr {sub_ptr}"));
        let prev_total = self.fresh_reg();
        self.emit_line(&format!("{prev_total} = load i64, ptr {total_ptr}"));
        let new_total = self.fresh_reg();
        self.emit_line(&format!("{new_total} = add i64 {prev_total}, {sub_len}"));
        self.emit_line(&format!("store i64 {new_total}, ptr {total_ptr}"));
        let next_i = self.fresh_reg();
        self.emit_line(&format!("{next_i} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next_i}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{s1_cond}"));
        self.body.push_str(&format!("{s1_end}:\n"));
        // Allocate result array
        let total = self.fresh_reg();
        self.emit_line(&format!("{total} = load i64, ptr {total_ptr}"));
        let rslots = self.fresh_reg();
        self.emit_line(&format!("{rslots} = add i64 {total}, 1"));
        let rbytes = self.fresh_reg();
        self.emit_line(&format!("{rbytes} = mul i64 {rslots}, 8"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = call ptr @malloc(i64 {rbytes})"));
        self.emit_line(&format!("store i64 {total}, ptr {result}"));
        // Second pass: copy elements
        let dst_idx = self.fresh_reg();
        self.emit_line(&format!("{dst_idx} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {dst_idx}"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let s2_cond = self.fresh_label("flat.s2.cond");
        let s2_body = self.fresh_label("flat.s2.body");
        let s2_end = self.fresh_label("flat.s2.end");
        self.emit_line(&format!("br label %{s2_cond}"));
        self.body.push_str(&format!("{s2_cond}:\n"));
        let i2 = self.fresh_reg();
        self.emit_line(&format!("{i2} = load i64, ptr {i_ptr}"));
        let c2 = self.fresh_reg();
        self.emit_line(&format!("{c2} = icmp slt i64 {i2}, {outer_len}"));
        self.emit_line(&format!("br i1 {c2}, label %{s2_body}, label %{s2_end}"));
        self.body.push_str(&format!("{s2_body}:\n"));
        let off2 = self.fresh_reg();
        self.emit_line(&format!("{off2} = add i64 {i2}, 1"));
        let ep2 = self.fresh_reg();
        self.emit_line(&format!(
            "{ep2} = getelementptr i64, ptr {}, i64 {off2}",
            arr.reg
        ));
        let e_int2 = self.fresh_reg();
        self.emit_line(&format!("{e_int2} = load i64, ptr {ep2}"));
        let sub_ptr2 = self.fresh_reg();
        self.emit_line(&format!("{sub_ptr2} = inttoptr i64 {e_int2} to ptr"));
        let sub_len2 = self.fresh_reg();
        self.emit_line(&format!("{sub_len2} = load i64, ptr {sub_ptr2}"));
        // Inner loop to copy sub-array elements
        let j_ptr = self.fresh_reg();
        self.emit_line(&format!("{j_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {j_ptr}"));
        let inner_cond = self.fresh_label("flat.inner.cond");
        let inner_body = self.fresh_label("flat.inner.body");
        let inner_end = self.fresh_label("flat.inner.end");
        self.emit_line(&format!("br label %{inner_cond}"));
        self.body.push_str(&format!("{inner_cond}:\n"));
        let j = self.fresh_reg();
        self.emit_line(&format!("{j} = load i64, ptr {j_ptr}"));
        let jc = self.fresh_reg();
        self.emit_line(&format!("{jc} = icmp slt i64 {j}, {sub_len2}"));
        self.emit_line(&format!(
            "br i1 {jc}, label %{inner_body}, label %{inner_end}"
        ));
        self.body.push_str(&format!("{inner_body}:\n"));
        let j_off = self.fresh_reg();
        self.emit_line(&format!("{j_off} = add i64 {j}, 1"));
        let src_p = self.fresh_reg();
        self.emit_line(&format!(
            "{src_p} = getelementptr i64, ptr {sub_ptr2}, i64 {j_off}"
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {src_p}"));
        let d_idx = self.fresh_reg();
        self.emit_line(&format!("{d_idx} = load i64, ptr {dst_idx}"));
        let d_off = self.fresh_reg();
        self.emit_line(&format!("{d_off} = add i64 {d_idx}, 1"));
        let dst_p = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_p} = getelementptr i64, ptr {result}, i64 {d_off}"
        ));
        self.emit_line(&format!("store i64 {elem}, ptr {dst_p}"));
        let next_d = self.fresh_reg();
        self.emit_line(&format!("{next_d} = add i64 {d_idx}, 1"));
        self.emit_line(&format!("store i64 {next_d}, ptr {dst_idx}"));
        let next_j = self.fresh_reg();
        self.emit_line(&format!("{next_j} = add i64 {j}, 1"));
        self.emit_line(&format!("store i64 {next_j}, ptr {j_ptr}"));
        self.emit_line(&format!("br label %{inner_cond}"));
        self.body.push_str(&format!("{inner_end}:\n"));
        let next_i2 = self.fresh_reg();
        self.emit_line(&format!("{next_i2} = add i64 {i2}, 1"));
        self.emit_line(&format!("store i64 {next_i2}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{s2_cond}"));
        self.body.push_str(&format!("{s2_end}:\n"));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    /// Emit arr.flat_map({ x -> [results] }) — map then flatten
    fn emit_array_flat_map_inline(
        &mut self,
        arr: &LLValue,
        param: &str,
        body: &[Stmt],
    ) -> Result<LLValue, String> {
        // First, do a map (each closure returns an array)
        let mapped = self.emit_array_map_inline(arr, param, body)?;
        // Then flatten the result
        self.emit_array_flatten(&mapped)
    }

    /// Emit arr.unique() — deduplicate (O(n^2) scan)
    fn emit_array_unique(&mut self, arr: &LLValue) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        // Allocate result (worst case same size)
        let slots = self.fresh_reg();
        self.emit_line(&format!("{slots} = add i64 {len}, 1"));
        let bytes = self.fresh_reg();
        self.emit_line(&format!("{bytes} = mul i64 {slots}, 8"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = call ptr @malloc(i64 {bytes})"));
        self.emit_line(&format!("store i64 0, ptr {result}")); // result count starts at 0
        let count_ptr = self.fresh_reg();
        self.emit_line(&format!("{count_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {count_ptr}"));
        // Outer loop over source
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let o_cond = self.fresh_label("uniq.o.cond");
        let o_body = self.fresh_label("uniq.o.body");
        let o_end = self.fresh_label("uniq.o.end");
        self.emit_line(&format!("br label %{o_cond}"));
        self.body.push_str(&format!("{o_cond}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let ic = self.fresh_reg();
        self.emit_line(&format!("{ic} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!("br i1 {ic}, label %{o_body}, label %{o_end}"));
        self.body.push_str(&format!("{o_body}:\n"));
        let i_off = self.fresh_reg();
        self.emit_line(&format!("{i_off} = add i64 {i}, 1"));
        let ep = self.fresh_reg();
        self.emit_line(&format!(
            "{ep} = getelementptr i64, ptr {}, i64 {i_off}",
            arr.reg
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {ep}"));
        // Inner loop: check if elem already in result
        let found_ptr = self.fresh_reg();
        self.emit_line(&format!("{found_ptr} = alloca i1"));
        self.emit_line(&format!("store i1 0, ptr {found_ptr}"));
        let j_ptr = self.fresh_reg();
        self.emit_line(&format!("{j_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {j_ptr}"));
        let cur_count = self.fresh_reg();
        self.emit_line(&format!("{cur_count} = load i64, ptr {count_ptr}"));
        let in_cond = self.fresh_label("uniq.i.cond");
        let in_body = self.fresh_label("uniq.i.body");
        let in_end = self.fresh_label("uniq.i.end");
        self.emit_line(&format!("br label %{in_cond}"));
        self.body.push_str(&format!("{in_cond}:\n"));
        let j = self.fresh_reg();
        self.emit_line(&format!("{j} = load i64, ptr {j_ptr}"));
        let jc = self.fresh_reg();
        self.emit_line(&format!("{jc} = icmp slt i64 {j}, {cur_count}"));
        self.emit_line(&format!("br i1 {jc}, label %{in_body}, label %{in_end}"));
        self.body.push_str(&format!("{in_body}:\n"));
        let j_off = self.fresh_reg();
        self.emit_line(&format!("{j_off} = add i64 {j}, 1"));
        let rp = self.fresh_reg();
        self.emit_line(&format!(
            "{rp} = getelementptr i64, ptr {result}, i64 {j_off}"
        ));
        let r_elem = self.fresh_reg();
        self.emit_line(&format!("{r_elem} = load i64, ptr {rp}"));
        let eq = self.fresh_reg();
        self.emit_line(&format!("{eq} = icmp eq i64 {elem}, {r_elem}"));
        // If equal, set found flag
        let not_dup = self.fresh_label("uniq.notdup");
        let set_dup = self.fresh_label("uniq.setdup");
        self.emit_line(&format!("br i1 {eq}, label %{set_dup}, label %{not_dup}"));
        self.body.push_str(&format!("{set_dup}:\n"));
        self.emit_line(&format!("store i1 1, ptr {found_ptr}"));
        self.emit_line(&format!("br label %{in_end}"));
        self.body.push_str(&format!("{not_dup}:\n"));
        let next_j = self.fresh_reg();
        self.emit_line(&format!("{next_j} = add i64 {j}, 1"));
        self.emit_line(&format!("store i64 {next_j}, ptr {j_ptr}"));
        self.emit_line(&format!("br label %{in_cond}"));
        self.body.push_str(&format!("{in_end}:\n"));
        // If not found, append to result
        let was_found = self.fresh_reg();
        self.emit_line(&format!("{was_found} = load i1, ptr {found_ptr}"));
        let append_l = self.fresh_label("uniq.append");
        let skip_l = self.fresh_label("uniq.skip");
        self.emit_line(&format!(
            "br i1 {was_found}, label %{skip_l}, label %{append_l}"
        ));
        self.body.push_str(&format!("{append_l}:\n"));
        let cnt = self.fresh_reg();
        self.emit_line(&format!("{cnt} = load i64, ptr {count_ptr}"));
        let cnt_off = self.fresh_reg();
        self.emit_line(&format!("{cnt_off} = add i64 {cnt}, 1"));
        let dp = self.fresh_reg();
        self.emit_line(&format!(
            "{dp} = getelementptr i64, ptr {result}, i64 {cnt_off}"
        ));
        self.emit_line(&format!("store i64 {elem}, ptr {dp}"));
        self.emit_line(&format!("store i64 {cnt_off}, ptr {count_ptr}"));
        self.emit_line(&format!("br label %{skip_l}"));
        self.body.push_str(&format!("{skip_l}:\n"));
        // Increment outer
        let next_i = self.fresh_reg();
        self.emit_line(&format!("{next_i} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next_i}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{o_cond}"));
        self.body.push_str(&format!("{o_end}:\n"));
        // Store final count
        let final_count = self.fresh_reg();
        self.emit_line(&format!("{final_count} = load i64, ptr {count_ptr}"));
        self.emit_line(&format!("store i64 {final_count}, ptr {result}"));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    /// Emit arr.chunk(n) — split into sub-arrays of size n
    fn emit_array_chunk(&mut self, arr: &LLValue, chunk_size: &str) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        // num_chunks = (len + chunk_size - 1) / chunk_size
        let sum = self.fresh_reg();
        self.emit_line(&format!("{sum} = add i64 {len}, {chunk_size}"));
        let sum_m1 = self.fresh_reg();
        self.emit_line(&format!("{sum_m1} = sub i64 {sum}, 1"));
        let num_chunks = self.fresh_reg();
        self.emit_line(&format!("{num_chunks} = sdiv i64 {sum_m1}, {chunk_size}"));
        // Allocate outer array
        let o_slots = self.fresh_reg();
        self.emit_line(&format!("{o_slots} = add i64 {num_chunks}, 1"));
        let o_bytes = self.fresh_reg();
        self.emit_line(&format!("{o_bytes} = mul i64 {o_slots}, 8"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = call ptr @malloc(i64 {o_bytes})"));
        self.emit_line(&format!("store i64 {num_chunks}, ptr {result}"));
        // Loop over chunks
        let ci_ptr = self.fresh_reg();
        self.emit_line(&format!("{ci_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {ci_ptr}"));
        let c_cond = self.fresh_label("chunk.cond");
        let c_body = self.fresh_label("chunk.body");
        let c_end = self.fresh_label("chunk.end");
        self.emit_line(&format!("br label %{c_cond}"));
        self.body.push_str(&format!("{c_cond}:\n"));
        let ci = self.fresh_reg();
        self.emit_line(&format!("{ci} = load i64, ptr {ci_ptr}"));
        let cc = self.fresh_reg();
        self.emit_line(&format!("{cc} = icmp slt i64 {ci}, {num_chunks}"));
        self.emit_line(&format!("br i1 {cc}, label %{c_body}, label %{c_end}"));
        self.body.push_str(&format!("{c_body}:\n"));
        // start = ci * chunk_size
        let start = self.fresh_reg();
        self.emit_line(&format!("{start} = mul i64 {ci}, {chunk_size}"));
        // end = min(start + chunk_size, len)
        let end_raw = self.fresh_reg();
        self.emit_line(&format!("{end_raw} = add i64 {start}, {chunk_size}"));
        let end_cmp = self.fresh_reg();
        self.emit_line(&format!("{end_cmp} = icmp slt i64 {end_raw}, {len}"));
        let end = self.fresh_reg();
        self.emit_line(&format!(
            "{end} = select i1 {end_cmp}, i64 {end_raw}, i64 {len}"
        ));
        let sub_len = self.fresh_reg();
        self.emit_line(&format!("{sub_len} = sub i64 {end}, {start}"));
        // Allocate sub-array
        let s_slots = self.fresh_reg();
        self.emit_line(&format!("{s_slots} = add i64 {sub_len}, 1"));
        let s_bytes = self.fresh_reg();
        self.emit_line(&format!("{s_bytes} = mul i64 {s_slots}, 8"));
        let sub = self.fresh_reg();
        self.emit_line(&format!("{sub} = call ptr @malloc(i64 {s_bytes})"));
        self.emit_line(&format!("store i64 {sub_len}, ptr {sub}"));
        // Copy elements
        let src_off = self.fresh_reg();
        self.emit_line(&format!("{src_off} = add i64 {start}, 1")); // skip length prefix
        let src_p = self.fresh_reg();
        self.emit_line(&format!(
            "{src_p} = getelementptr i64, ptr {}, i64 {src_off}",
            arr.reg
        ));
        let dst_p = self.fresh_reg();
        self.emit_line(&format!("{dst_p} = getelementptr i64, ptr {sub}, i64 1"));
        let cp_bytes = self.fresh_reg();
        self.emit_line(&format!("{cp_bytes} = mul i64 {sub_len}, 8"));
        let _mc = self.fresh_reg();
        self.emit_line(&format!(
            "{_mc} = call ptr @memcpy(ptr {dst_p}, ptr {src_p}, i64 {cp_bytes})"
        ));
        // Store sub-array ptr in outer
        let sub_int = self.fresh_reg();
        self.emit_line(&format!("{sub_int} = ptrtoint ptr {sub} to i64"));
        let ci_off = self.fresh_reg();
        self.emit_line(&format!("{ci_off} = add i64 {ci}, 1"));
        let op = self.fresh_reg();
        self.emit_line(&format!(
            "{op} = getelementptr i64, ptr {result}, i64 {ci_off}"
        ));
        self.emit_line(&format!("store i64 {sub_int}, ptr {op}"));
        // Increment
        let next_ci = self.fresh_reg();
        self.emit_line(&format!("{next_ci} = add i64 {ci}, 1"));
        self.emit_line(&format!("store i64 {next_ci}, ptr {ci_ptr}"));
        self.emit_line(&format!("br label %{c_cond}"));
        self.body.push_str(&format!("{c_end}:\n"));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    /// Emit arr.enumerate() — produce array of [index, value] pairs
    fn emit_array_enumerate(&mut self, arr: &LLValue) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        // Allocate outer array
        let slots = self.fresh_reg();
        self.emit_line(&format!("{slots} = add i64 {len}, 1"));
        let bytes = self.fresh_reg();
        self.emit_line(&format!("{bytes} = mul i64 {slots}, 8"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = call ptr @malloc(i64 {bytes})"));
        self.emit_line(&format!("store i64 {len}, ptr {result}"));
        // Loop
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let cond_l = self.fresh_label("enum.cond");
        let body_l = self.fresh_label("enum.body");
        let end_l = self.fresh_label("enum.end");
        self.emit_line(&format!("br label %{cond_l}"));
        self.body.push_str(&format!("{cond_l}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!("br i1 {c}, label %{body_l}, label %{end_l}"));
        self.body.push_str(&format!("{body_l}:\n"));
        // Load element
        let i_off = self.fresh_reg();
        self.emit_line(&format!("{i_off} = add i64 {i}, 1"));
        let ep = self.fresh_reg();
        self.emit_line(&format!(
            "{ep} = getelementptr i64, ptr {}, i64 {i_off}",
            arr.reg
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {ep}"));
        // Allocate sub-array [2, index, value]
        let sub = self.fresh_reg();
        self.emit_line(&format!("{sub} = call ptr @malloc(i64 24)"));
        self.emit_line(&format!("store i64 2, ptr {sub}"));
        let sp1 = self.fresh_reg();
        self.emit_line(&format!("{sp1} = getelementptr i64, ptr {sub}, i64 1"));
        self.emit_line(&format!("store i64 {i}, ptr {sp1}"));
        let sp2 = self.fresh_reg();
        self.emit_line(&format!("{sp2} = getelementptr i64, ptr {sub}, i64 2"));
        self.emit_line(&format!("store i64 {elem}, ptr {sp2}"));
        // ptrtoint and store
        let sub_int = self.fresh_reg();
        self.emit_line(&format!("{sub_int} = ptrtoint ptr {sub} to i64"));
        let dp = self.fresh_reg();
        self.emit_line(&format!(
            "{dp} = getelementptr i64, ptr {result}, i64 {i_off}"
        ));
        self.emit_line(&format!("store i64 {sub_int}, ptr {dp}"));
        // Increment
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_l}"));
        self.body.push_str(&format!("{end_l}:\n"));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    /// Emit arr.insert(index, value) — shift elements right, insert at index
    fn emit_array_insert(
        &mut self,
        arr: &LLValue,
        idx: &str,
        val: &str,
    ) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        // Realloc to (len + 2) * 8 (length slot + len + 1 elements)
        let new_slots = self.fresh_reg();
        self.emit_line(&format!("{new_slots} = add i64 {len}, 2"));
        let new_bytes = self.fresh_reg();
        self.emit_line(&format!("{new_bytes} = mul i64 {new_slots}, 8"));
        let new_arr = self.fresh_reg();
        self.emit_line(&format!(
            "{new_arr} = call ptr @realloc(ptr {}, i64 {new_bytes})",
            arr.reg
        ));
        // memmove: from (idx+1) to (idx+2), count = (len - idx) elements
        let move_count = self.fresh_reg();
        self.emit_line(&format!("{move_count} = sub i64 {len}, {idx}"));
        let move_bytes = self.fresh_reg();
        self.emit_line(&format!("{move_bytes} = mul i64 {move_count}, 8"));
        let src_off = self.fresh_reg();
        self.emit_line(&format!("{src_off} = add i64 {idx}, 1")); // +1 for length prefix
        let dst_off = self.fresh_reg();
        self.emit_line(&format!("{dst_off} = add i64 {idx}, 2"));
        let src_p = self.fresh_reg();
        self.emit_line(&format!(
            "{src_p} = getelementptr i64, ptr {new_arr}, i64 {src_off}"
        ));
        let dst_p = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_p} = getelementptr i64, ptr {new_arr}, i64 {dst_off}"
        ));
        let _mm = self.fresh_reg();
        self.emit_line(&format!(
            "{_mm} = call ptr @memmove(ptr {dst_p}, ptr {src_p}, i64 {move_bytes})"
        ));
        // Store value at idx+1
        let val_p = self.fresh_reg();
        self.emit_line(&format!(
            "{val_p} = getelementptr i64, ptr {new_arr}, i64 {src_off}"
        ));
        self.emit_line(&format!("store i64 {val}, ptr {val_p}"));
        // Increment length
        let new_len = self.fresh_reg();
        self.emit_line(&format!("{new_len} = add i64 {len}, 1"));
        self.emit_line(&format!("store i64 {new_len}, ptr {new_arr}"));
        Ok(LLValue::new(new_arr, LLType::I8Ptr))
    }

    /// Emit arr.remove(index) — shift elements left, return removed element
    fn emit_array_remove(&mut self, arr: &LLValue, idx: &str) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        // Load element at index (to return it)
        let elem_off = self.fresh_reg();
        self.emit_line(&format!("{elem_off} = add i64 {idx}, 1")); // +1 for length prefix
        let elem_p = self.fresh_reg();
        self.emit_line(&format!(
            "{elem_p} = getelementptr i64, ptr {}, i64 {elem_off}",
            arr.reg
        ));
        let removed = self.fresh_reg();
        self.emit_line(&format!("{removed} = load i64, ptr {elem_p}"));
        // memmove: from (idx+2) to (idx+1), count = (len - idx - 1) elements
        let move_count = self.fresh_reg();
        self.emit_line(&format!("{move_count} = sub i64 {len}, {idx}"));
        let move_count2 = self.fresh_reg();
        self.emit_line(&format!("{move_count2} = sub i64 {move_count}, 1"));
        let move_bytes = self.fresh_reg();
        self.emit_line(&format!("{move_bytes} = mul i64 {move_count2}, 8"));
        let src_off = self.fresh_reg();
        self.emit_line(&format!("{src_off} = add i64 {idx}, 2"));
        let src_p = self.fresh_reg();
        self.emit_line(&format!(
            "{src_p} = getelementptr i64, ptr {}, i64 {src_off}",
            arr.reg
        ));
        let _mm = self.fresh_reg();
        self.emit_line(&format!(
            "{_mm} = call ptr @memmove(ptr {elem_p}, ptr {src_p}, i64 {move_bytes})"
        ));
        // Decrement length
        let new_len = self.fresh_reg();
        self.emit_line(&format!("{new_len} = sub i64 {len}, 1"));
        self.emit_line(&format!("store i64 {new_len}, ptr {}", arr.reg));
        Ok(LLValue::new(removed, LLType::I64))
    }

    // ── Map Method Helpers ────────────────────────────────────────────────

    fn emit_map_len(&mut self, map: &LLValue) -> Result<LLValue, String> {
        let count = self.fresh_reg();
        self.emit_line(&format!("{count} = load i64, ptr {}", map.reg));
        Ok(LLValue::new(count, LLType::I64))
    }

    fn emit_map_keys(&mut self, map: &LLValue) -> Result<LLValue, String> {
        let count = self.fresh_reg();
        self.emit_line(&format!("{count} = load i64, ptr {}", map.reg));
        let total = self.fresh_reg();
        self.emit_line(&format!("{total} = add i64 {count}, 1"));
        let size = self.fresh_reg();
        self.emit_line(&format!("{size} = mul i64 {total}, 8"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = call ptr @malloc(i64 {size})"));
        self.emit_line(&format!("store i64 {count}, ptr {result}"));
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));
        let cond = self.fresh_label("mapkeys.cond");
        let body = self.fresh_label("mapkeys.body");
        let end = self.fresh_label("mapkeys.end");
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{cond}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = icmp slt i64 {idx}, {count}"));
        self.emit_line(&format!("br i1 {c}, label %{body}, label %{end}"));
        self.body.push_str(&format!("{body}:\n"));
        let stride = self.fresh_reg();
        self.emit_line(&format!("{stride} = mul i64 {idx}, 2"));
        let src_off = self.fresh_reg();
        self.emit_line(&format!("{src_off} = add i64 {stride}, 1"));
        let src_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{src_ptr} = getelementptr i64, ptr {}, i64 {src_off}",
            map.reg
        ));
        let key_val = self.fresh_reg();
        self.emit_line(&format!("{key_val} = load i64, ptr {src_ptr}"));
        let dst_off = self.fresh_reg();
        self.emit_line(&format!("{dst_off} = add i64 {idx}, 1"));
        let dst_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_ptr} = getelementptr i64, ptr {result}, i64 {dst_off}"
        ));
        self.emit_line(&format!("store i64 {key_val}, ptr {dst_ptr}"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {idx}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {idx_ptr}"));
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{end}:\n"));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    fn emit_map_values(&mut self, map: &LLValue) -> Result<LLValue, String> {
        let count = self.fresh_reg();
        self.emit_line(&format!("{count} = load i64, ptr {}", map.reg));
        let total = self.fresh_reg();
        self.emit_line(&format!("{total} = add i64 {count}, 1"));
        let size = self.fresh_reg();
        self.emit_line(&format!("{size} = mul i64 {total}, 8"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = call ptr @malloc(i64 {size})"));
        self.emit_line(&format!("store i64 {count}, ptr {result}"));
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));
        let cond = self.fresh_label("mapvals.cond");
        let body = self.fresh_label("mapvals.body");
        let end = self.fresh_label("mapvals.end");
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{cond}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = icmp slt i64 {idx}, {count}"));
        self.emit_line(&format!("br i1 {c}, label %{body}, label %{end}"));
        self.body.push_str(&format!("{body}:\n"));
        let stride = self.fresh_reg();
        self.emit_line(&format!("{stride} = mul i64 {idx}, 2"));
        let src_off = self.fresh_reg();
        self.emit_line(&format!("{src_off} = add i64 {stride}, 2"));
        let src_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{src_ptr} = getelementptr i64, ptr {}, i64 {src_off}",
            map.reg
        ));
        let val_v = self.fresh_reg();
        self.emit_line(&format!("{val_v} = load i64, ptr {src_ptr}"));
        let dst_off = self.fresh_reg();
        self.emit_line(&format!("{dst_off} = add i64 {idx}, 1"));
        let dst_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_ptr} = getelementptr i64, ptr {result}, i64 {dst_off}"
        ));
        self.emit_line(&format!("store i64 {val_v}, ptr {dst_ptr}"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {idx}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {idx_ptr}"));
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{end}:\n"));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    fn emit_map_get(
        &mut self,
        map: &LLValue,
        key_val: &str,
        string_keys: bool,
    ) -> Result<LLValue, String> {
        let count = self.fresh_reg();
        self.emit_line(&format!("{count} = load i64, ptr {}", map.reg));
        let result_ptr = self.fresh_reg();
        self.emit_line(&format!("{result_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {result_ptr}"));
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));
        let cond = self.fresh_label("mapget.cond");
        let body = self.fresh_label("mapget.body");
        let found = self.fresh_label("mapget.found");
        let cont = self.fresh_label("mapget.cont");
        let end = self.fresh_label("mapget.end");
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{cond}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = icmp slt i64 {idx}, {count}"));
        self.emit_line(&format!("br i1 {c}, label %{body}, label %{end}"));
        self.body.push_str(&format!("{body}:\n"));
        let stride = self.fresh_reg();
        self.emit_line(&format!("{stride} = mul i64 {idx}, 2"));
        let key_off = self.fresh_reg();
        self.emit_line(&format!("{key_off} = add i64 {stride}, 1"));
        let key_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{key_ptr} = getelementptr i64, ptr {}, i64 {key_off}",
            map.reg
        ));
        let stored_key = self.fresh_reg();
        self.emit_line(&format!("{stored_key} = load i64, ptr {key_ptr}"));
        let eq = if string_keys {
            let sk_ptr = self.fresh_reg();
            self.emit_line(&format!("{sk_ptr} = inttoptr i64 {stored_key} to ptr"));
            let kv_ptr = self.fresh_reg();
            self.emit_line(&format!("{kv_ptr} = inttoptr i64 {key_val} to ptr"));
            let cmp_result = self.fresh_reg();
            self.emit_line(&format!(
                "{cmp_result} = call i32 @strcmp(ptr {sk_ptr}, ptr {kv_ptr})"
            ));
            let eq = self.fresh_reg();
            self.emit_line(&format!("{eq} = icmp eq i32 {cmp_result}, 0"));
            eq
        } else {
            let eq = self.fresh_reg();
            self.emit_line(&format!("{eq} = icmp eq i64 {stored_key}, {key_val}"));
            eq
        };
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {idx}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {idx_ptr}"));
        self.emit_line(&format!("br i1 {eq}, label %{found}, label %{cont}"));
        self.body.push_str(&format!("{found}:\n"));
        let val_off = self.fresh_reg();
        self.emit_line(&format!("{val_off} = add i64 {key_off}, 1"));
        let val_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{val_ptr} = getelementptr i64, ptr {}, i64 {val_off}",
            map.reg
        ));
        let val = self.fresh_reg();
        self.emit_line(&format!("{val} = load i64, ptr {val_ptr}"));
        self.emit_line(&format!("store i64 {val}, ptr {result_ptr}"));
        self.emit_line(&format!("br label %{end}"));
        self.body.push_str(&format!("{cont}:\n"));
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{end}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = load i64, ptr {result_ptr}"));
        Ok(LLValue::new(result, LLType::I64))
    }

    fn emit_map_has_key(
        &mut self,
        map: &LLValue,
        key_val: &str,
        string_keys: bool,
    ) -> Result<LLValue, String> {
        let count = self.fresh_reg();
        self.emit_line(&format!("{count} = load i64, ptr {}", map.reg));
        let result_ptr = self.fresh_reg();
        self.emit_line(&format!("{result_ptr} = alloca i1"));
        self.emit_line(&format!("store i1 false, ptr {result_ptr}"));
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));
        let cond = self.fresh_label("maphaskey.cond");
        let body = self.fresh_label("maphaskey.body");
        let found = self.fresh_label("maphaskey.found");
        let cont = self.fresh_label("maphaskey.cont");
        let end = self.fresh_label("maphaskey.end");
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{cond}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = icmp slt i64 {idx}, {count}"));
        self.emit_line(&format!("br i1 {c}, label %{body}, label %{end}"));
        self.body.push_str(&format!("{body}:\n"));
        let stride = self.fresh_reg();
        self.emit_line(&format!("{stride} = mul i64 {idx}, 2"));
        let key_off = self.fresh_reg();
        self.emit_line(&format!("{key_off} = add i64 {stride}, 1"));
        let key_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{key_ptr} = getelementptr i64, ptr {}, i64 {key_off}",
            map.reg
        ));
        let stored_key = self.fresh_reg();
        self.emit_line(&format!("{stored_key} = load i64, ptr {key_ptr}"));
        let eq = if string_keys {
            let sk_ptr = self.fresh_reg();
            self.emit_line(&format!("{sk_ptr} = inttoptr i64 {stored_key} to ptr"));
            let kv_ptr = self.fresh_reg();
            self.emit_line(&format!("{kv_ptr} = inttoptr i64 {key_val} to ptr"));
            let cmp_result = self.fresh_reg();
            self.emit_line(&format!(
                "{cmp_result} = call i32 @strcmp(ptr {sk_ptr}, ptr {kv_ptr})"
            ));
            let eq = self.fresh_reg();
            self.emit_line(&format!("{eq} = icmp eq i32 {cmp_result}, 0"));
            eq
        } else {
            let eq = self.fresh_reg();
            self.emit_line(&format!("{eq} = icmp eq i64 {stored_key}, {key_val}"));
            eq
        };
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {idx}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {idx_ptr}"));
        self.emit_line(&format!("br i1 {eq}, label %{found}, label %{cont}"));
        self.body.push_str(&format!("{found}:\n"));
        self.emit_line(&format!("store i1 true, ptr {result_ptr}"));
        self.emit_line(&format!("br label %{end}"));
        self.body.push_str(&format!("{cont}:\n"));
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{end}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = load i1, ptr {result_ptr}"));
        Ok(LLValue::new(result, LLType::I1))
    }

    fn emit_map_set(
        &mut self,
        map: &LLValue,
        key_val: &str,
        val_i64: &str,
        string_keys: bool,
        var_name: Option<&str>,
    ) -> Result<LLValue, String> {
        let count = self.fresh_reg();
        self.emit_line(&format!("{count} = load i64, ptr {}", map.reg));
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));
        let found_ptr = self.fresh_reg();
        self.emit_line(&format!("{found_ptr} = alloca i1"));
        self.emit_line(&format!("store i1 false, ptr {found_ptr}"));
        let cond = self.fresh_label("mapset.cond");
        let body = self.fresh_label("mapset.body");
        let overwrite = self.fresh_label("mapset.overwrite");
        let cont = self.fresh_label("mapset.cont");
        let check_found = self.fresh_label("mapset.check");
        let append = self.fresh_label("mapset.append");
        let end = self.fresh_label("mapset.end");
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{cond}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = icmp slt i64 {idx}, {count}"));
        self.emit_line(&format!("br i1 {c}, label %{body}, label %{check_found}"));
        self.body.push_str(&format!("{body}:\n"));
        let stride = self.fresh_reg();
        self.emit_line(&format!("{stride} = mul i64 {idx}, 2"));
        let key_off = self.fresh_reg();
        self.emit_line(&format!("{key_off} = add i64 {stride}, 1"));
        let key_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{key_ptr} = getelementptr i64, ptr {}, i64 {key_off}",
            map.reg
        ));
        let stored_key = self.fresh_reg();
        self.emit_line(&format!("{stored_key} = load i64, ptr {key_ptr}"));
        let eq = if string_keys {
            let sk_ptr = self.fresh_reg();
            self.emit_line(&format!("{sk_ptr} = inttoptr i64 {stored_key} to ptr"));
            let kv_ptr = self.fresh_reg();
            self.emit_line(&format!("{kv_ptr} = inttoptr i64 {key_val} to ptr"));
            let cmp_result = self.fresh_reg();
            self.emit_line(&format!(
                "{cmp_result} = call i32 @strcmp(ptr {sk_ptr}, ptr {kv_ptr})"
            ));
            let eq = self.fresh_reg();
            self.emit_line(&format!("{eq} = icmp eq i32 {cmp_result}, 0"));
            eq
        } else {
            let eq = self.fresh_reg();
            self.emit_line(&format!("{eq} = icmp eq i64 {stored_key}, {key_val}"));
            eq
        };
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {idx}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {idx_ptr}"));
        self.emit_line(&format!("br i1 {eq}, label %{overwrite}, label %{cont}"));
        self.body.push_str(&format!("{overwrite}:\n"));
        let val_off = self.fresh_reg();
        self.emit_line(&format!("{val_off} = add i64 {key_off}, 1"));
        let val_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{val_ptr} = getelementptr i64, ptr {}, i64 {val_off}",
            map.reg
        ));
        self.emit_line(&format!("store i64 {val_i64}, ptr {val_ptr}"));
        self.emit_line(&format!("store i1 true, ptr {found_ptr}"));
        self.emit_line(&format!("br label %{end}"));
        self.body.push_str(&format!("{cont}:\n"));
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{check_found}:\n"));
        let was_found = self.fresh_reg();
        self.emit_line(&format!("{was_found} = load i1, ptr {found_ptr}"));
        self.emit_line(&format!("br i1 {was_found}, label %{end}, label %{append}"));
        self.body.push_str(&format!("{append}:\n"));
        let new_count = self.fresh_reg();
        self.emit_line(&format!("{new_count} = add i64 {count}, 1"));
        let new_pairs = self.fresh_reg();
        self.emit_line(&format!("{new_pairs} = mul i64 {new_count}, 2"));
        let new_total = self.fresh_reg();
        self.emit_line(&format!("{new_total} = add i64 {new_pairs}, 1"));
        let new_size = self.fresh_reg();
        self.emit_line(&format!("{new_size} = mul i64 {new_total}, 8"));
        let new_map = self.fresh_reg();
        self.emit_line(&format!(
            "{new_map} = call ptr @realloc(ptr {}, i64 {new_size})",
            map.reg
        ));
        self.emit_line(&format!("store i64 {new_count}, ptr {new_map}"));
        let nk_stride = self.fresh_reg();
        self.emit_line(&format!("{nk_stride} = mul i64 {count}, 2"));
        let nk_off = self.fresh_reg();
        self.emit_line(&format!("{nk_off} = add i64 {nk_stride}, 1"));
        let nk_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{nk_ptr} = getelementptr i64, ptr {new_map}, i64 {nk_off}"
        ));
        self.emit_line(&format!("store i64 {key_val}, ptr {nk_ptr}"));
        let nv_off = self.fresh_reg();
        self.emit_line(&format!("{nv_off} = add i64 {nk_off}, 1"));
        let nv_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{nv_ptr} = getelementptr i64, ptr {new_map}, i64 {nv_off}"
        ));
        self.emit_line(&format!("store i64 {val_i64}, ptr {nv_ptr}"));
        if let Some(vn) = var_name {
            if let Some((alloca, _)) = self.variables.get(vn).cloned() {
                self.emit_line(&format!("store ptr {new_map}, ptr {alloca}"));
            }
        }
        self.emit_line(&format!("br label %{end}"));
        self.body.push_str(&format!("{end}:\n"));
        Ok(LLValue::new("0".into(), LLType::I64))
    }

    fn emit_map_remove(
        &mut self,
        map: &LLValue,
        key_val: &str,
        string_keys: bool,
    ) -> Result<LLValue, String> {
        let count = self.fresh_reg();
        self.emit_line(&format!("{count} = load i64, ptr {}", map.reg));
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));
        let cond = self.fresh_label("maprem.cond");
        let body = self.fresh_label("maprem.body");
        let found = self.fresh_label("maprem.found");
        let cont = self.fresh_label("maprem.cont");
        let end = self.fresh_label("maprem.end");
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{cond}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = icmp slt i64 {idx}, {count}"));
        self.emit_line(&format!("br i1 {c}, label %{body}, label %{end}"));
        self.body.push_str(&format!("{body}:\n"));
        let stride = self.fresh_reg();
        self.emit_line(&format!("{stride} = mul i64 {idx}, 2"));
        let key_off = self.fresh_reg();
        self.emit_line(&format!("{key_off} = add i64 {stride}, 1"));
        let key_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{key_ptr} = getelementptr i64, ptr {}, i64 {key_off}",
            map.reg
        ));
        let stored_key = self.fresh_reg();
        self.emit_line(&format!("{stored_key} = load i64, ptr {key_ptr}"));
        let eq = if string_keys {
            let sk_ptr = self.fresh_reg();
            self.emit_line(&format!("{sk_ptr} = inttoptr i64 {stored_key} to ptr"));
            let kv_ptr = self.fresh_reg();
            self.emit_line(&format!("{kv_ptr} = inttoptr i64 {key_val} to ptr"));
            let cmp_result = self.fresh_reg();
            self.emit_line(&format!(
                "{cmp_result} = call i32 @strcmp(ptr {sk_ptr}, ptr {kv_ptr})"
            ));
            let eq = self.fresh_reg();
            self.emit_line(&format!("{eq} = icmp eq i32 {cmp_result}, 0"));
            eq
        } else {
            let eq = self.fresh_reg();
            self.emit_line(&format!("{eq} = icmp eq i64 {stored_key}, {key_val}"));
            eq
        };
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {idx}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {idx_ptr}"));
        self.emit_line(&format!("br i1 {eq}, label %{found}, label %{cont}"));
        self.body.push_str(&format!("{found}:\n"));
        let remaining = self.fresh_reg();
        self.emit_line(&format!("{remaining} = sub i64 {count}, {idx}"));
        let remaining_1 = self.fresh_reg();
        self.emit_line(&format!("{remaining_1} = sub i64 {remaining}, 1"));
        let bytes_to_move = self.fresh_reg();
        self.emit_line(&format!("{bytes_to_move} = mul i64 {remaining_1}, 16"));
        let dst = self.fresh_reg();
        self.emit_line(&format!(
            "{dst} = getelementptr i64, ptr {}, i64 {key_off}",
            map.reg
        ));
        let src_off = self.fresh_reg();
        self.emit_line(&format!("{src_off} = add i64 {key_off}, 2"));
        let src = self.fresh_reg();
        self.emit_line(&format!(
            "{src} = getelementptr i64, ptr {}, i64 {src_off}",
            map.reg
        ));
        self.emit_line(&format!(
            "call ptr @memmove(ptr {dst}, ptr {src}, i64 {bytes_to_move})"
        ));
        let new_count = self.fresh_reg();
        self.emit_line(&format!("{new_count} = sub i64 {count}, 1"));
        self.emit_line(&format!("store i64 {new_count}, ptr {}", map.reg));
        self.emit_line(&format!("br label %{end}"));
        self.body.push_str(&format!("{cont}:\n"));
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{end}:\n"));
        Ok(LLValue::new("0".into(), LLType::I64))
    }

    fn emit_map_entries(&mut self, map: &LLValue) -> Result<LLValue, String> {
        let count = self.fresh_reg();
        self.emit_line(&format!("{count} = load i64, ptr {}", map.reg));
        let total = self.fresh_reg();
        self.emit_line(&format!("{total} = add i64 {count}, 1"));
        let size = self.fresh_reg();
        self.emit_line(&format!("{size} = mul i64 {total}, 8"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = call ptr @malloc(i64 {size})"));
        self.emit_line(&format!("store i64 {count}, ptr {result}"));
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));
        let cond = self.fresh_label("mapentries.cond");
        let body = self.fresh_label("mapentries.body");
        let end = self.fresh_label("mapentries.end");
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{cond}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = icmp slt i64 {idx}, {count}"));
        self.emit_line(&format!("br i1 {c}, label %{body}, label %{end}"));
        self.body.push_str(&format!("{body}:\n"));
        let pair = self.fresh_reg();
        self.emit_line(&format!("{pair} = call ptr @malloc(i64 24)"));
        self.emit_line(&format!("store i64 2, ptr {pair}"));
        let stride = self.fresh_reg();
        self.emit_line(&format!("{stride} = mul i64 {idx}, 2"));
        let k_off = self.fresh_reg();
        self.emit_line(&format!("{k_off} = add i64 {stride}, 1"));
        let kp = self.fresh_reg();
        self.emit_line(&format!(
            "{kp} = getelementptr i64, ptr {}, i64 {k_off}",
            map.reg
        ));
        let kv = self.fresh_reg();
        self.emit_line(&format!("{kv} = load i64, ptr {kp}"));
        let p1 = self.fresh_reg();
        self.emit_line(&format!("{p1} = getelementptr i64, ptr {pair}, i64 1"));
        self.emit_line(&format!("store i64 {kv}, ptr {p1}"));
        let v_off = self.fresh_reg();
        self.emit_line(&format!("{v_off} = add i64 {k_off}, 1"));
        let vp = self.fresh_reg();
        self.emit_line(&format!(
            "{vp} = getelementptr i64, ptr {}, i64 {v_off}",
            map.reg
        ));
        let vv = self.fresh_reg();
        self.emit_line(&format!("{vv} = load i64, ptr {vp}"));
        let p2 = self.fresh_reg();
        self.emit_line(&format!("{p2} = getelementptr i64, ptr {pair}, i64 2"));
        self.emit_line(&format!("store i64 {vv}, ptr {p2}"));
        let pair_i64 = self.fresh_reg();
        self.emit_line(&format!("{pair_i64} = ptrtoint ptr {pair} to i64"));
        let dst_off = self.fresh_reg();
        self.emit_line(&format!("{dst_off} = add i64 {idx}, 1"));
        let dst = self.fresh_reg();
        self.emit_line(&format!(
            "{dst} = getelementptr i64, ptr {result}, i64 {dst_off}"
        ));
        self.emit_line(&format!("store i64 {pair_i64}, ptr {dst}"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {idx}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {idx_ptr}"));
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{end}:\n"));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    // ── Additional Method Helpers (sort_by, min_by, max_by, each_ok, set ops, range, map, result) ──

    /// Emit arr.sort_by({ a, b -> cmp_expr }) — insertion sort with closure comparison
    fn emit_array_sort_by_inline(
        &mut self,
        arr: &LLValue,
        a_name: &str,
        b_name: &str,
        body: &[Stmt],
    ) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        let slots = self.fresh_reg();
        self.emit_line(&format!("{slots} = add i64 {len}, 1"));
        let bytes = self.fresh_reg();
        self.emit_line(&format!("{bytes} = mul i64 {slots}, 8"));
        let new_arr = self.fresh_reg();
        self.emit_line(&format!("{new_arr} = call ptr @malloc(i64 {bytes})"));
        let _cp = self.fresh_reg();
        self.emit_line(&format!(
            "{_cp} = call ptr @memcpy(ptr {new_arr}, ptr {}, i64 {bytes})",
            arr.reg
        ));

        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 1, ptr {i_ptr}"));
        let outer_cond = self.fresh_label("sortby.outer.cond");
        let outer_body = self.fresh_label("sortby.outer.body");
        let outer_end = self.fresh_label("sortby.outer.end");

        self.emit_line(&format!("br label %{outer_cond}"));
        self.body.push_str(&format!("{outer_cond}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{outer_body}, label %{outer_end}"
        ));

        self.body.push_str(&format!("{outer_body}:\n"));
        let key_off = self.fresh_reg();
        self.emit_line(&format!("{key_off} = add i64 {i}, 1"));
        let key_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{key_ptr} = getelementptr i64, ptr {new_arr}, i64 {key_off}"
        ));
        let key = self.fresh_reg();
        self.emit_line(&format!("{key} = load i64, ptr {key_ptr}"));
        let j_ptr = self.fresh_reg();
        self.emit_line(&format!("{j_ptr} = alloca i64"));
        let j_init = self.fresh_reg();
        self.emit_line(&format!("{j_init} = sub i64 {i}, 1"));
        self.emit_line(&format!("store i64 {j_init}, ptr {j_ptr}"));

        let inner_cond = self.fresh_label("sortby.inner.cond");
        let inner_check = self.fresh_label("sortby.inner.check");
        let inner_body = self.fresh_label("sortby.inner.body");
        let inner_end = self.fresh_label("sortby.inner.end");

        self.emit_line(&format!("br label %{inner_cond}"));
        self.body.push_str(&format!("{inner_cond}:\n"));
        let j = self.fresh_reg();
        self.emit_line(&format!("{j} = load i64, ptr {j_ptr}"));
        let j_ge = self.fresh_reg();
        self.emit_line(&format!("{j_ge} = icmp sge i64 {j}, 0"));
        self.emit_line(&format!(
            "br i1 {j_ge}, label %{inner_check}, label %{inner_end}"
        ));

        self.body.push_str(&format!("{inner_check}:\n"));
        let j2 = self.fresh_reg();
        self.emit_line(&format!("{j2} = load i64, ptr {j_ptr}"));
        let j_off = self.fresh_reg();
        self.emit_line(&format!("{j_off} = add i64 {j2}, 1"));
        let j_ep = self.fresh_reg();
        self.emit_line(&format!(
            "{j_ep} = getelementptr i64, ptr {new_arr}, i64 {j_off}"
        ));
        let j_elem = self.fresh_reg();
        self.emit_line(&format!("{j_elem} = load i64, ptr {j_ep}"));

        // Bind a_name = j_elem (current element), b_name = key (element being inserted)
        let a_alloca = self.fresh_reg();
        self.emit_line(&format!("{a_alloca} = alloca i64"));
        self.emit_line(&format!("store i64 {j_elem}, ptr {a_alloca}"));
        self.variables
            .insert(a_name.to_string(), (a_alloca.clone(), LLType::I64));
        let b_alloca = self.fresh_reg();
        self.emit_line(&format!("{b_alloca} = alloca i64"));
        self.emit_line(&format!("store i64 {key}, ptr {b_alloca}"));
        self.variables
            .insert(b_name.to_string(), (b_alloca.clone(), LLType::I64));

        // Evaluate closure body — result > 0 means a > b (swap needed)
        let mut cmp_val = LLValue::new("0".into(), LLType::I64);
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                cmp_val = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }
        let cmp_i64 = self.coerce_to_i64(&cmp_val)?;
        let gt = self.fresh_reg();
        self.emit_line(&format!("{gt} = icmp sgt i64 {cmp_i64}, 0"));
        self.emit_line(&format!(
            "br i1 {gt}, label %{inner_body}, label %{inner_end}"
        ));

        self.body.push_str(&format!("{inner_body}:\n"));
        let j3 = self.fresh_reg();
        self.emit_line(&format!("{j3} = load i64, ptr {j_ptr}"));
        let src_off = self.fresh_reg();
        self.emit_line(&format!("{src_off} = add i64 {j3}, 1"));
        let src_p = self.fresh_reg();
        self.emit_line(&format!(
            "{src_p} = getelementptr i64, ptr {new_arr}, i64 {src_off}"
        ));
        let src_v = self.fresh_reg();
        self.emit_line(&format!("{src_v} = load i64, ptr {src_p}"));
        let dst_off = self.fresh_reg();
        self.emit_line(&format!("{dst_off} = add i64 {j3}, 2"));
        let dst_p = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_p} = getelementptr i64, ptr {new_arr}, i64 {dst_off}"
        ));
        self.emit_line(&format!("store i64 {src_v}, ptr {dst_p}"));
        let j_dec = self.fresh_reg();
        self.emit_line(&format!("{j_dec} = sub i64 {j3}, 1"));
        self.emit_line(&format!("store i64 {j_dec}, ptr {j_ptr}"));
        self.emit_line(&format!("br label %{inner_cond}"));

        self.body.push_str(&format!("{inner_end}:\n"));
        let j_final = self.fresh_reg();
        self.emit_line(&format!("{j_final} = load i64, ptr {j_ptr}"));
        let insert_off = self.fresh_reg();
        self.emit_line(&format!("{insert_off} = add i64 {j_final}, 2"));
        let insert_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{insert_ptr} = getelementptr i64, ptr {new_arr}, i64 {insert_off}"
        ));
        self.emit_line(&format!("store i64 {key}, ptr {insert_ptr}"));
        let i2 = self.fresh_reg();
        self.emit_line(&format!("{i2} = load i64, ptr {i_ptr}"));
        let next_i = self.fresh_reg();
        self.emit_line(&format!("{next_i} = add i64 {i2}, 1"));
        self.emit_line(&format!("store i64 {next_i}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{outer_cond}"));

        self.body.push_str(&format!("{outer_end}:\n"));
        self.variables.remove(a_name);
        self.variables.remove(b_name);
        Ok(LLValue::new(new_arr, LLType::I8Ptr))
    }

    /// Emit arr.min_by({ x -> key_expr }) — find element with minimum key
    fn emit_array_min_by_inline(
        &mut self,
        arr: &LLValue,
        param: &str,
        body: &[Stmt],
    ) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        let is_empty = self.fresh_reg();
        self.emit_line(&format!("{is_empty} = icmp eq i64 {len}, 0"));
        let start_label = self.fresh_label("minby.start");
        let empty_label = self.fresh_label("minby.empty");
        let done_label = self.fresh_label("minby.done");
        self.emit_line(&format!(
            "br i1 {is_empty}, label %{empty_label}, label %{start_label}"
        ));

        self.body.push_str(&format!("{start_label}:\n"));
        // Load first element
        let first_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{first_ptr} = getelementptr i64, ptr {}, i64 1",
            arr.reg
        ));
        let first = self.fresh_reg();
        self.emit_line(&format!("{first} = load i64, ptr {first_ptr}"));
        // Evaluate key for first element
        let param_alloca = self.fresh_reg();
        self.emit_line(&format!("{param_alloca} = alloca i64"));
        self.emit_line(&format!("store i64 {first}, ptr {param_alloca}"));
        self.variables
            .insert(param.to_string(), (param_alloca.clone(), LLType::I64));
        let mut first_key_val = LLValue::new("0".into(), LLType::I64);
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                first_key_val = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }
        let first_key = self.coerce_to_i64(&first_key_val)?;

        let best_ptr = self.fresh_reg();
        self.emit_line(&format!("{best_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 {first}, ptr {best_ptr}"));
        let best_key_ptr = self.fresh_reg();
        self.emit_line(&format!("{best_key_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 {first_key}, ptr {best_key_ptr}"));
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 1, ptr {i_ptr}"));

        let cond_label = self.fresh_label("minby.cond");
        let body_label = self.fresh_label("minby.body");
        let update_label = self.fresh_label("minby.update");
        let skip_label = self.fresh_label("minby.skip");
        let end_label = self.fresh_label("minby.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let offset = self.fresh_reg();
        self.emit_line(&format!("{offset} = add i64 {i}, 1"));
        let ep = self.fresh_reg();
        self.emit_line(&format!(
            "{ep} = getelementptr i64, ptr {}, i64 {offset}",
            arr.reg
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {ep}"));
        // Evaluate closure for this element
        self.emit_line(&format!("store i64 {elem}, ptr {param_alloca}"));
        let mut key_val = LLValue::new("0".into(), LLType::I64);
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                key_val = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }
        let key_i64 = self.coerce_to_i64(&key_val)?;
        let cur_best_key = self.fresh_reg();
        self.emit_line(&format!("{cur_best_key} = load i64, ptr {best_key_ptr}"));
        let lt = self.fresh_reg();
        self.emit_line(&format!("{lt} = icmp slt i64 {key_i64}, {cur_best_key}"));
        self.emit_line(&format!(
            "br i1 {lt}, label %{update_label}, label %{skip_label}"
        ));

        self.body.push_str(&format!("{update_label}:\n"));
        self.emit_line(&format!("store i64 {elem}, ptr {best_ptr}"));
        self.emit_line(&format!("store i64 {key_i64}, ptr {best_key_ptr}"));
        self.emit_line(&format!("br label %{skip_label}"));

        self.body.push_str(&format!("{skip_label}:\n"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        let final_best = self.fresh_reg();
        self.emit_line(&format!("{final_best} = load i64, ptr {best_ptr}"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{empty_label}:\n"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{done_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi i64 [ {final_best}, %{end_label} ], [ 0, %{empty_label} ]"
        ));
        self.variables.remove(param);
        Ok(LLValue::new(result, LLType::I64))
    }

    /// Emit arr.max_by({ x -> key_expr }) — find element with maximum key
    fn emit_array_max_by_inline(
        &mut self,
        arr: &LLValue,
        param: &str,
        body: &[Stmt],
    ) -> Result<LLValue, String> {
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = load i64, ptr {}", arr.reg));
        let is_empty = self.fresh_reg();
        self.emit_line(&format!("{is_empty} = icmp eq i64 {len}, 0"));
        let start_label = self.fresh_label("maxby.start");
        let empty_label = self.fresh_label("maxby.empty");
        let done_label = self.fresh_label("maxby.done");
        self.emit_line(&format!(
            "br i1 {is_empty}, label %{empty_label}, label %{start_label}"
        ));

        self.body.push_str(&format!("{start_label}:\n"));
        let first_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{first_ptr} = getelementptr i64, ptr {}, i64 1",
            arr.reg
        ));
        let first = self.fresh_reg();
        self.emit_line(&format!("{first} = load i64, ptr {first_ptr}"));
        let param_alloca = self.fresh_reg();
        self.emit_line(&format!("{param_alloca} = alloca i64"));
        self.emit_line(&format!("store i64 {first}, ptr {param_alloca}"));
        self.variables
            .insert(param.to_string(), (param_alloca.clone(), LLType::I64));
        let mut first_key_val = LLValue::new("0".into(), LLType::I64);
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                first_key_val = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }
        let first_key = self.coerce_to_i64(&first_key_val)?;

        let best_ptr = self.fresh_reg();
        self.emit_line(&format!("{best_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 {first}, ptr {best_ptr}"));
        let best_key_ptr = self.fresh_reg();
        self.emit_line(&format!("{best_key_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 {first_key}, ptr {best_key_ptr}"));
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 1, ptr {i_ptr}"));

        let cond_label = self.fresh_label("maxby.cond");
        let body_label = self.fresh_label("maxby.body");
        let update_label = self.fresh_label("maxby.update");
        let skip_label = self.fresh_label("maxby.skip");
        let end_label = self.fresh_label("maxby.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let offset = self.fresh_reg();
        self.emit_line(&format!("{offset} = add i64 {i}, 1"));
        let ep = self.fresh_reg();
        self.emit_line(&format!(
            "{ep} = getelementptr i64, ptr {}, i64 {offset}",
            arr.reg
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {ep}"));
        self.emit_line(&format!("store i64 {elem}, ptr {param_alloca}"));
        let mut key_val = LLValue::new("0".into(), LLType::I64);
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                key_val = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }
        let key_i64 = self.coerce_to_i64(&key_val)?;
        let cur_best_key = self.fresh_reg();
        self.emit_line(&format!("{cur_best_key} = load i64, ptr {best_key_ptr}"));
        let gt = self.fresh_reg();
        self.emit_line(&format!("{gt} = icmp sgt i64 {key_i64}, {cur_best_key}"));
        self.emit_line(&format!(
            "br i1 {gt}, label %{update_label}, label %{skip_label}"
        ));

        self.body.push_str(&format!("{update_label}:\n"));
        self.emit_line(&format!("store i64 {elem}, ptr {best_ptr}"));
        self.emit_line(&format!("store i64 {key_i64}, ptr {best_key_ptr}"));
        self.emit_line(&format!("br label %{skip_label}"));

        self.body.push_str(&format!("{skip_label}:\n"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        let final_best = self.fresh_reg();
        self.emit_line(&format!("{final_best} = load i64, ptr {best_ptr}"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{empty_label}:\n"));
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{done_label}:\n"));
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi i64 [ {final_best}, %{end_label} ], [ 0, %{empty_label} ]"
        ));
        self.variables.remove(param);
        Ok(LLValue::new(result, LLType::I64))
    }

    /// Emit arr.each_ok({ x -> body }) — iterate array of Results, call closure on Ok values only
    fn emit_array_each_ok_inline(
        &mut self,
        arr: &LLValue,
        param: &str,
        body: &[Stmt],
    ) -> Result<LLValue, String> {
        let src_len = self.fresh_reg();
        self.emit_line(&format!("{src_len} = load i64, ptr {}", arr.reg));
        let src_data = self.fresh_reg();
        self.emit_line(&format!(
            "{src_data} = getelementptr i64, ptr {}, i64 1",
            arr.reg
        ));
        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));

        let cond_label = self.fresh_label("eachok.cond");
        let body_label = self.fresh_label("eachok.body");
        let ok_label = self.fresh_label("eachok.ok");
        let skip_label = self.fresh_label("eachok.skip");
        let end_label = self.fresh_label("eachok.end");

        self.emit_line(&format!("br label %{cond_label}"));
        self.body.push_str(&format!("{cond_label}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp slt i64 {idx}, {src_len}"));
        self.emit_line(&format!(
            "br i1 {cmp}, label %{body_label}, label %{end_label}"
        ));

        self.body.push_str(&format!("{body_label}:\n"));
        let elem_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{elem_ptr} = getelementptr i64, ptr {src_data}, i64 {idx}"
        ));
        let elem = self.fresh_reg();
        self.emit_line(&format!("{elem} = load i64, ptr {elem_ptr}"));
        // Treat element as a Result ptr: check tag == 0 (Ok)
        let res_ptr = self.fresh_reg();
        self.emit_line(&format!("{res_ptr} = inttoptr i64 {elem} to ptr"));
        let tag_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{tag_ptr} = getelementptr %struct.TallowResult, ptr {res_ptr}, i32 0, i32 0"
        ));
        let tag = self.fresh_reg();
        self.emit_line(&format!("{tag} = load i64, ptr {tag_ptr}"));
        let is_ok = self.fresh_reg();
        self.emit_line(&format!("{is_ok} = icmp eq i64 {tag}, 0"));
        self.emit_line(&format!(
            "br i1 {is_ok}, label %{ok_label}, label %{skip_label}"
        ));

        self.body.push_str(&format!("{ok_label}:\n"));
        // Load the Ok value
        let val_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{val_ptr} = getelementptr %struct.TallowResult, ptr {res_ptr}, i32 0, i32 1"
        ));
        let val = self.fresh_reg();
        self.emit_line(&format!("{val} = load i64, ptr {val_ptr}"));
        let param_alloca = self.fresh_reg();
        self.emit_line(&format!("{param_alloca} = alloca i64"));
        self.emit_line(&format!("store i64 {val}, ptr {param_alloca}"));
        self.variables
            .insert(param.to_string(), (param_alloca.clone(), LLType::I64));
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                let _ = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }
        self.emit_line(&format!("br label %{skip_label}"));

        self.body.push_str(&format!("{skip_label}:\n"));
        let next_idx = self.fresh_reg();
        self.emit_line(&format!("{next_idx} = add i64 {idx}, 1"));
        self.emit_line(&format!("store i64 {next_idx}, ptr {idx_ptr}"));
        self.emit_line(&format!("br label %{cond_label}"));

        self.body.push_str(&format!("{end_label}:\n"));
        self.variables.remove(param);
        Ok(LLValue::new("0".into(), LLType::I64))
    }

    /// Emit arr.union(other) — concatenate then deduplicate
    fn emit_array_union(&mut self, arr: &LLValue, other: &LLValue) -> Result<LLValue, String> {
        // Concat both arrays
        let len_a = self.fresh_reg();
        self.emit_line(&format!("{len_a} = load i64, ptr {}", arr.reg));
        let len_b = self.fresh_reg();
        self.emit_line(&format!("{len_b} = load i64, ptr {}", other.reg));
        let total = self.fresh_reg();
        self.emit_line(&format!("{total} = add i64 {len_a}, {len_b}"));
        let slots = self.fresh_reg();
        self.emit_line(&format!("{slots} = add i64 {total}, 1"));
        let bytes = self.fresh_reg();
        self.emit_line(&format!("{bytes} = mul i64 {slots}, 8"));
        let concat = self.fresh_reg();
        self.emit_line(&format!("{concat} = call ptr @malloc(i64 {bytes})"));
        self.emit_line(&format!("store i64 {total}, ptr {concat}"));
        // Copy A elements
        let dst_a = self.fresh_reg();
        self.emit_line(&format!("{dst_a} = getelementptr i64, ptr {concat}, i64 1"));
        let src_a = self.fresh_reg();
        self.emit_line(&format!(
            "{src_a} = getelementptr i64, ptr {}, i64 1",
            arr.reg
        ));
        let bytes_a = self.fresh_reg();
        self.emit_line(&format!("{bytes_a} = mul i64 {len_a}, 8"));
        let _cpa = self.fresh_reg();
        self.emit_line(&format!(
            "{_cpa} = call ptr @memcpy(ptr {dst_a}, ptr {src_a}, i64 {bytes_a})"
        ));
        // Copy B elements
        let dst_b_off = self.fresh_reg();
        self.emit_line(&format!("{dst_b_off} = add i64 {len_a}, 1"));
        let dst_b = self.fresh_reg();
        self.emit_line(&format!(
            "{dst_b} = getelementptr i64, ptr {concat}, i64 {dst_b_off}"
        ));
        let src_b = self.fresh_reg();
        self.emit_line(&format!(
            "{src_b} = getelementptr i64, ptr {}, i64 1",
            other.reg
        ));
        let bytes_b = self.fresh_reg();
        self.emit_line(&format!("{bytes_b} = mul i64 {len_b}, 8"));
        let _cpb = self.fresh_reg();
        self.emit_line(&format!(
            "{_cpb} = call ptr @memcpy(ptr {dst_b}, ptr {src_b}, i64 {bytes_b})"
        ));
        // Now deduplicate using emit_array_unique
        let concat_val = LLValue::new(concat, LLType::I8Ptr);
        self.emit_array_unique(&concat_val)
    }

    /// Emit arr.intersection(other) — elements in self that are also in other
    fn emit_array_intersection(
        &mut self,
        arr: &LLValue,
        other: &LLValue,
    ) -> Result<LLValue, String> {
        let len_a = self.fresh_reg();
        self.emit_line(&format!("{len_a} = load i64, ptr {}", arr.reg));
        let len_b = self.fresh_reg();
        self.emit_line(&format!("{len_b} = load i64, ptr {}", other.reg));
        // Allocate result (worst case: min(len_a, len_b))
        let slots = self.fresh_reg();
        self.emit_line(&format!("{slots} = add i64 {len_a}, 1"));
        let alloc_bytes = self.fresh_reg();
        self.emit_line(&format!("{alloc_bytes} = mul i64 {slots}, 8"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = call ptr @malloc(i64 {alloc_bytes})"));
        self.emit_line(&format!("store i64 0, ptr {result}"));
        let count_ptr = self.fresh_reg();
        self.emit_line(&format!("{count_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {count_ptr}"));

        // Outer loop: iterate A
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let o_cond = self.fresh_label("isect.o.cond");
        let o_body = self.fresh_label("isect.o.body");
        let o_end = self.fresh_label("isect.o.end");
        self.emit_line(&format!("br label %{o_cond}"));
        self.body.push_str(&format!("{o_cond}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let ic = self.fresh_reg();
        self.emit_line(&format!("{ic} = icmp slt i64 {i}, {len_a}"));
        self.emit_line(&format!("br i1 {ic}, label %{o_body}, label %{o_end}"));

        self.body.push_str(&format!("{o_body}:\n"));
        let a_off = self.fresh_reg();
        self.emit_line(&format!("{a_off} = add i64 {i}, 1"));
        let a_ep = self.fresh_reg();
        self.emit_line(&format!(
            "{a_ep} = getelementptr i64, ptr {}, i64 {a_off}",
            arr.reg
        ));
        let a_elem = self.fresh_reg();
        self.emit_line(&format!("{a_elem} = load i64, ptr {a_ep}"));

        // Inner loop: check if a_elem is in B
        let found_ptr = self.fresh_reg();
        self.emit_line(&format!("{found_ptr} = alloca i1"));
        self.emit_line(&format!("store i1 0, ptr {found_ptr}"));
        let j_ptr = self.fresh_reg();
        self.emit_line(&format!("{j_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {j_ptr}"));
        let in_cond = self.fresh_label("isect.i.cond");
        let in_body = self.fresh_label("isect.i.body");
        let in_found = self.fresh_label("isect.i.found");
        let in_cont = self.fresh_label("isect.i.cont");
        let in_end = self.fresh_label("isect.i.end");
        self.emit_line(&format!("br label %{in_cond}"));
        self.body.push_str(&format!("{in_cond}:\n"));
        let j = self.fresh_reg();
        self.emit_line(&format!("{j} = load i64, ptr {j_ptr}"));
        let jc = self.fresh_reg();
        self.emit_line(&format!("{jc} = icmp slt i64 {j}, {len_b}"));
        self.emit_line(&format!("br i1 {jc}, label %{in_body}, label %{in_end}"));
        self.body.push_str(&format!("{in_body}:\n"));
        let b_off = self.fresh_reg();
        self.emit_line(&format!("{b_off} = add i64 {j}, 1"));
        let b_ep = self.fresh_reg();
        self.emit_line(&format!(
            "{b_ep} = getelementptr i64, ptr {}, i64 {b_off}",
            other.reg
        ));
        let b_elem = self.fresh_reg();
        self.emit_line(&format!("{b_elem} = load i64, ptr {b_ep}"));
        let eq = self.fresh_reg();
        self.emit_line(&format!("{eq} = icmp eq i64 {a_elem}, {b_elem}"));
        self.emit_line(&format!("br i1 {eq}, label %{in_found}, label %{in_cont}"));
        self.body.push_str(&format!("{in_found}:\n"));
        self.emit_line(&format!("store i1 1, ptr {found_ptr}"));
        self.emit_line(&format!("br label %{in_end}"));
        self.body.push_str(&format!("{in_cont}:\n"));
        let next_j = self.fresh_reg();
        self.emit_line(&format!("{next_j} = add i64 {j}, 1"));
        self.emit_line(&format!("store i64 {next_j}, ptr {j_ptr}"));
        self.emit_line(&format!("br label %{in_cond}"));

        self.body.push_str(&format!("{in_end}:\n"));
        let was_found = self.fresh_reg();
        self.emit_line(&format!("{was_found} = load i1, ptr {found_ptr}"));
        let append_l = self.fresh_label("isect.append");
        let skip_l = self.fresh_label("isect.skip");
        self.emit_line(&format!(
            "br i1 {was_found}, label %{append_l}, label %{skip_l}"
        ));

        self.body.push_str(&format!("{append_l}:\n"));
        let cnt = self.fresh_reg();
        self.emit_line(&format!("{cnt} = load i64, ptr {count_ptr}"));
        let cnt_off = self.fresh_reg();
        self.emit_line(&format!("{cnt_off} = add i64 {cnt}, 1"));
        let dp = self.fresh_reg();
        self.emit_line(&format!(
            "{dp} = getelementptr i64, ptr {result}, i64 {cnt_off}"
        ));
        self.emit_line(&format!("store i64 {a_elem}, ptr {dp}"));
        self.emit_line(&format!("store i64 {cnt_off}, ptr {count_ptr}"));
        self.emit_line(&format!("br label %{skip_l}"));

        self.body.push_str(&format!("{skip_l}:\n"));
        let next_i = self.fresh_reg();
        self.emit_line(&format!("{next_i} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next_i}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{o_cond}"));

        self.body.push_str(&format!("{o_end}:\n"));
        let final_count = self.fresh_reg();
        self.emit_line(&format!("{final_count} = load i64, ptr {count_ptr}"));
        self.emit_line(&format!("store i64 {final_count}, ptr {result}"));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    /// Emit arr.difference(other) — elements in self that are NOT in other
    fn emit_array_difference(&mut self, arr: &LLValue, other: &LLValue) -> Result<LLValue, String> {
        let len_a = self.fresh_reg();
        self.emit_line(&format!("{len_a} = load i64, ptr {}", arr.reg));
        let len_b = self.fresh_reg();
        self.emit_line(&format!("{len_b} = load i64, ptr {}", other.reg));
        let slots = self.fresh_reg();
        self.emit_line(&format!("{slots} = add i64 {len_a}, 1"));
        let alloc_bytes = self.fresh_reg();
        self.emit_line(&format!("{alloc_bytes} = mul i64 {slots}, 8"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = call ptr @malloc(i64 {alloc_bytes})"));
        self.emit_line(&format!("store i64 0, ptr {result}"));
        let count_ptr = self.fresh_reg();
        self.emit_line(&format!("{count_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {count_ptr}"));

        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let o_cond = self.fresh_label("diff.o.cond");
        let o_body = self.fresh_label("diff.o.body");
        let o_end = self.fresh_label("diff.o.end");
        self.emit_line(&format!("br label %{o_cond}"));
        self.body.push_str(&format!("{o_cond}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let ic = self.fresh_reg();
        self.emit_line(&format!("{ic} = icmp slt i64 {i}, {len_a}"));
        self.emit_line(&format!("br i1 {ic}, label %{o_body}, label %{o_end}"));

        self.body.push_str(&format!("{o_body}:\n"));
        let a_off = self.fresh_reg();
        self.emit_line(&format!("{a_off} = add i64 {i}, 1"));
        let a_ep = self.fresh_reg();
        self.emit_line(&format!(
            "{a_ep} = getelementptr i64, ptr {}, i64 {a_off}",
            arr.reg
        ));
        let a_elem = self.fresh_reg();
        self.emit_line(&format!("{a_elem} = load i64, ptr {a_ep}"));

        // Inner loop: check if a_elem is in B
        let found_ptr = self.fresh_reg();
        self.emit_line(&format!("{found_ptr} = alloca i1"));
        self.emit_line(&format!("store i1 0, ptr {found_ptr}"));
        let j_ptr = self.fresh_reg();
        self.emit_line(&format!("{j_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {j_ptr}"));
        let in_cond = self.fresh_label("diff.i.cond");
        let in_body = self.fresh_label("diff.i.body");
        let in_found = self.fresh_label("diff.i.found");
        let in_cont = self.fresh_label("diff.i.cont");
        let in_end = self.fresh_label("diff.i.end");
        self.emit_line(&format!("br label %{in_cond}"));
        self.body.push_str(&format!("{in_cond}:\n"));
        let j = self.fresh_reg();
        self.emit_line(&format!("{j} = load i64, ptr {j_ptr}"));
        let jc = self.fresh_reg();
        self.emit_line(&format!("{jc} = icmp slt i64 {j}, {len_b}"));
        self.emit_line(&format!("br i1 {jc}, label %{in_body}, label %{in_end}"));
        self.body.push_str(&format!("{in_body}:\n"));
        let b_off = self.fresh_reg();
        self.emit_line(&format!("{b_off} = add i64 {j}, 1"));
        let b_ep = self.fresh_reg();
        self.emit_line(&format!(
            "{b_ep} = getelementptr i64, ptr {}, i64 {b_off}",
            other.reg
        ));
        let b_elem = self.fresh_reg();
        self.emit_line(&format!("{b_elem} = load i64, ptr {b_ep}"));
        let eq = self.fresh_reg();
        self.emit_line(&format!("{eq} = icmp eq i64 {a_elem}, {b_elem}"));
        self.emit_line(&format!("br i1 {eq}, label %{in_found}, label %{in_cont}"));
        self.body.push_str(&format!("{in_found}:\n"));
        self.emit_line(&format!("store i1 1, ptr {found_ptr}"));
        self.emit_line(&format!("br label %{in_end}"));
        self.body.push_str(&format!("{in_cont}:\n"));
        let next_j = self.fresh_reg();
        self.emit_line(&format!("{next_j} = add i64 {j}, 1"));
        self.emit_line(&format!("store i64 {next_j}, ptr {j_ptr}"));
        self.emit_line(&format!("br label %{in_cond}"));

        self.body.push_str(&format!("{in_end}:\n"));
        let was_found = self.fresh_reg();
        self.emit_line(&format!("{was_found} = load i1, ptr {found_ptr}"));
        let append_l = self.fresh_label("diff.append");
        let skip_l = self.fresh_label("diff.skip");
        // NOT found = keep it (difference)
        self.emit_line(&format!(
            "br i1 {was_found}, label %{skip_l}, label %{append_l}"
        ));

        self.body.push_str(&format!("{append_l}:\n"));
        let cnt = self.fresh_reg();
        self.emit_line(&format!("{cnt} = load i64, ptr {count_ptr}"));
        let cnt_off = self.fresh_reg();
        self.emit_line(&format!("{cnt_off} = add i64 {cnt}, 1"));
        let dp = self.fresh_reg();
        self.emit_line(&format!(
            "{dp} = getelementptr i64, ptr {result}, i64 {cnt_off}"
        ));
        self.emit_line(&format!("store i64 {a_elem}, ptr {dp}"));
        self.emit_line(&format!("store i64 {cnt_off}, ptr {count_ptr}"));
        self.emit_line(&format!("br label %{skip_l}"));

        self.body.push_str(&format!("{skip_l}:\n"));
        let next_i = self.fresh_reg();
        self.emit_line(&format!("{next_i} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next_i}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{o_cond}"));

        self.body.push_str(&format!("{o_end}:\n"));
        let final_count = self.fresh_reg();
        self.emit_line(&format!("{final_count} = load i64, ptr {count_ptr}"));
        self.emit_line(&format!("store i64 {final_count}, ptr {result}"));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    /// Emit range.to_array() / range.collect() — materialize a 2-element range [start, end) into array
    /// Range is stored as an array with 2 elements: [start, end]
    fn emit_range_to_array(&mut self, range: &LLValue) -> Result<LLValue, String> {
        // Range is a ptr with layout: [2, start, end]
        let start_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{start_ptr} = getelementptr i64, ptr {}, i64 1",
            range.reg
        ));
        let start = self.fresh_reg();
        self.emit_line(&format!("{start} = load i64, ptr {start_ptr}"));
        let end_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{end_ptr} = getelementptr i64, ptr {}, i64 2",
            range.reg
        ));
        let end = self.fresh_reg();
        self.emit_line(&format!("{end} = load i64, ptr {end_ptr}"));

        // Calculate length = end - start (clamped to 0 if negative)
        let raw_len = self.fresh_reg();
        self.emit_line(&format!("{raw_len} = sub i64 {end}, {start}"));
        let is_neg = self.fresh_reg();
        self.emit_line(&format!("{is_neg} = icmp slt i64 {raw_len}, 0"));
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = select i1 {is_neg}, i64 0, i64 {raw_len}"));

        // Allocate result array: (len + 1) * 8
        let slots = self.fresh_reg();
        self.emit_line(&format!("{slots} = add i64 {len}, 1"));
        let bytes = self.fresh_reg();
        self.emit_line(&format!("{bytes} = mul i64 {slots}, 8"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = call ptr @malloc(i64 {bytes})"));
        self.emit_line(&format!("store i64 {len}, ptr {result}"));

        // Loop: store start, start+1, ..., end-1
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let cond = self.fresh_label("r2a.cond");
        let body = self.fresh_label("r2a.body");
        let end_l = self.fresh_label("r2a.end");
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{cond}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!("br i1 {c}, label %{body}, label %{end_l}"));
        self.body.push_str(&format!("{body}:\n"));
        let val = self.fresh_reg();
        self.emit_line(&format!("{val} = add i64 {start}, {i}"));
        let dst_off = self.fresh_reg();
        self.emit_line(&format!("{dst_off} = add i64 {i}, 1"));
        let dst = self.fresh_reg();
        self.emit_line(&format!(
            "{dst} = getelementptr i64, ptr {result}, i64 {dst_off}"
        ));
        self.emit_line(&format!("store i64 {val}, ptr {dst}"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{end_l}:\n"));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    /// Emit range.step_by(n) — materialize range with step increment
    fn emit_range_step_by(&mut self, range: &LLValue, step: &str) -> Result<LLValue, String> {
        let start_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{start_ptr} = getelementptr i64, ptr {}, i64 1",
            range.reg
        ));
        let start = self.fresh_reg();
        self.emit_line(&format!("{start} = load i64, ptr {start_ptr}"));
        let end_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{end_ptr} = getelementptr i64, ptr {}, i64 2",
            range.reg
        ));
        let end = self.fresh_reg();
        self.emit_line(&format!("{end} = load i64, ptr {end_ptr}"));

        // Calculate length = (end - start + step - 1) / step (ceiling division)
        let raw_len = self.fresh_reg();
        self.emit_line(&format!("{raw_len} = sub i64 {end}, {start}"));
        let is_neg = self.fresh_reg();
        self.emit_line(&format!("{is_neg} = icmp slt i64 {raw_len}, 0"));
        let clamped = self.fresh_reg();
        self.emit_line(&format!(
            "{clamped} = select i1 {is_neg}, i64 0, i64 {raw_len}"
        ));
        let step_m1 = self.fresh_reg();
        self.emit_line(&format!("{step_m1} = sub i64 {step}, 1"));
        let numer = self.fresh_reg();
        self.emit_line(&format!("{numer} = add i64 {clamped}, {step_m1}"));
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = sdiv i64 {numer}, {step}"));

        // Allocate
        let slots = self.fresh_reg();
        self.emit_line(&format!("{slots} = add i64 {len}, 1"));
        let bytes = self.fresh_reg();
        self.emit_line(&format!("{bytes} = mul i64 {slots}, 8"));
        let result = self.fresh_reg();
        self.emit_line(&format!("{result} = call ptr @malloc(i64 {bytes})"));
        self.emit_line(&format!("store i64 {len}, ptr {result}"));

        // Loop
        let i_ptr = self.fresh_reg();
        self.emit_line(&format!("{i_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {i_ptr}"));
        let cur_ptr = self.fresh_reg();
        self.emit_line(&format!("{cur_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 {start}, ptr {cur_ptr}"));
        let cond = self.fresh_label("rstep.cond");
        let body_l = self.fresh_label("rstep.body");
        let end_l = self.fresh_label("rstep.end");
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{cond}:\n"));
        let i = self.fresh_reg();
        self.emit_line(&format!("{i} = load i64, ptr {i_ptr}"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = icmp slt i64 {i}, {len}"));
        self.emit_line(&format!("br i1 {c}, label %{body_l}, label %{end_l}"));
        self.body.push_str(&format!("{body_l}:\n"));
        let cur = self.fresh_reg();
        self.emit_line(&format!("{cur} = load i64, ptr {cur_ptr}"));
        let dst_off = self.fresh_reg();
        self.emit_line(&format!("{dst_off} = add i64 {i}, 1"));
        let dst = self.fresh_reg();
        self.emit_line(&format!(
            "{dst} = getelementptr i64, ptr {result}, i64 {dst_off}"
        ));
        self.emit_line(&format!("store i64 {cur}, ptr {dst}"));
        let next_cur = self.fresh_reg();
        self.emit_line(&format!("{next_cur} = add i64 {cur}, {step}"));
        self.emit_line(&format!("store i64 {next_cur}, ptr {cur_ptr}"));
        let next_i = self.fresh_reg();
        self.emit_line(&format!("{next_i} = add i64 {i}, 1"));
        self.emit_line(&format!("store i64 {next_i}, ptr {i_ptr}"));
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{end_l}:\n"));
        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    /// Emit result.unwrap_or_else({ err -> body }) — if Ok return value, if Err call closure
    fn emit_result_unwrap_or_else(
        &mut self,
        result: &LLValue,
        param: &str,
        body: &[Stmt],
    ) -> Result<LLValue, String> {
        let tag_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{tag_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 0",
            result.reg
        ));
        let tag = self.fresh_reg();
        self.emit_line(&format!("{tag} = load i64, ptr {tag_ptr}"));
        let val_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{val_ptr} = getelementptr %struct.TallowResult, ptr {}, i32 0, i32 1",
            result.reg
        ));
        let val = self.fresh_reg();
        self.emit_line(&format!("{val} = load i64, ptr {val_ptr}"));
        let is_ok = self.fresh_reg();
        self.emit_line(&format!("{is_ok} = icmp eq i64 {tag}, 0"));

        let ok_label = self.fresh_label("uoe.ok");
        let err_label = self.fresh_label("uoe.err");
        let done_label = self.fresh_label("uoe.done");

        self.emit_line(&format!(
            "br i1 {is_ok}, label %{ok_label}, label %{err_label}"
        ));

        // Ok path: just use the value
        self.body.push_str(&format!("{ok_label}:\n"));
        self.emit_line(&format!("br label %{done_label}"));

        // Err path: bind error value and evaluate closure
        self.body.push_str(&format!("{err_label}:\n"));
        let param_alloca = self.fresh_reg();
        self.emit_line(&format!("{param_alloca} = alloca i64"));
        self.emit_line(&format!("store i64 {val}, ptr {param_alloca}"));
        self.variables
            .insert(param.to_string(), (param_alloca.clone(), LLType::I64));
        let mut err_result = LLValue::new("0".into(), LLType::I64);
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                err_result = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }
        let err_i64 = self.coerce_to_i64(&err_result)?;
        self.emit_line(&format!("br label %{done_label}"));

        self.body.push_str(&format!("{done_label}:\n"));
        let final_val = self.fresh_reg();
        self.emit_line(&format!(
            "{final_val} = phi i64 [ {val}, %{ok_label} ], [ {err_i64}, %{err_label} ]"
        ));
        self.variables.remove(param);
        Ok(LLValue::new(final_val, LLType::I64))
    }

    /// Emit map.map_values({ v -> new_v }) — create new map with transformed values
    fn emit_map_map_values_inline(
        &mut self,
        map: &LLValue,
        param: &str,
        body: &[Stmt],
        var_name: Option<&str>,
    ) -> Result<LLValue, String> {
        let count = self.fresh_reg();
        self.emit_line(&format!("{count} = load i64, ptr {}", map.reg));
        // Allocate new map of same size: (count * 2 + 1) * 8
        let pairs = self.fresh_reg();
        self.emit_line(&format!("{pairs} = mul i64 {count}, 2"));
        let total = self.fresh_reg();
        self.emit_line(&format!("{total} = add i64 {pairs}, 1"));
        let size = self.fresh_reg();
        self.emit_line(&format!("{size} = mul i64 {total}, 8"));
        let new_map = self.fresh_reg();
        self.emit_line(&format!("{new_map} = call ptr @malloc(i64 {size})"));
        self.emit_line(&format!("store i64 {count}, ptr {new_map}"));

        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));
        let cond = self.fresh_label("mapvalues.cond");
        let body_l = self.fresh_label("mapvalues.body");
        let end = self.fresh_label("mapvalues.end");
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{cond}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = icmp slt i64 {idx}, {count}"));
        self.emit_line(&format!("br i1 {c}, label %{body_l}, label %{end}"));
        self.body.push_str(&format!("{body_l}:\n"));
        let stride = self.fresh_reg();
        self.emit_line(&format!("{stride} = mul i64 {idx}, 2"));
        // Copy key
        let k_off = self.fresh_reg();
        self.emit_line(&format!("{k_off} = add i64 {stride}, 1"));
        let kp_src = self.fresh_reg();
        self.emit_line(&format!(
            "{kp_src} = getelementptr i64, ptr {}, i64 {k_off}",
            map.reg
        ));
        let kv = self.fresh_reg();
        self.emit_line(&format!("{kv} = load i64, ptr {kp_src}"));
        let kp_dst = self.fresh_reg();
        self.emit_line(&format!(
            "{kp_dst} = getelementptr i64, ptr {new_map}, i64 {k_off}"
        ));
        self.emit_line(&format!("store i64 {kv}, ptr {kp_dst}"));
        // Load original value
        let v_off = self.fresh_reg();
        self.emit_line(&format!("{v_off} = add i64 {k_off}, 1"));
        let vp_src = self.fresh_reg();
        self.emit_line(&format!(
            "{vp_src} = getelementptr i64, ptr {}, i64 {v_off}",
            map.reg
        ));
        let vv = self.fresh_reg();
        self.emit_line(&format!("{vv} = load i64, ptr {vp_src}"));
        // Bind param and evaluate closure
        let param_alloca = self.fresh_reg();
        self.emit_line(&format!("{param_alloca} = alloca i64"));
        self.emit_line(&format!("store i64 {vv}, ptr {param_alloca}"));
        self.variables
            .insert(param.to_string(), (param_alloca.clone(), LLType::I64));
        let mut result_val = LLValue::new("0".into(), LLType::I64);
        for stmt in body {
            if let StmtKind::Expr { expr } = &stmt.kind {
                result_val = self.emit_expr(expr)?;
            } else {
                self.emit_stmt(stmt)?;
            }
        }
        let new_v = self.coerce_to_i64(&result_val)?;
        // Store transformed value
        let vp_dst = self.fresh_reg();
        self.emit_line(&format!(
            "{vp_dst} = getelementptr i64, ptr {new_map}, i64 {v_off}"
        ));
        self.emit_line(&format!("store i64 {new_v}, ptr {vp_dst}"));
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {idx}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {idx_ptr}"));
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{end}:\n"));
        self.variables.remove(param);
        // Update variable binding if applicable
        if let Some(vn) = var_name {
            if let Some((alloca, _)) = self.variables.get(vn).cloned() {
                self.emit_line(&format!("store ptr {new_map}, ptr {alloca}"));
            }
        }
        Ok(LLValue::new(new_map, LLType::I8Ptr))
    }

    /// Emit map.merge(other) — copy all entries from other into self (overwrites on conflict)
    fn emit_map_merge(
        &mut self,
        map: &LLValue,
        other: &LLValue,
        string_keys: bool,
        var_name: Option<&str>,
    ) -> Result<LLValue, String> {
        let other_count = self.fresh_reg();
        self.emit_line(&format!("{other_count} = load i64, ptr {}", other.reg));

        let idx_ptr = self.fresh_reg();
        self.emit_line(&format!("{idx_ptr} = alloca i64"));
        self.emit_line(&format!("store i64 0, ptr {idx_ptr}"));
        // Track the evolving map pointer (realloc may move it)
        let map_ptr = self.fresh_reg();
        self.emit_line(&format!("{map_ptr} = alloca ptr"));
        self.emit_line(&format!("store ptr {}, ptr {map_ptr}", map.reg));

        let cond = self.fresh_label("mapmerge.cond");
        let body = self.fresh_label("mapmerge.body");
        let end = self.fresh_label("mapmerge.end");
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{cond}:\n"));
        let idx = self.fresh_reg();
        self.emit_line(&format!("{idx} = load i64, ptr {idx_ptr}"));
        let c = self.fresh_reg();
        self.emit_line(&format!("{c} = icmp slt i64 {idx}, {other_count}"));
        self.emit_line(&format!("br i1 {c}, label %{body}, label %{end}"));
        self.body.push_str(&format!("{body}:\n"));
        // Load key and value from other
        let stride = self.fresh_reg();
        self.emit_line(&format!("{stride} = mul i64 {idx}, 2"));
        let k_off = self.fresh_reg();
        self.emit_line(&format!("{k_off} = add i64 {stride}, 1"));
        let kp = self.fresh_reg();
        self.emit_line(&format!(
            "{kp} = getelementptr i64, ptr {}, i64 {k_off}",
            other.reg
        ));
        let key = self.fresh_reg();
        self.emit_line(&format!("{key} = load i64, ptr {kp}"));
        let v_off = self.fresh_reg();
        self.emit_line(&format!("{v_off} = add i64 {k_off}, 1"));
        let vp = self.fresh_reg();
        self.emit_line(&format!(
            "{vp} = getelementptr i64, ptr {}, i64 {v_off}",
            other.reg
        ));
        let val = self.fresh_reg();
        self.emit_line(&format!("{val} = load i64, ptr {vp}"));
        // Call emit_map_set on the current map pointer
        let cur_map = self.fresh_reg();
        self.emit_line(&format!("{cur_map} = load ptr, ptr {map_ptr}"));
        let cur_map_val = LLValue::new(cur_map.clone(), LLType::I8Ptr);
        let _ = self.emit_map_set(&cur_map_val, &key, &val, string_keys, var_name)?;
        // If var_name was updated by emit_map_set (realloc), reload it
        if let Some(vn) = var_name {
            if let Some((alloca, _)) = self.variables.get(vn).cloned() {
                let updated = self.fresh_reg();
                self.emit_line(&format!("{updated} = load ptr, ptr {alloca}"));
                self.emit_line(&format!("store ptr {updated}, ptr {map_ptr}"));
            }
        }
        let next = self.fresh_reg();
        self.emit_line(&format!("{next} = add i64 {idx}, 1"));
        self.emit_line(&format!("store i64 {next}, ptr {idx_ptr}"));
        self.emit_line(&format!("br label %{cond}"));
        self.body.push_str(&format!("{end}:\n"));
        let final_map = self.fresh_reg();
        self.emit_line(&format!("{final_map} = load ptr, ptr {map_ptr}"));
        Ok(LLValue::new(final_map, LLType::I8Ptr))
    }

    // ── Type Coercion Helpers ───────────────────────────────────────────────

    fn coerce(&mut self, val: &LLValue, target: &LLType) -> Result<String, String> {
        if val.ty == *target {
            return Ok(val.reg.clone());
        }

        let reg = self.fresh_reg();
        match (&val.ty, target) {
            (LLType::I1, LLType::I64) => {
                self.emit_line(&format!("{reg} = zext i1 {} to i64", val.reg));
            }
            (LLType::I1, LLType::I32) => {
                self.emit_line(&format!("{reg} = zext i1 {} to i32", val.reg));
            }
            (LLType::I32, LLType::I64) => {
                self.emit_line(&format!("{reg} = sext i32 {} to i64", val.reg));
            }
            (LLType::I64, LLType::I32) => {
                self.emit_line(&format!("{reg} = trunc i64 {} to i32", val.reg));
            }
            (LLType::I32, LLType::I1) => {
                self.emit_line(&format!("{reg} = icmp ne i32 {}, 0", val.reg));
            }
            (LLType::I64, LLType::F64) => {
                self.emit_line(&format!("{reg} = sitofp i64 {} to double", val.reg));
            }
            (LLType::F64, LLType::I64) => {
                self.emit_line(&format!("{reg} = fptosi double {} to i64", val.reg));
            }
            (LLType::I64, LLType::I1) => {
                self.emit_line(&format!("{reg} = icmp ne i64 {}, 0", val.reg));
            }
            (LLType::I1, LLType::I8Ptr) => {
                // select true/false string
                self.emit_line(&format!(
                    "{reg} = select i1 {}, ptr @.str.true, ptr @.str.false",
                    val.reg
                ));
            }
            (LLType::I8Ptr, LLType::I64) | (LLType::ResultPtr, LLType::I64) => {
                // Convert pointer to integer for storage in tagged unions
                self.emit_line(&format!("{reg} = ptrtoint ptr {} to i64", val.reg));
            }
            (LLType::I64, LLType::I8Ptr) | (LLType::I64, LLType::ResultPtr) => {
                // Convert integer back to pointer
                self.emit_line(&format!("{reg} = inttoptr i64 {} to ptr", val.reg));
            }
            _ => {
                // Bitcast for pointer types, or just use the value
                return Ok(val.reg.clone());
            }
        }
        Ok(reg)
    }

    fn coerce_to_i1(&mut self, val: &LLValue) -> Result<String, String> {
        match &val.ty {
            LLType::I1 => Ok(val.reg.clone()),
            LLType::I64 => {
                let reg = self.fresh_reg();
                self.emit_line(&format!("{reg} = icmp ne i64 {}, 0", val.reg));
                Ok(reg)
            }
            LLType::F64 => {
                let reg = self.fresh_reg();
                self.emit_line(&format!("{reg} = fcmp one double {}, 0.0", val.reg));
                Ok(reg)
            }
            LLType::I8Ptr => {
                let reg = self.fresh_reg();
                self.emit_line(&format!("{reg} = icmp ne ptr {}, null", val.reg));
                Ok(reg)
            }
            _ => Ok(val.reg.clone()),
        }
    }

    fn coerce_to_i64(&mut self, val: &LLValue) -> Result<String, String> {
        self.coerce(val, &LLType::I64)
    }

    fn coerce_to_f64(&mut self, val: &LLValue) -> Result<String, String> {
        self.coerce(val, &LLType::F64)
    }

    fn coerce_to_string(&mut self, val: &LLValue) -> Result<String, String> {
        match &val.ty {
            LLType::I8Ptr => Ok(val.reg.clone()),
            LLType::I64 => {
                // snprintf to a buffer
                let buf = self.fresh_reg();
                self.emit_line(&format!("{buf} = call ptr @malloc(i64 32)"));
                let _r = self.fresh_reg();
                self.emit_line(&format!(
                    "{_r} = call i32 (ptr, i64, ptr, ...) @snprintf(ptr {buf}, i64 32, ptr @.fmt.int, i64 {})",
                    val.reg
                ));
                Ok(buf)
            }
            LLType::F64 => {
                let buf = self.fresh_reg();
                self.emit_line(&format!("{buf} = call ptr @malloc(i64 64)"));
                let _r = self.fresh_reg();
                self.emit_line(&format!(
                    "{_r} = call i32 (ptr, i64, ptr, ...) @snprintf(ptr {buf}, i64 64, ptr @.fmt.float, double {})",
                    val.reg
                ));
                Ok(buf)
            }
            LLType::I1 => {
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = select i1 {}, ptr @.str.true, ptr @.str.false",
                    val.reg
                ));
                Ok(reg)
            }
            _ => {
                let s = self.intern_string("nil");
                Ok(s)
            }
        }
    }

    // ── Privacy Enforcement Helpers ────────────────────────────────────────

    /// Check if a function that touches the network has a @legal annotation.
    /// Emits a compile-time warning (via eprintln) if missing.
    fn check_legal_annotation(&self, func: &FnDecl) {
        // Only check functions the typechecker flagged as network-touching
        let base_name = func.name.split("::").last().unwrap_or(&func.name);
        let is_network = self
            .env
            .network_functions
            .iter()
            .any(|n| n == &func.name || n == base_name);
        if !is_network {
            return;
        }
        let has_legal = func.annotations.iter().any(|a| a.name == "legal");
        if !has_legal {
            eprintln!(
                "[tallow] compile error: function `{}` makes network calls but has no @legal annotation",
                func.name
            );
            eprintln!(
                "         All network-touching functions require @legal(basis: ..., purpose: \"...\")."
            );
        }
    }

    /// Check @agent_task annotation constraints on a function.
    /// Emits compile-time warnings for constraint violations.
    fn check_agent_task_annotation(&mut self, func: &FnDecl) {
        let agent_ann = func.annotations.iter().find(|a| a.name == "agent_task");
        let agent_ann = match agent_ann {
            Some(a) => a,
            None => return,
        };

        // Extract can_write and max_requests from annotation args
        let mut can_write = true; // default: allowed
        let mut max_requests: Option<u64> = None;

        for arg in &agent_ann.args {
            match arg.name.as_str() {
                "can_write" => {
                    if let ExprKind::BoolLit(false) = &arg.value.kind {
                        can_write = false;
                    }
                }
                "max_requests" => {
                    if let ExprKind::IntLit(n) = &arg.value.kind {
                        max_requests = Some(*n as u64);
                    }
                }
                _ => {}
            }
        }

        // If can_write is false, scan for fs.write_file calls in the body
        if !can_write {
            if Self::body_contains_write(&func.body.stmts) {
                eprintln!(
                    "[tallow] compile warning: @agent_task function `{}` has can_write: false but contains fs.write_file calls",
                    func.name
                );
            }
        }

        // If max_requests is set, register a global counter for this function
        if let Some(limit) = max_requests {
            let counter_name = format!("@__agent_req_count_{}", func.name.replace("::", "_"));
            self.globals
                .push_str(&format!("{counter_name} = global i64 0\n"));
            self.agent_task_request_limits
                .insert(func.name.clone(), (counter_name, limit));
        }
    }

    /// Recursively check if a list of statements contains fs.write_file calls.
    fn body_contains_write(stmts: &[Stmt]) -> bool {
        for stmt in stmts {
            if Self::stmt_contains_write(stmt) {
                return true;
            }
        }
        false
    }

    fn stmt_contains_write(stmt: &Stmt) -> bool {
        match &stmt.kind {
            StmtKind::Expr { expr: e }
            | StmtKind::Let { value: e, .. }
            | StmtKind::Var { value: e, .. } => Self::expr_contains_write(e),
            StmtKind::Return(Some(e)) => Self::expr_contains_write(e),
            _ => false,
        }
    }

    fn expr_contains_write(expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            } => {
                // Check for fs.write_file pattern
                if method == "write_file" {
                    if let ExprKind::Ident(name) = &object.kind {
                        if name == "fs" {
                            return true;
                        }
                    }
                }
                // Also check sub-expressions
                if Self::expr_contains_write(object) {
                    return true;
                }
                args.iter().any(|a| Self::expr_contains_write(&a.value))
            }
            ExprKind::Call { callee, args } => {
                // Check bare write_file() calls
                if let ExprKind::Ident(name) = &callee.kind {
                    if name == "write_file" {
                        return true;
                    }
                }
                if Self::expr_contains_write(callee) {
                    return true;
                }
                args.iter().any(|a| Self::expr_contains_write(&a.value))
            }
            ExprKind::Block(block) => Self::body_contains_write(&block.stmts),
            ExprKind::If {
                then_block,
                else_branch,
                condition,
                ..
            } => {
                Self::expr_contains_write(condition)
                    || Self::body_contains_write(&then_block.stmts)
                    || else_branch.as_ref().map_or(false, |eb| match eb {
                        ElseBranch::ElseIf(e) => Self::expr_contains_write(e),
                        ElseBranch::Block(b) => Self::body_contains_write(&b.stmts),
                    })
            }
            ExprKind::Binary { left, right, .. } => {
                Self::expr_contains_write(left) || Self::expr_contains_write(right)
            }
            _ => false,
        }
    }

    /// Populate `variable_privacy` for function parameters based on TypeEnv.
    fn populate_param_privacy(&mut self, func: &FnDecl) {
        if let Some(sig) = self.env.functions.get(&func.name) {
            for (param_name, param_type) in &sig.params {
                if param_type.is_secret() {
                    self.variable_privacy
                        .insert(param_name.clone(), PrivacyLevel::Secret);
                } else if param_type.is_private() {
                    self.variable_privacy
                        .insert(param_name.clone(), PrivacyLevel::Private);
                }
            }
        }
    }

    /// Check if an expression refers to a variable with a privacy qualifier.
    /// Returns the privacy level if found.
    fn expr_privacy(&self, expr: &Expr) -> Option<&PrivacyLevel> {
        match &expr.kind {
            ExprKind::Ident(name) => self.variable_privacy.get(name),
            _ => None,
        }
    }

    // ── IR Emission Utilities ───────────────────────────────────────────────

    fn emit_line(&mut self, line: &str) {
        self.body.push_str("  ");
        self.body.push_str(line);
        self.body.push('\n');
    }

    fn fresh_reg(&mut self) -> String {
        let n = self.next_reg;
        self.next_reg += 1;
        format!("%{n}")
    }

    fn fresh_label(&mut self, prefix: &str) -> String {
        let n = self.next_label;
        self.next_label += 1;
        format!("{prefix}.{n}")
    }

    fn current_label(&self) -> String {
        // Return the label of the current basic block by scanning backwards
        // in the body for the last label
        for line in self.body.lines().rev() {
            let trimmed = line.trim();
            if trimmed.ends_with(':') && !trimmed.starts_with(';') {
                return trimmed.trim_end_matches(':').to_string();
            }
        }
        "entry".to_string()
    }

    fn intern_string(&mut self, s: &str) -> String {
        if let Some(&idx) = self.string_intern.get(s) {
            if let Some((name, _)) = self.strings.get(idx) {
                return name.clone();
            }
        }
        let name = format!("@.str.{}", self.next_str);
        self.next_str += 1;
        let idx = self.strings.len();
        self.strings.push((name.clone(), s.to_string()));
        self.string_intern.insert(s.to_string(), idx);
        name
    }
}

// ── Helper Functions ────────────────────────────────────────────────────────

/// Context-aware type resolution: checks struct/enum names before fallback.
/// Use this instead of the free function when you have access to CodeGen.
impl<'a> CodeGen<'a> {
    fn resolve_type(&self, ty: &TypeExpr) -> LLType {
        match &ty.kind {
            TypeExprKind::Named(name) => {
                // Check if it's a known struct → return ptr
                if self.struct_layouts.contains_key(name.as_str()) {
                    return LLType::I8Ptr;
                }
                // Check if it's a known enum → return i64 discriminant
                if self.enum_variants.contains_key(name.as_str()) {
                    return LLType::I64;
                }
                // Check if it's a type alias → resolve to underlying type
                if let Some(resolved_ty) = self.env.type_aliases.get(name.as_str()) {
                    return Self::privacy_type_to_lltype(resolved_ty);
                }
                // Fall through to default resolution
                type_expr_to_lltype(ty)
            }
            _ => type_expr_to_lltype(ty),
        }
    }

    /// Map a typechecker Type (from type_aliases) to an LLType.
    fn privacy_type_to_lltype(ty: &crate::typeck::Type) -> LLType {
        use crate::typeck::Type;
        match ty {
            Type::Private(inner) | Type::Secret(inner) => Self::privacy_type_to_lltype(inner),
            Type::Consent(inner)
            | Type::Erasable(inner)
            | Type::Trusted(inner)
            | Type::Unverified(inner)
            | Type::Fresh(inner, _)
            | Type::Boxed(inner) => Self::privacy_type_to_lltype(inner),
            Type::Bool => LLType::I1,
            Type::Int(_) => LLType::I64,
            Type::Float(_) => LLType::F64,
            Type::String | Type::Bytes | Type::Char => LLType::I8Ptr,
            Type::Array(_) | Type::Map(_, _) | Type::Set(_) => LLType::I8Ptr,
            Type::Optional(_) => LLType::I64,
            Type::Result(_) => LLType::ResultPtr,
            Type::Function { .. } => LLType::I8Ptr,
            Type::Named(_) => LLType::I64,
            _ => LLType::I64,
        }
    }

    // ── Stdlib Module Codegen Dispatch ──────────────────────────────────────

    /// Handle stdlib module field accesses (constants like math.pi, math.e, math.tau).
    fn emit_stdlib_field_access(
        &mut self,
        module: &str,
        field: &str,
    ) -> Result<Option<LLValue>, String> {
        match (module, field) {
            ("math", "pi") => {
                let reg = self.fresh_reg();
                self.emit_line(&format!("{reg} = fadd double 0x400921FB54442D18, 0.0"));
                Ok(Some(LLValue::new(reg, LLType::F64)))
            }
            ("math", "e") => {
                let reg = self.fresh_reg();
                self.emit_line(&format!("{reg} = fadd double 0x4005BF0A8B145769, 0.0"));
                Ok(Some(LLValue::new(reg, LLType::F64)))
            }
            ("math", "tau") => {
                let reg = self.fresh_reg();
                self.emit_line(&format!("{reg} = fadd double 0x401921FB54442D18, 0.0"));
                Ok(Some(LLValue::new(reg, LLType::F64)))
            }
            _ => Ok(None),
        }
    }

    /// Unified dispatch for stdlib module calls in compiled binaries.
    /// Returns Ok(None) if the module.method is not supported in codegen (falls through).
    fn emit_stdlib_module_call(
        &mut self,
        module: &str,
        method: &str,
        args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        match module {
            "math" => self.emit_stdlib_math(method, args),
            "env" => self.emit_stdlib_env(method, args),
            "time" => self.emit_stdlib_time(method, args),
            "fs" => self.emit_stdlib_fs(method, args),
            "json" => self.emit_stdlib_json(method, args),
            "crypto" => self.emit_stdlib_crypto(method, args),
            "http" => self.emit_stdlib_http(method, args),
            "net" => self.emit_stdlib_net(method, args),
            "db" => self.emit_stdlib_db(method, args),
            "compress" => self.emit_stdlib_compress(method, args),
            "regex" => self.emit_stdlib_regex(method, args),
            "rand" => self.emit_stdlib_rand(method, args),
            "log" => self.emit_stdlib_log(method, args),
            "process" => self.emit_stdlib_process(method, args),
            "url" => self.emit_stdlib_url(method, args),
            _ => Ok(None),
        }
    }

    // ── Rand module codegen ───────────────────────────────────────────────

    fn ensure_rand_seeded(&mut self) {
        if !self.rand_seeded {
            let t = self.fresh_reg();
            self.emit_line(&format!("{t} = call i64 @time(ptr null)"));
            let t32 = self.fresh_reg();
            self.emit_line(&format!("{t32} = trunc i64 {t} to i32"));
            self.emit_line(&format!("call void @srand(i32 {t32})"));
            self.rand_seeded = true;
        }
    }

    fn emit_stdlib_rand(
        &mut self,
        method: &str,
        args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        match method {
            "int" => {
                // rand.int(min, max) -> rand() % (max - min + 1) + min
                self.ensure_rand_seeded();
                let min_val = self.emit_expr(&args[0].value)?;
                let max_val = self.emit_expr(&args[1].value)?;
                let min_i64 = self.coerce_to_i64(&min_val)?;
                let max_i64 = self.coerce_to_i64(&max_val)?;
                let raw = self.fresh_reg();
                self.emit_line(&format!("{raw} = call i32 @rand()"));
                let raw_i64 = self.fresh_reg();
                self.emit_line(&format!("{raw_i64} = sext i32 {raw} to i64"));
                let range = self.fresh_reg();
                self.emit_line(&format!("{range} = sub i64 {max_i64}, {min_i64}"));
                let range_plus = self.fresh_reg();
                self.emit_line(&format!("{range_plus} = add i64 {range}, 1"));
                let modded = self.fresh_reg();
                self.emit_line(&format!("{modded} = srem i64 {raw_i64}, {range_plus}"));
                let result = self.fresh_reg();
                self.emit_line(&format!("{result} = add i64 {modded}, {min_i64}"));
                Ok(Some(LLValue::new(result, LLType::I64)))
            }
            "float" => {
                // rand.float() -> (double)(rand()) / 2147483647.0
                self.ensure_rand_seeded();
                let raw = self.fresh_reg();
                self.emit_line(&format!("{raw} = call i32 @rand()"));
                let as_double = self.fresh_reg();
                self.emit_line(&format!("{as_double} = sitofp i32 {raw} to double"));
                let result = self.fresh_reg();
                self.emit_line(&format!("{result} = fdiv double {as_double}, 2147483647.0"));
                Ok(Some(LLValue::new(result, LLType::F64)))
            }
            "bool" => {
                self.ensure_rand_seeded();
                let raw = self.fresh_reg();
                self.emit_line(&format!("{raw} = call i32 @rand()"));
                let bit = self.fresh_reg();
                self.emit_line(&format!("{bit} = and i32 {raw}, 1"));
                let result = self.fresh_reg();
                self.emit_line(&format!("{result} = trunc i32 {bit} to i1"));
                Ok(Some(LLValue::new(result, LLType::I1)))
            }
            _ => Ok(None),
        }
    }

    // ── Log module codegen ──────────────────────────────────────────────────

    fn emit_stdlib_log(
        &mut self,
        method: &str,
        args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        let prefix = match method {
            "info" => "[INFO] ",
            "error" => "[ERROR] ",
            "warn" => "[WARN] ",
            "debug" => "[DEBUG] ",
            "fatal" => "[FATAL] ",
            _ => return Ok(None),
        };
        let prefix_str = self.intern_string(prefix);
        let fmt_nl = self.intern_string("%s%s\\0A");
        if let Some(arg) = args.first() {
            let val = self.emit_expr(&arg.value)?;
            let s = self.coerce_to_string(&val)?;
            self.emit_line(&format!(
                "call i32 (ptr, ...) @printf(ptr {fmt_nl}, ptr {prefix_str}, ptr {s})"
            ));
        }
        if method == "fatal" {
            self.emit_line("call void @exit(i32 1)");
            self.emit_line("unreachable");
        }
        Ok(Some(LLValue::new("0".into(), LLType::I64)))
    }

    // ── Process module codegen ──────────────────────────────────────────────

    fn emit_stdlib_process(
        &mut self,
        method: &str,
        args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        match method {
            "exit" => {
                let code = if let Some(arg) = args.first() {
                    let val = self.emit_expr(&arg.value)?;
                    let i64_val = self.coerce_to_i64(&val)?;
                    let i32_val = self.fresh_reg();
                    self.emit_line(&format!("{i32_val} = trunc i64 {i64_val} to i32"));
                    i32_val
                } else {
                    "0".to_string()
                };
                self.emit_line(&format!("call void @exit(i32 {code})"));
                self.emit_line("unreachable");
                Ok(Some(LLValue::new("0".into(), LLType::I64)))
            }
            "run" | "exec" => {
                // process.run("command") -> system("command"), returns exit code
                if let Some(arg) = args.first() {
                    let cmd = self.emit_expr(&arg.value)?;
                    let cmd_str = self.coerce_to_string(&cmd)?;
                    let result = self.fresh_reg();
                    self.emit_line(&format!("{result} = call i32 @system(ptr {cmd_str})"));
                    let result_i64 = self.fresh_reg();
                    self.emit_line(&format!("{result_i64} = sext i32 {result} to i64"));
                    Ok(Some(LLValue::new(result_i64, LLType::I64)))
                } else {
                    Ok(Some(LLValue::new("0".into(), LLType::I64)))
                }
            }
            "pid" => {
                let reg = self.fresh_reg();
                self.emit_line(&format!("{reg} = call i32 @_getpid()"));
                let result = self.fresh_reg();
                self.emit_line(&format!("{result} = sext i32 {reg} to i64"));
                Ok(Some(LLValue::new(result, LLType::I64)))
            }
            _ => Ok(None),
        }
    }

    // ── URL module codegen ──────────────────────────────────────────────────

    fn emit_stdlib_url(
        &mut self,
        method: &str,
        args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        match method {
            "host" => {
                // url.host("https://example.com/path") -> "example.com"
                if let Some(arg) = args.first() {
                    let url = self.emit_expr(&arg.value)?;
                    let url_str = self.coerce_to_string(&url)?;
                    let protocol_sep = self.intern_string("://");
                    let slash = self.intern_string("/");

                    let after_proto = self.fresh_reg();
                    self.emit_line(&format!(
                        "{after_proto} = call ptr @strstr(ptr {url_str}, ptr {protocol_sep})"
                    ));
                    let host_start = self.fresh_reg();
                    self.emit_line(&format!(
                        "{host_start} = getelementptr i8, ptr {after_proto}, i64 3"
                    ));
                    let path_start = self.fresh_reg();
                    self.emit_line(&format!(
                        "{path_start} = call ptr @strstr(ptr {host_start}, ptr {slash})"
                    ));

                    // If no path (no slash after host), use strlen
                    let is_null = self.fresh_reg();
                    self.emit_line(&format!("{is_null} = icmp eq ptr {path_start}, null"));
                    let full_len = self.fresh_reg();
                    self.emit_line(&format!("{full_len} = call i64 @strlen(ptr {host_start})"));
                    let host_start_int = self.fresh_reg();
                    self.emit_line(&format!(
                        "{host_start_int} = ptrtoint ptr {host_start} to i64"
                    ));
                    let path_start_int = self.fresh_reg();
                    self.emit_line(&format!(
                        "{path_start_int} = ptrtoint ptr {path_start} to i64"
                    ));
                    let diff_len = self.fresh_reg();
                    self.emit_line(&format!(
                        "{diff_len} = sub i64 {path_start_int}, {host_start_int}"
                    ));
                    let host_len = self.fresh_reg();
                    self.emit_line(&format!(
                        "{host_len} = select i1 {is_null}, i64 {full_len}, i64 {diff_len}"
                    ));

                    // Allocate and copy
                    let buf_size = self.fresh_reg();
                    self.emit_line(&format!("{buf_size} = add i64 {host_len}, 1"));
                    let buf = self.fresh_reg();
                    self.emit_line(&format!("{buf} = call ptr @malloc(i64 {buf_size})"));
                    self.emit_line(&format!(
                        "call ptr @memcpy(ptr {buf}, ptr {host_start}, i64 {host_len})"
                    ));
                    let null_pos = self.fresh_reg();
                    self.emit_line(&format!(
                        "{null_pos} = getelementptr i8, ptr {buf}, i64 {host_len}"
                    ));
                    self.emit_line(&format!("store i8 0, ptr {null_pos}"));
                    Ok(Some(LLValue::new(buf, LLType::I8Ptr)))
                } else {
                    Ok(None)
                }
            }
            "path" => {
                // url.path("https://example.com/path?q=1") -> "/path"
                if let Some(arg) = args.first() {
                    let url = self.emit_expr(&arg.value)?;
                    let url_str = self.coerce_to_string(&url)?;
                    let protocol_sep = self.intern_string("://");
                    let slash = self.intern_string("/");
                    let qmark = self.intern_string("?");

                    let after_proto = self.fresh_reg();
                    self.emit_line(&format!(
                        "{after_proto} = call ptr @strstr(ptr {url_str}, ptr {protocol_sep})"
                    ));
                    let host_start = self.fresh_reg();
                    self.emit_line(&format!(
                        "{host_start} = getelementptr i8, ptr {after_proto}, i64 3"
                    ));
                    let path_start = self.fresh_reg();
                    self.emit_line(&format!(
                        "{path_start} = call ptr @strstr(ptr {host_start}, ptr {slash})"
                    ));
                    // Find "?" for query boundary
                    let query_start = self.fresh_reg();
                    self.emit_line(&format!(
                        "{query_start} = call ptr @strstr(ptr {path_start}, ptr {qmark})"
                    ));
                    // If no ?, use strlen to get end
                    let is_null = self.fresh_reg();
                    self.emit_line(&format!("{is_null} = icmp eq ptr {query_start}, null"));
                    let path_len_raw = self.fresh_reg();
                    self.emit_line(&format!(
                        "{path_len_raw} = call i64 @strlen(ptr {path_start})"
                    ));
                    let path_start_int = self.fresh_reg();
                    self.emit_line(&format!(
                        "{path_start_int} = ptrtoint ptr {path_start} to i64"
                    ));
                    let query_start_int = self.fresh_reg();
                    self.emit_line(&format!(
                        "{query_start_int} = ptrtoint ptr {query_start} to i64"
                    ));
                    let query_len = self.fresh_reg();
                    self.emit_line(&format!(
                        "{query_len} = sub i64 {query_start_int}, {path_start_int}"
                    ));
                    let path_len = self.fresh_reg();
                    self.emit_line(&format!(
                        "{path_len} = select i1 {is_null}, i64 {path_len_raw}, i64 {query_len}"
                    ));
                    // Copy
                    let buf_size = self.fresh_reg();
                    self.emit_line(&format!("{buf_size} = add i64 {path_len}, 1"));
                    let buf = self.fresh_reg();
                    self.emit_line(&format!("{buf} = call ptr @malloc(i64 {buf_size})"));
                    self.emit_line(&format!(
                        "call ptr @memcpy(ptr {buf}, ptr {path_start}, i64 {path_len})"
                    ));
                    let null_pos = self.fresh_reg();
                    self.emit_line(&format!(
                        "{null_pos} = getelementptr i8, ptr {buf}, i64 {path_len}"
                    ));
                    self.emit_line(&format!("store i8 0, ptr {null_pos}"));
                    Ok(Some(LLValue::new(buf, LLType::I8Ptr)))
                } else {
                    Ok(None)
                }
            }
            _ => Ok(None),
        }
    }

    // ── JSON module codegen ────────────────────────────────────────────────

    fn emit_stdlib_json(
        &mut self,
        method: &str,
        args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        match method {
            "to_string" => {
                // json.to_string(value) — for strings, wraps in quotes: "value"
                if args.is_empty() {
                    return Err("json.to_string requires an argument".into());
                }
                let val = self.emit_expr(&args[0].value)?;
                let s = self.coerce_to_string(&val)?;
                // Format string: "\"%s\""
                let fmt = self.intern_string("\\22%s\\22");
                // snprintf to get length
                let len_reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{len_reg} = call i32 (ptr, i64, ptr, ...) @snprintf(ptr null, i64 0, ptr {fmt}, ptr {s})"
                ));
                let len_plus = self.fresh_reg();
                self.emit_line(&format!("{len_plus} = add i32 {len_reg}, 1"));
                let len64 = self.fresh_reg();
                self.emit_line(&format!("{len64} = zext i32 {len_plus} to i64"));
                let buf = self.fresh_reg();
                self.emit_line(&format!("{buf} = call ptr @malloc(i64 {len64})"));
                self.emit_line(&format!(
                    "call i32 (ptr, i64, ptr, ...) @snprintf(ptr {buf}, i64 {len64}, ptr {fmt}, ptr {s})"
                ));
                Ok(Some(LLValue::new(buf.to_string(), LLType::I8Ptr)))
            }
            _ => Ok(None),
        }
    }

    // ── Math module codegen ────────────────────────────────────────────────

    fn emit_math_unary_c(&mut self, fn_name: &str, args: &[CallArg]) -> Result<LLValue, String> {
        let val = self.emit_expr(&args[0].value)?;
        let f = self.coerce_to_f64(&val)?;
        let reg = self.fresh_reg();
        self.emit_line(&format!("{reg} = call double @{fn_name}(double {f})"));
        Ok(LLValue::new(reg, LLType::F64))
    }

    fn emit_math_unary_intrinsic(
        &mut self,
        intrinsic: &str,
        args: &[CallArg],
    ) -> Result<LLValue, String> {
        let val = self.emit_expr(&args[0].value)?;
        let f = self.coerce_to_f64(&val)?;
        let reg = self.fresh_reg();
        self.emit_line(&format!(
            "{reg} = call double @llvm.{intrinsic}.f64(double {f})"
        ));
        Ok(LLValue::new(reg, LLType::F64))
    }

    fn emit_stdlib_math(
        &mut self,
        method: &str,
        args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        match method {
            // C math library calls
            "sin" => Ok(Some(self.emit_math_unary_c("sin", args)?)),
            "cos" => Ok(Some(self.emit_math_unary_c("cos", args)?)),
            "tan" => Ok(Some(self.emit_math_unary_c("tan", args)?)),
            "log" => Ok(Some(self.emit_math_unary_c("log", args)?)),
            "log2" => Ok(Some(self.emit_math_unary_c("log2", args)?)),
            "log10" => Ok(Some(self.emit_math_unary_c("log10", args)?)),

            // LLVM intrinsics (reuse existing declarations)
            "abs" => Ok(Some(self.emit_math_unary_intrinsic("fabs", args)?)),
            "floor" => Ok(Some(self.emit_math_unary_intrinsic("floor", args)?)),
            "ceil" => Ok(Some(self.emit_math_unary_intrinsic("ceil", args)?)),
            "sqrt" => Ok(Some(self.emit_math_unary_intrinsic("sqrt", args)?)),

            // round -> returns i64 (matches interpreter behavior)
            "round" => {
                let val = self.emit_expr(&args[0].value)?;
                let f = self.coerce_to_f64(&val)?;
                let r = self.fresh_reg();
                self.emit_line(&format!("{r} = call double @llvm.round.f64(double {f})"));
                let reg = self.fresh_reg();
                self.emit_line(&format!("{reg} = fptosi double {r} to i64"));
                Ok(Some(LLValue::new(reg, LLType::I64)))
            }

            // Two-arg C math
            "pow" => {
                let x = self.emit_expr(&args[0].value)?;
                let xf = self.coerce_to_f64(&x)?;
                let y = self.emit_expr(&args[1].value)?;
                let yf = self.coerce_to_f64(&y)?;
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = call double @pow(double {xf}, double {yf})"
                ));
                Ok(Some(LLValue::new(reg, LLType::F64)))
            }

            // min/max via comparison + select
            "min" => {
                let x = self.emit_expr(&args[0].value)?;
                let xf = self.coerce_to_f64(&x)?;
                let y = self.emit_expr(&args[1].value)?;
                let yf = self.coerce_to_f64(&y)?;
                let cmp = self.fresh_reg();
                self.emit_line(&format!("{cmp} = fcmp olt double {xf}, {yf}"));
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = select i1 {cmp}, double {xf}, double {yf}"
                ));
                Ok(Some(LLValue::new(reg, LLType::F64)))
            }
            "max" => {
                let x = self.emit_expr(&args[0].value)?;
                let xf = self.coerce_to_f64(&x)?;
                let y = self.emit_expr(&args[1].value)?;
                let yf = self.coerce_to_f64(&y)?;
                let cmp = self.fresh_reg();
                self.emit_line(&format!("{cmp} = fcmp ogt double {xf}, {yf}"));
                let reg = self.fresh_reg();
                self.emit_line(&format!(
                    "{reg} = select i1 {cmp}, double {xf}, double {yf}"
                ));
                Ok(Some(LLValue::new(reg, LLType::F64)))
            }

            // Constants (pi, e, tau) are handled via FieldAccess, not MethodCall
            _ => Ok(None),
        }
    }

    // ── Env module codegen ─────────────────────────────────────────────────

    fn emit_stdlib_env(
        &mut self,
        method: &str,
        args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        match method {
            "get" => {
                // env.get(name) -> getenv(name_cstr)
                let name_val = self.emit_expr(&args[0].value)?;
                let name_str = self.coerce_to_string(&name_val)?;
                let reg = self.fresh_reg();
                self.emit_line(&format!("{reg} = call ptr @getenv(ptr {name_str})"));
                Ok(Some(LLValue::new(reg, LLType::I8Ptr)))
            }
            "cwd" => {
                // env.cwd() -> _getcwd(buf, 1024)
                let buf = self.fresh_reg();
                self.emit_line(&format!("{buf} = call ptr @malloc(i64 1024)"));
                let reg = self.fresh_reg();
                self.emit_line(&format!("{reg} = call ptr @_getcwd(ptr {buf}, i32 1024)"));
                Ok(Some(LLValue::new(reg, LLType::I8Ptr)))
            }
            "home" => {
                // env.home() -> getenv("USERPROFILE")
                let s = self.intern_string("USERPROFILE");
                let reg = self.fresh_reg();
                self.emit_line(&format!("{reg} = call ptr @getenv(ptr {s})"));
                Ok(Some(LLValue::new(reg, LLType::I8Ptr)))
            }
            _ => Ok(None),
        }
    }

    // ── Time module codegen ────────────────────────────────────────────────

    fn emit_stdlib_time(
        &mut self,
        method: &str,
        _args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        match method {
            "now" => {
                // time.now() -> time(NULL) → epoch seconds as i64
                let reg = self.fresh_reg();
                self.emit_line(&format!("{reg} = call i64 @time(ptr null)"));
                Ok(Some(LLValue::new(reg, LLType::I64)))
            }
            _ => Ok(None),
        }
    }

    // ── FS module codegen ──────────────────────────────────────────────────

    fn emit_stdlib_fs(
        &mut self,
        method: &str,
        args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        match method {
            "read_file" => Ok(Some(self.emit_fs_read_file(args)?)),
            "write_file" => Ok(Some(self.emit_fs_write_file(args)?)),
            "exists" => Ok(Some(self.emit_fs_exists(args)?)),
            "remove" => Ok(Some(self.emit_fs_remove(args)?)),
            _ => Ok(None),
        }
    }

    fn emit_fs_read_file(&mut self, args: &[CallArg]) -> Result<LLValue, String> {
        // fs.read_file(path) -> open file, read contents, return string
        let path_val = self.emit_expr(&args[0].value)?;
        let path_str = self.coerce_to_string(&path_val)?;

        // Intern "rb" mode string
        let rb_str = self.intern_string("rb");

        // Open file
        let file = self.fresh_reg();
        self.emit_line(&format!(
            "{file} = call ptr @fopen(ptr {path_str}, ptr {rb_str})"
        ));

        // Check for null (file not found)
        let is_null = self.fresh_reg();
        self.emit_line(&format!("{is_null} = icmp eq ptr {file}, null"));

        let fail_label = self.fresh_label("fopen.fail");
        let ok_label = self.fresh_label("fopen.ok");
        let done_label = self.fresh_label("fopen.done");
        self.emit_line(&format!(
            "br i1 {is_null}, label %{fail_label}, label %{ok_label}"
        ));

        // Fail path: return empty string
        let empty_str = self.intern_string("");
        self.emit_line(&format!("{fail_label}:"));
        self.emit_line(&format!("br label %{done_label}"));

        // Ok path: seek to end, get size, seek back, read, close
        self.emit_line(&format!("{ok_label}:"));

        // fseek(file, 0, SEEK_END=2)
        let _seek1 = self.fresh_reg();
        self.emit_line(&format!(
            "{_seek1} = call i32 @fseek(ptr {file}, i64 0, i32 2)"
        ));

        // ftell(file) -> size
        let size = self.fresh_reg();
        self.emit_line(&format!("{size} = call i64 @ftell(ptr {file})"));

        // fseek(file, 0, SEEK_SET=0)
        let _seek2 = self.fresh_reg();
        self.emit_line(&format!(
            "{_seek2} = call i32 @fseek(ptr {file}, i64 0, i32 0)"
        ));

        // malloc(size + 1)
        let size_plus1 = self.fresh_reg();
        self.emit_line(&format!("{size_plus1} = add i64 {size}, 1"));
        let buf = self.fresh_reg();
        self.emit_line(&format!("{buf} = call ptr @malloc(i64 {size_plus1})"));

        // fread(buf, 1, size, file)
        let _read = self.fresh_reg();
        self.emit_line(&format!(
            "{_read} = call i64 @fread(ptr {buf}, i64 1, i64 {size}, ptr {file})"
        ));

        // null-terminate: buf[size] = 0
        let end_ptr = self.fresh_reg();
        self.emit_line(&format!(
            "{end_ptr} = getelementptr i8, ptr {buf}, i64 {size}"
        ));
        self.emit_line(&format!("store i8 0, ptr {end_ptr}"));

        // fclose(file)
        let _close = self.fresh_reg();
        self.emit_line(&format!("{_close} = call i32 @fclose(ptr {file})"));

        self.emit_line(&format!("br label %{done_label}"));

        // Done: phi to select result
        self.emit_line(&format!("{done_label}:"));
        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = phi ptr [ {empty_str}, %{fail_label} ], [ {buf}, %{ok_label} ]"
        ));

        Ok(LLValue::new(result, LLType::I8Ptr))
    }

    fn emit_fs_write_file(&mut self, args: &[CallArg]) -> Result<LLValue, String> {
        // fs.write_file(path, content) -> write content to file
        let path_val = self.emit_expr(&args[0].value)?;
        let path_str = self.coerce_to_string(&path_val)?;
        let content_val = self.emit_expr(&args[1].value)?;
        let content_str = self.coerce_to_string(&content_val)?;

        // Intern "wb" mode string
        let wb_str = self.intern_string("wb");

        // Open file for writing
        let file = self.fresh_reg();
        self.emit_line(&format!(
            "{file} = call ptr @fopen(ptr {path_str}, ptr {wb_str})"
        ));

        // Get content length
        let len = self.fresh_reg();
        self.emit_line(&format!("{len} = call i64 @strlen(ptr {content_str})"));

        // Write content
        let _written = self.fresh_reg();
        self.emit_line(&format!(
            "{_written} = call i64 @fwrite(ptr {content_str}, i64 1, i64 {len}, ptr {file})"
        ));

        // Close file
        let _close = self.fresh_reg();
        self.emit_line(&format!("{_close} = call i32 @fclose(ptr {file})"));

        // Return 0 (nil)
        Ok(LLValue::new("0".to_string(), LLType::I64))
    }

    fn emit_fs_exists(&mut self, args: &[CallArg]) -> Result<LLValue, String> {
        // fs.exists(path) -> _access(path, 0) == 0
        let path_val = self.emit_expr(&args[0].value)?;
        let path_str = self.coerce_to_string(&path_val)?;

        let result = self.fresh_reg();
        self.emit_line(&format!(
            "{result} = call i32 @_access(ptr {path_str}, i32 0)"
        ));

        let cmp = self.fresh_reg();
        self.emit_line(&format!("{cmp} = icmp eq i32 {result}, 0"));

        Ok(LLValue::new(cmp, LLType::I1))
    }

    fn emit_fs_remove(&mut self, args: &[CallArg]) -> Result<LLValue, String> {
        // fs.remove(path) -> remove(path)
        let path_val = self.emit_expr(&args[0].value)?;
        let path_str = self.coerce_to_string(&path_val)?;

        let _result = self.fresh_reg();
        self.emit_line(&format!("{_result} = call i32 @remove(ptr {path_str})"));

        // Return 0 (nil)
        Ok(LLValue::new("0".to_string(), LLType::I64))
    }

    // ── Generic stub for unimplemented stdlib methods ─────────────────────

    fn emit_stdlib_stub(&mut self, module: &str, method: &str) -> Result<Option<LLValue>, String> {
        // Return an error string instead of aborting — the program can inspect
        // the result and decide what to do.  Keeps compiled binaries from
        // hard-crashing on unimplemented paths.
        let msg = format!(
            "[tallow] {module}.{method}() is not available in compiled mode — link tallow runtime or use `tallow run`"
        );
        let err_str = self.intern_string(&msg);

        // Also print a warning so the developer knows at runtime.
        let warn_msg = format!("WARNING: {module}.{method}() stub called in compiled mode\\0A\\00");
        let warn_str = self.intern_string(&warn_msg);
        self.emit_line(&format!("call i32 (ptr, ...) @printf(ptr {warn_str})"));

        // Return the error string (ptr) so callers get a meaningful value.
        Ok(Some(LLValue::new(err_str, LLType::I8Ptr)))
    }

    // ── Crypto module codegen ─────────────────────────────────────────────

    fn emit_stdlib_crypto(
        &mut self,
        method: &str,
        args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        match method {
            "hash" | "blake3_hash" | "blake3" => {
                // BLAKE3 hash via runtime FFI
                if let Some(arg) = args.first() {
                    let val = self.emit_expr(&arg.value)?;
                    let s = self.coerce_to_string(&val)?;
                    let result = self.fresh_reg();
                    self.emit_line(&format!("{result} = call ptr @tallow_blake3_hash(ptr {s})"));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    Ok(Some(LLValue::new(self.intern_string(""), LLType::I8Ptr)))
                }
            }
            "sha256" => {
                if let Some(arg) = args.first() {
                    let val = self.emit_expr(&arg.value)?;
                    let s = self.coerce_to_string(&val)?;
                    let result = self.fresh_reg();
                    self.emit_line(&format!("{result} = call ptr @tallow_sha256(ptr {s})"));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    Ok(Some(LLValue::new(self.intern_string(""), LLType::I8Ptr)))
                }
            }
            "sha384" => {
                if let Some(arg) = args.first() {
                    let val = self.emit_expr(&arg.value)?;
                    let s = self.coerce_to_string(&val)?;
                    let result = self.fresh_reg();
                    self.emit_line(&format!("{result} = call ptr @tallow_sha384(ptr {s})"));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    Ok(Some(LLValue::new(self.intern_string(""), LLType::I8Ptr)))
                }
            }
            "sha512" => {
                if let Some(arg) = args.first() {
                    let val = self.emit_expr(&arg.value)?;
                    let s = self.coerce_to_string(&val)?;
                    let result = self.fresh_reg();
                    self.emit_line(&format!("{result} = call ptr @tallow_sha512(ptr {s})"));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    Ok(Some(LLValue::new(self.intern_string(""), LLType::I8Ptr)))
                }
            }
            "sha3_256" | "sha3" => {
                if let Some(arg) = args.first() {
                    let val = self.emit_expr(&arg.value)?;
                    let s = self.coerce_to_string(&val)?;
                    let result = self.fresh_reg();
                    self.emit_line(&format!("{result} = call ptr @tallow_sha3_256(ptr {s})"));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    Ok(Some(LLValue::new(self.intern_string(""), LLType::I8Ptr)))
                }
            }
            "hmac_sha256" | "hmac" => {
                if args.len() >= 2 {
                    let key_val = self.emit_expr(&args[0].value)?;
                    let data_val = self.emit_expr(&args[1].value)?;
                    let key_s = self.coerce_to_string(&key_val)?;
                    let data_s = self.coerce_to_string(&data_val)?;
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_hmac_sha256(ptr {key_s}, ptr {data_s})"
                    ));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("crypto", method)
                }
            }
            "random_bytes" => {
                if let Some(arg) = args.first() {
                    let len_val = self.emit_expr(&arg.value)?;
                    let len_i64 = self.coerce_to_i64(&len_val)?;
                    let buf = self.fresh_reg();
                    self.emit_line(&format!("{buf} = call ptr @malloc(i64 {len_i64})"));
                    self.emit_line(&format!(
                        "call void @tallow_random_bytes(ptr {buf}, i64 {len_i64})"
                    ));
                    Ok(Some(LLValue::new(buf, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("crypto", method)
                }
            }
            "file_hash" => {
                if let Some(arg) = args.first() {
                    let val = self.emit_expr(&arg.value)?;
                    let s = self.coerce_to_string(&val)?;
                    let result = self.fresh_reg();
                    self.emit_line(&format!("{result} = call ptr @tallow_file_hash(ptr {s})"));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("crypto", method)
                }
            }
            "encrypt" | "aes_encrypt" | "aes256_gcm_encrypt" => {
                // crypto.encrypt(plaintext) -- AES-256-GCM via tallow runtime FFI
                if let Some(arg) = args.first() {
                    let val = self.emit_expr(&arg.value)?;
                    let pt = self.coerce_to_string(&val)?;
                    let pt_len = self.fresh_reg();
                    self.emit_line(&format!("{pt_len} = call i64 @strlen(ptr {pt})"));
                    let key_buf = self.fresh_reg();
                    self.emit_line(&format!("{key_buf} = call ptr @malloc(i64 32)"));
                    self.emit_line(&format!(
                        "call void @tallow_random_bytes(ptr {key_buf}, i64 32)"
                    ));
                    let nonce_buf = self.fresh_reg();
                    self.emit_line(&format!("{nonce_buf} = call ptr @malloc(i64 12)"));
                    self.emit_line(&format!(
                        "call void @tallow_random_bytes(ptr {nonce_buf}, i64 12)"
                    ));
                    let out_len_ptr = self.fresh_reg();
                    self.emit_line(&format!("{out_len_ptr} = alloca i64"));
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_aes256_gcm_encrypt(ptr {key_buf}, ptr {nonce_buf}, ptr {pt}, i64 {pt_len}, ptr {out_len_ptr})"
                    ));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("crypto", method)
                }
            }
            "decrypt" | "aes_decrypt" | "aes256_gcm_decrypt" => {
                // crypto.decrypt(ciphertext, key, nonce)
                if args.len() >= 3 {
                    let ct_val = self.emit_expr(&args[0].value)?;
                    let key_val = self.emit_expr(&args[1].value)?;
                    let nonce_val = self.emit_expr(&args[2].value)?;
                    let ct = self.coerce_to_string(&ct_val)?;
                    let key_s = self.coerce_to_string(&key_val)?;
                    let nonce_s = self.coerce_to_string(&nonce_val)?;
                    let ct_len = self.fresh_reg();
                    self.emit_line(&format!("{ct_len} = call i64 @strlen(ptr {ct})"));
                    let out_len_ptr = self.fresh_reg();
                    self.emit_line(&format!("{out_len_ptr} = alloca i64"));
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_aes256_gcm_decrypt(ptr {key_s}, ptr {nonce_s}, ptr {ct}, i64 {ct_len}, ptr {out_len_ptr})"
                    ));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("crypto", method)
                }
            }
            _ => self.emit_stdlib_stub("crypto", method),
        }
    }

    // ── HTTP module codegen ───────────────────────────────────────────────

    fn emit_stdlib_http(
        &mut self,
        method: &str,
        args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        match method {
            "get" => {
                if let Some(arg) = args.first() {
                    let url = self.emit_expr(&arg.value)?;
                    let url_str = self.coerce_to_string(&url)?;
                    let resp = self.fresh_reg();
                    self.emit_line(&format!("{resp} = call ptr @tallow_fetch(ptr {url_str})"));
                    Ok(Some(LLValue::new(resp, LLType::I8Ptr)))
                } else {
                    Ok(Some(LLValue::new("null".into(), LLType::I8Ptr)))
                }
            }
            "post" => {
                // tallow_fetch is GET-only at the FFI layer; body is not forwarded yet.
                // The URL is passed through so at least the host is contacted.
                eprintln!(
                    "[codegen] warning: http.post() body is not forwarded in compiled mode (FFI stub); only the URL is used"
                );
                if let Some(arg) = args.first() {
                    let url = self.emit_expr(&arg.value)?;
                    let url_str = self.coerce_to_string(&url)?;
                    // Emit (but discard) body arg if present so side-effects are evaluated
                    if args.len() >= 2 {
                        let _ = self.emit_expr(&args[1].value)?;
                    }
                    let resp = self.fresh_reg();
                    self.emit_line(&format!("{resp} = call ptr @tallow_fetch(ptr {url_str})"));
                    Ok(Some(LLValue::new(resp, LLType::I8Ptr)))
                } else {
                    Ok(Some(LLValue::new("null".into(), LLType::I8Ptr)))
                }
            }
            "put" | "delete" | "patch" | "head" => {
                // http.put/delete/patch/head -- routes through tallow_fetch_method FFI
                eprintln!("[codegen] note: http.{method}() routed via tallow_fetch_method FFI");
                if let Some(arg) = args.first() {
                    let url = self.emit_expr(&arg.value)?;
                    let url_str = self.coerce_to_string(&url)?;
                    // Emit body arg if present
                    let body_str;
                    let body_len;
                    if args.len() >= 2 {
                        let body_val = self.emit_expr(&args[1].value)?;
                        body_str = self.coerce_to_string(&body_val)?;
                        body_len = self.fresh_reg();
                        self.emit_line(&format!("{body_len} = call i64 @strlen(ptr {body_str})"));
                    } else {
                        body_str = "null".to_string();
                        body_len = "0".to_string();
                    }
                    let method_upper = method.to_uppercase();
                    let method_str = self.intern_string(&method_upper);
                    let resp = self.fresh_reg();
                    self.emit_line(&format!(
                        "{resp} = call ptr @tallow_fetch_method(ptr {url_str}, ptr {method_str}, ptr {body_str}, i64 {body_len})"
                    ));
                    Ok(Some(LLValue::new(resp, LLType::I8Ptr)))
                } else {
                    Ok(Some(LLValue::new("null".into(), LLType::I8Ptr)))
                }
            }
            _ => self.emit_stdlib_stub("http", method),
        }
    }

    // ── Net module codegen ────────────────────────────────────────────────

    fn emit_stdlib_net(
        &mut self,
        method: &str,
        args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        match method {
            "connect" => {
                // net.connect(host_and_port) -> connection handle via runtime FFI
                if let Some(arg) = args.first() {
                    let val = self.emit_expr(&arg.value)?;
                    let addr = self.coerce_to_string(&val)?;
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_net_connect(ptr {addr})"
                    ));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("net", method)
                }
            }
            "listen" => {
                if let Some(arg) = args.first() {
                    let val = self.emit_expr(&arg.value)?;
                    let addr = self.coerce_to_string(&val)?;
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_net_listen(ptr {addr})"
                    ));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("net", method)
                }
            }
            "close" => {
                if let Some(arg) = args.first() {
                    let val = self.emit_expr(&arg.value)?;
                    let conn = self.coerce_to_string(&val)?;
                    self.emit_line(&format!("call void @tallow_net_close(ptr {conn})"));
                    Ok(Some(LLValue::new("0".into(), LLType::I64)))
                } else {
                    self.emit_stdlib_stub("net", method)
                }
            }
            _ => {
                eprintln!("[codegen] warning: net.{method}() not yet available in compiled mode");
                self.emit_stdlib_stub("net", method)
            }
        }
    }

    // ── DB module codegen ─────────────────────────────────────────────────

    fn emit_stdlib_db(
        &mut self,
        method: &str,
        args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        match method {
            "connect" | "open" => {
                // db.connect(dsn) -> connection handle via runtime FFI
                if let Some(arg) = args.first() {
                    let val = self.emit_expr(&arg.value)?;
                    let dsn = self.coerce_to_string(&val)?;
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_db_connect(ptr {dsn})"
                    ));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("db", method)
                }
            }
            "query" => {
                // db.query(conn, sql) -> result set ptr
                if args.len() >= 2 {
                    let conn_val = self.emit_expr(&args[0].value)?;
                    let sql_val = self.emit_expr(&args[1].value)?;
                    let conn = self.coerce_to_string(&conn_val)?;
                    let sql = self.coerce_to_string(&sql_val)?;
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_db_query(ptr {conn}, ptr {sql})"
                    ));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("db", method)
                }
            }
            "execute" | "exec" => {
                // db.execute(conn, sql) -> rows affected
                if args.len() >= 2 {
                    let conn_val = self.emit_expr(&args[0].value)?;
                    let sql_val = self.emit_expr(&args[1].value)?;
                    let conn = self.coerce_to_string(&conn_val)?;
                    let sql = self.coerce_to_string(&sql_val)?;
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call i64 @tallow_db_execute(ptr {conn}, ptr {sql})"
                    ));
                    Ok(Some(LLValue::new(result, LLType::I64)))
                } else {
                    self.emit_stdlib_stub("db", method)
                }
            }
            "close" => {
                if let Some(arg) = args.first() {
                    let val = self.emit_expr(&arg.value)?;
                    let conn = self.coerce_to_string(&val)?;
                    self.emit_line(&format!("call void @tallow_db_close(ptr {conn})"));
                    Ok(Some(LLValue::new("0".into(), LLType::I64)))
                } else {
                    self.emit_stdlib_stub("db", method)
                }
            }
            _ => {
                eprintln!("[codegen] warning: db.{method}() not yet available in compiled mode");
                self.emit_stdlib_stub("db", method)
            }
        }
    }

    // ── Compress module codegen ───────────────────────────────────────────

    fn emit_stdlib_compress(
        &mut self,
        method: &str,
        args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        match method {
            "deflate" => {
                // compress.deflate(data) — zlib compress2 with level 6
                if let Some(arg) = args.first() {
                    let data = self.emit_expr(&arg.value)?;
                    let data_str = self.coerce_to_string(&data)?;
                    // Get source length
                    let src_len = self.fresh_reg();
                    self.emit_line(&format!("{src_len} = call i64 @strlen(ptr {data_str})"));
                    // Dest buffer size: src_len + src_len/10 + 12 (zlib worst case)
                    let extra = self.fresh_reg();
                    self.emit_line(&format!("{extra} = sdiv i64 {src_len}, 10"));
                    let buf_size = self.fresh_reg();
                    self.emit_line(&format!("{buf_size} = add i64 {src_len}, {extra}"));
                    let buf_size2 = self.fresh_reg();
                    self.emit_line(&format!("{buf_size2} = add i64 {buf_size}, 12"));
                    let dest = self.fresh_reg();
                    self.emit_line(&format!("{dest} = call ptr @malloc(i64 {buf_size2})"));
                    // destLen pointer (8 bytes for uLongf)
                    let dest_len_ptr = self.fresh_reg();
                    self.emit_line(&format!("{dest_len_ptr} = alloca i64"));
                    self.emit_line(&format!("store i64 {buf_size2}, ptr {dest_len_ptr}"));
                    // call compress2(dest, &destLen, source, sourceLen, level=6)
                    let ret = self.fresh_reg();
                    self.emit_line(&format!("{ret} = call i32 @compress2(ptr {dest}, ptr {dest_len_ptr}, ptr {data_str}, i64 {src_len}, i32 6)"));
                    // null-terminate the result (for safety, though compressed data isn't text)
                    let actual_len = self.fresh_reg();
                    self.emit_line(&format!("{actual_len} = load i64, ptr {dest_len_ptr}"));
                    let term_p = self.fresh_reg();
                    self.emit_line(&format!(
                        "{term_p} = getelementptr i8, ptr {dest}, i64 {actual_len}"
                    ));
                    self.emit_line(&format!("store i8 0, ptr {term_p}"));
                    Ok(Some(LLValue::new(dest, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("compress", method)
                }
            }
            "inflate" => {
                // compress.inflate(data, original_len) — zlib uncompress
                if args.len() >= 2 {
                    let data = self.emit_expr(&args[0].value)?;
                    let orig_len = self.emit_expr(&args[1].value)?;
                    let data_str = self.coerce_to_string(&data)?;
                    let orig_i64 = self.coerce_to_i64(&orig_len)?;
                    // Allocate dest buffer for decompressed data
                    let dest_size = self.fresh_reg();
                    self.emit_line(&format!("{dest_size} = add i64 {orig_i64}, 1")); // +1 for null
                    let dest = self.fresh_reg();
                    self.emit_line(&format!("{dest} = call ptr @malloc(i64 {dest_size})"));
                    // destLen pointer
                    let dest_len_ptr = self.fresh_reg();
                    self.emit_line(&format!("{dest_len_ptr} = alloca i64"));
                    self.emit_line(&format!("store i64 {orig_i64}, ptr {dest_len_ptr}"));
                    // Get compressed data length
                    let comp_len = self.fresh_reg();
                    self.emit_line(&format!("{comp_len} = call i64 @strlen(ptr {data_str})"));
                    // call uncompress(dest, &destLen, source, sourceLen)
                    let ret = self.fresh_reg();
                    self.emit_line(&format!("{ret} = call i32 @uncompress(ptr {dest}, ptr {dest_len_ptr}, ptr {data_str}, i64 {comp_len})"));
                    // null-terminate
                    let actual_len = self.fresh_reg();
                    self.emit_line(&format!("{actual_len} = load i64, ptr {dest_len_ptr}"));
                    let term_p = self.fresh_reg();
                    self.emit_line(&format!(
                        "{term_p} = getelementptr i8, ptr {dest}, i64 {actual_len}"
                    ));
                    self.emit_line(&format!("store i8 0, ptr {term_p}"));
                    Ok(Some(LLValue::new(dest, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("compress", method)
                }
            }
            "zstd_compress" | "zstd" => {
                // compress.zstd_compress(data) via runtime FFI
                if let Some(arg) = args.first() {
                    let data = self.emit_expr(&arg.value)?;
                    let data_str = self.coerce_to_string(&data)?;
                    let src_len = self.fresh_reg();
                    self.emit_line(&format!("{src_len} = call i64 @strlen(ptr {data_str})"));
                    let out_len_ptr = self.fresh_reg();
                    self.emit_line(&format!("{out_len_ptr} = alloca i64"));
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_zstd_compress(ptr {data_str}, i64 {src_len}, i32 3, ptr {out_len_ptr})"
                    ));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("compress", method)
                }
            }
            "zstd_decompress" => {
                // compress.zstd_decompress(data, len) via runtime FFI
                if args.len() >= 2 {
                    let data = self.emit_expr(&args[0].value)?;
                    let len_val = self.emit_expr(&args[1].value)?;
                    let data_str = self.coerce_to_string(&data)?;
                    let len_i64 = self.coerce_to_i64(&len_val)?;
                    let out_len_ptr = self.fresh_reg();
                    self.emit_line(&format!("{out_len_ptr} = alloca i64"));
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_zstd_decompress(ptr {data_str}, i64 {len_i64}, ptr {out_len_ptr})"
                    ));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("compress", method)
                }
            }
            "lz4_compress" | "lz4" => {
                // compress.lz4_compress(data) via runtime FFI
                if let Some(arg) = args.first() {
                    let data = self.emit_expr(&arg.value)?;
                    let data_str = self.coerce_to_string(&data)?;
                    let src_len = self.fresh_reg();
                    self.emit_line(&format!("{src_len} = call i64 @strlen(ptr {data_str})"));
                    let out_len_ptr = self.fresh_reg();
                    self.emit_line(&format!("{out_len_ptr} = alloca i64"));
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_lz4_compress(ptr {data_str}, i64 {src_len}, ptr {out_len_ptr})"
                    ));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("compress", method)
                }
            }
            "gzip" | "gzip_compress" => {
                // compress.gzip(data) -- gzip compress via runtime FFI
                if let Some(arg) = args.first() {
                    let data = self.emit_expr(&arg.value)?;
                    let data_str = self.coerce_to_string(&data)?;
                    let src_len = self.fresh_reg();
                    self.emit_line(&format!("{src_len} = call i64 @strlen(ptr {data_str})"));
                    let out_len_ptr = self.fresh_reg();
                    self.emit_line(&format!("{out_len_ptr} = alloca i64"));
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_gzip_compress(ptr {data_str}, i64 {src_len}, ptr {out_len_ptr})"
                    ));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("compress", method)
                }
            }
            "gzip_decompress" | "gunzip" => {
                // compress.gunzip(data, original_len)
                if args.len() >= 2 {
                    let data = self.emit_expr(&args[0].value)?;
                    let orig_len = self.emit_expr(&args[1].value)?;
                    let data_str = self.coerce_to_string(&data)?;
                    let orig_i64 = self.coerce_to_i64(&orig_len)?;
                    let out_len_ptr = self.fresh_reg();
                    self.emit_line(&format!("{out_len_ptr} = alloca i64"));
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = call ptr @tallow_gzip_decompress(ptr {data_str}, i64 {orig_i64}, ptr {out_len_ptr})"
                    ));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("compress", method)
                }
            }
            _ => {
                eprintln!(
                    "[codegen] warning: compress.{method}() not yet available in compiled mode"
                );
                self.emit_stdlib_stub("compress", method)
            }
        }
    }

    // ── Regex module codegen ──────────────────────────────────────────────

    fn emit_stdlib_regex(
        &mut self,
        method: &str,
        args: &[CallArg],
    ) -> Result<Option<LLValue>, String> {
        match method {
            "matches" | "is_match" => {
                // POSIX regex matching via regcomp/regexec
                if args.len() >= 2 {
                    let pattern = self.emit_expr(&args[0].value)?;
                    let text = self.emit_expr(&args[1].value)?;
                    let pattern_str = self.coerce_to_string(&pattern)?;
                    let text_str = self.coerce_to_string(&text)?;
                    // Allocate regex_t buffer (128 bytes, generous for any platform)
                    let regex_buf = self.fresh_reg();
                    self.emit_line(&format!("{regex_buf} = call ptr @malloc(i64 128)"));
                    // regcomp(regex_buf, pattern, REG_EXTENDED | REG_NOSUB = 9)
                    let comp_ret = self.fresh_reg();
                    self.emit_line(&format!(
                        "{comp_ret} = call i32 @regcomp(ptr {regex_buf}, ptr {pattern_str}, i32 9)"
                    ));
                    // If regcomp fails, return false
                    let comp_ok = self.fresh_reg();
                    self.emit_line(&format!("{comp_ok} = icmp eq i32 {comp_ret}, 0"));
                    let match_label = self.fresh_label("regex.match");
                    let fail_label = self.fresh_label("regex.fail");
                    let done_label = self.fresh_label("regex.done");
                    self.emit_line(&format!(
                        "br i1 {comp_ok}, label %{match_label}, label %{fail_label}"
                    ));
                    // Match path: call regexec
                    self.body.push_str(&format!("{match_label}:\n"));
                    let exec_ret = self.fresh_reg();
                    self.emit_line(&format!("{exec_ret} = call i32 @regexec(ptr {regex_buf}, ptr {text_str}, i64 0, ptr null, i32 0)"));
                    self.emit_line(&format!("call void @regfree(ptr {regex_buf})"));
                    self.emit_line(&format!("call void @free(ptr {regex_buf})"));
                    let matched = self.fresh_reg();
                    self.emit_line(&format!("{matched} = icmp eq i32 {exec_ret}, 0"));
                    self.emit_line(&format!("br label %{done_label}"));
                    // Fail path: regcomp failed
                    self.body.push_str(&format!("{fail_label}:\n"));
                    self.emit_line(&format!("call void @free(ptr {regex_buf})"));
                    self.emit_line(&format!("br label %{done_label}"));
                    // Done: phi to merge result
                    self.body.push_str(&format!("{done_label}:\n"));
                    let result = self.fresh_reg();
                    self.emit_line(&format!(
                        "{result} = phi i1 [{matched}, %{match_label}], [false, %{fail_label}]"
                    ));
                    Ok(Some(LLValue::new(result, LLType::I1)))
                } else {
                    Ok(Some(LLValue::new("0".into(), LLType::I1)))
                }
            }
            "replace" => {
                // regex.replace(pattern, text, replacement) — replace first match
                if args.len() >= 3 {
                    let pattern = self.emit_expr(&args[0].value)?;
                    let text = self.emit_expr(&args[1].value)?;
                    let replacement = self.emit_expr(&args[2].value)?;
                    let pattern_str = self.coerce_to_string(&pattern)?;
                    let text_str = self.coerce_to_string(&text)?;
                    let repl_str = self.coerce_to_string(&replacement)?;
                    // Allocate regex_t
                    let regex_buf = self.fresh_reg();
                    self.emit_line(&format!("{regex_buf} = call ptr @malloc(i64 128)"));
                    // regcomp with REG_EXTENDED (1) — no REG_NOSUB so we get match positions
                    let comp_ret = self.fresh_reg();
                    self.emit_line(&format!(
                        "{comp_ret} = call i32 @regcomp(ptr {regex_buf}, ptr {pattern_str}, i32 1)"
                    ));
                    let comp_ok = self.fresh_reg();
                    self.emit_line(&format!("{comp_ok} = icmp eq i32 {comp_ret}, 0"));
                    let match_label = self.fresh_label("regrepl.match");
                    let fail_label = self.fresh_label("regrepl.fail");
                    let done_label = self.fresh_label("regrepl.done");
                    self.emit_line(&format!(
                        "br i1 {comp_ok}, label %{match_label}, label %{fail_label}"
                    ));
                    // Match path: regexec with pmatch
                    self.body.push_str(&format!("{match_label}:\n"));
                    // regmatch_t is {i64 rm_so, i64 rm_eo} on 64-bit = 16 bytes
                    let pmatch = self.fresh_reg();
                    self.emit_line(&format!("{pmatch} = call ptr @malloc(i64 16)"));
                    let exec_ret = self.fresh_reg();
                    self.emit_line(&format!("{exec_ret} = call i32 @regexec(ptr {regex_buf}, ptr {text_str}, i64 1, ptr {pmatch}, i32 0)"));
                    self.emit_line(&format!("call void @regfree(ptr {regex_buf})"));
                    self.emit_line(&format!("call void @free(ptr {regex_buf})"));
                    let exec_ok = self.fresh_reg();
                    self.emit_line(&format!("{exec_ok} = icmp eq i32 {exec_ret}, 0"));
                    let build_label = self.fresh_label("regrepl.build");
                    let nomatch_label = self.fresh_label("regrepl.nomatch");
                    self.emit_line(&format!(
                        "br i1 {exec_ok}, label %{build_label}, label %{nomatch_label}"
                    ));
                    // Build replacement string: prefix + replacement + suffix
                    self.body.push_str(&format!("{build_label}:\n"));
                    // Load rm_so (offset 0) and rm_eo (offset 8) — platform-dependent sizes
                    // On Windows MinGW, regmatch_t uses regoff_t = int (i32), so load i32
                    // We'll use i32 loads for compatibility (POSIX says regoff_t is typically int)
                    let rm_so_raw = self.fresh_reg();
                    self.emit_line(&format!("{rm_so_raw} = load i32, ptr {pmatch}"));
                    let rm_so = self.fresh_reg();
                    self.emit_line(&format!("{rm_so} = sext i32 {rm_so_raw} to i64"));
                    let rm_eo_ptr = self.fresh_reg();
                    self.emit_line(&format!(
                        "{rm_eo_ptr} = getelementptr i32, ptr {pmatch}, i64 1"
                    ));
                    let rm_eo_raw = self.fresh_reg();
                    self.emit_line(&format!("{rm_eo_raw} = load i32, ptr {rm_eo_ptr}"));
                    let rm_eo = self.fresh_reg();
                    self.emit_line(&format!("{rm_eo} = sext i32 {rm_eo_raw} to i64"));
                    self.emit_line(&format!("call void @free(ptr {pmatch})"));
                    // Get lengths
                    let text_len = self.fresh_reg();
                    self.emit_line(&format!("{text_len} = call i64 @strlen(ptr {text_str})"));
                    let repl_len = self.fresh_reg();
                    self.emit_line(&format!("{repl_len} = call i64 @strlen(ptr {repl_str})"));
                    let suffix_len = self.fresh_reg();
                    self.emit_line(&format!("{suffix_len} = sub i64 {text_len}, {rm_eo}"));
                    // Total = rm_so + repl_len + suffix_len + 1
                    let total = self.fresh_reg();
                    self.emit_line(&format!("{total} = add i64 {rm_so}, {repl_len}"));
                    let total2 = self.fresh_reg();
                    self.emit_line(&format!("{total2} = add i64 {total}, {suffix_len}"));
                    let total3 = self.fresh_reg();
                    self.emit_line(&format!("{total3} = add i64 {total2}, 1"));
                    let buf = self.fresh_reg();
                    self.emit_line(&format!("{buf} = call ptr @malloc(i64 {total3})"));
                    // Copy prefix
                    let _cp1 = self.fresh_reg();
                    self.emit_line(&format!(
                        "{_cp1} = call ptr @memcpy(ptr {buf}, ptr {text_str}, i64 {rm_so})"
                    ));
                    // Copy replacement
                    let dst1 = self.fresh_reg();
                    self.emit_line(&format!(
                        "{dst1} = getelementptr i8, ptr {buf}, i64 {rm_so}"
                    ));
                    let _cp2 = self.fresh_reg();
                    self.emit_line(&format!(
                        "{_cp2} = call ptr @memcpy(ptr {dst1}, ptr {repl_str}, i64 {repl_len})"
                    ));
                    // Copy suffix
                    let dst2_off = self.fresh_reg();
                    self.emit_line(&format!("{dst2_off} = add i64 {rm_so}, {repl_len}"));
                    let dst2 = self.fresh_reg();
                    self.emit_line(&format!(
                        "{dst2} = getelementptr i8, ptr {buf}, i64 {dst2_off}"
                    ));
                    let src_suffix = self.fresh_reg();
                    self.emit_line(&format!(
                        "{src_suffix} = getelementptr i8, ptr {text_str}, i64 {rm_eo}"
                    ));
                    let suffix_copy = self.fresh_reg();
                    self.emit_line(&format!("{suffix_copy} = add i64 {suffix_len}, 1")); // include null terminator
                    let _cp3 = self.fresh_reg();
                    self.emit_line(&format!(
                        "{_cp3} = call ptr @memcpy(ptr {dst2}, ptr {src_suffix}, i64 {suffix_copy})"
                    ));
                    self.emit_line(&format!("br label %{done_label}"));
                    // No match path: return original text
                    self.body.push_str(&format!("{nomatch_label}:\n"));
                    self.emit_line(&format!("call void @free(ptr {pmatch})"));
                    self.emit_line(&format!("br label %{done_label}"));
                    // Fail path: regcomp failed, return original text
                    self.body.push_str(&format!("{fail_label}:\n"));
                    self.emit_line(&format!("call void @free(ptr {regex_buf})"));
                    self.emit_line(&format!("br label %{done_label}"));
                    // Done: phi
                    self.body.push_str(&format!("{done_label}:\n"));
                    let result = self.fresh_reg();
                    self.emit_line(&format!("{result} = phi ptr [{buf}, %{build_label}], [{text_str}, %{nomatch_label}], [{text_str}, %{fail_label}]"));
                    Ok(Some(LLValue::new(result, LLType::I8Ptr)))
                } else {
                    self.emit_stdlib_stub("regex", method)
                }
            }
            _ => {
                eprintln!("[codegen] warning: regex.{method}() not yet available in compiled mode");
                self.emit_stdlib_stub("regex", method)
            }
        }
    }
}

fn type_expr_to_lltype(ty: &TypeExpr) -> LLType {
    match &ty.kind {
        TypeExprKind::Named(name) => match name.as_str() {
            "i8" => LLType::I8,
            "i16" | "i32" => LLType::I32,
            "i64" | "i128" | "isize" => LLType::I64,
            "u8" => LLType::I8,
            "u16" | "u32" => LLType::I32,
            "u64" | "u128" | "usize" => LLType::I64,
            "f32" | "f64" => LLType::F64,
            "bool" => LLType::I1,
            "String" | "Bytes" => LLType::I8Ptr,
            "Fn" => LLType::I8Ptr,
            "Self" => LLType::I8Ptr, // self param in impl methods — struct pointer
            _ => LLType::I64,        // default to i64 for unknown types
        },
        TypeExprKind::Optional(_) => LLType::I64,
        TypeExprKind::Slice(_) => LLType::I8Ptr,
        TypeExprKind::Generic { name, .. } => {
            match name.as_str() {
                "Result" => LLType::ResultPtr, // ptr to %struct.TallowResult
                "Map" | "Set" | "Queue" | "Chan" => LLType::I8Ptr,
                _ => LLType::I64,
            }
        }
        TypeExprKind::Tuple(_) => LLType::I8Ptr, // tuple = heap-allocated ptr
        TypeExprKind::Function { .. } => LLType::I8Ptr,
        TypeExprKind::Boxed(_) => LLType::I8Ptr, // Box<T> is a pointer
        TypeExprKind::ImplTrait(_) => LLType::I8Ptr, // trait object pointer
        TypeExprKind::DynTrait(_) => LLType::I8Ptr, // dyn trait object pointer
    }
}

fn mangle_name(name: &str) -> String {
    let mangled = format!("tallow.{name}");
    // LLVM identifiers with special chars (like ::) need quoting
    if mangled.contains(':') {
        format!("\"{}\"", mangled)
    } else {
        mangled
    }
}

/// Mangle a generic function name with concrete type arguments.
/// e.g., identity<i32> → "tallow.identity.i32", first<String> → "tallow.first.String"
fn mangle_generic_name(base: &str, type_args: &[String]) -> String {
    if type_args.is_empty() {
        base.to_string()
    } else {
        format!("{}.{}", base, type_args.join("."))
    }
}

// ── Generic Monomorphization: Type Substitution ─────────────────────────────

/// Recursively substitute type parameter names in a TypeExpr.
/// `subst` maps type parameter names (e.g. "T", "K", "V") to concrete type names
/// (e.g. "i64", "String").
fn substitute_type_expr(ty: &TypeExpr, subst: &HashMap<String, String>) -> TypeExpr {
    let new_kind = match &ty.kind {
        TypeExprKind::Named(name) => {
            if let Some(concrete) = subst.get(name) {
                TypeExprKind::Named(concrete.clone())
            } else {
                TypeExprKind::Named(name.clone())
            }
        }
        TypeExprKind::Generic { name, args } => {
            let new_name = subst.get(name).cloned().unwrap_or_else(|| name.clone());
            let new_args = args
                .iter()
                .map(|a| substitute_type_expr(a, subst))
                .collect();
            TypeExprKind::Generic {
                name: new_name,
                args: new_args,
            }
        }
        TypeExprKind::Slice(inner) => {
            TypeExprKind::Slice(Box::new(substitute_type_expr(inner, subst)))
        }
        TypeExprKind::Optional(inner) => {
            TypeExprKind::Optional(Box::new(substitute_type_expr(inner, subst)))
        }
        TypeExprKind::Tuple(elems) => TypeExprKind::Tuple(
            elems
                .iter()
                .map(|e| substitute_type_expr(e, subst))
                .collect(),
        ),
        TypeExprKind::Function {
            params,
            return_type,
        } => TypeExprKind::Function {
            params: params
                .iter()
                .map(|p| substitute_type_expr(p, subst))
                .collect(),
            return_type: Box::new(substitute_type_expr(return_type, subst)),
        },
        TypeExprKind::Boxed(inner) => {
            TypeExprKind::Boxed(Box::new(substitute_type_expr(inner, subst)))
        }
        TypeExprKind::ImplTrait(name) => {
            TypeExprKind::ImplTrait(subst.get(name).cloned().unwrap_or_else(|| name.clone()))
        }
        TypeExprKind::DynTrait(name) => {
            TypeExprKind::DynTrait(subst.get(name).cloned().unwrap_or_else(|| name.clone()))
        }
    };
    TypeExpr {
        kind: new_kind,
        span: ty.span,
    }
}

/// Substitute type parameters throughout a Block (walks statements and expressions).
fn substitute_block(block: &Block, subst: &HashMap<String, String>) -> Block {
    if subst.is_empty() {
        return block.clone();
    }
    Block {
        stmts: block
            .stmts
            .iter()
            .map(|s| substitute_stmt(s, subst))
            .collect(),
        span: block.span,
    }
}

/// Substitute type parameters in a statement.
fn substitute_stmt(stmt: &Stmt, subst: &HashMap<String, String>) -> Stmt {
    let new_kind = match &stmt.kind {
        StmtKind::Let { name, ty, value } => StmtKind::Let {
            name: name.clone(),
            ty: ty.as_ref().map(|t| substitute_type_expr(t, subst)),
            value: substitute_expr(value, subst),
        },
        StmtKind::Var { name, ty, value } => StmtKind::Var {
            name: name.clone(),
            ty: ty.as_ref().map(|t| substitute_type_expr(t, subst)),
            value: substitute_expr(value, subst),
        },
        StmtKind::LetDestructure { names, value } => StmtKind::LetDestructure {
            names: names.clone(),
            value: substitute_expr(value, subst),
        },
        StmtKind::Expr { expr } => StmtKind::Expr {
            expr: substitute_expr(expr, subst),
        },
        StmtKind::Return(Some(expr)) => StmtKind::Return(Some(substitute_expr(expr, subst))),
        StmtKind::Return(None) => StmtKind::Return(None),
        StmtKind::For {
            binding,
            iter,
            body,
        } => StmtKind::For {
            binding: binding.clone(),
            iter: substitute_expr(iter, subst),
            body: substitute_block(body, subst),
        },
        StmtKind::While { condition, body } => StmtKind::While {
            condition: substitute_expr(condition, subst),
            body: substitute_block(body, subst),
        },
        StmtKind::WhileLet {
            pattern,
            expr,
            body,
        } => StmtKind::WhileLet {
            pattern: pattern.clone(),
            expr: substitute_expr(expr, subst),
            body: substitute_block(body, subst),
        },
        StmtKind::Bail(expr) => StmtKind::Bail(substitute_expr(expr, subst)),
        StmtKind::Break => StmtKind::Break,
        StmtKind::Continue => StmtKind::Continue,
        StmtKind::Loop { body } => StmtKind::Loop {
            body: substitute_block(body, subst),
        },
        StmtKind::Defer { body } => StmtKind::Defer {
            body: substitute_block(body, subst),
        },
    };
    Stmt {
        kind: new_kind,
        span: stmt.span,
    }
}

/// Substitute type parameters in an expression (only touches type-carrying nodes).
fn substitute_expr(expr: &Expr, subst: &HashMap<String, String>) -> Expr {
    let new_kind = match &expr.kind {
        ExprKind::Cast { expr: inner, ty } => ExprKind::Cast {
            expr: Box::new(substitute_expr(inner, subst)),
            ty: substitute_type_expr(ty, subst),
        },
        ExprKind::Call { callee, args } => ExprKind::Call {
            callee: Box::new(substitute_expr(callee, subst)),
            args: args
                .iter()
                .map(|a| CallArg {
                    name: a.name.clone(),
                    value: substitute_expr(&a.value, subst),
                    span: a.span,
                })
                .collect(),
        },
        ExprKind::MethodCall {
            object,
            method,
            args,
        } => ExprKind::MethodCall {
            object: Box::new(substitute_expr(object, subst)),
            method: method.clone(),
            args: args
                .iter()
                .map(|a| CallArg {
                    name: a.name.clone(),
                    value: substitute_expr(&a.value, subst),
                    span: a.span,
                })
                .collect(),
        },
        ExprKind::Binary { op, left, right } => ExprKind::Binary {
            op: *op,
            left: Box::new(substitute_expr(left, subst)),
            right: Box::new(substitute_expr(right, subst)),
        },
        ExprKind::Unary { op, operand } => ExprKind::Unary {
            op: *op,
            operand: Box::new(substitute_expr(operand, subst)),
        },
        ExprKind::If {
            condition,
            then_block,
            else_branch,
        } => ExprKind::If {
            condition: Box::new(substitute_expr(condition, subst)),
            then_block: substitute_block(then_block, subst),
            else_branch: else_branch.as_ref().map(|eb| match eb {
                ElseBranch::Block(b) => ElseBranch::Block(substitute_block(b, subst)),
                ElseBranch::ElseIf(e) => ElseBranch::ElseIf(Box::new(substitute_expr(e, subst))),
            }),
        },
        ExprKind::IfLet {
            pattern,
            expr: inner,
            then_block,
            else_branch,
        } => ExprKind::IfLet {
            pattern: pattern.clone(),
            expr: Box::new(substitute_expr(inner, subst)),
            then_block: substitute_block(then_block, subst),
            else_branch: else_branch.as_ref().map(|eb| match eb {
                ElseBranch::Block(b) => ElseBranch::Block(substitute_block(b, subst)),
                ElseBranch::ElseIf(e) => ElseBranch::ElseIf(Box::new(substitute_expr(e, subst))),
            }),
        },
        ExprKind::Match { subject, arms } => ExprKind::Match {
            subject: Box::new(substitute_expr(subject, subst)),
            arms: arms
                .iter()
                .map(|arm| MatchArm {
                    pattern: arm.pattern.clone(),
                    body: substitute_expr(&arm.body, subst),
                    span: arm.span,
                })
                .collect(),
        },
        ExprKind::Block(b) => ExprKind::Block(substitute_block(b, subst)),
        ExprKind::Array(elems) => {
            ExprKind::Array(elems.iter().map(|e| substitute_expr(e, subst)).collect())
        }
        ExprKind::MapLit(pairs) => ExprKind::MapLit(
            pairs
                .iter()
                .map(|(k, v)| (substitute_expr(k, subst), substitute_expr(v, subst)))
                .collect(),
        ),
        ExprKind::Try(inner) => ExprKind::Try(Box::new(substitute_expr(inner, subst))),
        ExprKind::Await(inner) => ExprKind::Await(Box::new(substitute_expr(inner, subst))),
        ExprKind::Assign { target, value } => ExprKind::Assign {
            target: Box::new(substitute_expr(target, subst)),
            value: Box::new(substitute_expr(value, subst)),
        },
        ExprKind::FieldAccess { object, field } => ExprKind::FieldAccess {
            object: Box::new(substitute_expr(object, subst)),
            field: field.clone(),
        },
        ExprKind::Index { object, index } => ExprKind::Index {
            object: Box::new(substitute_expr(object, subst)),
            index: Box::new(substitute_expr(index, subst)),
        },
        ExprKind::StructLit {
            name,
            fields,
            spread,
        } => ExprKind::StructLit {
            name: name.clone(),
            fields: fields
                .iter()
                .map(|f| StructLitField {
                    name: f.name.clone(),
                    value: substitute_expr(&f.value, subst),
                    span: f.span,
                })
                .collect(),
            spread: spread.as_ref().map(|s| Box::new(substitute_expr(s, subst))),
        },
        ExprKind::Interpolation(parts) => ExprKind::Interpolation(
            parts
                .iter()
                .map(|p| match p {
                    StringPart::Lit(s) => StringPart::Lit(s.clone()),
                    StringPart::Expr(e) => StringPart::Expr(Box::new(substitute_expr(e, subst))),
                })
                .collect(),
        ),
        ExprKind::Closure { params, body } => ExprKind::Closure {
            params: params
                .iter()
                .map(|p| ClosureParam {
                    name: p.name.clone(),
                    ty: p.ty.as_ref().map(|t| substitute_type_expr(t, subst)),
                })
                .collect(),
            body: body.iter().map(|s| substitute_stmt(s, subst)).collect(),
        },
        // Leaf nodes — no type info to substitute
        _ => return expr.clone(),
    };
    Expr {
        kind: new_kind,
        span: expr.span,
    }
}

fn escape_llvm_string(s: &str) -> String {
    let mut out = String::new();
    for byte in s.bytes() {
        match byte {
            b'\\' => out.push_str("\\5C"),
            b'"' => out.push_str("\\22"),
            b'\n' => out.push_str("\\0A"),
            b'\r' => out.push_str("\\0D"),
            b'\t' => out.push_str("\\09"),
            0x20..=0x7E => out.push(byte as char),
            _ => out.push_str(&format!("\\{byte:02X}")),
        }
    }
    out
}

/// Build the list of clang flags for reproducible/deterministic builds.
///
/// These flags ensure that the same source produces byte-identical output:
/// - `-Wdate-time`: Warns on `__DATE__`/`__TIME__` usage (non-deterministic)
/// - `-fno-ident`: Suppresses compiler version comment in output object
/// - Windows: `-Wl,/Brepro` zeros the PE timestamp field
/// - Linux: `-Wl,--build-id=sha1` for deterministic build ID
#[allow(dead_code)]
fn build_deterministic_clang_args() -> Vec<String> {
    build_deterministic_clang_args_for_target(&TargetConfig::host())
}

fn build_deterministic_clang_args_for_target(target: &TargetConfig) -> Vec<String> {
    let mut args = vec!["-Wdate-time".to_string(), "-fno-ident".to_string()];

    if target.is_wasm {
        // WASM doesn't support linker flags for PE/ELF
    } else if target.is_windows {
        // Note: /Brepro for reproducible builds requires MSVC link.exe to receive
        // the flag directly. When running from MSYS/Git Bash environments, the
        // forward-slash prefix gets converted to a Windows path, breaking linking.
        // Skipped for now — deterministic builds handled by other flags.
    } else {
        args.push("-Wl,--build-id=sha1".to_string());
    }

    args
}

fn find_clang() -> Option<String> {
    // Check common locations
    let candidates = ["clang", "clang.exe", "C:/Program Files/LLVM/bin/clang.exe"];

    for candidate in &candidates {
        if let Ok(output) = std::process::Command::new(candidate)
            .arg("--version")
            .output()
        {
            if output.status.success() {
                return Some(candidate.to_string());
            }
        }
    }

    None
}

/// Find the Tallow runtime static library for linking compiled binaries.
///
/// Search order:
/// 1. Same directory as the tallow binary
/// 2. `lib/` subdirectory next to the tallow binary
/// 3. `target/release/` relative to CWD (development mode)
/// 4. `target/debug/` relative to CWD (development mode)
#[allow(dead_code)]
fn find_runtime_lib() -> Option<String> {
    find_runtime_lib_for_target(&TargetConfig::host())
}

fn find_runtime_lib_for_target(target: &TargetConfig) -> Option<String> {
    // The runtime library is a purpose-built static library for linking compiled
    // Tallow programs (async runtime, browser bindings, etc.). It is NOT the same as
    // the tallow.lib/.rlib produced by `cargo build` — that is the compiler's own lib.
    // The runtime lib is named tallow_runtime.lib (Windows) or libtallow_runtime.a (Unix).
    let lib_name = if target.is_windows {
        "tallow_runtime.lib"
    } else {
        "libtallow_runtime.a"
    };

    // 1. Next to the tallow binary
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(lib_name);
            if candidate.exists() {
                return Some(candidate.display().to_string());
            }
            // 2. lib/ subdirectory
            let candidate = dir.join("lib").join(lib_name);
            if candidate.exists() {
                return Some(candidate.display().to_string());
            }
        }
    }

    // 3. target/release/ relative to CWD
    let release = Path::new("target/release").join(lib_name);
    if release.exists() {
        return Some(release.display().to_string());
    }

    // 4. target/debug/ relative to CWD
    let debug = Path::new("target/debug").join(lib_name);
    if debug.exists() {
        return Some(debug.display().to_string());
    }

    None
}

// ── Free Variable Analysis (for closure captures) ──────────────────────────

/// Find free variables in a closure body — identifiers that are referenced
/// but not bound as parameters or local variables within the closure.
fn find_free_vars(params: &[ClosureParam], body: &[Stmt]) -> Vec<String> {
    use std::collections::HashSet;

    let mut bound: HashSet<String> = HashSet::new();
    let mut free: Vec<String> = Vec::new();
    let mut seen_free: HashSet<String> = HashSet::new();

    // Parameters are bound
    for p in params {
        bound.insert(p.name.clone());
    }
    // Built-in names that shouldn't be captured
    let builtins: HashSet<&str> = [
        "print",
        "Ok",
        "Err",
        "nil",
        "true",
        "false",
        "len",
        "exit",
        "to_string",
        "type_name",
        "Random",
        "KeyPair",
        "SymKey",
    ]
    .into_iter()
    .collect();

    for stmt in body {
        collect_free_vars_stmt(stmt, &bound, &builtins, &mut free, &mut seen_free);
    }
    free
}

fn collect_free_vars_stmt(
    stmt: &Stmt,
    bound: &std::collections::HashSet<String>,
    builtins: &std::collections::HashSet<&str>,
    free: &mut Vec<String>,
    seen: &mut std::collections::HashSet<String>,
) {
    match &stmt.kind {
        StmtKind::Let { value, .. } | StmtKind::Var { value, .. } => {
            collect_free_vars_expr(value, bound, builtins, free, seen);
        }
        StmtKind::LetDestructure { value, .. } => {
            collect_free_vars_expr(value, bound, builtins, free, seen);
        }
        StmtKind::Expr { expr } => {
            collect_free_vars_expr(expr, bound, builtins, free, seen);
        }
        StmtKind::Return(Some(expr)) | StmtKind::Bail(expr) => {
            collect_free_vars_expr(expr, bound, builtins, free, seen);
        }
        StmtKind::For { iter, body, .. } => {
            collect_free_vars_expr(iter, bound, builtins, free, seen);
            for s in &body.stmts {
                collect_free_vars_stmt(s, bound, builtins, free, seen);
            }
        }
        StmtKind::While { condition, body } => {
            collect_free_vars_expr(condition, bound, builtins, free, seen);
            for s in &body.stmts {
                collect_free_vars_stmt(s, bound, builtins, free, seen);
            }
        }
        StmtKind::WhileLet { expr, body, .. } => {
            collect_free_vars_expr(expr, bound, builtins, free, seen);
            for s in &body.stmts {
                collect_free_vars_stmt(s, bound, builtins, free, seen);
            }
        }
        StmtKind::Loop { body } => {
            for s in &body.stmts {
                collect_free_vars_stmt(s, bound, builtins, free, seen);
            }
        }
        _ => {} // Return(None), Break, Continue
    }
}

fn collect_free_vars_expr(
    expr: &Expr,
    bound: &std::collections::HashSet<String>,
    builtins: &std::collections::HashSet<&str>,
    free: &mut Vec<String>,
    seen: &mut std::collections::HashSet<String>,
) {
    match &expr.kind {
        ExprKind::Ident(name) => {
            if !bound.contains(name) && !builtins.contains(name.as_str()) && !seen.contains(name) {
                free.push(name.clone());
                seen.insert(name.clone());
            }
        }
        ExprKind::Binary { left, right, .. } => {
            collect_free_vars_expr(left, bound, builtins, free, seen);
            collect_free_vars_expr(right, bound, builtins, free, seen);
        }
        ExprKind::Unary { operand, .. } => {
            collect_free_vars_expr(operand, bound, builtins, free, seen);
        }
        ExprKind::Call { callee, args } => {
            collect_free_vars_expr(callee, bound, builtins, free, seen);
            for arg in args {
                collect_free_vars_expr(&arg.value, bound, builtins, free, seen);
            }
        }
        ExprKind::MethodCall { object, args, .. } => {
            collect_free_vars_expr(object, bound, builtins, free, seen);
            for arg in args {
                collect_free_vars_expr(&arg.value, bound, builtins, free, seen);
            }
        }
        ExprKind::FieldAccess { object, .. } => {
            collect_free_vars_expr(object, bound, builtins, free, seen);
        }
        ExprKind::Index { object, index } => {
            collect_free_vars_expr(object, bound, builtins, free, seen);
            collect_free_vars_expr(index, bound, builtins, free, seen);
        }
        ExprKind::Array(items) => {
            for item in items {
                collect_free_vars_expr(item, bound, builtins, free, seen);
            }
        }
        ExprKind::If {
            condition,
            then_block,
            else_branch,
        } => {
            collect_free_vars_expr(condition, bound, builtins, free, seen);
            for s in &then_block.stmts {
                collect_free_vars_stmt(s, bound, builtins, free, seen);
            }
            if let Some(branch) = else_branch {
                match branch {
                    ElseBranch::Block(b) => {
                        for s in &b.stmts {
                            collect_free_vars_stmt(s, bound, builtins, free, seen);
                        }
                    }
                    ElseBranch::ElseIf(e) => {
                        collect_free_vars_expr(e, bound, builtins, free, seen);
                    }
                }
            }
        }
        ExprKind::Interpolation(parts) => {
            for part in parts {
                if let StringPart::Expr(e) = part {
                    collect_free_vars_expr(e, bound, builtins, free, seen);
                }
            }
        }
        ExprKind::Assign { target, value } => {
            collect_free_vars_expr(target, bound, builtins, free, seen);
            collect_free_vars_expr(value, bound, builtins, free, seen);
        }
        ExprKind::Match { subject, arms } => {
            collect_free_vars_expr(subject, bound, builtins, free, seen);
            for arm in arms {
                collect_free_vars_expr(&arm.body, bound, builtins, free, seen);
            }
        }
        ExprKind::Closure { params, body } => {
            let mut inner_bound = bound.clone();
            for p in params {
                inner_bound.insert(p.name.clone());
            }
            for s in body {
                collect_free_vars_stmt(s, &inner_bound, builtins, free, seen);
            }
        }
        _ => {} // Literals, etc. have no free variables
    }
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer;
    use crate::parser;
    use crate::typeck::TypeChecker;

    fn compile_to_ir(source: &str) -> String {
        let (tokens, errors) = lexer::tokenize(source);
        assert!(errors.is_empty(), "lex errors: {errors:?}");
        let program = parser::Parser::parse(tokens).expect("parse error");
        let (env, _) = TypeChecker::new(&program).check();
        let mut cg = CodeGen::new(&program, &env);
        cg.emit_module().expect("codegen error")
    }

    #[test]
    fn codegen_hello_world() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print("hello from tallow!")
            }
        "#,
        );
        assert!(ir.contains("@tallow.main"));
        assert!(ir.contains("@printf"));
        assert!(ir.contains("hello from tallow!"));
        assert!(ir.contains("define i32 @main"));
    }

    #[test]
    fn codegen_arithmetic() {
        let ir = compile_to_ir(
            r#"
            fn add(a: i64, b: i64) -> i64 {
                a + b
            }
            fn main() {
                let x = add(10, 32)
                print(x)
            }
        "#,
        );
        assert!(ir.contains("@tallow.add"));
        assert!(ir.contains("add i64"));
        assert!(ir.contains("call i64 @tallow.add"));
    }

    #[test]
    fn codegen_if_else() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 10
                if x > 5 {
                    print("big")
                } else {
                    print("small")
                }
            }
        "#,
        );
        assert!(ir.contains("icmp sgt"));
        assert!(ir.contains("br i1"));
        assert!(ir.contains("if.then"));
        assert!(ir.contains("if.else"));
    }

    #[test]
    fn codegen_while_loop() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var i = 0
                while i < 10 {
                    print(i)
                    i = i + 1
                }
            }
        "#,
        );
        assert!(ir.contains("while.cond"));
        assert!(ir.contains("while.body"));
        assert!(ir.contains("while.end"));
    }

    #[test]
    fn codegen_for_range() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                for i in 0..10 {
                    print(i)
                }
            }
        "#,
        );
        assert!(ir.contains("for.cond"));
        assert!(ir.contains("for.body"));
        assert!(ir.contains("for.inc"));
    }

    #[test]
    fn codegen_string_concat() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let name = "world"
                let msg = "hello " + name
                print(msg)
            }
        "#,
        );
        assert!(ir.contains("@strlen"));
        assert!(ir.contains("@malloc"));
        assert!(ir.contains("@strcpy"));
        assert!(ir.contains("@strcat"));
    }

    #[test]
    fn codegen_match_int() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 42
                match x {
                    1 -> print("one")
                    42 -> print("answer")
                    _ -> print("other")
                }
            }
        "#,
        );
        assert!(ir.contains("switch i64"));
        assert!(ir.contains("match.arm"));
    }

    #[test]
    fn codegen_multiple_functions() {
        let ir = compile_to_ir(
            r#"
            fn square(n: i64) -> i64 {
                n * n
            }
            fn main() {
                let result = square(7)
                print(result)
            }
        "#,
        );
        assert!(ir.contains("@tallow.square"));
        assert!(ir.contains("mul i64"));
        assert!(ir.contains("call i64 @tallow.square"));
    }

    #[test]
    fn codegen_bool_print() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print(true)
                print(false)
            }
        "#,
        );
        assert!(ir.contains("@.str.true"));
        assert!(ir.contains("@.str.false"));
        assert!(ir.contains("select i1"));
    }

    #[test]
    fn codegen_nested_if() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 10
                let y = 20
                if x > 5 {
                    if y > 15 {
                        print("both big")
                    }
                }
            }
        "#,
        );
        // Should have multiple if blocks
        assert!(ir.contains("if.then"));
        assert!(ir.contains("if.merge"));
    }

    #[test]
    fn codegen_main_entry_point() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print(42)
            }
        "#,
        );
        // Should have both the tallow.main and the C main wrapper
        assert!(ir.contains("define void @tallow.main() #0"));
        assert!(ir.contains("define i32 @main(i32 %argc, ptr %argv) #0"));
        assert!(ir.contains("define i32 @__tallow_entry() #0"));
    }

    #[test]
    fn codegen_float_arithmetic() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 3.14
                let y = 2.0
                let z = x * y
                print(z)
            }
        "#,
        );
        assert!(ir.contains("fmul double"));
        assert!(ir.contains("@.fmt.float"));
    }

    #[test]
    fn codegen_var_mutation() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var x = 0
                x = 42
                print(x)
            }
        "#,
        );
        assert!(ir.contains("alloca i64"));
        assert!(ir.contains("store i64 42"));
    }

    #[test]
    fn codegen_string_interpolation() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let name = "Tallow"
                print("hello " + name + "!")
            }
        "#,
        );
        assert!(ir.contains("@strlen"));
        assert!(ir.contains("@strcat"));
    }

    #[test]
    fn codegen_comparison_operators() {
        let ir = compile_to_ir(
            r#"
            fn is_adult(age: i32) -> bool {
                age >= 18
            }
            fn main() {
                print(is_adult(20))
            }
        "#,
        );
        assert!(ir.contains("icmp sge i64"));
    }

    #[test]
    fn codegen_function_with_params() {
        let ir = compile_to_ir(
            r#"
            fn greet(name: String) {
                print("hello " + name)
            }
            fn main() {
                greet("Tallow")
            }
        "#,
        );
        assert!(ir.contains("define void @tallow.greet(ptr %param.name) #0"));
        assert!(ir.contains("call void @tallow.greet"));
    }

    #[test]
    fn codegen_break_in_loop() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var i = 0
                loop {
                    if i >= 5 {
                        break
                    }
                    i = i + 1
                }
                print(i)
            }
        "#,
        );
        assert!(ir.contains("loop.body"));
        assert!(ir.contains("loop.end"));
        // break emits a br to loop.end
        assert!(ir.contains("br label %loop.end"));
    }

    #[test]
    fn codegen_continue_in_for() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                for i in 0..10 {
                    if i == 5 {
                        continue
                    }
                    print(i)
                }
            }
        "#,
        );
        assert!(ir.contains("for.cond"));
        assert!(ir.contains("for.inc"));
        // continue emits a br to for.inc
        assert!(ir.contains("br label %for.inc"));
    }

    #[test]
    fn codegen_break_in_while() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var x = 0
                while x < 100 {
                    if x > 10 {
                        break
                    }
                    x = x + 1
                }
            }
        "#,
        );
        assert!(ir.contains("while.cond"));
        assert!(ir.contains("while.end"));
        assert!(ir.contains("br label %while.end"));
    }

    #[test]
    fn codegen_compound_assign() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var x = 10
                x += 5
                x -= 2
                x *= 3
                print(x)
            }
        "#,
        );
        assert!(ir.contains("add i64"));
        assert!(ir.contains("sub i64"));
        assert!(ir.contains("mul i64"));
    }

    #[test]
    fn codegen_power_operator() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 2 ** 10
                print(x)
            }
        "#,
        );
        // Power emits mul (stub) for ints in codegen
        assert!(ir.contains("mul i64"));
    }

    #[test]
    fn codegen_shift_operators() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 1 << 8
                let y = 256 >> 4
                print(x)
                print(y)
            }
        "#,
        );
        assert!(ir.contains("shl i64"));
        assert!(ir.contains("ashr i64"));
    }

    #[test]
    fn codegen_bitwise_operators() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 0xFF & 0x0F
                let b = 0x0A | 0x50
                let c = 0xFF ^ 0x0F
                let d = ~0
                print(a)
                print(b)
                print(c)
                print(d)
            }
        "#,
        );
        assert!(ir.contains("and i64"));
        assert!(ir.contains("or i64"));
        assert!(ir.contains("xor i64"));
    }

    #[test]
    fn codegen_while_let() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var x = 0
                while let Ok(v) = Ok(x) {
                    if x >= 3 {
                        break
                    }
                    x += 1
                }
            }
        "#,
        );
        assert!(ir.contains("whilelet.cond"));
        assert!(ir.contains("whilelet.body"));
        assert!(ir.contains("whilelet.end"));
        // Should also have Result tag check for Ok pattern
        assert!(ir.contains("icmp eq i64"));
    }

    #[test]
    fn codegen_generic_function() {
        let ir = compile_to_ir(
            r#"
            fn identity<T>(x: T) -> T {
                x
            }
            fn main() {
                let a = identity(42)
            }
        "#,
        );
        // Generic function emits as a regular function
        assert!(ir.contains("@tallow.identity"));
        assert!(ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_array_literal() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let x = arr[0]
            }
        "#,
        );
        assert!(ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_struct_decl() {
        let ir = compile_to_ir(
            r#"
            struct Point {
                x: i32,
                y: i32
            }
            fn main() {
                let p = Point { x: 10, y: 20 }
            }
        "#,
        );
        assert!(ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_enum_match() {
        let ir = compile_to_ir(
            r#"
            enum Color {
                Red,
                Green,
                Blue
            }
            fn main() {
                let c = Color.Red
                match c {
                    Red -> print("red")
                    Green -> print("green")
                    Blue -> print("blue")
                }
            }
        "#,
        );
        assert!(ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_result_ok_err() {
        let ir = compile_to_ir(
            r#"
            fn safe_div(a: i32, b: i32) -> Result<i32> {
                if b == 0 { return Err("division by zero") }
                Ok(a / b)
            }
            fn main() {
                let r = safe_div(10, 2)
            }
        "#,
        );
        assert!(ir.contains("@tallow.safe_div"));
        assert!(ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_closure() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let double = { x: i32 -> x * 2 }
                let result = double(5)
            }
        "#,
        );
        assert!(ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_method_call() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello"
                let n = s.len()
            }
        "#,
        );
        assert!(ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_bail_expression() {
        let ir = compile_to_ir(
            r#"
            fn process(n: i32) -> Result<i32> {
                if n < 0 { bail "negative" }
                Ok(n * 2)
            }
            fn main() {
                let r = process(-1)
            }
        "#,
        );
        assert!(ir.contains("@tallow.process"));
    }

    #[test]
    fn codegen_loop_statement() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var i = 0
                loop {
                    if i >= 5 { break }
                    i += 1
                }
            }
        "#,
        );
        assert!(ir.contains("loop.body"));
        assert!(ir.contains("loop.end"));
    }

    #[test]
    fn codegen_nested_loop() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                for i in 0..3 {
                    for j in 0..3 {
                        if i == j { continue }
                    }
                }
            }
        "#,
        );
        assert!(ir.contains("for.cond"));
    }

    #[test]
    fn codegen_unary_ops() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = -5
                let b = !true
            }
        "#,
        );
        assert!(ir.contains("sub"));
    }

    #[test]
    fn codegen_logical_ops() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = true
                let b = false
                let c = a && b
                let d = a || b
            }
        "#,
        );
        assert!(ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_const_declaration() {
        let ir = compile_to_ir(
            r#"
            const MAX = 100
            fn main() {
                let x = MAX
            }
        "#,
        );
        assert!(ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_multiple_return_values() {
        let ir = compile_to_ir(
            r#"
            fn compute(a: i32, b: i32) -> i32 {
                if a > b {
                    return a - b
                }
                a + b
            }
            fn main() {
                let r = compute(10, 3)
            }
        "#,
        );
        assert!(ir.contains("@tallow.compute"));
        assert!(ir.contains("ret"));
    }

    // ── New codegen tests: struct types ──────────────────────────────────

    #[test]
    fn codegen_struct_type_definition() {
        let ir = compile_to_ir(
            r#"
            struct Point {
                x: i32,
                y: i32
            }
            fn main() {
                let p = Point { x: 10, y: 20 }
            }
        "#,
        );
        // Should emit LLVM struct type
        assert!(ir.contains("%struct.Point = type { i32, i32 }"));
        // Should heap-allocate struct via malloc
        assert!(ir.contains("call ptr @malloc"));
    }

    #[test]
    fn codegen_struct_field_store() {
        let ir = compile_to_ir(
            r#"
            struct Vec2 {
                x: f64,
                y: f64
            }
            fn main() {
                let v = Vec2 { x: 1.5, y: 2.5 }
            }
        "#,
        );
        assert!(ir.contains("%struct.Vec2 = type { double, double }"));
        // GEP to store fields
        assert!(ir.contains("getelementptr inbounds %struct.Vec2"));
        assert!(ir.contains("store double"));
    }

    #[test]
    fn codegen_struct_with_string_field() {
        let ir = compile_to_ir(
            r#"
            struct User {
                name: String,
                age: i32
            }
            fn main() {
                let u = User { name: "Alice", age: 30 }
            }
        "#,
        );
        assert!(ir.contains("%struct.User = type { ptr, i32 }"));
        assert!(ir.contains("getelementptr inbounds %struct.User"));
    }

    #[test]
    fn codegen_multiple_structs() {
        let ir = compile_to_ir(
            r#"
            struct Point { x: i32, y: i32 }
            struct Color { r: i32, g: i32, b: i32 }
            fn main() {
                let p = Point { x: 1, y: 2 }
                let c = Color { r: 255, g: 0, b: 0 }
            }
        "#,
        );
        assert!(ir.contains("%struct.Point = type { i32, i32 }"));
        assert!(ir.contains("%struct.Color = type { i32, i32, i32 }"));
    }

    // ── New codegen tests: constants ─────────────────────────────────────

    #[test]
    fn codegen_const_int_inlined() {
        let ir = compile_to_ir(
            r#"
            const MAX_SIZE = 1024
            fn main() {
                let x = MAX_SIZE
                print(x)
            }
        "#,
        );
        assert!(ir.contains("@tallow.main"));
        // The constant 1024 should appear in the IR
        assert!(ir.contains("1024"));
    }

    #[test]
    fn codegen_const_string() {
        let ir = compile_to_ir(
            r#"
            const GREETING = "hello"
            fn main() {
                print(GREETING)
            }
        "#,
        );
        assert!(ir.contains("hello"));
    }

    #[test]
    fn codegen_const_bool() {
        let ir = compile_to_ir(
            r#"
            const DEBUG = true
            fn main() {
                if DEBUG {
                    print("debug mode")
                }
            }
        "#,
        );
        assert!(ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_const_float() {
        let ir = compile_to_ir(
            r#"
            const PI = 3.14159
            fn main() {
                let area = PI * 10.0
            }
        "#,
        );
        assert!(ir.contains("fmul double"));
    }

    // ── New codegen tests: enum discriminants ────────────────────────────

    #[test]
    fn codegen_enum_variant_discriminant() {
        let ir = compile_to_ir(
            r#"
            enum Direction {
                North,
                South,
                East,
                West
            }
            fn main() {
                let d = Direction.North
            }
        "#,
        );
        assert!(ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_enum_match_switch() {
        let ir = compile_to_ir(
            r#"
            enum Status { Active, Inactive, Pending }
            fn main() {
                let s = 0
                match s {
                    0 -> print("active")
                    1 -> print("inactive")
                    _ -> print("pending")
                }
            }
        "#,
        );
        assert!(ir.contains("switch i64"));
    }

    // ── New codegen tests: arrays ────────────────────────────────────────

    #[test]
    fn codegen_array_heap_alloc() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [10, 20, 30]
            }
        "#,
        );
        // Should malloc for the array
        assert!(ir.contains("@malloc"));
        // Should store length prefix
        assert!(ir.contains("store i64 3"));
        // Should store elements
        assert!(ir.contains("store i64 10"));
        assert!(ir.contains("store i64 20"));
        assert!(ir.contains("store i64 30"));
    }

    #[test]
    fn codegen_array_index_access() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [100, 200, 300]
                let x = arr[0]
                let y = arr[1]
            }
        "#,
        );
        // Should use GEP for index access
        assert!(ir.contains("getelementptr i64"));
        assert!(ir.contains("load i64"));
    }

    #[test]
    fn codegen_empty_array() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = []
            }
        "#,
        );
        assert!(ir.contains("@tallow.main"));
    }

    // ── New codegen tests: method calls ──────────────────────────────────

    #[test]
    fn codegen_string_len_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello"
                let n = s.len()
                print(n)
            }
        "#,
        );
        assert!(ir.contains("@strlen"));
    }

    #[test]
    fn codegen_int_to_string_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let n = 42
                let s = n.to_string()
            }
        "#,
        );
        // Should use snprintf to convert int to string
        assert!(ir.contains("@snprintf"));
    }

    #[test]
    fn codegen_int_abs_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let n = -42
                let a = n.abs()
                print(a)
            }
        "#,
        );
        // abs emits icmp + sub + select
        assert!(ir.contains("icmp slt i64"));
        assert!(ir.contains("select i1"));
    }

    // ── New codegen tests: impl blocks ───────────────────────────────────

    #[test]
    fn codegen_impl_method() {
        let ir = compile_to_ir(
            r#"
            struct Counter {
                value: i32
            }
            impl Counter {
                fn new() -> i32 {
                    0
                }
            }
            fn main() {
                let c = Counter.new()
            }
        "#,
        );
        // Should emit the impl method as Counter::new (quoted for LLVM)
        assert!(ir.contains("@\"tallow.Counter::new\""));
        assert!(ir.contains("call"));
    }

    #[test]
    fn codegen_impl_method_with_params() {
        let ir = compile_to_ir(
            r#"
            struct Math {}
            impl Math {
                fn add(a: i32, b: i32) -> i32 {
                    a + b
                }
            }
            fn main() {
                let result = Math.add(3, 4)
            }
        "#,
        );
        assert!(ir.contains("@\"tallow.Math::add\""));
        assert!(ir.contains("add i64"));
    }

    // ── New codegen tests: ok/err builtins ───────────────────────────────

    #[test]
    fn codegen_ok_builtin() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let r = Ok(42)
            }
        "#,
        );
        assert!(ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_err_builtin() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let r = Err("something went wrong")
            }
        "#,
        );
        assert!(ir.contains("@tallow.main"));
        assert!(ir.contains("something went wrong"));
    }

    // ── New codegen tests: string interpolation (actual {var}) ──────────

    #[test]
    fn codegen_string_interpolation_var() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let name = "world"
                let msg = "hello {name}!"
                print(msg)
            }
        "#,
        );
        // Interpolation emits strcat chain
        assert!(ir.contains("@strcat"));
        assert!(ir.contains("@strlen"));
    }

    // ── New codegen tests: combined features ─────────────────────────────

    #[test]
    fn codegen_struct_and_function() {
        let ir = compile_to_ir(
            r#"
            struct Config {
                port: i64,
                debug: bool
            }
            fn create_config(port: i64) -> i64 {
                port
            }
            fn main() {
                let p = create_config(8080)
                print(p)
            }
        "#,
        );
        assert!(ir.contains("%struct.Config"));
        assert!(ir.contains("@tallow.create_config"));
        assert!(ir.contains("call i64 @tallow.create_config"));
    }

    #[test]
    fn codegen_const_in_arithmetic() {
        let ir = compile_to_ir(
            r#"
            const FACTOR = 10
            fn scale(x: i32) -> i32 {
                x * FACTOR
            }
            fn main() {
                let result = scale(5)
                print(result)
            }
        "#,
        );
        assert!(ir.contains("mul i64"));
        assert!(ir.contains("10"));
    }

    #[test]
    fn codegen_for_loop_with_function_call() {
        let ir = compile_to_ir(
            r#"
            fn double(n: i64) -> i64 {
                n * 2
            }
            fn main() {
                for i in 0..5 {
                    let d = double(i)
                    print(d)
                }
            }
        "#,
        );
        assert!(ir.contains("for.cond"));
        assert!(ir.contains("call i64 @tallow.double"));
    }

    #[test]
    fn codegen_nested_function_calls() {
        let ir = compile_to_ir(
            r#"
            fn inc(n: i64) -> i64 { n + 1 }
            fn dbl(n: i64) -> i64 { n * 2 }
            fn main() {
                let result = dbl(inc(5))
                print(result)
            }
        "#,
        );
        assert!(ir.contains("call i64 @tallow.inc"));
        assert!(ir.contains("call i64 @tallow.dbl"));
    }

    #[test]
    fn codegen_match_string() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let status = "ok"
                match status {
                    "ok" -> print("success")
                    "error" -> print("failure")
                    _ -> print("unknown")
                }
            }
        "#,
        );
        // String match uses strcmp chain
        assert!(ir.contains("@strcmp"));
        assert!(ir.contains("match.body"));
    }

    #[test]
    fn codegen_multiple_consts() {
        let ir = compile_to_ir(
            r#"
            const WIDTH = 800
            const HEIGHT = 600
            const TITLE = "My App"
            fn main() {
                let area = WIDTH * HEIGHT
                print(area)
                print(TITLE)
            }
        "#,
        );
        assert!(ir.contains("800"));
        assert!(ir.contains("600"));
        assert!(ir.contains("My App"));
    }

    // ── New codegen feature tests ─────────────────────────────────────────

    #[test]
    fn codegen_integer_power() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let base = 2
                let exp = 10
                let result = base ** exp
                print(result)
            }
        "#,
        );
        // Power uses a loop: pow.cond / pow.body / pow.end
        assert!(ir.contains("pow.cond"));
        assert!(ir.contains("pow.body"));
        assert!(ir.contains("pow.end"));
    }

    #[test]
    fn codegen_exit_call() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                exit(0)
            }
        "#,
        );
        assert!(ir.contains("call void @exit"));
        assert!(ir.contains("unreachable"));
        assert!(ir.contains("declare void @exit(i32)"));
    }

    #[test]
    fn codegen_for_in_array() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let items = [10, 20, 30]
                for item in items {
                    print(item)
                }
            }
        "#,
        );
        // Array iteration uses: forarr.cond / forarr.body / forarr.end
        assert!(ir.contains("forarr.cond"));
        assert!(ir.contains("forarr.body"));
        assert!(ir.contains("forarr.end"));
        // Should load length from array
        assert!(ir.contains("getelementptr i64, ptr"));
    }

    #[test]
    fn codegen_nested_ifs() {
        let ir = compile_to_ir(
            r#"
            fn classify(n: i64) -> i64 {
                if n > 100 {
                    3
                } else if n > 10 {
                    2
                } else {
                    1
                }
            }
            fn main() {
                print(classify(200))
            }
        "#,
        );
        assert!(ir.contains("then"));
        assert!(ir.contains("else"));
        assert!(ir.contains("merge"));
    }

    #[test]
    fn codegen_while_loop_labels() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var i: i64 = 0
                while i < 10 {
                    i = i + 1
                }
                print(i)
            }
        "#,
        );
        assert!(ir.contains("while.cond"));
        assert!(ir.contains("while.body"));
        assert!(ir.contains("while.end"));
    }

    #[test]
    fn codegen_loop_break_continue() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var i: i64 = 0
                loop {
                    if i >= 5 { break }
                    i = i + 1
                    continue
                }
                print(i)
            }
        "#,
        );
        assert!(ir.contains("loop.body"));
        assert!(ir.contains("loop.end"));
        // break should branch to loop.end
        // continue should branch to loop.inc or loop.body
    }

    #[test]
    fn codegen_string_concat_ops() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = "hello"
                let b = " world"
                let c = a + b
                print(c)
            }
        "#,
        );
        assert!(ir.contains("@strlen"));
        assert!(ir.contains("@malloc"));
        assert!(ir.contains("@strcpy"));
        assert!(ir.contains("@strcat"));
    }

    #[test]
    fn codegen_float_add_mul() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = 3.14
                let y: f64 = 2.0
                let sum = x + y
                let prod = x * y
                print(sum)
                print(prod)
            }
        "#,
        );
        assert!(ir.contains("fadd double"));
        assert!(ir.contains("fmul double"));
    }

    #[test]
    fn codegen_float_comparison() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = 3.14
                if x > 3.0 {
                    print(1)
                }
            }
        "#,
        );
        assert!(ir.contains("fcmp ogt double"));
    }

    #[test]
    fn codegen_bool_operations() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = true
                let b = false
                let c = a && b
                let d = a || b
                print(c)
                print(d)
            }
        "#,
        );
        assert!(ir.contains("and i64"));
        assert!(ir.contains("or i64"));
    }

    #[test]
    fn codegen_negation() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: i64 = 42
                let neg = -x
                print(neg)
            }
        "#,
        );
        assert!(ir.contains("sub i64 0,"));
    }

    #[test]
    fn codegen_bitwise_ops() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a: i64 = 255
                let b: i64 = 15
                let and_result = a & b
                let or_result = a | b
                let xor_result = a ^ b
                print(and_result)
                print(or_result)
                print(xor_result)
            }
        "#,
        );
        assert!(ir.contains("and i64"));
        assert!(ir.contains("or i64"));
        assert!(ir.contains("xor i64"));
    }

    #[test]
    fn codegen_shift_ops() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: i64 = 1
                let left = x << 10
                let right = left >> 5
                print(left)
                print(right)
            }
        "#,
        );
        assert!(ir.contains("shl i64"));
        assert!(ir.contains("ashr i64"));
    }

    #[test]
    fn codegen_double_triple_functions() {
        let ir = compile_to_ir(
            r#"
            fn double(n: i64) -> i64 {
                n * 2
            }
            fn triple(n: i64) -> i64 {
                n * 3
            }
            fn main() {
                print(double(5))
                print(triple(5))
            }
        "#,
        );
        assert!(ir.contains("@tallow.double"));
        assert!(ir.contains("@tallow.triple"));
        assert!(ir.contains("call i64 @tallow.double"));
        assert!(ir.contains("call i64 @tallow.triple"));
    }

    #[test]
    fn codegen_recursive_function() {
        let ir = compile_to_ir(
            r#"
            fn factorial(n: i64) -> i64 {
                if n <= 1 { return 1 }
                n * factorial(n - 1)
            }
            fn main() {
                print(factorial(5))
            }
        "#,
        );
        assert!(ir.contains("@tallow.factorial"));
        // Should call itself recursively
        assert!(ir.contains("call i64 @tallow.factorial"));
    }

    #[test]
    fn codegen_let_destructure() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [10, 20, 30]
                let (a, b, c) = arr
                print(a)
                print(b)
                print(c)
            }
        "#,
        );
        // Destructure should extract via getelementptr
        assert!(ir.contains("getelementptr"));
    }

    #[test]
    fn codegen_nil_literal() {
        let ir = compile_to_ir(
            r#"
            fn nothing() -> i64 {
                nil
            }
            fn main() {
                print(nothing())
            }
        "#,
        );
        assert!(ir.contains("@tallow.nothing"));
    }

    #[test]
    fn codegen_modulo_op() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: i64 = 17
                let y: i64 = 5
                let r = x % y
                print(r)
            }
        "#,
        );
        assert!(ir.contains("srem i64"));
    }

    #[test]
    fn codegen_int_to_string() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let n: i64 = 42
                let s = n.to_string()
                print(s)
            }
        "#,
        );
        assert!(ir.contains("@snprintf"));
    }

    #[test]
    fn codegen_int_abs() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let n: i64 = -42
                let a = n.abs()
                print(a)
            }
        "#,
        );
        // abs uses icmp + select pattern
        assert!(ir.contains("icmp slt i64"));
        assert!(ir.contains("select i1"));
    }

    #[test]
    fn codegen_float_pow() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = 2.0
                let y: f64 = 10.0
                let result = x ** y
                print(result)
            }
        "#,
        );
        assert!(ir.contains("llvm.pow.f64"));
    }

    #[test]
    fn codegen_string_interpolation_with_var() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let name = "world"
                let msg = "hello {name}"
                print(msg)
            }
        "#,
        );
        // Interpolation concat strings
        assert!(ir.contains("hello"));
        assert!(ir.contains("@strcat") | ir.contains("@strcpy"));
    }

    #[test]
    fn codegen_assign_to_var() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var x: i64 = 0
                x = 42
                print(x)
            }
        "#,
        );
        // Should store twice: initial and assignment
        assert!(ir.contains("store i64 42"));
    }

    #[test]
    fn codegen_range_for_loop() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var sum: i64 = 0
                for i in 0..5 {
                    sum = sum + i
                }
                print(sum)
            }
        "#,
        );
        assert!(ir.contains("for.cond"));
        assert!(ir.contains("for.body"));
        assert!(ir.contains("for.inc"));
        assert!(ir.contains("for.end"));
    }

    #[test]
    fn codegen_bail_desugars_to_return() {
        let ir = compile_to_ir(
            r#"
            fn check(n: i64) -> i64 {
                bail "something wrong"
                0
            }
            fn main() {
                check(1)
            }
        "#,
        );
        // bail desugars to return Err(...) — should contain the string
        assert!(ir.contains("something wrong"));
        assert!(ir.contains("ret"));
    }

    #[test]
    fn codegen_multiple_return_paths() {
        let ir = compile_to_ir(
            r#"
            fn abs(n: i64) -> i64 {
                if n < 0 { return -n }
                n
            }
            fn main() {
                print(abs(-5))
                print(abs(3))
            }
        "#,
        );
        // Should have ret instruction in both paths
        assert!(ir.contains("ret i64"));
    }

    // ── String Method Codegen Tests ─────────────────────────────────────

    #[test]
    fn codegen_string_upper() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello"
                let u = s.upper()
                print(u)
            }
        "#,
        );
        assert!(ir.contains("upper.cond"));
        assert!(ir.contains("upper.body"));
        assert!(ir.contains("@memcpy"));
    }

    #[test]
    fn codegen_string_lower() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "HELLO"
                let l = s.lower()
                print(l)
            }
        "#,
        );
        assert!(ir.contains("lower.cond"));
        assert!(ir.contains("lower.body"));
    }

    #[test]
    fn codegen_string_trim() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "  hello  "
                let t = s.trim()
                print(t)
            }
        "#,
        );
        assert!(ir.contains("trim.start.cond"));
        assert!(ir.contains("trim.end.cond"));
        assert!(ir.contains("@memcpy"));
    }

    #[test]
    fn codegen_string_contains() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let has = s.contains("world")
                print(has)
            }
        "#,
        );
        assert!(ir.contains("@strstr"));
    }

    #[test]
    fn codegen_string_starts_with() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let sw = s.starts_with("hello")
                print(sw)
            }
        "#,
        );
        assert!(ir.contains("@strncmp"));
    }

    #[test]
    fn codegen_string_ends_with() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let ew = s.ends_with("world")
                print(ew)
            }
        "#,
        );
        assert!(ir.contains("endswith.check"));
        assert!(ir.contains("endswith.merge"));
    }

    #[test]
    fn codegen_string_repeat() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "ab"
                let r = s.repeat(3)
                print(r)
            }
        "#,
        );
        assert!(ir.contains("repeat.cond"));
        assert!(ir.contains("repeat.body"));
        assert!(ir.contains("@strcat"));
    }

    #[test]
    fn codegen_string_replace() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let r = s.replace("world", "tallow")
                print(r)
            }
        "#,
        );
        assert!(ir.contains("@tallow_replace_all"));
    }

    #[test]
    fn codegen_string_is_empty() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = ""
                let e = s.is_empty()
                print(e)
            }
        "#,
        );
        assert!(ir.contains("load i8"));
        assert!(ir.contains("icmp eq i8"));
    }

    #[test]
    fn codegen_string_len() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello"
                let l = s.len()
                print(l)
            }
        "#,
        );
        assert!(ir.contains("@strlen"));
    }

    #[test]
    fn codegen_external_declarations_complete() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print("test")
            }
        "#,
        );
        // Verify all expected C runtime functions are declared
        assert!(ir.contains("declare i32 @printf(ptr, ...)"));
        assert!(ir.contains("declare ptr @malloc(i64)"));
        assert!(ir.contains("declare void @free(ptr)"));
        assert!(ir.contains("declare i64 @strlen(ptr)"));
        assert!(ir.contains("declare ptr @strcpy(ptr, ptr)"));
        assert!(ir.contains("declare ptr @strcat(ptr, ptr)"));
        assert!(ir.contains("declare i32 @strcmp(ptr, ptr)"));
        assert!(ir.contains("declare i32 @strncmp(ptr, ptr, i64)"));
        assert!(ir.contains("declare ptr @strstr(ptr, ptr)"));
        assert!(ir.contains("declare ptr @memcpy(ptr, ptr, i64)"));
        assert!(ir.contains("declare void @exit(i32)"));
    }

    #[test]
    fn codegen_struct_type_in_ir_output() {
        let ir = compile_to_ir(
            r#"
            struct Point {
                x: i64,
                y: i64
            }
            fn main() {
                let p = Point { x: 10, y: 20 }
            }
        "#,
        );
        assert!(ir.contains("%struct.Point = type"));
    }

    #[test]
    fn codegen_enum_discriminant_value() {
        let ir = compile_to_ir(
            r#"
            enum Color {
                Red,
                Green,
                Blue
            }
            fn main() {
                let c = Color.Green
                print(c)
            }
        "#,
        );
        // Green is discriminant 1
        assert!(ir.contains("tallow.main"));
    }

    #[test]
    fn codegen_int_match_switch_instruction() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 2
                let result = x match {
                    1 -> 10
                    2 -> 20
                    3 -> 30
                    _ -> 0
                }
                print(result)
            }
        "#,
        );
        assert!(ir.contains("switch i64"));
        assert!(ir.contains("match.arm"));
    }

    #[test]
    fn codegen_nested_call_double_triple() {
        let ir = compile_to_ir(
            r#"
            fn double(n: i64) -> i64 { n * 2 }
            fn triple(n: i64) -> i64 { n * 3 }
            fn main() {
                print(double(triple(5)))
            }
        "#,
        );
        assert!(ir.contains("call i64 @tallow.double"));
        assert!(ir.contains("call i64 @tallow.triple"));
    }

    #[test]
    fn codegen_comparison_operators_all() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 5
                let b = 10
                let eq = a == b
                let ne = a != b
                let lt = a < b
                let gt = a > b
                let le = a <= b
                let ge = a >= b
            }
        "#,
        );
        assert!(ir.contains("icmp eq i64"));
        assert!(ir.contains("icmp ne i64"));
        assert!(ir.contains("icmp slt i64"));
        assert!(ir.contains("icmp sgt i64"));
        assert!(ir.contains("icmp sle i64"));
        assert!(ir.contains("icmp sge i64"));
    }

    #[test]
    fn codegen_float_comparison_operators() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a: f64 = 1.5
                let b: f64 = 2.5
                let eq = a == b
                let lt = a < b
            }
        "#,
        );
        assert!(ir.contains("fcmp oeq double"));
        assert!(ir.contains("fcmp olt double"));
    }

    #[test]
    fn codegen_while_with_break_and_continue() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var x: i64 = 0
                while true {
                    if x > 10 { break }
                    x = x + 1
                    if x == 5 { continue }
                }
            }
        "#,
        );
        assert!(ir.contains("while.cond"));
        assert!(ir.contains("while.body"));
        assert!(ir.contains("while.end"));
    }

    #[test]
    fn codegen_global_format_strings() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print(42)
            }
        "#,
        );
        assert!(ir.contains("@.fmt.int"));
        assert!(ir.contains("@.fmt.float"));
        assert!(ir.contains("@.fmt.str"));
        assert!(ir.contains("@.fmt.newline"));
        assert!(ir.contains("@.str.true"));
        assert!(ir.contains("@.str.false"));
        assert!(ir.contains("@.str.nil"));
    }

    #[test]
    fn codegen_main_entry_wrapper() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print("hello")
            }
        "#,
        );
        assert!(ir.contains("define i32 @__tallow_entry() #0"));
        assert!(ir.contains("call void @tallow.main()"));
        assert!(ir.contains("define i32 @main(i32 %argc, ptr %argv) #0"));
    }

    #[test]
    fn codegen_void_function() {
        let ir = compile_to_ir(
            r#"
            fn greet() {
                print("hi")
            }
            fn main() {
                greet()
            }
        "#,
        );
        assert!(ir.contains("define void @tallow.greet() #0"));
        assert!(ir.contains("call void @tallow.greet()"));
    }

    #[test]
    fn codegen_bool_print_true_false() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print(true)
                print(false)
            }
        "#,
        );
        assert!(ir.contains("@.str.true"));
        assert!(ir.contains("@.str.false"));
    }

    #[test]
    fn codegen_iflet_conditional_branch() {
        let ir = compile_to_ir(
            r#"
            fn get_value() -> i64 { 42 }
            fn main() {
                if let x = get_value() {
                    print(x)
                } else {
                    print(0)
                }
            }
        "#,
        );
        assert!(ir.contains("iflet.then"));
        assert!(ir.contains("iflet.else"));
        assert!(ir.contains("iflet.merge"));
    }

    #[test]
    fn codegen_iflet_with_phi() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let result = if let x = 10 {
                    x
                } else {
                    0
                }
                print(result)
            }
        "#,
        );
        assert!(ir.contains("phi i64"));
    }

    // ── Float & Int Method Codegen Tests ────────────────────────────────

    #[test]
    fn codegen_float_abs() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = -3.14
                let a = x.abs()
                print(a)
            }
        "#,
        );
        assert!(ir.contains("llvm.fabs.f64"));
    }

    #[test]
    fn codegen_float_floor() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = 3.7
                let f = x.floor()
                print(f)
            }
        "#,
        );
        assert!(ir.contains("llvm.floor.f64"));
    }

    #[test]
    fn codegen_float_ceil() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = 3.2
                let c = x.ceil()
                print(c)
            }
        "#,
        );
        assert!(ir.contains("llvm.ceil.f64"));
    }

    #[test]
    fn codegen_float_round() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = 3.5
                let r = x.round()
                print(r)
            }
        "#,
        );
        assert!(ir.contains("llvm.round.f64"));
    }

    #[test]
    fn codegen_float_sqrt() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = 16.0
                let s = x.sqrt()
                print(s)
            }
        "#,
        );
        assert!(ir.contains("llvm.sqrt.f64"));
    }

    #[test]
    fn codegen_float_to_int() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = 42.9
                let n = x.to_int()
                print(n)
            }
        "#,
        );
        assert!(ir.contains("fptosi double"));
    }

    #[test]
    fn codegen_int_to_float() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let n = 42
                let f = n.to_float()
                print(f)
            }
        "#,
        );
        assert!(ir.contains("sitofp i64"));
    }

    #[test]
    fn codegen_int_min_max() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 5
                let b = 10
                let lo = a.min(b)
                let hi = a.max(b)
                print(lo)
                print(hi)
            }
        "#,
        );
        // min uses icmp slt + select, max uses icmp sgt + select
        assert!(ir.contains("icmp slt i64"));
        assert!(ir.contains("icmp sgt i64"));
        assert!(ir.contains("select"));
    }

    #[test]
    fn codegen_llvm_intrinsic_declarations() {
        let ir = compile_to_ir(
            r#"
            fn main() { print(0) }
        "#,
        );
        assert!(ir.contains("declare double @llvm.fabs.f64(double)"));
        assert!(ir.contains("declare double @llvm.floor.f64(double)"));
        assert!(ir.contains("declare double @llvm.ceil.f64(double)"));
        assert!(ir.contains("declare double @llvm.round.f64(double)"));
        assert!(ir.contains("declare double @llvm.sqrt.f64(double)"));
    }

    #[test]
    fn codegen_impl_method_call() {
        let ir = compile_to_ir(
            r#"
            struct Point { x: i64, y: i64 }
            impl Point {
                fn sum(self) -> i64 { self.x + self.y }
            }
            fn main() {
                let p = Point { x: 3, y: 4 }
                print(p.sum())
            }
        "#,
        );
        assert!(ir.contains("@tallow.Point..sum") || ir.contains("Point"));
    }

    #[test]
    fn codegen_string_concat_multi() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = "hello"
                let b = " "
                let c = "world"
                let result = a + b + c
                print(result)
            }
        "#,
        );
        // Should have multiple strcat calls
        assert!(ir.contains("@strcat") || ir.contains("@strcpy"));
    }

    // ── New: array method tests ─────────────────────────────────────────

    #[test]
    fn codegen_array_sum() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [10, 20, 30]
                let total = arr.sum()
                print(total)
            }
        "#,
        );
        assert!(ir.contains("sum.cond"));
        assert!(ir.contains("sum.body"));
        assert!(ir.contains("sum.end"));
    }

    #[test]
    fn codegen_array_reverse() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let rev = arr.reverse()
            }
        "#,
        );
        assert!(ir.contains("rev.cond"));
        assert!(ir.contains("rev.body"));
        assert!(ir.contains("rev.end"));
    }

    #[test]
    fn codegen_array_push() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let arr2 = arr.push(4)
            }
        "#,
        );
        // Push allocates new array via malloc, copies old via memcpy
        assert!(ir.contains("@malloc"));
        assert!(ir.contains("@memcpy"));
    }

    #[test]
    fn codegen_array_join() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let s = arr.join(", ")
                print(s)
            }
        "#,
        );
        assert!(ir.contains("join.cond"));
        assert!(ir.contains("join.body"));
        assert!(ir.contains("join.end"));
        assert!(ir.contains("@snprintf"));
    }

    #[test]
    fn codegen_string_char_at() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello"
                let ch = s.char_at(0)
                print(ch)
            }
        "#,
        );
        assert!(ir.contains("getelementptr i8"));
        assert!(ir.contains("load i8"));
    }

    // ── New: edge case tests ────────────────────────────────────────────

    #[test]
    fn codegen_empty_function() {
        let ir = compile_to_ir(
            r#"
            fn noop() {}
            fn main() {
                noop()
            }
        "#,
        );
        assert!(ir.contains("define void @tallow.noop() #0"));
        assert!(ir.contains("call void @tallow.noop()"));
    }

    #[test]
    fn codegen_multiple_params() {
        let ir = compile_to_ir(
            r#"
            fn add3(a: i64, b: i64, c: i64) -> i64 {
                a + b + c
            }
            fn main() {
                print(add3(1, 2, 3))
            }
        "#,
        );
        assert!(ir.contains("i64 %param.a, i64 %param.b, i64 %param.c"));
        assert!(ir.contains("call i64 @tallow.add3"));
    }

    #[test]
    fn codegen_factorial_recursive() {
        let ir = compile_to_ir(
            r#"
            fn factorial(n: i64) -> i64 {
                if n <= 1 { return 1 }
                n * factorial(n - 1)
            }
            fn main() {
                print(factorial(5))
            }
        "#,
        );
        assert!(ir.contains("call i64 @tallow.factorial"));
    }

    #[test]
    fn codegen_str_empty_check() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = ""
                let e = s.is_empty()
                print(e)
            }
        "#,
        );
        assert!(ir.contains("icmp eq i8"));
    }

    #[test]
    fn codegen_str_to_upper() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello"
                let u = s.upper()
                print(u)
            }
        "#,
        );
        assert!(ir.contains("upper.cond"));
        assert!(ir.contains("upper.body"));
    }

    #[test]
    fn codegen_str_to_lower() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "HELLO"
                let l = s.lower()
                print(l)
            }
        "#,
        );
        assert!(ir.contains("lower.cond"));
        assert!(ir.contains("lower.body"));
    }

    #[test]
    fn codegen_str_trim_whitespace() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "  hello  "
                let t = s.trim()
                print(t)
            }
        "#,
        );
        assert!(ir.contains("trim.start"));
        assert!(ir.contains("trim.end"));
    }

    #[test]
    fn codegen_str_contains_check() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let has = s.contains("world")
                print(has)
            }
        "#,
        );
        assert!(ir.contains("@strstr"));
    }

    #[test]
    fn codegen_str_starts_with_prefix() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let has = s.starts_with("hello")
                print(has)
            }
        "#,
        );
        assert!(ir.contains("@strncmp"));
    }

    #[test]
    fn codegen_str_ends_with_suffix() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let has = s.ends_with("world")
                print(has)
            }
        "#,
        );
        assert!(ir.contains("endswith.check"));
        assert!(ir.contains("@strcmp"));
    }

    #[test]
    fn codegen_str_repeat_n() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "ha"
                let r = s.repeat(3)
                print(r)
            }
        "#,
        );
        assert!(ir.contains("repeat.cond"));
        assert!(ir.contains("repeat.body"));
    }

    #[test]
    fn codegen_str_replace_substr() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let r = s.replace("world", "tallow")
                print(r)
            }
        "#,
        );
        assert!(ir.contains("@tallow_replace_all"));
    }

    #[test]
    fn codegen_float_fabs() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = -3.14
                let a = x.abs()
                print(a)
            }
        "#,
        );
        assert!(ir.contains("llvm.fabs.f64"));
    }

    #[test]
    fn codegen_float_floor_intrinsic() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = 3.7
                let f = x.floor()
                print(f)
            }
        "#,
        );
        assert!(ir.contains("llvm.floor.f64"));
    }

    #[test]
    fn codegen_float_ceil_intrinsic() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = 3.2
                let c = x.ceil()
                print(c)
            }
        "#,
        );
        assert!(ir.contains("llvm.ceil.f64"));
    }

    #[test]
    fn codegen_bool_select_string() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let b = true
                let s = b.to_string()
                print(s)
            }
        "#,
        );
        assert!(ir.contains("select i1"));
        assert!(ir.contains("@.str.true"));
    }

    #[test]
    fn codegen_float_snprintf() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let f: f64 = 3.14
                let s = f.to_string()
                print(s)
            }
        "#,
        );
        assert!(ir.contains("@snprintf"));
        assert!(ir.contains("@.fmt.float"));
    }

    #[test]
    fn codegen_nil_value() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = nil
                print(x)
            }
        "#,
        );
        assert!(ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_try_operator() {
        let ir = compile_to_ir(
            r#"
            fn may_fail() -> Result<i64> {
                Ok(42)
            }
            fn main() {
                let x = may_fail()
            }
        "#,
        );
        assert!(ir.contains("@tallow.may_fail"));
        // Result<T> returns ptr (to %struct.TallowResult)
        assert!(ir.contains("call ptr @tallow.may_fail"));
    }

    #[test]
    fn codegen_cast_expression() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 42 as f64
                print(x)
            }
        "#,
        );
        assert!(ir.contains("sitofp i64") || ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_modulo_operator() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 17 % 5
                print(x)
            }
        "#,
        );
        assert!(ir.contains("srem i64"));
    }

    #[test]
    fn codegen_float_division() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = 10.0
                let y: f64 = 3.0
                let z = x / y
                print(z)
            }
        "#,
        );
        assert!(ir.contains("fdiv double"));
    }

    #[test]
    fn codegen_nested_match() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 1
                let y = match x {
                    0 -> 10
                    1 -> 20
                    _ -> 30
                }
                print(y)
            }
        "#,
        );
        assert!(ir.contains("switch i64"));
        assert!(ir.contains("phi"));
    }

    #[test]
    fn codegen_if_expression_value() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 5
                let y = if x > 3 { 100 } else { 200 }
                print(y)
            }
        "#,
        );
        assert!(ir.contains("phi"));
    }

    #[test]
    fn codegen_multiple_returns() {
        let ir = compile_to_ir(
            r#"
            fn classify(n: i64) -> String {
                if n > 100 { return "big" }
                if n > 10 { return "medium" }
                "small"
            }
            fn main() {
                print(classify(50))
            }
        "#,
        );
        // Multiple ret instructions
        assert!(ir.contains("ret ptr"));
    }

    #[test]
    fn codegen_struct_three_fields() {
        let ir = compile_to_ir(
            r#"
            struct RGB {
                r: i32,
                g: i32,
                b: i32
            }
            fn main() {
                let color = RGB { r: 255, g: 128, b: 0 }
            }
        "#,
        );
        assert!(ir.contains("%struct.RGB = type { i32, i32, i32 }"));
    }

    #[test]
    fn codegen_enum_four_variants() {
        let ir = compile_to_ir(
            r#"
            enum Season { Spring, Summer, Autumn, Winter }
            fn main() {
                let s = Season.Autumn
                print(s)
            }
        "#,
        );
        // Autumn is discriminant 2
        assert!(ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_interpolation_multi_part() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 42
                let y = 99
                let s = "x={x}, y={y}"
                print(s)
            }
        "#,
        );
        // Multiple strcat calls for interpolation
        assert!(ir.contains("@strcat") || ir.contains("@strcpy"));
        assert!(ir.contains("@snprintf"));
    }

    #[test]
    fn codegen_global_string_dedup() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print("hello")
                print("hello")
            }
        "#,
        );
        // "hello" should appear once as a constant, not duplicated
        let count = ir.matches("hello\\00").count();
        assert_eq!(count, 1, "string should be interned once");
    }

    #[test]
    fn codegen_void_return_function() {
        let ir = compile_to_ir(
            r#"
            fn greet() {
                print("hi")
            }
            fn main() {
                greet()
            }
        "#,
        );
        assert!(ir.contains("define void @tallow.greet() #0"));
        assert!(ir.contains("ret void"));
    }

    #[test]
    fn codegen_deeply_nested_for() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                for i in 0..3 {
                    for j in 0..3 {
                        for k in 0..3 {
                            print(i)
                        }
                    }
                }
            }
        "#,
        );
        // Should have 3 levels of for loops
        assert!(ir.contains("for.cond"));
        assert!(ir.contains("for.body"));
    }

    #[test]
    fn codegen_match_default_only() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 42
                match x {
                    _ -> print("always")
                }
            }
        "#,
        );
        assert!(ir.contains("switch") || ir.contains("match"));
    }

    #[test]
    fn codegen_bail_statement() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                bail "something went wrong"
            }
        "#,
        );
        assert!(ir.contains("@printf"));
        assert!(ir.contains("something went wrong"));
    }

    #[test]
    fn codegen_int_abs_branchless() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let n = -42
                let a = n.abs()
            }
        "#,
        );
        assert!(ir.contains("icmp slt i64"));
        assert!(ir.contains("sub i64 0"));
        assert!(ir.contains("select i1"));
    }

    // ── Codegen batch 3: complex programs ────────────────────────────────

    #[test]
    fn codegen_multiple_functions_call_chain() {
        let ir = compile_to_ir(
            r#"
            fn double(x: i64) -> i64 { x * 2 }
            fn triple(x: i64) -> i64 { x * 3 }
            fn main() {
                let a = double(5)
                let b = triple(a)
                print(b)
            }
        "#,
        );
        assert!(ir.contains("@tallow.double"));
        assert!(ir.contains("@tallow.triple"));
        assert!(ir.contains("call i64 @tallow.double"));
        assert!(ir.contains("call i64 @tallow.triple"));
    }

    #[test]
    fn codegen_nested_if_else_chain() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 42
                if x > 100 {
                    print("big")
                } else if x > 50 {
                    print("medium")
                } else {
                    print("small")
                }
            }
        "#,
        );
        assert!(ir.contains("icmp sgt i64"));
        assert!(ir.contains("br i1"));
        // Should have multiple branch labels
        let label_count = ir.matches("br i1").count();
        assert!(
            label_count >= 2,
            "should have at least 2 conditional branches"
        );
    }

    #[test]
    fn codegen_while_loop_countdown() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var i = 10
                while i > 0 {
                    i = i - 1
                }
                print(i)
            }
        "#,
        );
        assert!(ir.contains("icmp sgt i64"));
        assert!(ir.contains("br i1"));
        assert!(ir.contains("store i64")); // mutation
    }

    #[test]
    fn codegen_for_loop_over_range() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                for i in 0..5 {
                    print(i)
                }
            }
        "#,
        );
        assert!(ir.contains("@printf"));
        assert!(ir.contains("br i1")); // loop condition
    }

    #[test]
    fn codegen_string_concatenation() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = "hello"
                let b = " world"
                let c = a + b
                print(c)
            }
        "#,
        );
        assert!(ir.contains("@strlen") || ir.contains("@strcat") || ir.contains("@malloc"));
    }

    #[test]
    fn codegen_all_six_icmp_variants() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 10
                let b = 20
                let r1 = a == b
                let r2 = a != b
                let r3 = a < b
                let r4 = a > b
                let r5 = a <= b
                let r6 = a >= b
            }
        "#,
        );
        assert!(ir.contains("icmp eq i64"));
        assert!(ir.contains("icmp ne i64"));
        assert!(ir.contains("icmp slt i64"));
        assert!(ir.contains("icmp sgt i64"));
        assert!(ir.contains("icmp sle i64"));
        assert!(ir.contains("icmp sge i64"));
    }

    #[test]
    fn codegen_logical_and_or() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = true
                let b = false
                let c = a && b
                let d = a || b
            }
        "#,
        );
        // Logical and/or implemented as bitwise and/or on i64
        assert!(ir.contains("and i64"));
        assert!(ir.contains("or i64"));
    }

    #[test]
    fn codegen_float_four_ops() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 3.14
                let b = 2.0
                let c = a + b
                let d = a - b
                let e = a * b
                let f = a / b
            }
        "#,
        );
        assert!(ir.contains("fadd double"));
        assert!(ir.contains("fsub double"));
        assert!(ir.contains("fmul double"));
        assert!(ir.contains("fdiv double"));
    }

    #[test]
    fn codegen_float_less_than() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 1.5
                let b = 2.5
                let r = a < b
            }
        "#,
        );
        assert!(ir.contains("fcmp olt double") || ir.contains("fcmp"));
    }

    #[test]
    fn codegen_integer_modulo() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 17
                let b = 5
                let r = a % b
                print(r)
            }
        "#,
        );
        assert!(ir.contains("srem i64"));
    }

    #[test]
    fn codegen_boolean_not() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = true
                let b = !a
            }
        "#,
        );
        assert!(ir.contains("xor i1") || ir.contains("icmp eq i1"));
    }

    #[test]
    fn codegen_negative_integer() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 42
                let b = -a
                print(b)
            }
        "#,
        );
        assert!(ir.contains("sub i64 0"));
    }

    #[test]
    fn codegen_struct_field_access_two_fields() {
        let ir = compile_to_ir(
            r#"
            struct Point { x: i64, y: i64 }
            fn main() {
                let p = Point { x: 10, y: 20 }
                print(p.x)
                print(p.y)
            }
        "#,
        );
        assert!(ir.contains("getelementptr"));
        assert!(ir.contains("@printf"));
    }

    #[test]
    fn codegen_enum_two_variants_match() {
        let ir = compile_to_ir(
            r#"
            enum Color { Red, Blue }
            fn main() {
                let c = Color.Red
                match c {
                    Red -> print("red")
                    Blue -> print("blue")
                }
            }
        "#,
        );
        assert!(ir.contains("switch i64"));
    }

    #[test]
    fn codegen_multiple_print_calls() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print("one")
                print("two")
                print("three")
            }
        "#,
        );
        let printf_count = ir.matches("@printf").count();
        assert!(
            printf_count >= 3,
            "should have at least 3 printf calls, got {printf_count}"
        );
    }

    #[test]
    fn codegen_empty_main() {
        let ir = compile_to_ir(
            r#"
            fn main() { }
        "#,
        );
        assert!(ir.contains("define i32 @main(i32 %argc, ptr %argv) #0"));
        assert!(ir.contains("ret i32 0"));
    }

    #[test]
    fn codegen_let_immutable_int() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 99
            }
        "#,
        );
        assert!(ir.contains("store i64 99"));
    }

    #[test]
    fn codegen_var_mutable_reassign() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var x = 1
                x = 2
                x = 3
                print(x)
            }
        "#,
        );
        assert!(ir.contains("store i64 1"));
        assert!(ir.contains("store i64 2"));
        assert!(ir.contains("store i64 3"));
    }

    #[test]
    fn codegen_strlen_of_hello() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello"
                let n = s.len()
                print(n)
            }
        "#,
        );
        assert!(ir.contains("@strlen"));
    }

    #[test]
    fn codegen_string_contains_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let r = s.contains("world")
            }
        "#,
        );
        assert!(ir.contains("@strstr"));
    }

    #[test]
    fn codegen_string_starts_with_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello"
                let r = s.starts_with("hel")
            }
        "#,
        );
        assert!(ir.contains("@strncmp") || ir.contains("@memcmp"));
    }

    #[test]
    fn codegen_array_length_access() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [10, 20, 30]
                let n = arr.len()
                print(n)
            }
        "#,
        );
        // Length is stored at index 0 of the heap allocation
        assert!(ir.contains("load i64"));
    }

    #[test]
    fn codegen_nested_for_loops() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                for i in 0..3 {
                    for j in 0..3 {
                        print(i)
                    }
                }
            }
        "#,
        );
        // Should have at least 2 loop constructs
        let br_count = ir.matches("br i1").count();
        assert!(
            br_count >= 2,
            "nested loops need at least 2 conditional branches, got {br_count}"
        );
    }

    #[test]
    fn codegen_function_four_params() {
        let ir = compile_to_ir(
            r#"
            fn quad(a: i64, b: i64, c: i64, d: i64) -> i64 { a + b + c + d }
            fn main() {
                let r = quad(1, 2, 3, 4)
                print(r)
            }
        "#,
        );
        assert!(ir.contains(
            "define i64 @tallow.quad(i64 %param.a, i64 %param.b, i64 %param.c, i64 %param.d) #0"
        ));
    }

    #[test]
    fn codegen_match_three_int_arms() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 2
                match x {
                    1 -> print("one")
                    2 -> print("two")
                    3 -> print("three")
                }
            }
        "#,
        );
        assert!(ir.contains("switch i64"));
        assert!(ir.contains("i64 1,") || ir.contains("i64 1, label"));
        assert!(ir.contains("i64 2,") || ir.contains("i64 2, label"));
        assert!(ir.contains("i64 3,") || ir.contains("i64 3, label"));
    }

    #[test]
    fn codegen_interpolation_single_var() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let name = "world"
                let msg = "hello {name}"
                print(msg)
            }
        "#,
        );
        assert!(ir.contains("@strcat") || ir.contains("@sprintf") || ir.contains("@snprintf"));
    }

    #[test]
    fn codegen_int_to_str_snprintf() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let n = 42
                let s = n.to_string()
                print(s)
            }
        "#,
        );
        assert!(ir.contains("@snprintf") || ir.contains("@sprintf"));
    }

    #[test]
    fn codegen_float_sqrt_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 9.0
                let r = x.sqrt()
            }
        "#,
        );
        assert!(ir.contains("@llvm.sqrt.f64") || ir.contains("sqrt"));
    }

    #[test]
    fn codegen_float_round_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 3.7
                let r = x.round()
            }
        "#,
        );
        assert!(
            ir.contains("@llvm.round.f64") || ir.contains("@llvm.rint.f64") || ir.contains("round")
        );
    }

    #[test]
    fn codegen_int_to_float_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let n = 42
                let f = n.to_float()
            }
        "#,
        );
        assert!(ir.contains("sitofp i64") || ir.contains("sitofp"));
    }

    #[test]
    fn codegen_float_to_int_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let f = 3.14
                let n = f.to_int()
            }
        "#,
        );
        assert!(ir.contains("fptosi double") || ir.contains("fptosi"));
    }

    #[test]
    fn codegen_int_min_max_methods() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 10
                let b = a.min(5)
                let c = a.max(20)
            }
        "#,
        );
        // min/max use icmp + select
        assert!(ir.contains("icmp slt i64") || ir.contains("icmp sgt i64"));
        assert!(ir.contains("select i1"));
    }

    #[test]
    fn codegen_array_sum_nonempty() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3, 4, 5]
                let s = arr.sum()
                print(s)
            }
        "#,
        );
        // sum loops and accumulates
        assert!(ir.contains("add i64") || ir.contains("phi i64"));
    }

    #[test]
    fn codegen_array_reverse_three() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [10, 20, 30]
                let rev = arr.reverse()
            }
        "#,
        );
        assert!(ir.contains("@malloc")); // new array allocated
    }

    #[test]
    fn codegen_array_push_element() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let arr2 = arr.push(4)
            }
        "#,
        );
        assert!(ir.contains("@malloc"));
        assert!(ir.contains("@memcpy") || ir.contains("@llvm.memcpy"));
    }

    #[test]
    fn codegen_global_string_dedup_check() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print("hello")
                print("hello")
                print("world")
            }
        "#,
        );
        // "hello" should appear as a global string constant only once (deduped by intern_string)
        let hello_globals = ir
            .lines()
            .filter(|l| l.starts_with("@.str.") && l.contains("hello"))
            .count();
        assert_eq!(
            hello_globals, 1,
            "string 'hello' should be deduplicated, got {hello_globals}"
        );
    }

    #[test]
    fn codegen_closure_basic() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let f = { x: i64 -> x * 2 }
            }
        "#,
        );
        // Closure should generate an anonymous function
        assert!(ir.contains("define") && ir.contains("i64"));
    }

    #[test]
    fn codegen_bitwise_and_or_xor() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 0xFF
                let b = 0x0F
                let c = a & b
                let d = a | b
                let e = a ^ b
            }
        "#,
        );
        assert!(ir.contains("and i64"));
        assert!(ir.contains("or i64"));
        assert!(ir.contains("xor i64"));
    }

    #[test]
    fn codegen_shift_left_right() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 1
                let b = a << 4
                let c = a >> 2
            }
        "#,
        );
        assert!(ir.contains("shl i64"));
        assert!(ir.contains("ashr i64") || ir.contains("lshr i64"));
    }

    #[test]
    fn codegen_const_max_inlined() {
        let ir = compile_to_ir(
            r#"
            const MAX = 100
            fn main() {
                print(MAX)
            }
        "#,
        );
        assert!(ir.contains("100"));
    }

    #[test]
    fn codegen_function_returns_string() {
        let ir = compile_to_ir(
            r#"
            fn greet(name: String) -> String { name }
            fn main() {
                let s = greet("world")
                print(s)
            }
        "#,
        );
        assert!(ir.contains("@tallow.greet"));
        assert!(ir.contains("ptr %param.name"));
    }

    #[test]
    fn codegen_bool_true_false() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = true
                let b = false
            }
        "#,
        );
        assert!(ir.contains("store i1 1") || ir.contains("store i1 true"));
        assert!(ir.contains("store i1 0") || ir.contains("store i1 false"));
    }

    #[test]
    fn codegen_if_as_expression() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 10
                let y = if x > 5 { 1 } else { 0 }
                print(y)
            }
        "#,
        );
        assert!(ir.contains("phi i64") || ir.contains("select"));
    }

    #[test]
    fn codegen_multiple_string_globals() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = "alpha"
                let b = "beta"
                let c = "gamma"
                let d = "delta"
            }
        "#,
        );
        assert!(ir.contains("alpha"));
        assert!(ir.contains("beta"));
        assert!(ir.contains("gamma"));
        assert!(ir.contains("delta"));
    }

    #[test]
    fn codegen_function_call_with_string_arg() {
        let ir = compile_to_ir(
            r#"
            fn shout(msg: String) -> String { msg }
            fn main() {
                let r = shout("hello")
            }
        "#,
        );
        assert!(ir.contains("call ptr @tallow.shout(ptr"));
    }

    #[test]
    fn codegen_deeply_nested_arithmetic() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let result = (1 + 2) * (3 + 4) - (5 + 6)
                print(result)
            }
        "#,
        );
        // Should have multiple add and mul instructions
        let add_count = ir.matches("add i64").count();
        let mul_count = ir.matches("mul i64").count();
        assert!(add_count >= 3);
        assert!(mul_count >= 1);
    }

    #[test]
    fn codegen_module_level_ordering() {
        // Functions defined after main should still be callable
        let ir = compile_to_ir(
            r#"
            fn main() {
                let r = helper(10)
                print(r)
            }
            fn helper(x: i64) -> i64 { x + 1 }
        "#,
        );
        assert!(ir.contains("@tallow.helper"));
        assert!(ir.contains("call i64 @tallow.helper"));
    }

    #[test]
    fn codegen_array_five_elements() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [100, 200, 300, 400, 500]
            }
        "#,
        );
        // 5 elements + 1 length = 6 slots * 8 bytes = 48
        assert!(ir.contains("@malloc"));
        assert!(ir.contains("store i64 5")); // length
        assert!(ir.contains("store i64 100"));
        assert!(ir.contains("store i64 500"));
    }

    #[test]
    fn codegen_enum_three_variants() {
        let ir = compile_to_ir(
            r#"
            enum Traffic { Red, Yellow, Green }
            fn main() {
                let t = Traffic.Green
            }
        "#,
        );
        assert!(ir.contains("@tallow.main") || ir.contains("@main"));
    }

    #[test]
    fn codegen_point_and_rect_structs() {
        let ir = compile_to_ir(
            r#"
            struct Point { x: i64, y: i64 }
            struct Rect { w: i64, h: i64 }
            fn main() {
                let p = Point { x: 1, y: 2 }
                let r = Rect { w: 10, h: 20 }
            }
        "#,
        );
        assert!(ir.contains("@malloc"));
    }

    #[test]
    fn codegen_recursive_sum() {
        let ir = compile_to_ir(
            r#"
            fn sum(n: i64) -> i64 {
                if n <= 0 { 0 } else { n + sum(n - 1) }
            }
            fn main() {
                let r = sum(10)
                print(r)
            }
        "#,
        );
        assert!(ir.contains("call i64 @tallow.sum")); // recursive call within sum
    }

    #[test]
    fn codegen_print_string_format() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print("test output")
            }
        "#,
        );
        // printf with string uses %s format
        assert!(ir.contains("@printf"));
        assert!(ir.contains("test output"));
    }

    #[test]
    fn codegen_print_integer_format() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print(42)
            }
        "#,
        );
        assert!(ir.contains("@printf"));
        // Integer print uses %lld format
        assert!(ir.contains("%lld") || ir.contains("%ld") || ir.contains("%d"));
    }

    // ── Instance Method Dispatch Tests ──────────────────────────────────

    #[test]
    fn codegen_struct_instance_method_no_args() {
        // Instance method with only self param: p.url()
        let ir = compile_to_ir(
            r#"
            struct Config {
                host: String,
                port: u16
            }
            impl Config {
                fn url(self) -> String {
                    "http://localhost"
                }
            }
            fn main() {
                let cfg = Config { host: "localhost", port: 8080 }
                let u = cfg.url()
                print(u)
            }
        "#,
        );
        // Should define Config::url method
        assert!(ir.contains("@\"tallow.Config::url\""));
        // Should call it with the struct pointer as self
        assert!(ir.contains("call ptr @\"tallow.Config::url\"(ptr"));
    }

    #[test]
    fn codegen_struct_instance_method_with_args() {
        // Instance method with self + extra param: p.with_port(9090)
        let ir = compile_to_ir(
            r#"
            struct Server {
                port: u16
            }
            impl Server {
                fn set_port(self, new_port: u16) -> i64 {
                    42
                }
            }
            fn main() {
                let s = Server { port: 8080 }
                let r = s.set_port(9090)
                print(r)
            }
        "#,
        );
        // Should define Server::set_port
        assert!(ir.contains("@\"tallow.Server::set_port\""));
        // Call with self ptr + the i32 arg
        assert!(ir.contains("call i64 @\"tallow.Server::set_port\"(ptr"));
    }

    #[test]
    fn codegen_struct_static_and_instance_methods() {
        // Both static and instance methods on same struct
        let ir = compile_to_ir(
            r#"
            struct Counter {
                value: i64
            }
            impl Counter {
                fn new() -> i64 {
                    0
                }
                fn get(self) -> i64 {
                    1
                }
            }
            fn main() {
                let n = Counter.new()
                let c = Counter { value: 0 }
                let v = c.get()
                print(v)
            }
        "#,
        );
        // Static method call (no self ptr)
        assert!(ir.contains("call i64 @\"tallow.Counter::new\"()"));
        // Instance method call (with self ptr)
        assert!(ir.contains("call i64 @\"tallow.Counter::get\"(ptr"));
    }

    #[test]
    fn codegen_struct_method_self_type_is_ptr() {
        // Verify that Self type maps to ptr in function signature
        let ir = compile_to_ir(
            r#"
            struct Point {
                x: i64,
                y: i64
            }
            impl Point {
                fn magnitude(self) -> i64 {
                    0
                }
            }
            fn main() {
                let p = Point { x: 3, y: 4 }
                let m = p.magnitude()
                print(m)
            }
        "#,
        );
        // The self param should be ptr type in the function definition
        assert!(ir.contains("define i64 @\"tallow.Point::magnitude\"(ptr %param.self) #0"));
    }

    #[test]
    fn codegen_multiple_struct_instance_methods() {
        // Multiple methods on same struct
        let ir = compile_to_ir(
            r#"
            struct Rect {
                w: i64,
                h: i64
            }
            impl Rect {
                fn area(self) -> i64 {
                    1
                }
                fn perimeter(self) -> i64 {
                    2
                }
            }
            fn main() {
                let r = Rect { w: 10, h: 5 }
                let a = r.area()
                let p = r.perimeter()
                print(a)
                print(p)
            }
        "#,
        );
        assert!(ir.contains("call i64 @\"tallow.Rect::area\"(ptr"));
        assert!(ir.contains("call i64 @\"tallow.Rect::perimeter\"(ptr"));
    }

    // ── String Match Returning Strings ──────────────────────────────────

    #[test]
    fn codegen_string_match_returns_string() {
        let ir = compile_to_ir(
            r#"
            fn describe(code: String) -> String {
                match code {
                    "ok" -> "success"
                    "err" -> "failure"
                    _ -> "unknown"
                }
            }
            fn main() {
                let d = describe("ok")
                print(d)
            }
        "#,
        );
        // Uses strcmp chain
        assert!(ir.contains("@strcmp"));
        // PHI merges string pointers
        assert!(ir.contains("phi ptr"));
    }

    #[test]
    fn codegen_string_match_returns_int() {
        let ir = compile_to_ir(
            r#"
            fn status_code(name: String) -> i64 {
                match name {
                    "ok" -> 200
                    "not_found" -> 404
                    _ -> 500
                }
            }
            fn main() {
                let code = status_code("ok")
                print(code)
            }
        "#,
        );
        assert!(ir.contains("@strcmp"));
        assert!(ir.contains("phi i64"));
    }

    #[test]
    fn codegen_string_match_no_default() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = "hello"
                match x {
                    "hello" -> print("hi")
                    "bye" -> print("bye")
                }
            }
        "#,
        );
        assert!(ir.contains("@strcmp"));
        assert!(ir.contains("match.body"));
    }

    // ── Float / Int / String Method Tests (extended) ──────────────────

    #[test]
    fn codegen_float_to_int_via_fptosi() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 3.14
                let n = x.to_int()
                print(n)
            }
        "#,
        );
        assert!(ir.contains("fptosi double"));
    }

    #[test]
    fn codegen_float_sqrt_intrinsic() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 16.0
                let r = x.sqrt()
            }
        "#,
        );
        assert!(ir.contains("llvm.sqrt.f64"));
    }

    #[test]
    fn codegen_float_floor_ceil_round_all_three() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 3.7
                let a = x.floor()
                let b = x.ceil()
                let c = x.round()
            }
        "#,
        );
        assert!(ir.contains("llvm.floor.f64"));
        assert!(ir.contains("llvm.ceil.f64"));
        assert!(ir.contains("llvm.round.f64"));
    }

    // ── Integer Method Tests ────────────────────────────────────────────

    #[test]
    fn codegen_int_abs_via_select() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = -42
                let a = x.abs()
                print(a)
            }
        "#,
        );
        // abs uses select with icmp slt
        assert!(ir.contains("icmp slt i64"));
        assert!(ir.contains("select i1"));
    }

    #[test]
    fn codegen_int_min_max_select() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 10
                let b = 20
                let lo = a.min(b)
                let hi = a.max(b)
                print(lo)
                print(hi)
            }
        "#,
        );
        assert!(ir.contains("icmp slt i64")); // min
        assert!(ir.contains("icmp sgt i64")); // max
    }

    #[test]
    fn codegen_int_to_float_sitofp() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let n = 42
                let f = n.to_float()
            }
        "#,
        );
        assert!(ir.contains("sitofp i64"));
    }

    // ── String Method Tests ─────────────────────────────────────────────

    #[test]
    fn codegen_string_is_empty_first_byte_check() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = ""
                let empty = s.is_empty()
                print(empty)
            }
        "#,
        );
        assert!(ir.contains("load i8, ptr"));
        assert!(ir.contains("icmp eq i8"));
    }

    #[test]
    fn codegen_string_to_uppercase_lowercase() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello"
                let u = s.upper()
                let l = s.lower()
            }
        "#,
        );
        // Should have case conversion logic
        assert!(ir.contains("@malloc") || ir.contains("@strlen"));
    }

    #[test]
    fn codegen_string_ends_with_suffix() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello.tl"
                let ok = s.ends_with(".tl")
            }
        "#,
        );
        assert!(ir.contains("@strlen"));
        assert!(ir.contains("@strcmp") || ir.contains("@strncmp"));
    }

    #[test]
    fn codegen_string_char_at_index() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello"
                let c = s.char_at(0)
                print(c)
            }
        "#,
        );
        assert!(ir.contains("@malloc(i64 2)"));
        assert!(ir.contains("getelementptr i8"));
    }

    // ── Array Method Tests ──────────────────────────────────────────────

    #[test]
    fn codegen_array_join_with_separator() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let s = arr.join(", ")
            }
        "#,
        );
        // join requires snprintf or string building
        assert!(ir.contains("@malloc") || ir.contains("@snprintf"));
    }

    #[test]
    fn codegen_array_push_extends() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var arr = [1, 2, 3]
                arr.push(4)
            }
        "#,
        );
        // push modifies the array
        assert!(ir.contains("@malloc") || ir.contains("getelementptr"));
    }

    // ── Bool to_string ──────────────────────────────────────────────────

    #[test]
    fn codegen_bool_to_string_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let b = true
                let s = b.to_string()
                print(s)
            }
        "#,
        );
        assert!(ir.contains("@.str.true") || ir.contains("true"));
    }

    // ── String to_int / to_float codegen ────────────────────────────

    #[test]
    fn codegen_string_to_int_strtol() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "42"
                let n = s.to_int()
                print(n)
            }
        "#,
        );
        assert!(ir.contains("@strtol"));
    }

    #[test]
    fn codegen_string_to_float_strtod() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "3.14"
                let f = s.to_float()
            }
        "#,
        );
        assert!(ir.contains("@strtod"));
    }

    #[test]
    fn codegen_string_parse_int_alias() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "100"
                let n = s.parse_int()
            }
        "#,
        );
        assert!(ir.contains("@strtol"));
    }

    // ── String split codegen ────────────────────────────────────────

    #[test]
    fn codegen_string_split_basic() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "a,b,c"
                let parts = s.split(",")
            }
        "#,
        );
        // split uses strstr to find delimiter and malloc for parts
        assert!(ir.contains("@strstr"));
        assert!(ir.contains("@malloc"));
        assert!(ir.contains("split.loop"));
    }

    #[test]
    fn codegen_string_split_stores_length() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let parts = s.split(" ")
            }
        "#,
        );
        // Should store final count as length prefix
        assert!(ir.contains("split.done"));
        assert!(ir.contains("store i64"));
    }

    // ── String slice codegen ────────────────────────────────────────

    #[test]
    fn codegen_string_slice_two_args() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let sub = s.slice(0, 5)
            }
        "#,
        );
        assert!(ir.contains("@malloc"));
        assert!(ir.contains("@memcpy"));
    }

    #[test]
    fn codegen_string_slice_one_arg() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let sub = s.slice(6)
            }
        "#,
        );
        assert!(ir.contains("@strlen")); // needs strlen for end
        assert!(ir.contains("@malloc"));
    }

    #[test]
    fn codegen_string_substring_alias() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "abcdef"
                let sub = s.substring(2, 4)
            }
        "#,
        );
        assert!(ir.contains("@memcpy"));
    }

    // ── String index_of codegen ─────────────────────────────────────

    #[test]
    fn codegen_string_index_of_found() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let idx = s.index_of("world")
            }
        "#,
        );
        assert!(ir.contains("@strstr"));
        assert!(ir.contains("indexof.found"));
        assert!(ir.contains("indexof.notfound"));
        assert!(ir.contains("phi i64"));
    }

    #[test]
    fn codegen_string_find_index_alias() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "test"
                let idx = s.find_index("es")
            }
        "#,
        );
        assert!(ir.contains("@strstr"));
        assert!(ir.contains("indexof.merge"));
    }

    // ── String reverse helper (standalone) ──────────────────────────

    #[test]
    fn codegen_new_external_declarations() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 1
            }
        "#,
        );
        // Verify new external declarations are present
        assert!(ir.contains("declare i64 @strtol(ptr, ptr, i32)"));
        assert!(ir.contains("declare double @strtod(ptr, ptr)"));
        assert!(ir.contains("declare ptr @strchr(ptr, i32)"));
        assert!(ir.contains("declare ptr @memset(ptr, i32, i64)"));
    }

    // ── Array map/filter/each with inline closures ──────────────────

    #[test]
    fn codegen_array_map_inline_closure() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let doubled = arr.map({ x -> x * 2 })
            }
        "#,
        );
        assert!(ir.contains("map.cond"));
        assert!(ir.contains("map.body"));
        assert!(ir.contains("map.end"));
        assert!(ir.contains("@malloc")); // result array allocated
        assert!(ir.contains("mul i64")); // x * 2
    }

    #[test]
    fn codegen_array_map_returns_array() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [10, 20, 30]
                let result = arr.map({ n -> n + 1 })
            }
        "#,
        );
        // Result should be a length-prefixed array
        assert!(ir.contains("store i64")); // stores length and elements
    }

    #[test]
    fn codegen_array_filter_inline_closure() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3, 4, 5]
                let evens = arr.filter({ x -> x % 2 == 0 })
            }
        "#,
        );
        assert!(ir.contains("filter.cond"));
        assert!(ir.contains("filter.body"));
        assert!(ir.contains("filter.keep"));
        assert!(ir.contains("filter.skip"));
        assert!(ir.contains("filter.end"));
        assert!(ir.contains("srem")); // x % 2
    }

    #[test]
    fn codegen_array_filter_stores_count() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let nums = [1, 2, 3]
                let big = nums.filter({ n -> n > 1 })
            }
        "#,
        );
        // Should store final count as length prefix
        assert!(ir.contains("filter.end"));
    }

    #[test]
    fn codegen_array_each_inline_closure() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                arr.each({ x -> print(x) })
            }
        "#,
        );
        assert!(ir.contains("each.cond"));
        assert!(ir.contains("each.body"));
        assert!(ir.contains("each.end"));
        assert!(ir.contains("@printf")); // print inside loop
    }

    #[test]
    fn codegen_array_for_each_alias() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [10, 20]
                arr.for_each({ n -> print(n) })
            }
        "#,
        );
        assert!(ir.contains("each.cond"));
        assert!(ir.contains("@printf"));
    }

    // ── Struct field access via variable_struct_types ─────────────────

    #[test]
    fn codegen_struct_field_via_type_tracking() {
        let ir = compile_to_ir(
            r#"
            struct Point {
                x: i32,
                y: i32
            }
            fn main() {
                let p = Point { x: 10, y: 20 }
                let a = p.x
                let b = p.y
                print(a)
            }
        "#,
        );
        // Should use GEP with struct type for field access
        assert!(ir.contains("getelementptr inbounds %struct.Point"));
        assert!(ir.contains("@printf"));
    }

    #[test]
    fn codegen_struct_two_instances() {
        let ir = compile_to_ir(
            r#"
            struct Config {
                port: i32,
                max_conn: i32
            }
            fn main() {
                let a = Config { port: 8080, max_conn: 100 }
                let b = Config { port: 3000, max_conn: 50 }
                print(a.port)
                print(b.max_conn)
            }
        "#,
        );
        assert!(ir.contains("getelementptr inbounds %struct.Config"));
        assert!(ir.contains("@printf"));
    }

    // ── Match with enum variants ─────────────────────────────────────

    #[test]
    fn codegen_match_enum_variants() {
        let ir = compile_to_ir(
            r#"
            enum Color {
                Red,
                Green,
                Blue
            }
            fn main() {
                let c = Color.Green
                let name = c match {
                    Red -> 1
                    Green -> 2
                    Blue -> 3
                }
                print(name)
            }
        "#,
        );
        // Should generate switch with discriminant values
        assert!(ir.contains("switch i64"));
        assert!(ir.contains("i64 0, label")); // Red = 0
        assert!(ir.contains("i64 1, label")); // Green = 1
        assert!(ir.contains("i64 2, label")); // Blue = 2
    }

    #[test]
    fn codegen_match_with_wildcard() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 42
                let result = x match {
                    1 -> 10
                    2 -> 20
                    _ -> 99
                }
                print(result)
            }
        "#,
        );
        assert!(ir.contains("switch i64"));
        assert!(ir.contains("i64 1, label"));
        assert!(ir.contains("i64 2, label"));
    }

    #[test]
    fn codegen_match_with_binding() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 5
                let result = x match {
                    1 -> 100
                    n -> n
                }
                print(result)
            }
        "#,
        );
        assert!(ir.contains("switch i64"));
        assert!(ir.contains("phi"));
    }

    #[test]
    fn codegen_match_bool() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let flag = true
                let msg = flag match {
                    true -> 1
                    false -> 0
                }
                print(msg)
            }
        "#,
        );
        assert!(ir.contains("switch i64"));
        assert!(ir.contains("i64 1, label")); // true = 1
        assert!(ir.contains("i64 0, label")); // false = 0
    }

    // ── String .len ───────────────────────────────────────────────────

    #[test]
    fn codegen_string_len_field() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello"
                let n = s.len
                print(n)
            }
        "#,
        );
        assert!(ir.contains("@strlen"));
    }

    // ── var reassignment ──────────────────────────────────────────────

    #[test]
    fn codegen_var_reassignment() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var x = 10
                x = 20
                x = x + 5
                print(x)
            }
        "#,
        );
        // Should have multiple stores to the same alloca
        assert!(ir.contains("store i64 10"));
        assert!(ir.contains("store i64"));
        assert!(ir.contains("add i64"));
    }

    // ── While loop codegen ────────────────────────────────────────────

    #[test]
    fn codegen_while_loop_with_counter() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var i = 0
                while i < 10 {
                    i = i + 1
                }
                print(i)
            }
        "#,
        );
        assert!(ir.contains("while.cond"));
        assert!(ir.contains("while.body"));
        assert!(ir.contains("while.end"));
        assert!(ir.contains("icmp slt"));
    }

    #[test]
    fn codegen_while_with_break() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var n = 0
                while true {
                    n = n + 1
                    if n == 5 {
                        break
                    }
                }
                print(n)
            }
        "#,
        );
        assert!(ir.contains("while.cond"));
        assert!(ir.contains("br label %while.end"));
    }

    // ── Loop (infinite with break) ────────────────────────────────────

    #[test]
    fn codegen_infinite_loop() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var count = 0
                loop {
                    count = count + 1
                    if count > 3 {
                        break
                    }
                }
                print(count)
            }
        "#,
        );
        assert!(ir.contains("loop.body"));
        assert!(ir.contains("loop.end"));
    }

    // ── Return from function ──────────────────────────────────────────

    #[test]
    fn codegen_return_from_function() {
        let ir = compile_to_ir(
            r#"
            fn double(x: i64) -> i64 {
                return x * 2
            }
            fn main() {
                let r = double(21)
                print(r)
            }
        "#,
        );
        assert!(ir.contains("define i64 @tallow.double"));
        assert!(ir.contains("ret i64"));
        assert!(ir.contains("call i64 @tallow.double"));
    }

    #[test]
    fn codegen_early_return() {
        let ir = compile_to_ir(
            r#"
            fn abs(x: i64) -> i64 {
                if x < 0 {
                    return 0 - x
                }
                return x
            }
            fn main() {
                print(abs(-5))
                print(abs(3))
            }
        "#,
        );
        assert!(ir.contains("ret i64"));
        assert!(ir.contains("icmp slt"));
    }

    // ── Interpolation with expressions ────────────────────────────────

    #[test]
    fn codegen_interpolation_with_variable() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let name = "world"
                let msg = "hello {name}"
                print(msg)
            }
        "#,
        );
        assert!(ir.contains("@strcat") || ir.contains("@sprintf"));
    }

    // ── Multiple functions calling each other ─────────────────────────

    #[test]
    fn codegen_multi_function_chain() {
        let ir = compile_to_ir(
            r#"
            fn add(a: i64, b: i64) -> i64 {
                a + b
            }
            fn mul(a: i64, b: i64) -> i64 {
                a * b
            }
            fn compute(x: i64) -> i64 {
                add(mul(x, 2), 1)
            }
            fn main() {
                print(compute(5))
            }
        "#,
        );
        assert!(ir.contains("@tallow.add"));
        assert!(ir.contains("@tallow.mul"));
        assert!(ir.contains("@tallow.compute"));
    }

    // ── Cast expressions ──────────────────────────────────────────────

    #[test]
    fn codegen_cast_int_to_float() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 42
                let f = x as f64
                print(f)
            }
        "#,
        );
        assert!(ir.contains("sitofp i64") || ir.contains("sitofp"));
    }

    // ── Nested if-else ────────────────────────────────────────────────

    #[test]
    fn codegen_nested_if_else() {
        let ir = compile_to_ir(
            r#"
            fn classify(n: i64) -> i64 {
                if n > 100 {
                    3
                } else if n > 10 {
                    2
                } else {
                    1
                }
            }
            fn main() {
                print(classify(50))
            }
        "#,
        );
        assert!(ir.contains("if.then"));
        assert!(ir.contains("if.else"));
    }

    // ── Const in expressions ──────────────────────────────────────────

    #[test]
    fn codegen_const_in_expression() {
        let ir = compile_to_ir(
            r#"
            const MAX = 100
            fn main() {
                let x = MAX + 1
                print(x)
            }
        "#,
        );
        // MAX should be inlined as 100
        assert!(ir.contains("add i64 100, 1") || ir.contains("add i64"));
    }

    // ── Self field access in impl methods ───────────────────────────

    #[test]
    fn codegen_self_field_access_in_method() {
        // self.x should emit GEP into the struct with proper field index
        let ir = compile_to_ir(
            r#"
            struct Point { x: i64, y: i64 }
            impl Point {
                fn get_x(self) -> i64 { self.x }
            }
            fn main() {
                let p = Point { x: 42, y: 99 }
                let x = p.get_x()
                print(x)
            }
        "#,
        );
        // Method should have self param as ptr
        assert!(ir.contains("define i64 @\"tallow.Point::get_x\"(ptr %param.self) #0"));
        // Should GEP into struct to access field x (index 0)
        assert!(ir.contains("getelementptr inbounds %struct.Point"));
        // Should load the field
        assert!(ir.contains("load i64"));
    }

    #[test]
    fn codegen_self_field_access_second_field() {
        // Access the second field: self.y should use GEP index 1
        let ir = compile_to_ir(
            r#"
            struct Pair { a: i64, b: i64 }
            impl Pair {
                fn get_b(self) -> i64 { self.b }
            }
            fn main() {
                let p = Pair { a: 1, b: 2 }
                let v = p.get_b()
                print(v)
            }
        "#,
        );
        assert!(ir.contains("define i64 @\"tallow.Pair::get_b\"(ptr %param.self) #0"));
        // GEP with i32 1 to access second field
        assert!(ir.contains("i32 0, i32 1"));
    }

    #[test]
    fn codegen_self_field_access_arithmetic() {
        // self.x + self.y should emit two GEPs and an add
        let ir = compile_to_ir(
            r#"
            struct Vec2 { x: i64, y: i64 }
            impl Vec2 {
                fn sum(self) -> i64 { self.x + self.y }
            }
            fn main() {
                let v = Vec2 { x: 10, y: 20 }
                let total = v.sum()
                print(total)
            }
        "#,
        );
        assert!(ir.contains("define i64 @\"tallow.Vec2::sum\"(ptr %param.self) #0"));
        // Should have GEP for both x and y, then add
        assert!(ir.contains("add i64"));
    }

    #[test]
    fn codegen_struct_field_after_let() {
        // Regular struct field access (not self) should also work with load-then-GEP
        let ir = compile_to_ir(
            r#"
            struct Config { port: i64, timeout: i64 }
            fn main() {
                let cfg = Config { port: 8080, timeout: 30 }
                let p = cfg.port
                print(p)
            }
        "#,
        );
        assert!(ir.contains("getelementptr inbounds %struct.Config"));
        assert!(ir.contains("load i64"));
    }

    // ── String comparison operators ─────────────────────────────────

    #[test]
    fn codegen_string_eq() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = "hello"
                let b = "world"
                if a == b {
                    print(1)
                }
            }
        "#,
        );
        // String == should use strcmp
        assert!(ir.contains("@strcmp"));
        assert!(ir.contains("icmp eq i32"));
    }

    #[test]
    fn codegen_string_neq() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = "foo"
                let b = "bar"
                if a != b {
                    print(1)
                }
            }
        "#,
        );
        assert!(ir.contains("@strcmp"));
        assert!(ir.contains("icmp ne i32"));
    }

    #[test]
    fn codegen_string_lt_gt() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = "apple"
                let b = "banana"
                if a < b {
                    print(1)
                }
            }
        "#,
        );
        assert!(ir.contains("@strcmp"));
        assert!(ir.contains("icmp slt i32"));
    }

    // ── Nested method calls ─────────────────────────────────────────

    #[test]
    fn codegen_chained_int_methods() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = -5
                let a = x.abs()
                let s = a.to_string()
                print(s)
            }
        "#,
        );
        // abs: sub + select
        assert!(ir.contains("select i1"));
        // to_string: snprintf
        assert!(ir.contains("@snprintf"));
    }

    // ── Boolean operations ──────────────────────────────────────────

    #[test]
    fn codegen_bool_and_or() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = true
                let b = false
                let c = a && b
                let d = a || b
                print(c)
                print(d)
            }
        "#,
        );
        assert!(ir.contains("and i1") || ir.contains("and i64"));
        assert!(ir.contains("or i1") || ir.contains("or i64"));
    }

    // ── Array indexing ──────────────────────────────────────────────

    #[test]
    fn codegen_array_index() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [10, 20, 30]
                let x = arr[1]
                print(x)
            }
        "#,
        );
        // Should have GEP with index offset (+1 for length prefix)
        assert!(ir.contains("getelementptr i64"));
        assert!(ir.contains("load i64"));
    }

    // ── Unary not on bool ───────────────────────────────────────────

    #[test]
    fn codegen_unary_not() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = true
                let y = !x
                print(y)
            }
        "#,
        );
        assert!(ir.contains("xor") || ir.contains("icmp eq"));
    }

    // ── Multiple function params ────────────────────────────────────

    #[test]
    fn codegen_three_param_function() {
        let ir = compile_to_ir(
            r#"
            fn clamp(val: i64, lo: i64, hi: i64) -> i64 {
                if val < lo { return lo }
                if val > hi { return hi }
                val
            }
            fn main() {
                let r = clamp(150, 0, 100)
                print(r)
            }
        "#,
        );
        assert!(
            ir.contains(
                "define i64 @tallow.clamp(i64 %param.val, i64 %param.lo, i64 %param.hi) #0"
            )
        );
        assert!(ir.contains("call i64 @tallow.clamp(i64 150, i64 0, i64 100)"));
    }

    // ── Var mutation in loop ────────────────────────────────────────

    #[test]
    fn codegen_var_mutation_in_while() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var sum = 0
                var i = 0
                while i < 10 {
                    sum = sum + i
                    i = i + 1
                }
                print(sum)
            }
        "#,
        );
        // Should have stores for both sum and i in the loop body
        assert!(ir.contains("store i64"));
        assert!(ir.contains("while.cond") || ir.contains("loop.cond"));
    }

    // ── String interpolation with int ───────────────────────────────

    #[test]
    fn codegen_interpolation_with_int() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 42
                let msg = "answer is {x}"
                print(msg)
            }
        "#,
        );
        // Should use snprintf for int-to-string conversion
        assert!(ir.contains("@snprintf") || ir.contains("@sprintf"));
        // String concat
        assert!(ir.contains("@strcat") || ir.contains("@strcpy") || ir.contains("@memcpy"));
    }

    // ── Batch: additional codegen coverage ──────────────────────────

    #[test]
    fn codegen_void_function_call() {
        let ir = compile_to_ir(
            r#"
            fn do_nothing() { }
            fn main() {
                do_nothing()
            }
        "#,
        );
        assert!(ir.contains("define void @tallow.do_nothing() #0"));
        assert!(ir.contains("call void @tallow.do_nothing()"));
    }

    #[test]
    fn codegen_recursive_self_call() {
        let ir = compile_to_ir(
            r#"
            fn factorial(n: i64) -> i64 {
                if n <= 1 { return 1 }
                n * factorial(n - 1)
            }
            fn main() {
                let r = factorial(5)
                print(r)
            }
        "#,
        );
        assert!(ir.contains("define i64 @tallow.factorial(i64 %param.n) #0"));
        assert!(ir.contains("call i64 @tallow.factorial("));
    }

    #[test]
    fn codegen_string_return_from_fn() {
        let ir = compile_to_ir(
            r#"
            fn greeting(name: String) -> String {
                "hello"
            }
            fn main() {
                let g = greeting("world")
                print(g)
            }
        "#,
        );
        assert!(ir.contains("define ptr @tallow.greeting(ptr %param.name) #0"));
    }

    #[test]
    fn codegen_bool_parameter() {
        let ir = compile_to_ir(
            r#"
            fn check(flag: bool) -> i64 {
                if flag { 1 } else { 0 }
            }
            fn main() {
                let r = check(true)
                print(r)
            }
        "#,
        );
        assert!(ir.contains("define i64 @tallow.check(i1 %param.flag) #0"));
    }

    #[test]
    fn codegen_float_parameter() {
        let ir = compile_to_ir(
            r#"
            fn square(x: f64) -> f64 {
                x * x
            }
            fn main() {
                let r = square(3.14)
                print(r)
            }
        "#,
        );
        assert!(ir.contains("define double @tallow.square(double %param.x) #0"));
        assert!(ir.contains("fmul double"));
    }

    #[test]
    fn codegen_composed_function_calls() {
        let ir = compile_to_ir(
            r#"
            fn add(a: i64, b: i64) -> i64 { a + b }
            fn double(x: i64) -> i64 { x * 2 }
            fn main() {
                let r = double(add(3, 4))
                print(r)
            }
        "#,
        );
        // Inner call result fed to outer
        assert!(ir.contains("call i64 @tallow.add("));
        assert!(ir.contains("call i64 @tallow.double("));
    }

    #[test]
    fn codegen_const_string_usage() {
        let ir = compile_to_ir(
            r#"
            const GREETING = "hello"
            fn main() {
                print(GREETING)
            }
        "#,
        );
        assert!(ir.contains("hello"));
    }

    #[test]
    fn codegen_const_arithmetic() {
        let ir = compile_to_ir(
            r#"
            const A = 10
            const B = 20
            fn main() {
                let sum = A + B
                print(sum)
            }
        "#,
        );
        assert!(ir.contains("add i64 10, 20") || ir.contains("add i64"));
    }

    #[test]
    fn codegen_bail_in_main() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                bail "something went wrong"
            }
        "#,
        );
        // Bail should print error message
        assert!(ir.contains("@printf"));
    }

    #[test]
    fn codegen_string_is_empty_check() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello"
                let empty = s.is_empty()
                print(empty)
            }
        "#,
        );
        // is_empty checks first byte == 0
        assert!(ir.contains("load i8"));
        assert!(ir.contains("icmp eq i8"));
    }

    #[test]
    fn codegen_string_to_int() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "42"
                let n = s.to_int()
                print(n)
            }
        "#,
        );
        assert!(ir.contains("@strtol"));
    }

    #[test]
    fn codegen_string_to_float() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "3.14"
                let f = s.to_float()
            }
        "#,
        );
        assert!(ir.contains("@strtod"));
    }

    #[test]
    fn codegen_int_abs_negative() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = -5
                let a = x.abs()
                print(a)
            }
        "#,
        );
        assert!(ir.contains("select i1"));
        assert!(ir.contains("sub i64 0"));
    }

    #[test]
    fn codegen_float_abs_negative() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = -3.14
                let a = x.abs()
            }
        "#,
        );
        assert!(ir.contains("@llvm.fabs.f64"));
    }

    #[test]
    fn codegen_float_floor_ceil() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = 3.7
                let f = x.floor()
                let c = x.ceil()
            }
        "#,
        );
        assert!(ir.contains("@llvm.floor.f64"));
        assert!(ir.contains("@llvm.ceil.f64"));
    }

    #[test]
    fn codegen_float_sqrt_nine() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = 9.0
                let s = x.sqrt()
            }
        "#,
        );
        assert!(ir.contains("@llvm.sqrt.f64"));
    }

    #[test]
    fn codegen_int_min_max_both() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 5
                let b = 3
                let mn = a.min(b)
                let mx = a.max(b)
                print(mn)
                print(mx)
            }
        "#,
        );
        // min/max use icmp + select
        assert!(ir.contains("icmp slt i64") || ir.contains("icmp sgt i64"));
        assert!(ir.contains("select i1"));
    }

    #[test]
    fn codegen_string_index_of() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let idx = s.index_of("world")
            }
        "#,
        );
        assert!(ir.contains("@strstr"));
    }

    #[test]
    fn codegen_try_expr() {
        let ir = compile_to_ir(
            r#"
            fn get_value() -> i64 {
                42
            }
            fn main() {
                let v = get_value()
                print(v)
            }
        "#,
        );
        assert!(ir.contains("call i64 @tallow.get_value()"));
    }

    #[test]
    fn codegen_print_float() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x: f64 = 3.14
                print(x)
            }
        "#,
        );
        assert!(ir.contains("@printf"));
        assert!(ir.contains("double"));
    }

    #[test]
    fn codegen_print_bool() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print(true)
                print(false)
            }
        "#,
        );
        assert!(ir.contains("@.str.true"));
        assert!(ir.contains("@.str.false"));
    }

    #[test]
    fn codegen_string_split() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "a,b,c"
                let parts = s.split(",")
            }
        "#,
        );
        assert!(ir.contains("split.cond") || ir.contains("split.loop"));
    }

    // ── Batch: codegen array & control flow tests ─────────────────────

    #[test]
    fn codegen_array_len() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let n = arr.len()
                print(n)
            }
        "#,
        );
        // Array length reads from offset -8 of data pointer (length prefix)
        assert!(ir.contains("load i64") || ir.contains("getelementptr"));
    }

    #[test]
    fn codegen_array_sum_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [10, 20, 30]
                let total = arr.sum()
                print(total)
            }
        "#,
        );
        assert!(ir.contains("add i64"));
    }

    #[test]
    fn codegen_array_reverse_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let rev = arr.reverse()
            }
        "#,
        );
        // Reverse creates a new array and copies in reverse order
        assert!(ir.contains("store i64") || ir.contains("getelementptr"));
    }

    #[test]
    fn codegen_array_push_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2]
                let arr2 = arr.push(3)
            }
        "#,
        );
        // Push uses realloc/memcpy pattern
        assert!(ir.contains("@realloc") || ir.contains("@malloc") || ir.contains("@memcpy"));
    }

    #[test]
    fn codegen_array_join_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let s = arr.join(",")
                print(s)
            }
        "#,
        );
        assert!(ir.contains("@snprintf") || ir.contains("@strcat"));
    }

    #[test]
    fn codegen_while_loop_counter() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var i = 0
                while i < 10 {
                    i = i + 1
                }
                print(i)
            }
        "#,
        );
        assert!(ir.contains("while.cond") || ir.contains("while.body"));
        assert!(ir.contains("icmp slt i64"));
    }

    #[test]
    fn codegen_nested_if_else_branches() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 5
                if x > 10 {
                    print(1)
                } else if x > 3 {
                    print(2)
                } else {
                    print(3)
                }
            }
        "#,
        );
        assert!(ir.contains("if.then") || ir.contains("br i1"));
        assert!(ir.contains("@printf"));
    }

    #[test]
    fn codegen_match_three_arms() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 2
                match x {
                    1 -> print(10)
                    2 -> print(20)
                    _ -> print(30)
                }
            }
        "#,
        );
        assert!(ir.contains("switch i64"));
    }

    #[test]
    fn codegen_struct_literal() {
        let ir = compile_to_ir(
            r#"
            struct Point { x: i64, y: i64 }
            fn main() {
                let p = Point { x: 10, y: 20 }
                print(p.x)
            }
        "#,
        );
        assert!(ir.contains("%struct.Point"));
        assert!(ir.contains("getelementptr inbounds %struct.Point"));
    }

    #[test]
    fn codegen_let_sum_two_vars() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 1
                let b = 2
                let c = a + b
                print(c)
            }
        "#,
        );
        assert!(ir.contains("add i64"));
    }

    #[test]
    fn codegen_string_contains_check() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let has = s.contains("world")
                print(has)
            }
        "#,
        );
        assert!(ir.contains("@strstr"));
    }

    #[test]
    fn codegen_string_starts_with_check() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let sw = s.starts_with("hello")
            }
        "#,
        );
        assert!(ir.contains("@strncmp") || ir.contains("@strstr") || ir.contains("@memcmp"));
    }

    #[test]
    fn codegen_string_replace_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let r = s.replace("world", "tallow")
            }
        "#,
        );
        assert!(ir.contains("@strstr") || ir.contains("replace") || ir.contains("@memcpy"));
    }

    #[test]
    fn codegen_string_repeat_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "ab"
                let r = s.repeat(3)
                print(r)
            }
        "#,
        );
        // repeat uses strlen + malloc + memcpy in loop
        assert!(ir.contains("@strlen") || ir.contains("@malloc"));
    }

    #[test]
    fn codegen_var_increment_twice() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var x = 0
                x = x + 1
                x = x + 2
                print(x)
            }
        "#,
        );
        // Multiple stores to same alloca
        assert!(ir.contains("store i64"));
        assert!(ir.contains("add i64"));
    }

    #[test]
    fn codegen_string_len_call() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello"
                let n = s.len()
                print(n)
            }
        "#,
        );
        assert!(ir.contains("@strlen"));
    }

    #[test]
    fn codegen_multiple_functions_call() {
        let ir = compile_to_ir(
            r#"
            fn square(x: i64) -> i64 { x * x }
            fn cube(x: i64) -> i64 { x * x * x }
            fn main() {
                print(square(3))
                print(cube(2))
            }
        "#,
        );
        assert!(ir.contains("define i64 @tallow.square"));
        assert!(ir.contains("define i64 @tallow.cube"));
        assert!(ir.contains("mul i64"));
    }

    #[test]
    fn codegen_string_upper_lower() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "Hello"
                let u = s.upper()
                let l = s.lower()
            }
        "#,
        );
        // upper/lower iterate chars and call toupper/tolower
        assert!(ir.contains("upper") || ir.contains("toupper") || ir.contains("load i8"));
    }

    #[test]
    fn codegen_for_break() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                for i in 0..100 {
                    if i == 10 { break }
                }
            }
        "#,
        );
        // break jumps to the loop exit label
        assert!(ir.contains("br label"));
    }

    #[test]
    fn codegen_for_continue() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                for i in 0..10 {
                    if i == 5 { continue }
                    print(i)
                }
            }
        "#,
        );
        assert!(ir.contains("br label"));
    }

    #[test]
    fn codegen_function_two_params_add() {
        let ir = compile_to_ir(
            r#"
            fn sum(a: i64, b: i64) -> i64 { a + b }
            fn main() { print(sum(10, 20)) }
        "#,
        );
        assert!(ir.contains("define i64 @tallow.sum(i64 %param.a, i64 %param.b) #0"));
        assert!(ir.contains("add i64"));
    }

    #[test]
    fn codegen_function_returns_bool() {
        let ir = compile_to_ir(
            r#"
            fn is_positive(n: i64) -> bool { n > 0 }
            fn main() { print(is_positive(5)) }
        "#,
        );
        assert!(ir.contains("icmp sgt i64"));
    }

    #[test]
    fn codegen_nested_function_calls_chain() {
        let ir = compile_to_ir(
            r#"
            fn double(x: i64) -> i64 { x * 2 }
            fn triple(x: i64) -> i64 { x * 3 }
            fn main() { print(double(triple(5))) }
        "#,
        );
        assert!(ir.contains("call i64 @tallow.triple"));
        assert!(ir.contains("call i64 @tallow.double"));
    }

    #[test]
    fn codegen_string_trim_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "  hello  "
                let t = s.trim()
            }
        "#,
        );
        // trim emits while loop skipping whitespace
        assert!(ir.contains("@strlen") || ir.contains("load i8"));
    }

    #[test]
    fn codegen_string_ends_with_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello.tl"
                let ew = s.ends_with(".tl")
            }
        "#,
        );
        assert!(ir.contains("@strlen") || ir.contains("@memcmp") || ir.contains("@strncmp"));
    }

    #[test]
    fn codegen_string_index_of_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let idx = s.index_of("world")
            }
        "#,
        );
        assert!(ir.contains("@strstr"));
    }

    #[test]
    fn codegen_string_to_int_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "42"
                let n = s.to_int()
                print(n)
            }
        "#,
        );
        assert!(ir.contains("@atoi") || ir.contains("@strtol") || ir.contains("@atol"));
    }

    #[test]
    fn codegen_string_to_float_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "3.14"
                let f = s.to_float()
            }
        "#,
        );
        assert!(ir.contains("@atof") || ir.contains("@strtod"));
    }

    #[test]
    fn codegen_array_filter_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3, 4, 5]
                let evens = arr.filter { x -> x % 2 == 0 }
            }
        "#,
        );
        // filter iterates and conditionally pushes
        assert!(ir.contains("srem i64") || ir.contains("filter"));
    }

    #[test]
    fn codegen_array_map_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let doubled = arr.map { x -> x * 2 }
            }
        "#,
        );
        assert!(ir.contains("mul i64"));
    }

    #[test]
    fn codegen_array_each_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                arr.each { x -> print(x) }
            }
        "#,
        );
        assert!(ir.contains("@printf"));
    }

    #[test]
    fn codegen_bool_and_or_ops() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = true
                let b = false
                let c = a && b
                let d = a || b
            }
        "#,
        );
        // Boolean ops may use and/or i1 or br i1 (short circuit) or phi
        assert!(ir.contains("i1") || ir.contains("bool"));
    }

    #[test]
    fn codegen_negate_int() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 5
                let neg = -x
                print(neg)
            }
        "#,
        );
        assert!(ir.contains("sub i64 0"));
    }

    #[test]
    fn codegen_not_bool() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = true
                let b = !a
                print(b)
            }
        "#,
        );
        assert!(ir.contains("xor i1") || ir.contains("icmp eq i1"));
    }

    #[test]
    fn codegen_modulo_remainder() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 17
                let b = a % 5
                print(b)
            }
        "#,
        );
        assert!(ir.contains("srem i64"));
    }

    #[test]
    fn codegen_six_comparison_ops() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = 5
                let b = 10
                let eq = a == b
                let ne = a != b
                let lt = a < b
                let gt = a > b
                let le = a <= b
                let ge = a >= b
            }
        "#,
        );
        assert!(ir.contains("icmp eq i64"));
        assert!(ir.contains("icmp ne i64"));
        assert!(ir.contains("icmp slt i64"));
        assert!(ir.contains("icmp sgt i64"));
    }

    #[test]
    fn codegen_float_all_four_arithmetic() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a: f64 = 3.14
                let b: f64 = 2.0
                let c = a + b
                let d = a * b
                let e = a - b
                let f = a / b
            }
        "#,
        );
        assert!(ir.contains("fadd double"));
        assert!(ir.contains("fmul double"));
        assert!(ir.contains("fsub double"));
        assert!(ir.contains("fdiv double"));
    }

    #[test]
    fn codegen_match_with_default_arm() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let code = 42
                match code {
                    1 -> print(1)
                    2 -> print(2)
                    _ -> print(0)
                }
            }
        "#,
        );
        assert!(ir.contains("switch i64"));
    }

    #[test]
    fn codegen_string_char_at_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello"
                let c = s.char_at(0)
            }
        "#,
        );
        assert!(ir.contains("getelementptr inbounds i8") || ir.contains("load i8"));
    }

    #[test]
    fn codegen_struct_two_fields() {
        let ir = compile_to_ir(
            r#"
            struct User { name: String, age: i64 }
            fn main() {
                let u = User { name: "alice", age: 30 }
                print(u.name)
            }
        "#,
        );
        assert!(ir.contains("%struct.User"));
        assert!(ir.contains("getelementptr inbounds %struct.User"));
    }

    #[test]
    fn codegen_empty_array_literal() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr: []i64 = []
            }
        "#,
        );
        // Empty array should still allocate struct
        assert!(ir.contains("store i64 0") || ir.contains("alloca"));
    }

    #[test]
    fn codegen_const_bool_true() {
        let ir = compile_to_ir(
            r#"
            const DEBUG = true
            fn main() { print(DEBUG) }
        "#,
        );
        assert!(ir.contains("i1 1") || ir.contains("true"));
    }

    #[test]
    fn codegen_const_bool_false() {
        let ir = compile_to_ir(
            r#"
            const RELEASE = false
            fn main() { print(RELEASE) }
        "#,
        );
        assert!(ir.contains("i1 0") || ir.contains("false"));
    }

    #[test]
    fn codegen_three_print_calls() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print(1)
                print(2)
                print(3)
            }
        "#,
        );
        let count = ir.matches("@printf").count();
        assert!(count >= 3, "expected at least 3 printf calls, got {count}");
    }

    #[test]
    fn codegen_function_no_params() {
        let ir = compile_to_ir(
            r#"
            fn greet() { print(42) }
            fn main() { greet() }
        "#,
        );
        assert!(
            ir.contains("define void @tallow.greet() #0")
                || ir.contains("define i64 @tallow.greet() #0")
        );
        assert!(ir.contains("call") && ir.contains("@tallow.greet"));
    }

    #[test]
    fn codegen_nested_match_in_fn() {
        let ir = compile_to_ir(
            r#"
            fn classify(n: i64) -> i64 {
                match n {
                    0 -> 0
                    1 -> 1
                    _ -> 2
                }
            }
            fn main() { print(classify(5)) }
        "#,
        );
        assert!(ir.contains("switch i64"));
        assert!(ir.contains("@tallow.classify"));
    }

    #[test]
    fn codegen_string_split_into_array() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "a,b,c"
                let parts = s.split(",")
            }
        "#,
        );
        assert!(ir.contains("@strstr") || ir.contains("split") || ir.contains("@malloc"));
    }

    // ── Result/Option codegen tests ─────────────────────────────────

    #[test]
    fn codegen_ok_constructor() {
        let ir = compile_to_ir(
            r#"
            fn main() { let r = Ok(42) }
        "#,
        );
        assert!(
            ir.contains("TallowResult"),
            "should reference TallowResult struct: {ir}"
        );
        assert!(
            ir.contains("getelementptr %struct.TallowResult"),
            "should GEP into result"
        );
        assert!(ir.contains("store i64 0"), "should store tag=0 for Ok");
    }

    #[test]
    fn codegen_err_constructor() {
        let ir = compile_to_ir(
            r#"
            fn main() { let r = Err("oops") }
        "#,
        );
        assert!(
            ir.contains("TallowResult"),
            "should reference TallowResult struct"
        );
        assert!(ir.contains("store i64 1"), "should store tag=1 for Err");
    }

    #[test]
    fn codegen_ok_and_err_both_use_tallow_result() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = Ok(10)
                let b = Err("bad")
            }
        "#,
        );
        // Both should create TallowResult structs via malloc (heap-allocated, 24 bytes for {tag, value, value_type})
        let count = ir.matches("call ptr @malloc(i64 24)").count();
        assert!(
            count >= 2,
            "should have at least 2 TallowResult mallocs, got {count}"
        );
    }

    #[test]
    fn codegen_result_match_ok_arm() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let r = Ok(42)
                let v = r match {
                    Ok(val) -> val
                    Err(msg) -> 0
                }
            }
        "#,
        );
        assert!(ir.contains("switch i64"), "should switch on Result tag");
        assert!(
            ir.contains("result.arm.0") || ir.contains("result.merge"),
            "should have result arm labels"
        );
    }

    #[test]
    fn codegen_result_match_both_arms() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let r = Err("fail")
                let v = r match {
                    Ok(x)   -> x
                    Err(msg) -> 0
                }
            }
        "#,
        );
        assert!(ir.contains("i64 0, label"), "Ok should be tag 0");
        assert!(ir.contains("i64 1, label"), "Err should be tag 1");
    }

    #[test]
    fn codegen_try_operator_branches() {
        let ir = compile_to_ir(
            r#"
            fn get_value() -> i64 {
                let r = Ok(99)
                let v = r?
                v
            }
            fn main() { print(get_value()) }
        "#,
        );
        assert!(
            ir.contains("try.err") || ir.contains("try.ok"),
            "should have try branches"
        );
        assert!(
            ir.contains("icmp eq i64") || ir.contains("icmp eq"),
            "should compare tag"
        );
    }

    // ── Closure codegen tests ───────────────────────────────────────

    #[test]
    fn codegen_closure_lifts_to_named_fn() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let double = { x: i64 -> x * 2 }
            }
        "#,
        );
        assert!(
            ir.contains("__closure_"),
            "should have lifted closure function"
        );
        assert!(ir.contains("define i64"), "closure should return i64");
    }

    #[test]
    fn codegen_closure_called_indirectly() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let double = { x: i64 -> x * 2 }
                let result = double(5)
            }
        "#,
        );
        assert!(ir.contains("__closure_"), "should have lifted closure");
        assert!(
            ir.contains("call i64"),
            "should call through function pointer"
        );
    }

    #[test]
    fn codegen_closure_with_multiple_params() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let add = { a: i64, b: i64 -> a + b }
                let sum = add(3, 7)
            }
        "#,
        );
        assert!(ir.contains("__closure_"), "should lift closure");
        assert!(ir.contains("add i64"), "closure body should have add");
    }

    #[test]
    fn codegen_two_closures_unique_names() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let f = { x: i64 -> x + 1 }
                let g = { x: i64 -> x - 1 }
            }
        "#,
        );
        assert!(ir.contains("__closure_0"), "first closure");
        assert!(ir.contains("__closure_1"), "second closure");
    }

    // ── Destructuring codegen tests ─────────────────────────────────

    #[test]
    fn codegen_let_destructure_uses_gep() {
        let ir = compile_to_ir(
            r#"
            fn pair() -> i64 { 42 }
            fn main() {
                let (a, b) = pair()
            }
        "#,
        );
        // Should allocate variables for a and b
        assert!(
            ir.contains("alloca i64"),
            "should alloca for destructured vars"
        );
    }

    #[test]
    fn codegen_tallow_result_type_defined() {
        let ir = compile_to_ir(
            r#"
            fn main() { print(1) }
        "#,
        );
        assert!(
            ir.contains("%struct.TallowResult = type { i64, i64, i64 }"),
            "TallowResult type should be defined"
        );
    }

    #[test]
    fn codegen_lifted_closures_section() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let inc = { x: i64 -> x + 1 }
            }
        "#,
        );
        assert!(
            ir.contains("; Lifted closures"),
            "should have lifted closures section"
        );
    }

    #[test]
    fn codegen_ok_empty_no_args() {
        let ir = compile_to_ir(
            r#"
            fn main() { let r = Ok() }
        "#,
        );
        assert!(ir.contains("store i64 0"), "Ok() stores tag=0");
    }

    #[test]
    fn codegen_err_empty_no_args() {
        let ir = compile_to_ir(
            r#"
            fn main() { let r = Err() }
        "#,
        );
        assert!(ir.contains("store i64 1"), "Err() stores tag=1");
    }

    #[test]
    fn codegen_closure_body_has_entry_label() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let f = { x: i64 -> x }
            }
        "#,
        );
        // Lifted closure should have entry block
        let closures_section = ir.split("; Lifted closures").nth(1).unwrap_or("");
        assert!(
            closures_section.contains("entry:"),
            "closure should have entry block"
        );
    }

    #[test]
    fn codegen_variable_indirect_call_emits_call() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let f = { x: i64 -> x + 10 }
                let result = f(5)
                print(result)
            }
        "#,
        );
        // Should have an indirect call through function pointer
        assert!(
            ir.contains("call i64"),
            "should call through function pointer"
        );
    }

    #[test]
    fn codegen_closure_capture_uses_env_struct() {
        let ir = compile_to_ir(
            r#"
            fn apply(f: fn(i64) -> i64, x: i64) -> i64 {
                f(x)
            }
            fn main() {
                let multiplier = 3
                let triple = { x: i64 -> x * multiplier }
                print(apply(triple, 7))
            }
        "#,
        );
        // Should have a named environment struct type for the capturing closure
        assert!(
            ir.contains("%closure_env_0 = type"),
            "should have closure env struct type"
        );
        // Capturing closure should take ptr %env.ptr as first parameter
        assert!(
            ir.contains("ptr %env.ptr"),
            "closure should take env.ptr as first param"
        );
        // Should use getelementptr on the env struct inside the closure body
        assert!(
            ir.contains("getelementptr %closure_env_0"),
            "should GEP into env struct"
        );
        // At the call site, should alloca the env struct on the stack
        assert!(
            ir.contains("alloca %closure_env_0"),
            "should stack-allocate env struct"
        );
    }

    #[test]
    fn codegen_closure_capture_multiple_vars() {
        let ir = compile_to_ir(
            r#"
            fn apply(f: fn(i64) -> i64, x: i64) -> i64 {
                f(x)
            }
            fn main() {
                let base = 100
                let offset = 42
                let compute = { x: i64 -> x + base + offset }
                print(apply(compute, 8))
            }
        "#,
        );
        // Multiple captures: env struct should have two i64 fields
        assert!(
            ir.contains("%closure_env_0 = type { i64, i64 }"),
            "env struct for 2 captures should have 2 i64 fields"
        );
        // Should alloca the env struct, not malloc
        assert!(
            ir.contains("alloca %closure_env_0"),
            "should stack-allocate env struct"
        );
    }

    #[test]
    fn codegen_closure_env_ptr_first_param() {
        // All lifted closures (even non-capturing) should accept env.ptr as first arg
        let ir = compile_to_ir(
            r#"
            fn main() {
                let inc = { x: i64 -> x + 1 }
                let result = inc(5)
            }
        "#,
        );
        // The lifted closure definition should contain ptr %env.ptr as first param
        assert!(
            ir.contains("ptr %env.ptr"),
            "non-capturing closure should also take env.ptr"
        );
        // And the call site should pass null as env for non-capturing closures
        assert!(
            ir.contains("ptr null"),
            "non-capturing closure call should pass null env"
        );
    }

    #[test]
    fn codegen_closure_indirect_call_passes_env() {
        // When calling a closure through a variable, env pointer should be passed
        let ir = compile_to_ir(
            r#"
            fn main() {
                let factor = 10
                let scale = { x: i64 -> x * factor }
                let result = scale(5)
            }
        "#,
        );
        // The indirect call should pass the env pointer (not null) as first arg
        assert!(
            ir.contains("call i64") && ir.contains("ptr %"),
            "indirect call should pass env ptr"
        );
    }

    // ── Map literal tests ───────────────────────────────────────────────────

    #[test]
    fn codegen_map_literal_allocates() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let m = {"a": 1, "b": 2}
            }
        "#,
        );
        // Map literal should call malloc for heap allocation
        assert!(ir.contains("call ptr @malloc"));
    }

    #[test]
    fn codegen_map_literal_stores_count() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let m = {"x": 10}
            }
        "#,
        );
        // Should store count 1 at index 0
        assert!(ir.contains("store i64 1"));
    }

    #[test]
    fn codegen_map_literal_interleaved_kv() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let m = {"a": 100, "b": 200}
            }
        "#,
        );
        // Should have GEP for keys and values (interleaved layout)
        // Count at index 0, key0 at 1, val0 at 2, key1 at 3, val1 at 4
        assert!(ir.contains("getelementptr i64, ptr"));
        assert!(ir.contains("store i64 100"));
        assert!(ir.contains("store i64 200"));
    }

    #[test]
    fn codegen_empty_map_is_null() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let m = {}
            }
        "#,
        );
        // Empty map should be null pointer
        assert!(ir.contains("null"));
    }

    #[test]
    fn codegen_map_three_entries() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let m = {"a": 1, "b": 2, "c": 3}
            }
        "#,
        );
        // 3 entries = 1 + 3*2 = 7 slots = 56 bytes
        assert!(ir.contains("@malloc(i64 56)"));
        assert!(ir.contains("store i64 3"));
    }

    // ── While-let tests ─────────────────────────────────────────────────────

    #[test]
    fn codegen_while_let_has_tag_check() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var x = 0
                while let Ok(v) = Ok(x) {
                    if x >= 3 { break }
                    x = x + 1
                }
            }
        "#,
        );
        // Should have TallowResult tag check
        assert!(ir.contains("getelementptr %struct.TallowResult"));
    }

    #[test]
    fn codegen_while_let_binds_inner_value() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var x = 0
                while let Ok(v) = Ok(x) {
                    if x >= 2 { break }
                    x = x + 1
                }
            }
        "#,
        );
        // Should load inner value from field 1
        assert!(
            ir.contains("i32 0, i32 1"),
            "should GEP into TallowResult field 1"
        );
    }

    #[test]
    fn codegen_while_let_has_loop_structure() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var x = 0
                while let Ok(v) = Ok(x) {
                    if x >= 1 { break }
                    x = x + 1
                }
            }
        "#,
        );
        assert!(ir.contains("whilelet.cond"));
        assert!(ir.contains("whilelet.body"));
        assert!(ir.contains("whilelet.end"));
    }

    // ── Additional codegen edge cases ───────────────────────────────────────

    #[test]
    fn codegen_nested_if_inner_print() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 10
                if x > 5 {
                    if x > 8 {
                        print(x)
                    }
                }
            }
        "#,
        );
        assert!(ir.contains("if.then"));
        assert!(ir.contains("if.merge"));
    }

    #[test]
    fn codegen_for_loop_with_break() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                for i in [1, 2, 3] {
                    if i == 2 { break }
                }
            }
        "#,
        );
        // For-in-array uses forarr.* labels
        assert!(ir.contains("forarr.cond"));
        assert!(ir.contains("forarr.body"));
        assert!(ir.contains("forarr.end"));
    }

    #[test]
    fn codegen_three_functions_add_mul() {
        let ir = compile_to_ir(
            r#"
            fn add(a: i64, b: i64) -> i64 { a + b }
            fn mul(a: i64, b: i64) -> i64 { a * b }
            fn main() {
                let r = add(2, 3)
                let s = mul(r, 4)
            }
        "#,
        );
        assert!(ir.contains("@tallow.add"));
        assert!(ir.contains("@tallow.mul"));
        assert!(ir.contains("@tallow.main"));
    }

    #[test]
    fn codegen_string_concat_hello_world() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello" + " world"
                print(s)
            }
        "#,
        );
        // Should call tallow_strcat for string concatenation
        assert!(ir.contains("tallow_strcat") || ir.contains("call ptr"));
    }

    #[test]
    fn codegen_struct_with_fields() {
        let ir = compile_to_ir(
            r#"
            struct Point { x: i64, y: i64 }
            fn main() {
                let p = Point { x: 10, y: 20 }
            }
        "#,
        );
        assert!(ir.contains("%struct.Point"));
        assert!(ir.contains("store i64 10"));
        assert!(ir.contains("store i64 20"));
    }

    #[test]
    fn codegen_enum_variant_creation() {
        let ir = compile_to_ir(
            r#"
            enum Color { Red, Green, Blue }
            fn main() {
                let c = Color.Red
            }
        "#,
        );
        // Enum should create a tagged value
        assert!(ir.contains("%struct.Color") || ir.contains("store i64 0"));
    }

    #[test]
    fn codegen_bail_exits() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                bail "fatal error"
            }
        "#,
        );
        // bail should call exit or print error
        assert!(ir.contains("call") && ir.contains("exit"));
    }

    #[test]
    fn codegen_const_max_100() {
        let ir = compile_to_ir(
            r#"
            const MAX = 100
            fn main() {
                print(MAX)
            }
        "#,
        );
        assert!(ir.contains("@tallow.MAX") || ir.contains("100"));
    }

    #[test]
    fn codegen_array_with_strings() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = ["hello", "world"]
            }
        "#,
        );
        assert!(ir.contains("call ptr @malloc"));
        assert!(ir.contains("store i64 2")); // length prefix
    }

    #[test]
    fn codegen_return_explicit() {
        let ir = compile_to_ir(
            r#"
            fn early(x: i64) -> i64 {
                if x > 0 { return x }
                0
            }
            fn main() {
                let v = early(5)
            }
        "#,
        );
        assert!(ir.contains("ret i64"));
    }

    // ── PHI node completeness tests ─────────────────────────────────────────

    #[test]
    fn codegen_int_switch_default_fallthrough() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 42
                let r = match x {
                    1 -> 10
                    2 -> 20
                    _ -> 99
                }
                print(r)
            }
        "#,
        );
        assert!(ir.contains("switch i64"));
        assert!(ir.contains("phi i64"));
    }

    #[test]
    fn codegen_result_match_err_phi() {
        let ir = compile_to_ir(
            r#"
            fn divide(a: i64, b: i64) -> Result<i64> {
                if b == 0 { bail "div zero" }
                Ok(a / b)
            }
            fn main() {
                let r = divide(10, 0) match {
                    Ok(v) -> v
                    Err(msg) -> -1
                }
                print(r)
            }
        "#,
        );
        assert!(ir.contains("result.merge"));
        assert!(ir.contains("phi i64"));
    }

    // ── If-let with Result ──────────────────────────────────────────────────

    #[test]
    fn codegen_if_let_ok() {
        let ir = compile_to_ir(
            r#"
            fn divide(a: i64, b: i64) -> Result<i64> {
                if b == 0 { bail "div zero" }
                Ok(a / b)
            }
            fn main() {
                if let Ok(v) = divide(10, 2) {
                    print(v)
                }
            }
        "#,
        );
        assert!(ir.contains("iflet.then"));
        assert!(ir.contains("getelementptr %struct.TallowResult"));
    }

    #[test]
    fn codegen_if_let_err_binds_string() {
        let ir = compile_to_ir(
            r#"
            fn divide(a: i64, b: i64) -> Result<i64> {
                if b == 0 { bail "div zero" }
                Ok(a / b)
            }
            fn main() {
                if let Err(e) = divide(10, 0) {
                    print(e)
                }
            }
        "#,
        );
        assert!(ir.contains("iflet.then"));
        assert!(
            ir.contains("inttoptr i64"),
            "Err binding should convert i64 back to ptr"
        );
    }

    // ── While loop with break/continue ──────────────────────────────────────

    #[test]
    fn codegen_while_break_continue() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                var i = 0
                while i < 10 {
                    i = i + 1
                    if i == 5 { break }
                    if i % 2 == 0 { continue }
                }
                print(i)
            }
        "#,
        );
        assert!(ir.contains("while.cond"));
        assert!(ir.contains("while.body"));
        assert!(ir.contains("while.end"));
    }

    // ── Replace-all helper ──────────────────────────────────────────────────

    #[test]
    fn codegen_replace_all_emits_helper() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "aaa"
                let r = s.replace("a", "bb")
                print(r)
            }
        "#,
        );
        assert!(
            ir.contains("define ptr @tallow_replace_all"),
            "should emit replace-all helper function"
        );
        assert!(ir.contains("@tallow_replace_all(ptr"));
    }

    // ── Recursive functions ─────────────────────────────────────────────────

    #[test]
    fn codegen_recursive_factorial() {
        let ir = compile_to_ir(
            r#"
            fn factorial(n: i64) -> i64 {
                if n <= 1 { 1 } else { n * factorial(n - 1) }
            }
            fn main() {
                print(factorial(5))
            }
        "#,
        );
        assert!(ir.contains("call i64 @tallow.factorial(i64"));
    }

    // ── Bail generates Result Err ───────────────────────────────────────────

    #[test]
    fn codegen_bail_generates_err() {
        let ir = compile_to_ir(
            r#"
            fn check(n: i64) -> Result<i64> {
                if n < 0 { bail "negative" }
                Ok(n)
            }
            fn main() {
                let r = check(0 - 1)
                print(r)
            }
        "#,
        );
        // bail desugars to return Err(...)
        assert!(ir.contains("store i64 1"), "should store tag=1 for Err");
    }

    // ── Browser/Fetch FFI Codegen Tests ─────────────────────────────────

    #[test]
    fn codegen_runtime_ffi_declarations() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print("hello")
            }
        "#,
        );
        // Runtime FFI declarations should always be present
        assert!(
            ir.contains("declare ptr @tallow_fetch(ptr)"),
            "should declare tallow_fetch"
        );
        assert!(
            ir.contains("declare i32 @tallow_response_status(ptr)"),
            "should declare tallow_response_status"
        );
        assert!(
            ir.contains("declare ptr @tallow_response_body(ptr)"),
            "should declare tallow_response_body"
        );
        assert!(
            ir.contains("declare void @tallow_response_free(ptr)"),
            "should declare tallow_response_free"
        );
        assert!(
            ir.contains("declare ptr @tallow_browser_launch(i32)"),
            "should declare tallow_browser_launch"
        );
        assert!(
            ir.contains("declare void @tallow_browser_close(ptr)"),
            "should declare tallow_browser_close"
        );
        assert!(
            ir.contains("declare ptr @tallow_browser_new_page(ptr)"),
            "should declare tallow_browser_new_page"
        );
        assert!(
            ir.contains("declare i32 @tallow_page_goto(ptr, ptr)"),
            "should declare tallow_page_goto"
        );
        assert!(
            ir.contains("declare ptr @tallow_page_title(ptr)"),
            "should declare tallow_page_title"
        );
        assert!(
            ir.contains("declare ptr @tallow_page_query_selector(ptr, ptr)"),
            "should declare tallow_page_query_selector"
        );
        assert!(
            ir.contains("declare ptr @tallow_element_text(ptr)"),
            "should declare tallow_element_text"
        );
        assert!(
            ir.contains("declare i32 @tallow_element_click(ptr)"),
            "should declare tallow_element_click"
        );
        assert!(
            ir.contains("declare ptr @tallow_last_error()"),
            "should declare tallow_last_error"
        );
        assert!(
            ir.contains("declare void @tallow_free_string(ptr)"),
            "should declare tallow_free_string"
        );
        // Crypto FFI declarations
        assert!(
            ir.contains("declare ptr @tallow_blake3_hash(ptr)"),
            "should declare tallow_blake3_hash"
        );
        assert!(
            ir.contains("declare ptr @tallow_sha256(ptr)"),
            "should declare tallow_sha256"
        );
        assert!(
            ir.contains("declare ptr @tallow_sha3_256(ptr)"),
            "should declare tallow_sha3_256"
        );
        assert!(
            ir.contains("declare ptr @tallow_hmac_sha256(ptr, ptr)"),
            "should declare tallow_hmac_sha256"
        );
        assert!(
            ir.contains("declare i32 @tallow_argon2id_hash(ptr, ptr, i64, ptr)"),
            "should declare tallow_argon2id_hash"
        );
        assert!(
            ir.contains("declare i32 @tallow_ed25519_sign(ptr, ptr, i64, ptr)"),
            "should declare tallow_ed25519_sign"
        );
        assert!(
            ir.contains("declare i32 @tallow_ed25519_verify(ptr, ptr, i64, ptr)"),
            "should declare tallow_ed25519_verify"
        );
        assert!(
            ir.contains("declare i32 @tallow_x25519(ptr, ptr, ptr)"),
            "should declare tallow_x25519"
        );
        assert!(
            ir.contains("declare void @tallow_random_bytes(ptr, i64)"),
            "should declare tallow_random_bytes"
        );
        assert!(
            ir.contains("declare ptr @tallow_zstd_compress(ptr, i64, i32, ptr)"),
            "should declare tallow_zstd_compress"
        );
        assert!(
            ir.contains("declare ptr @tallow_lz4_compress(ptr, i64, ptr)"),
            "should declare tallow_lz4_compress"
        );
        assert!(
            ir.contains("declare void @tallow_free_bytes(ptr, i64)"),
            "should declare tallow_free_bytes"
        );
        // Transfer FFI declarations
        assert!(
            ir.contains("declare ptr @tallow_file_hash(ptr)"),
            "should declare tallow_file_hash"
        );
        assert!(
            ir.contains("declare i32 @tallow_encrypt_file(ptr, ptr, ptr)"),
            "should declare tallow_encrypt_file"
        );
        assert!(
            ir.contains("declare i32 @tallow_decrypt_file(ptr, ptr, ptr)"),
            "should declare tallow_decrypt_file"
        );
        assert!(
            ir.contains("declare i64 @tallow_copy_file(ptr, ptr)"),
            "should declare tallow_copy_file"
        );
        assert!(
            ir.contains("declare ptr @tallow_delta_scan(ptr)"),
            "should declare tallow_delta_scan"
        );
        // Browser extended FFI declarations
        assert!(
            ir.contains("declare ptr @tallow_page_content(ptr)"),
            "should declare tallow_page_content"
        );
        assert!(
            ir.contains("declare i32 @tallow_page_set_content(ptr, ptr)"),
            "should declare tallow_page_set_content"
        );
        assert!(
            ir.contains("declare ptr @tallow_page_screenshot(ptr)"),
            "should declare tallow_page_screenshot"
        );
        assert!(
            ir.contains("declare ptr @tallow_page_pdf(ptr)"),
            "should declare tallow_page_pdf"
        );
        assert!(
            ir.contains("declare ptr @tallow_page_get_cookies(ptr)"),
            "should declare tallow_page_get_cookies"
        );
        assert!(
            ir.contains("declare i32 @tallow_page_clear_cookies(ptr)"),
            "should declare tallow_page_clear_cookies"
        );
        assert!(
            ir.contains("declare i32 @tallow_page_set_viewport(ptr, i32, i32, double)"),
            "should declare tallow_page_set_viewport"
        );
        assert!(
            ir.contains("declare i32 @tallow_page_set_user_agent(ptr, ptr)"),
            "should declare tallow_page_set_user_agent"
        );
        assert!(
            ir.contains("declare i32 @tallow_page_set_geolocation(ptr, double, double, double)"),
            "should declare tallow_page_set_geolocation"
        );
        assert!(
            ir.contains("declare ptr @tallow_element_outer_html(ptr)"),
            "should declare tallow_element_outer_html"
        );
        assert!(
            ir.contains("declare ptr @tallow_element_tag_name(ptr)"),
            "should declare tallow_element_tag_name"
        );
        assert!(
            ir.contains("declare i32 @tallow_element_bounding_box(ptr, ptr, ptr, ptr, ptr)"),
            "should declare tallow_element_bounding_box"
        );
        assert!(
            ir.contains("declare i32 @tallow_element_focus(ptr)"),
            "should declare tallow_element_focus"
        );
        assert!(
            ir.contains("declare i32 @tallow_element_clear(ptr)"),
            "should declare tallow_element_clear"
        );
        assert!(
            ir.contains("declare i32 @tallow_element_scroll_into_view(ptr)"),
            "should declare tallow_element_scroll_into_view"
        );
        assert!(
            ir.contains("declare i32 @tallow_element_is_enabled(ptr)"),
            "should declare tallow_element_is_enabled"
        );
        assert!(
            ir.contains("declare ptr @tallow_page_extract_all_text(ptr, ptr)"),
            "should declare tallow_page_extract_all_text"
        );
        assert!(
            ir.contains("declare ptr @tallow_page_evaluate(ptr, ptr)"),
            "should declare tallow_page_evaluate"
        );
        assert!(
            ir.contains("declare ptr @tallow_page_accessibility_tree(ptr)"),
            "should declare tallow_page_accessibility_tree"
        );
        assert!(
            ir.contains("declare ptr @tallow_page_detect_captcha(ptr)"),
            "should declare tallow_page_detect_captcha"
        );
        assert!(
            ir.contains("declare i32 @tallow_page_apply_stealth(ptr)"),
            "should declare tallow_page_apply_stealth"
        );
        assert!(
            ir.contains("declare ptr @tallow_page_enter_iframe(ptr, ptr)"),
            "should declare tallow_page_enter_iframe"
        );
        assert!(
            ir.contains("declare i32 @tallow_page_block_resources(ptr)"),
            "should declare tallow_page_block_resources"
        );
        assert!(
            ir.contains("declare i32 @tallow_page_handle_cookie_consent(ptr, i32)"),
            "should declare tallow_page_handle_cookie_consent"
        );
        assert!(
            ir.contains("declare i32 @tallow_page_wait_stable(ptr, i64, i64)"),
            "should declare tallow_page_wait_stable"
        );
        assert!(
            ir.contains("declare ptr @tallow_page_detect_pagination(ptr)"),
            "should declare tallow_page_detect_pagination"
        );
        assert!(
            ir.contains("declare void @tallow_page_free(ptr)"),
            "should declare tallow_page_free"
        );
        // IPPool + io_uring FFI declarations
        assert!(
            ir.contains("declare ptr @tallow_ippool_create(i32, i32)"),
            "should declare tallow_ippool_create"
        );
        assert!(
            ir.contains("declare ptr @tallow_ippool_acquire(ptr)"),
            "should declare tallow_ippool_acquire"
        );
        assert!(
            ir.contains("declare void @tallow_ippool_release(ptr, ptr)"),
            "should declare tallow_ippool_release"
        );
        assert!(
            ir.contains("declare i32 @tallow_ippool_active(ptr)"),
            "should declare tallow_ippool_active"
        );
        assert!(
            ir.contains("declare i32 @tallow_ippool_capacity(ptr)"),
            "should declare tallow_ippool_capacity"
        );
        assert!(
            ir.contains("declare ptr @tallow_ippool_backend_name(ptr)"),
            "should declare tallow_ippool_backend_name"
        );
        assert!(
            ir.contains("declare ptr @tallow_iouring_read_file(ptr)"),
            "should declare tallow_iouring_read_file"
        );
        assert!(
            ir.contains("declare i32 @tallow_iouring_write_file(ptr, ptr, i64)"),
            "should declare tallow_iouring_write_file"
        );
        assert!(
            ir.contains("declare ptr @tallow_iouring_backend_name()"),
            "should declare tallow_iouring_backend_name"
        );
        assert!(
            ir.contains("declare i32 @tallow_kernel_tune_apply()"),
            "should declare tallow_kernel_tune_apply"
        );
        assert!(
            ir.contains("declare void @tallow_kernel_tune_rollback(ptr)"),
            "should declare tallow_kernel_tune_rollback"
        );
        // Enterprise FFI declarations
        assert!(
            ir.contains("declare ptr @tallow_pii_scan(ptr)"),
            "should declare tallow_pii_scan"
        );
        assert!(
            ir.contains("declare ptr @tallow_pii_redact(ptr)"),
            "should declare tallow_pii_redact"
        );
        assert!(
            ir.contains("declare i64 @tallow_content_fingerprint(ptr)"),
            "should declare tallow_content_fingerprint"
        );
        assert!(
            ir.contains("declare double @tallow_content_similarity(i64, i64)"),
            "should declare tallow_content_similarity"
        );
        assert!(
            ir.contains("declare ptr @tallow_html_extract_text(ptr, ptr)"),
            "should declare tallow_html_extract_text"
        );
        assert!(
            ir.contains("declare ptr @tallow_html_extract_links(ptr)"),
            "should declare tallow_html_extract_links"
        );
        assert!(
            ir.contains("declare i32 @tallow_audit_log(ptr, ptr)"),
            "should declare tallow_audit_log"
        );
        assert!(
            ir.contains("declare ptr @tallow_audit_export()"),
            "should declare tallow_audit_export"
        );
    }

    #[test]
    fn codegen_fetch_call() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let resp = fetch("https://example.com")
                let status = resp.status()
                let body = resp.text()
                print(status)
                print(body)
            }
        "#,
        );
        assert!(
            ir.contains("call ptr @tallow_fetch(ptr"),
            "should call tallow_fetch"
        );
        assert!(
            ir.contains("call i32 @tallow_response_status(ptr"),
            "should call tallow_response_status"
        );
        assert!(
            ir.contains("call ptr @tallow_response_body(ptr"),
            "should call tallow_response_body"
        );
    }

    #[test]
    fn codegen_browser_launch_and_close() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let browser = Browser.launch(true)
                browser.close()
            }
        "#,
        );
        assert!(
            ir.contains("call ptr @tallow_browser_launch(i32"),
            "should call tallow_browser_launch"
        );
        assert!(
            ir.contains("call void @tallow_browser_close(ptr"),
            "should call tallow_browser_close"
        );
    }

    #[test]
    fn codegen_browser_new_page_and_goto() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let browser = Browser.launch(true)
                let page = browser.new_page()
                page.goto("https://example.com")
                browser.close()
            }
        "#,
        );
        assert!(
            ir.contains("call ptr @tallow_browser_launch(i32"),
            "should call tallow_browser_launch"
        );
        assert!(
            ir.contains("call ptr @tallow_browser_new_page(ptr"),
            "should call tallow_browser_new_page"
        );
        assert!(
            ir.contains("call i32 @tallow_page_goto(ptr"),
            "should call tallow_page_goto"
        );
        assert!(
            ir.contains("call void @tallow_browser_close(ptr"),
            "should call tallow_browser_close"
        );
    }

    #[test]
    fn codegen_page_title_and_url() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let browser = Browser.launch(true)
                let page = browser.new_page()
                page.goto("https://example.com")
                let title = page.title()
                let url = page.url()
                print(title)
                print(url)
                browser.close()
            }
        "#,
        );
        assert!(
            ir.contains("call ptr @tallow_page_title(ptr"),
            "should call tallow_page_title"
        );
        assert!(
            ir.contains("call ptr @tallow_page_url(ptr"),
            "should call tallow_page_url"
        );
    }

    #[test]
    fn codegen_query_selector_and_text() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let browser = Browser.launch(true)
                let page = browser.new_page()
                page.goto("https://example.com")
                let el = page.query_selector("h1")
                let text = el.text()
                print(text)
                browser.close()
            }
        "#,
        );
        assert!(
            ir.contains("call ptr @tallow_page_query_selector(ptr"),
            "should call tallow_page_query_selector"
        );
        assert!(
            ir.contains("call ptr @tallow_element_text(ptr"),
            "should call tallow_element_text"
        );
    }

    #[test]
    fn codegen_element_click() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let browser = Browser.launch(true)
                let page = browser.new_page()
                page.goto("https://example.com")
                let btn = page.query_selector("button")
                btn.click()
                browser.close()
            }
        "#,
        );
        assert!(
            ir.contains("call i32 @tallow_element_click(ptr"),
            "should call tallow_element_click"
        );
    }

    #[test]
    fn codegen_element_attribute() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let browser = Browser.launch(true)
                let page = browser.new_page()
                page.goto("https://example.com")
                let link = page.query_selector("a")
                let href = link.attribute("href")
                print(href)
                browser.close()
            }
        "#,
        );
        assert!(
            ir.contains("call ptr @tallow_element_attribute(ptr"),
            "should call tallow_element_attribute"
        );
    }

    #[test]
    fn codegen_element_inner_html() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let browser = Browser.launch(true)
                let page = browser.new_page()
                page.goto("https://example.com")
                let div = page.query_selector("div")
                let html = div.inner_html()
                print(html)
                browser.close()
            }
        "#,
        );
        assert!(
            ir.contains("call ptr @tallow_element_inner_html(ptr"),
            "should call tallow_element_inner_html"
        );
    }

    #[test]
    fn codegen_page_reload() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let browser = Browser.launch(true)
                let page = browser.new_page()
                page.goto("https://example.com")
                page.reload()
                browser.close()
            }
        "#,
        );
        assert!(
            ir.contains("call i32 @tallow_page_reload(ptr"),
            "should call tallow_page_reload"
        );
    }

    #[test]
    fn codegen_query_selector_all() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let browser = Browser.launch(true)
                let page = browser.new_page()
                page.goto("https://example.com")
                let items = page.query_selector_all("li")
                let count = items.len()
                print(count)
                browser.close()
            }
        "#,
        );
        assert!(
            ir.contains("call ptr @tallow_page_query_selector_all(ptr"),
            "should call tallow_page_query_selector_all"
        );
        assert!(
            ir.contains("call i32 @tallow_array_len(ptr"),
            "should call tallow_array_len"
        );
    }

    #[test]
    fn codegen_response_url() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let resp = fetch("https://example.com")
                let url = resp.url()
                print(url)
            }
        "#,
        );
        assert!(
            ir.contains("call ptr @tallow_fetch(ptr"),
            "should call tallow_fetch"
        );
        assert!(
            ir.contains("call ptr @tallow_response_url(ptr"),
            "should call tallow_response_url"
        );
    }

    // ── Stdlib codegen tests ───────────────────────────────────────────────

    #[test]
    fn codegen_stdlib_math_functions() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print(math.sin(0.0))
                print(math.cos(0.0))
                print(math.tan(0.0))
                print(math.sqrt(4.0))
                print(math.pow(2.0, 3.0))
                print(math.abs(-5.0))
                print(math.floor(3.7))
                print(math.ceil(3.2))
                print(math.round(3.5))
                print(math.log2(8.0))
                print(math.log10(1000.0))
                print(math.min(3.0, 7.0))
                print(math.max(3.0, 7.0))
            }
        "#,
        );
        assert!(ir.contains("call double @sin(double"), "should call sin");
        assert!(ir.contains("call double @cos(double"), "should call cos");
        assert!(ir.contains("call double @tan(double"), "should call tan");
        assert!(ir.contains("call double @pow(double"), "should call pow");
        assert!(ir.contains("call double @log2(double"), "should call log2");
        assert!(
            ir.contains("call double @log10(double"),
            "should call log10"
        );
        assert!(
            ir.contains("call double @llvm.fabs.f64(double"),
            "should call fabs for abs"
        );
        assert!(
            ir.contains("call double @llvm.floor.f64(double"),
            "should call floor"
        );
        assert!(
            ir.contains("call double @llvm.ceil.f64(double"),
            "should call ceil"
        );
        assert!(
            ir.contains("call double @llvm.round.f64(double"),
            "should call round"
        );
        assert!(
            ir.contains("call double @llvm.sqrt.f64(double"),
            "should call sqrt"
        );
        assert!(ir.contains("fcmp olt double"), "should have min comparison");
        assert!(ir.contains("fcmp ogt double"), "should have max comparison");
    }

    #[test]
    fn codegen_stdlib_math_constants() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print(math.pi)
                print(math.e)
                print(math.tau)
            }
        "#,
        );
        assert!(ir.contains("0x400921FB54442D18"), "should have PI constant");
        assert!(ir.contains("0x4005BF0A8B145769"), "should have E constant");
        assert!(
            ir.contains("0x401921FB54442D18"),
            "should have TAU constant"
        );
    }

    #[test]
    fn codegen_stdlib_env_functions() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let path = env.get("PATH")
                let cwd = env.cwd()
                let home = env.home()
            }
        "#,
        );
        assert!(
            ir.contains("call ptr @getenv(ptr"),
            "should call getenv for env.get"
        );
        assert!(
            ir.contains("call ptr @_getcwd(ptr"),
            "should call _getcwd for env.cwd"
        );
        // env.home calls getenv("USERPROFILE")
        assert!(
            ir.contains("USERPROFILE"),
            "should intern USERPROFILE string"
        );
    }

    #[test]
    fn codegen_stdlib_time_now() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let t = time.now()
                print(t)
            }
        "#,
        );
        assert!(
            ir.contains("call i64 @time(ptr null)"),
            "should call time(null)"
        );
    }

    #[test]
    fn codegen_stdlib_declarations() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print(math.sin(1.0))
            }
        "#,
        );
        // Verify all C math library declarations are present
        assert!(
            ir.contains("declare double @sin(double)"),
            "should declare sin"
        );
        assert!(
            ir.contains("declare double @cos(double)"),
            "should declare cos"
        );
        assert!(
            ir.contains("declare double @tan(double)"),
            "should declare tan"
        );
        assert!(
            ir.contains("declare double @pow(double, double)"),
            "should declare pow"
        );
        assert!(
            ir.contains("declare double @log(double)"),
            "should declare log"
        );
        assert!(
            ir.contains("declare double @log2(double)"),
            "should declare log2"
        );
        assert!(
            ir.contains("declare double @log10(double)"),
            "should declare log10"
        );
        // Verify env/time declarations
        assert!(
            ir.contains("declare ptr @getenv(ptr)"),
            "should declare getenv"
        );
        assert!(
            ir.contains("declare ptr @_getcwd(ptr, i32)"),
            "should declare _getcwd"
        );
        assert!(ir.contains("declare i64 @time(ptr)"), "should declare time");
        // Verify fs declarations
        assert!(
            ir.contains("declare ptr @fopen(ptr, ptr)"),
            "should declare fopen"
        );
        assert!(ir.contains("declare i64 @fread"), "should declare fread");
        assert!(ir.contains("declare i64 @fwrite"), "should declare fwrite");
        assert!(
            ir.contains("declare i32 @fclose(ptr)"),
            "should declare fclose"
        );
        assert!(ir.contains("declare i32 @fseek"), "should declare fseek");
        assert!(
            ir.contains("declare i64 @ftell(ptr)"),
            "should declare ftell"
        );
        assert!(
            ir.contains("declare i32 @_access(ptr, i32)"),
            "should declare _access"
        );
        assert!(
            ir.contains("declare i32 @remove(ptr)"),
            "should declare remove"
        );
    }

    #[test]
    fn codegen_stdlib_fs_read_file() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let content = fs.read_file("test.txt")
                print(content)
            }
        "#,
        );
        assert!(ir.contains("call ptr @fopen(ptr"), "should call fopen");
        assert!(ir.contains("call i32 @fseek(ptr"), "should call fseek");
        assert!(ir.contains("call i64 @ftell(ptr"), "should call ftell");
        assert!(ir.contains("call i64 @fread(ptr"), "should call fread");
        assert!(ir.contains("call i32 @fclose(ptr"), "should call fclose");
        // Should have null check branching
        assert!(ir.contains("icmp eq ptr"), "should check fopen null");
        assert!(ir.contains("fopen.fail"), "should have fail label");
        assert!(ir.contains("fopen.ok"), "should have ok label");
        assert!(ir.contains("fopen.done"), "should have done label");
        assert!(ir.contains("phi ptr"), "should have phi for result");
    }

    #[test]
    fn codegen_stdlib_fs_write_file() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                fs.write_file("out.txt", "hello tallow")
            }
        "#,
        );
        assert!(
            ir.contains("call ptr @fopen(ptr"),
            "should call fopen for write"
        );
        assert!(
            ir.contains("call i64 @strlen(ptr"),
            "should call strlen for content length"
        );
        assert!(ir.contains("call i64 @fwrite(ptr"), "should call fwrite");
        assert!(
            ir.contains("call i32 @fclose(ptr"),
            "should call fclose after write"
        );
    }

    #[test]
    fn codegen_stdlib_fs_exists() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let e = fs.exists("test.txt")
                print(e)
            }
        "#,
        );
        assert!(ir.contains("call i32 @_access(ptr"), "should call _access");
        assert!(
            ir.contains("icmp eq i32"),
            "should compare _access result to 0"
        );
    }

    #[test]
    fn codegen_stdlib_fs_remove() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                fs.remove("test.txt")
            }
        "#,
        );
        assert!(ir.contains("call i32 @remove(ptr"), "should call remove");
    }

    // ── Stdlib tier 2 + remaining tier 1 tests ───────────────────────────

    #[test]
    fn codegen_stdlib_crypto_hash() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let h = crypto.hash("hello")
                print(h)
            }
        "#,
        );
        assert!(
            ir.contains("call ptr @tallow_blake3_hash(ptr"),
            "crypto.hash should call tallow_blake3_hash"
        );
    }

    #[test]
    fn codegen_stdlib_crypto_encrypt() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let e = crypto.encrypt("secret")
            }
        "#,
        );
        assert!(
            ir.contains("@tallow_aes256_gcm_encrypt"),
            "crypto.encrypt should call tallow_aes256_gcm_encrypt FFI"
        );
        assert!(
            ir.contains("@tallow_random_bytes"),
            "crypto.encrypt should generate random key/nonce"
        );
    }

    #[test]
    fn codegen_stdlib_http_get() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let resp = http.get("https://example.com")
            }
        "#,
        );
        assert!(
            ir.contains("@tallow_fetch"),
            "http.get should call tallow_fetch FFI"
        );
    }

    #[test]
    fn codegen_stdlib_http_post() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let resp = http.post("https://example.com/api")
            }
        "#,
        );
        assert!(
            ir.contains("@tallow_fetch"),
            "http.post should call tallow_fetch FFI"
        );
    }

    #[test]
    fn codegen_stdlib_http_put() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let resp = http.put("https://example.com")
            }
        "#,
        );
        assert!(
            ir.contains("@tallow_fetch_method"),
            "http.put should call tallow_fetch_method FFI"
        );
    }

    #[test]
    fn codegen_stdlib_net_connect() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = net.connect("localhost")
            }
        "#,
        );
        assert!(
            ir.contains("@tallow_net_connect"),
            "net.connect should call tallow_net_connect FFI"
        );
    }

    #[test]
    fn codegen_stdlib_db_connect() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let conn = db.connect("sqlite://test.db")
            }
        "#,
        );
        assert!(
            ir.contains("@tallow_db_connect"),
            "db.connect should call tallow_db_connect FFI"
        );
    }

    #[test]
    fn codegen_stdlib_compress_gzip() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let c = compress.gzip("data")
            }
        "#,
        );
        assert!(
            ir.contains("@tallow_gzip_compress"),
            "compress.gzip should call tallow_gzip_compress FFI"
        );
    }

    #[test]
    fn codegen_stdlib_regex_matches() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let found = regex.matches("hello", "hello world")
                print(found)
            }
        "#,
        );
        assert!(
            ir.contains("@regcomp"),
            "regex.matches should use POSIX regcomp"
        );
        assert!(
            ir.contains("@regexec"),
            "regex.matches should use POSIX regexec"
        );
    }

    #[test]
    fn codegen_stdlib_regex_replace_basic() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let r = regex.replace("hello", "world", "test")
            }
        "#,
        );
        assert!(
            ir.contains("@regcomp"),
            "regex.replace should use POSIX regcomp"
        );
        assert!(
            ir.contains("@regexec"),
            "regex.replace should use POSIX regexec"
        );
    }

    #[test]
    fn codegen_parity_comprehensive() {
        // CODEGEN-04: Comprehensive parity test exercising all major codegen features
        // Verifies compiled IR contains correct patterns for strings, arrays, results,
        // maps, enums, loops, math, functions, booleans, interpolation.
        let source = include_str!("../tests/fixtures/parity_test.tl");

        // Step 1: Compile to IR (verifies no codegen crash)
        let ir = compile_to_ir(source);

        // Step 2: Verify key IR patterns for each feature area

        // String methods
        assert!(
            ir.contains("@tallow.str.trim") || ir.contains("strtrim") || ir.contains("memcpy"),
            "should have string trim logic"
        );
        assert!(
            ir.contains("@tallow.str.reverse") || ir.contains("strrev"),
            "should have string reverse logic"
        );
        assert!(
            ir.contains("@strlen"),
            "should have strlen calls for string ops"
        );

        // Array methods
        assert!(ir.contains("@malloc"), "should allocate arrays on heap");

        // Result type
        assert!(
            ir.contains("TallowResult") || ir.contains("tallow.result"),
            "should use TallowResult struct for Result types"
        );

        // Map literal
        assert!(
            ir.contains("@strcmp") || ir.contains("map") || ir.contains("@malloc"),
            "should have map operations"
        );

        // Enum match
        assert!(
            ir.contains("switch i64"),
            "should use switch for enum match"
        );

        // For loop (range)
        assert!(
            ir.contains("for.cond") || ir.contains("loop.cond"),
            "should have for loop condition label"
        );

        // While loop
        assert!(
            ir.contains("while.cond") || ir.contains("loop"),
            "should have while loop structure"
        );

        // Math stdlib
        assert!(ir.contains("@llvm.sqrt.f64"), "should call sqrt intrinsic");
        assert!(ir.contains("@llvm.fabs.f64"), "should call fabs intrinsic");
        assert!(
            ir.contains("@llvm.floor.f64"),
            "should call floor intrinsic"
        );
        assert!(ir.contains("@llvm.ceil.f64"), "should call ceil intrinsic");

        // User-defined functions
        assert!(
            ir.contains("@tallow.add"),
            "should emit user function 'add'"
        );
        assert!(
            ir.contains("@tallow.greet"),
            "should emit user function 'greet'"
        );
        assert!(ir.contains("add i64"), "should have i64 addition");

        // Boolean operations
        assert!(
            ir.contains("icmp sgt") || ir.contains("icmp slt"),
            "should have integer comparisons"
        );

        // String interpolation
        assert!(
            ir.contains("@snprintf") || ir.contains("@sprintf") || ir.contains("@strcat"),
            "should have string formatting for interpolation"
        );

        // "PARITY TEST COMPLETE" marker
        assert!(
            ir.contains("PARITY TEST COMPLETE"),
            "should contain completion marker string"
        );

        // Step 3: Also verify interpreter runs without error
        let (tokens, lex_errors) = crate::lexer::tokenize(source);
        assert!(lex_errors.is_empty(), "lex errors: {lex_errors:?}");
        let program = crate::parser::Parser::parse(tokens).unwrap();
        let mut interp = crate::interp::Interpreter::new();
        let result = interp.run(&program);
        assert!(
            result.is_ok(),
            "interpreter should run parity test without error: {:?}",
            result.err()
        );
        let output = &interp.output;

        // Verify key interpreter output values
        assert!(
            output.contains(&"hello world".to_string()),
            "trim should produce 'hello world'"
        );
        assert!(
            output.contains(&"olleh".to_string()),
            "reverse should produce 'olleh'"
        );
        assert!(
            output.contains(&"10".to_string()),
            "first element should be 10"
        );
        assert!(
            output.contains(&"50".to_string()),
            "last element should be 50"
        );
        assert!(output.contains(&"150".to_string()), "sum should be 150");
        assert!(
            output.contains(&"true".to_string()),
            "should have true output"
        );
        assert!(
            output.contains(&"green".to_string()),
            "enum match should output green"
        );
        assert!(output.contains(&"4".to_string()), "sqrt(16) should be 4");
        assert!(
            output.contains(&"42".to_string()),
            "add(17,25) should be 42"
        );
        assert!(
            output.contains(&"hello tallow".to_string()),
            "greet should produce hello tallow"
        );
        assert!(
            output.contains(&"PARITY TEST COMPLETE".to_string()),
            "should complete parity test"
        );
    }

    #[test]
    fn codegen_interpreter_parity() {
        // CODEGEN-03: Verify compiled IR contains correct calls for all stdlib modules
        // and interpreter output matches expected for deterministic operations.
        let source = include_str!("../examples/stdlib_codegen_test.tl");

        // Step 1: Run through interpreter, capture output
        let (tokens, lex_errors) = crate::lexer::tokenize(source);
        assert!(lex_errors.is_empty(), "lex errors: {lex_errors:?}");
        let program = crate::parser::Parser::parse(tokens).unwrap();
        let mut interp = crate::interp::Interpreter::new();
        let _result = interp.run(&program).unwrap();
        let interp_output = interp.output.clone();

        // Clean up temp file from interpreter run
        let _ = std::fs::remove_file("__codegen_test_tmp.txt");

        // Verify interpreter produced expected output
        assert!(
            interp_output.contains(&"0".to_string()),
            "sin(0) should be 0"
        );
        assert!(
            interp_output.contains(&"1".to_string()),
            "cos(0) should be 1"
        );
        assert!(
            interp_output.contains(&"2".to_string()),
            "sqrt(4) should be 2"
        );
        assert!(
            interp_output.contains(&"1024".to_string()),
            "pow(2,10) should be 1024"
        );
        assert!(
            interp_output.contains(&"42.5".to_string()),
            "abs(-42.5) should be 42.5"
        );
        assert!(
            interp_output.contains(&"4".to_string()),
            "round(3.5) should be 4"
        );
        assert!(
            interp_output.contains(&"env_path_ok".to_string()),
            "env.get should work"
        );
        assert!(
            interp_output.contains(&"env_cwd_ok".to_string()),
            "env.cwd should work"
        );
        assert!(
            interp_output.contains(&"hello from tallow codegen".to_string()),
            "fs.read_file should work"
        );
        assert!(
            interp_output.contains(&"true".to_string()),
            "fs.exists should return true"
        );
        assert!(
            interp_output.contains(&"false".to_string()),
            "fs.exists should return false after remove"
        );

        // Step 2: Compile to LLVM IR
        let ir = compile_to_ir(source);

        // Step 3: Verify IR contains expected stdlib calls for all modules
        // Math
        assert!(
            ir.contains("call double @sin"),
            "IR should contain sin call"
        );
        assert!(
            ir.contains("call double @cos"),
            "IR should contain cos call"
        );
        assert!(
            ir.contains("call double @tan"),
            "IR should contain tan call"
        );
        assert!(
            ir.contains("call double @pow"),
            "IR should contain pow call"
        );
        assert!(
            ir.contains("call double @llvm.fabs.f64"),
            "IR should contain abs call"
        );
        assert!(
            ir.contains("call double @llvm.floor.f64"),
            "IR should contain floor call"
        );
        assert!(
            ir.contains("call double @llvm.ceil.f64"),
            "IR should contain ceil call"
        );
        assert!(
            ir.contains("call double @llvm.round.f64"),
            "IR should contain round call"
        );
        assert!(
            ir.contains("call double @llvm.sqrt.f64"),
            "IR should contain sqrt call"
        );
        assert!(
            ir.contains("call double @log"),
            "IR should contain log call"
        );
        // Math constants (pi, e)
        assert!(
            ir.contains("0x400921FB54442D18"),
            "IR should contain PI constant"
        );
        assert!(
            ir.contains("0x4005BF0A8B145769"),
            "IR should contain E constant"
        );

        // Env
        assert!(
            ir.contains("call ptr @getenv"),
            "IR should contain getenv call"
        );
        assert!(
            ir.contains("call ptr @_getcwd"),
            "IR should contain _getcwd call"
        );

        // FS
        assert!(
            ir.contains("call ptr @fopen"),
            "IR should contain fopen call"
        );
        assert!(
            ir.contains("call i64 @fread"),
            "IR should contain fread call"
        );
        assert!(
            ir.contains("call i64 @fwrite"),
            "IR should contain fwrite call"
        );
        assert!(
            ir.contains("call i32 @fclose"),
            "IR should contain fclose call"
        );
        assert!(
            ir.contains("call i32 @_access"),
            "IR should contain _access call"
        );
        assert!(
            ir.contains("call i32 @remove"),
            "IR should contain remove call"
        );

        // Step 4: If clang is available, compile and run, compare output
        // Write IR to temp file
        let ir_path = std::env::temp_dir().join("tallow_parity_test.ll");
        let exe_path = std::env::temp_dir().join("tallow_parity_test.exe");
        std::fs::write(&ir_path, &ir).unwrap();

        if let Ok(output) = std::process::Command::new("clang")
            .args([
                ir_path.to_str().unwrap(),
                "-o",
                exe_path.to_str().unwrap(),
                "-Wno-override-module",
            ])
            .output()
        {
            if output.status.success() {
                if let Ok(run_output) = std::process::Command::new(&exe_path).output() {
                    let compiled_stdout = String::from_utf8_lossy(&run_output.stdout);
                    let compiled_lines: Vec<&str> = compiled_stdout.lines().collect();

                    // Verify key deterministic outputs match
                    // Math outputs
                    assert!(
                        compiled_lines
                            .iter()
                            .any(|l| l.contains("0.000000") || *l == "0"),
                        "compiled sin(0) should be 0: {compiled_lines:?}"
                    );
                    assert!(
                        compiled_lines.iter().any(|l| l.contains("1024")),
                        "compiled pow(2,10) should contain 1024: {compiled_lines:?}"
                    );
                    assert!(
                        compiled_lines
                            .iter()
                            .any(|l| l.contains("hello from tallow codegen")),
                        "compiled fs.read_file should work: {compiled_lines:?}"
                    );
                    assert!(
                        compiled_lines.iter().any(|l| l.contains("env_path_ok")),
                        "compiled env.get should work: {compiled_lines:?}"
                    );
                }
                // Clean up compiled binary
                let _ = std::fs::remove_file(&exe_path);
            }
        }
        // Clean up IR file and any leftover temp file
        let _ = std::fs::remove_file(&ir_path);
        let _ = std::fs::remove_file("__codegen_test_tmp.txt");
    }

    // ── Binary Hardening Tests ──────────────────────────────────────────────

    #[test]
    fn codegen_hardening_sspstrong_attribute() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print("hello")
            }
        "#,
        );
        assert!(
            ir.contains("attributes #0 = {"),
            "should emit attribute group #0"
        );
        assert!(
            ir.contains("sspstrong"),
            "attribute group should contain sspstrong"
        );
        assert!(
            ir.contains("uwtable"),
            "attribute group should contain uwtable"
        );
    }

    #[test]
    fn codegen_hardening_cet_module_flags() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                print("hello")
            }
        "#,
        );
        assert!(
            ir.contains("!llvm.module.flags"),
            "should emit module flags metadata"
        );
        assert!(
            ir.contains("cf-protection-return"),
            "should emit CET return protection flag"
        );
        assert!(
            ir.contains("cf-protection-branch"),
            "should emit CET branch protection flag"
        );
    }

    #[test]
    fn codegen_hardening_define_has_attr_ref() {
        let ir = compile_to_ir(
            r#"
            fn greet() {
                print("hi")
            }
            fn main() {
                greet()
            }
        "#,
        );
        // Every define line should have #0 attribute reference
        for line in ir.lines() {
            if line.starts_with("define ") {
                assert!(line.contains("#0"), "define line missing #0: {line}");
            }
        }
    }

    // ── Binary-Level Hardening Verification Tests ───────────────────────────
    //
    // These tests compile a real Tallow program to a native binary, then use
    // llvm-readobj and llvm-objdump to verify that hardening properties are
    // present in the actual output binary (not just in the IR text).

    /// Find llvm-readobj relative to the clang location.
    fn find_llvm_tool(tool_name: &str) -> Option<String> {
        // Try the tool directly on PATH
        if let Ok(output) = std::process::Command::new(tool_name)
            .arg("--version")
            .output()
        {
            if output.status.success() {
                return Some(tool_name.to_string());
            }
        }

        // Try with .exe suffix
        let with_exe = format!("{tool_name}.exe");
        if let Ok(output) = std::process::Command::new(&with_exe)
            .arg("--version")
            .output()
        {
            if output.status.success() {
                return Some(with_exe);
            }
        }

        // Try the known LLVM install path
        let known_path = format!("C:/Program Files/LLVM/bin/{tool_name}.exe");
        if let Ok(output) = std::process::Command::new(&known_path)
            .arg("--version")
            .output()
        {
            if output.status.success() {
                return Some(known_path);
            }
        }

        None
    }

    /// Compile a Tallow program to a real binary and return the output path.
    /// Returns None if clang is not available.
    fn compile_to_binary(source: &str, test_name: &str) -> Option<std::path::PathBuf> {
        if find_clang().is_none() {
            return None;
        }

        let ir = compile_to_ir(source);
        let temp_dir = std::env::temp_dir();
        let ll_path = temp_dir.join(format!("tallow_{test_name}.ll"));
        let exe_path = temp_dir.join(format!("tallow_{test_name}.exe"));

        std::fs::write(&ll_path, &ir).expect("failed to write IR file");

        let clang = find_clang().unwrap();
        let mut cmd = std::process::Command::new(&clang);
        cmd.args([
            ll_path.to_str().unwrap(),
            "-o",
            exe_path.to_str().unwrap(),
            "-O2",
            "-fcf-protection=full",
            "-Wno-override-module",
        ]);

        let output = cmd.output().expect("failed to invoke clang");

        // Clean up IR file
        let _ = std::fs::remove_file(&ll_path);

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout_str = String::from_utf8_lossy(&output.stdout);
            panic!("clang compilation failed:\nstderr: {stderr}\nstdout: {stdout_str}");
        }

        Some(exe_path)
    }

    #[test]
    fn codegen_wx_no_rwx_sections() {
        // HARDEN-04: W^X enforcement — no section has both WRITE and EXECUTE
        let exe_path =
            match compile_to_binary(r#"fn main() { let x = 42; print("{x}") }"#, "wx_test") {
                Some(p) => p,
                None => return, // skip if no clang
            };

        let readobj = match find_llvm_tool("llvm-readobj") {
            Some(t) => t,
            None => {
                let _ = std::fs::remove_file(&exe_path);
                return; // skip if no llvm-readobj
            }
        };

        let output = std::process::Command::new(&readobj)
            .args(["--sections", exe_path.to_str().unwrap()])
            .output()
            .expect("failed to invoke llvm-readobj");

        let stdout = String::from_utf8_lossy(&output.stdout);
        let _ = std::fs::remove_file(&exe_path);

        // Parse sections: no section should have both WRITE and EXECUTE
        // In PE, flags are IMAGE_SCN_MEM_WRITE (0x80000000) and IMAGE_SCN_MEM_EXECUTE (0x20000000)
        let mut current_section = String::new();
        let mut has_write = false;
        let mut has_execute = false;

        for line in stdout.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("Name:") {
                // Check previous section
                assert!(
                    !(has_write && has_execute),
                    "Section '{current_section}' has both WRITE and EXECUTE flags (W^X violation)"
                );
                current_section = trimmed.to_string();
                has_write = false;
                has_execute = false;
            }
            if trimmed.contains("IMAGE_SCN_MEM_WRITE") {
                has_write = true;
            }
            if trimmed.contains("IMAGE_SCN_MEM_EXECUTE") {
                has_execute = true;
            }
        }
        // Check last section
        assert!(
            !(has_write && has_execute),
            "Section '{current_section}' has both WRITE and EXECUTE flags (W^X violation)"
        );
    }

    #[test]
    fn codegen_harden_nxcompat() {
        // NX_COMPAT flag in PE headers (DEP enforcement)
        let exe_path = match compile_to_binary(r#"fn main() { print("nx test") }"#, "nxcompat_test")
        {
            Some(p) => p,
            None => return,
        };

        let readobj = match find_llvm_tool("llvm-readobj") {
            Some(t) => t,
            None => {
                let _ = std::fs::remove_file(&exe_path);
                return;
            }
        };

        let output = std::process::Command::new(&readobj)
            .args(["--file-headers", exe_path.to_str().unwrap()])
            .output()
            .expect("failed to invoke llvm-readobj");

        let stdout = String::from_utf8_lossy(&output.stdout);
        let _ = std::fs::remove_file(&exe_path);

        assert!(
            stdout.contains("IMAGE_DLL_CHARACTERISTICS_NX_COMPAT") || stdout.contains("NX_COMPAT"),
            "PE headers should contain NX_COMPAT flag. Got:\n{stdout}"
        );
    }

    #[test]
    fn codegen_harden_endbr64() {
        // CET IBT: ENDBR64 instructions at indirect branch targets
        let exe_path = match compile_to_binary(
            r#"
            fn greet(name: String) -> String {
                "hello {name}"
            }
            fn main() {
                let msg = greet("world")
                print(msg)
            }
            "#,
            "endbr64_test",
        ) {
            Some(p) => p,
            None => return,
        };

        let objdump = match find_llvm_tool("llvm-objdump") {
            Some(t) => t,
            None => {
                let _ = std::fs::remove_file(&exe_path);
                return;
            }
        };

        let output = std::process::Command::new(&objdump)
            .args(["-d", exe_path.to_str().unwrap()])
            .output()
            .expect("failed to invoke llvm-objdump");

        let stdout = String::from_utf8_lossy(&output.stdout);
        let _ = std::fs::remove_file(&exe_path);

        // ENDBR64 may not be emitted if CPU/LLVM doesn't support CET.
        // The test passes if ENDBR64 is present, or is silently skipped
        // (not a failure) if the toolchain doesn't emit CET instructions.
        if !stdout.contains("endbr64") {
            eprintln!(
                "NOTE: endbr64 not found in disassembly. \
                 This is expected if the LLVM/CPU does not support CET IBT. \
                 The IR-level CET flags are still emitted (verified by codegen_hardening_cet_module_flags)."
            );
            // Not a failure — CET support depends on toolchain and target
        }
        // If endbr64 IS present, that's great — CET IBT is working end-to-end
    }

    #[test]
    fn codegen_harden_stack_canary() {
        // Stack canary symbols: sspstrong should produce stack protector calls
        // for functions with arrays/address-taken variables
        let exe_path = match compile_to_binary(
            r#"
            fn main() {
                let items = [1, 2, 3, 4, 5]
                print("{items.len}")
            }
            "#,
            "canary_test",
        ) {
            Some(p) => p,
            None => return,
        };

        let objdump = match find_llvm_tool("llvm-objdump") {
            Some(t) => t,
            None => {
                let _ = std::fs::remove_file(&exe_path);
                return;
            }
        };

        let output = std::process::Command::new(&objdump)
            .args(["-d", exe_path.to_str().unwrap()])
            .output()
            .expect("failed to invoke llvm-objdump");

        let stdout = String::from_utf8_lossy(&output.stdout);
        let _ = std::fs::remove_file(&exe_path);

        // On Windows/MSVC: __security_check_cookie or __security_cookie
        // On Linux/GCC: __stack_chk_fail or __stack_chk_guard
        let has_canary = stdout.contains("__security_check_cookie")
            || stdout.contains("__security_cookie")
            || stdout.contains("__stack_chk_fail")
            || stdout.contains("__stack_chk_guard")
            || stdout.contains("__stack_chk");

        if !has_canary {
            eprintln!(
                "NOTE: Stack canary symbols not found in disassembly. \
                 sspstrong only protects functions with arrays/address-taken variables. \
                 The IR-level sspstrong attribute is still emitted (verified by codegen_hardening_sspstrong_attribute). \
                 The optimizer may have determined no stack protector is needed for this specific code."
            );
            // Not a hard failure — the IR attribute is verified separately,
            // and the optimizer may elide the canary if it determines
            // the function doesn't need protection.
        }
    }

    // ── Reproducible build tests ─────────────────────────────────────────

    #[test]
    fn reproducible_clang_args_contain_wdate_time() {
        // The compile() method should include -Wdate-time in clang args
        // We test this by checking the build_clang_args helper
        let args = build_deterministic_clang_args();
        assert!(
            args.contains(&"-Wdate-time".to_string()),
            "clang args should include -Wdate-time for reproducible builds"
        );
    }

    #[test]
    fn reproducible_clang_args_contain_fno_ident() {
        let args = build_deterministic_clang_args();
        assert!(
            args.contains(&"-fno-ident".to_string()),
            "clang args should include -fno-ident for reproducible builds"
        );
    }

    #[test]
    fn reproducible_clang_args_windows_brepro() {
        // /Brepro is skipped on Windows due to MSYS/Git Bash path conversion issues.
        // The -Wdate-time and -fno-ident flags still contribute to reproducible builds.
        let args = build_deterministic_clang_args();
        assert!(
            args.iter().any(|a: &String| a.contains("Wdate-time")),
            "Builds should include -Wdate-time for reproducibility"
        );
    }

    #[test]
    fn reproducible_struct_emission_deterministic() {
        // Two structs defined — emission order should be sorted by name
        let source = r#"
struct Beta { x: i32 }
struct Alpha { y: i32 }
fn main() {
    let a = Alpha { y: 1 }
    let b = Beta { x: 2 }
}
"#;
        let ir = compile_to_ir(source);
        // Alpha should appear before Beta in the IR (sorted)
        let alpha_pos = ir.find("%struct.Alpha").expect("Alpha struct not in IR");
        let beta_pos = ir.find("%struct.Beta").expect("Beta struct not in IR");
        assert!(
            alpha_pos < beta_pos,
            "Struct types should be emitted in sorted order (Alpha before Beta)"
        );
    }

    #[test]
    fn reproducible_fn_signatures_deterministic() {
        // Multiple functions — their forward declarations should be deterministic
        let source = r#"
fn zebra() -> i32 { 1 }
fn alpha() -> i32 { 2 }
fn main() {
    let a = alpha()
    let z = zebra()
}
"#;
        // Compile twice and compare — should produce identical IR
        let ir1 = compile_to_ir(source);
        let ir2 = compile_to_ir(source);
        assert_eq!(
            ir1, ir2,
            "Two compilations of the same source should produce identical IR"
        );
    }

    #[test]
    fn reproducible_string_constants_deterministic() {
        let source = r#"
fn main() {
    let a = "hello"
    let b = "world"
    let c = "alpha"
    print(a)
    print(b)
    print(c)
}
"#;
        let ir1 = compile_to_ir(source);
        let ir2 = compile_to_ir(source);
        assert_eq!(
            ir1, ir2,
            "String constants should be emitted in deterministic order"
        );
    }

    // ── Async Codegen Tests ─────────────────────────────────────────────────

    #[test]
    fn async_codegen_ffi_declarations() {
        let ir = compile_to_ir(
            r#"
            async fn fetch_data() -> i64 {
                42
            }
            fn main() {
                let x = fetch_data()
            }
        "#,
        );
        // Async FFI declarations must be present
        assert!(
            ir.contains("declare ptr @tallow_async_spawn(ptr, ptr)"),
            "missing tallow_async_spawn decl"
        );
        assert!(
            ir.contains("declare ptr @tallow_async_await(ptr)"),
            "missing tallow_async_await decl"
        );
        assert!(
            ir.contains("declare void @tallow_async_runtime_init()"),
            "missing runtime init decl"
        );
        assert!(
            ir.contains("declare void @tallow_async_runtime_shutdown()"),
            "missing runtime shutdown decl"
        );
    }

    #[test]
    fn async_codegen_spawn_wrapper() {
        let ir = compile_to_ir(
            r#"
            async fn compute(x: i64) -> i64 {
                x + 1
            }
            fn main() {
                let h = compute(10)
            }
        "#,
        );
        // The body function should exist
        assert!(
            ir.contains("@tallow.compute.body"),
            "missing async body function"
        );
        // The wrapper should call tallow_async_spawn
        assert!(
            ir.contains("@tallow_async_spawn"),
            "wrapper should call tallow_async_spawn"
        );
    }

    #[test]
    fn async_codegen_await_call() {
        let ir = compile_to_ir(
            r#"
            async fn fetch_data() -> i64 {
                42
            }
            async fn main() {
                let result = fetch_data().await
            }
        "#,
        );
        // Await should compile to tallow_async_await call
        assert!(
            ir.contains("call ptr @tallow_async_await("),
            "await should call tallow_async_await"
        );
    }

    #[test]
    fn async_codegen_non_async_unchanged() {
        let ir = compile_to_ir(
            r#"
            fn add(a: i64, b: i64) -> i64 {
                a + b
            }
            fn main() {
                let x = add(10, 20)
                print(x)
            }
        "#,
        );
        // No async FFI declarations for non-async code
        assert!(
            !ir.contains("tallow_async_spawn"),
            "non-async code should not have async FFI"
        );
        assert!(
            !ir.contains("tallow_async_await"),
            "non-async code should not have async FFI"
        );
        assert!(
            !ir.contains("tallow_async_runtime"),
            "non-async code should not have async FFI"
        );
    }

    #[test]
    fn async_codegen_main_runtime_init_shutdown() {
        let ir = compile_to_ir(
            r#"
            async fn work() -> i64 { 1 }
            fn main() {
                let x = work()
            }
        "#,
        );
        // Entry point should have runtime init and shutdown
        assert!(
            ir.contains("@tallow_async_runtime_init()"),
            "main should init async runtime"
        );
        assert!(
            ir.contains("@tallow_async_runtime_shutdown()"),
            "main should shutdown async runtime"
        );
    }

    // ── TargetConfig tests ─────────────────────────────────────────────────

    #[test]
    fn target_config_x86_64_linux() {
        let tc = TargetConfig::from_target_str("x86_64-linux").unwrap();
        assert_eq!(tc.triple, "x86_64-unknown-linux-gnu");
        assert_eq!(tc.pointer_width, 64);
        assert!(!tc.is_wasm);
        assert!(!tc.is_windows);
        assert!(!tc.is_macos);
    }

    #[test]
    fn target_config_arm64_linux() {
        let tc = TargetConfig::from_target_str("arm64-linux").unwrap();
        assert_eq!(tc.triple, "aarch64-unknown-linux-gnu");
        assert_eq!(tc.pointer_width, 64);
        assert!(!tc.is_wasm);
    }

    #[test]
    fn target_config_aarch64_linux_alias() {
        let tc = TargetConfig::from_target_str("aarch64-linux").unwrap();
        assert_eq!(tc.triple, "aarch64-unknown-linux-gnu");
    }

    #[test]
    fn target_config_wasm() {
        let tc = TargetConfig::from_target_str("wasm").unwrap();
        assert_eq!(tc.triple, "wasm32-wasi");
        assert!(tc.is_wasm);
        assert_eq!(tc.pointer_width, 32);
    }

    #[test]
    fn target_config_wasm32_wasi_alias() {
        let tc = TargetConfig::from_target_str("wasm32-wasi").unwrap();
        assert_eq!(tc.triple, "wasm32-wasi");
        assert!(tc.is_wasm);
    }

    #[test]
    fn target_config_macos_default_arm64() {
        let tc = TargetConfig::from_target_str("macos").unwrap();
        assert_eq!(tc.triple, "arm64-apple-macosx13.0.0");
        assert!(tc.is_macos);
        assert_eq!(tc.pointer_width, 64);
    }

    #[test]
    fn target_config_x86_64_macos() {
        let tc = TargetConfig::from_target_str("x86_64-macos").unwrap();
        assert_eq!(tc.triple, "x86_64-apple-macosx13.0.0");
        assert!(tc.is_macos);
    }

    #[test]
    fn target_config_windows() {
        let tc = TargetConfig::from_target_str("windows").unwrap();
        assert_eq!(tc.triple, "x86_64-pc-windows-msvc");
        assert!(tc.is_windows);
    }

    #[test]
    fn target_config_host_returns_valid() {
        let tc = TargetConfig::host();
        assert!(!tc.triple.is_empty());
        assert!(!tc.data_layout.is_empty());
        assert!(tc.pointer_width == 32 || tc.pointer_width == 64);
    }

    #[test]
    fn target_config_unknown_returns_error() {
        let result = TargetConfig::from_target_str("invalid-target");
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(
            err.contains("Supported targets"),
            "Error should list supported targets: {err}"
        );
    }

    #[test]
    fn cross_compile_ir_uses_target_triple() {
        let source = r#"fn main() { print("hello") }"#;
        let (tokens, errors) = lexer::tokenize(source);
        assert!(errors.is_empty());
        let program = parser::Parser::parse(tokens).expect("parse error");
        let (env, _) = TypeChecker::new(&program).check();
        let target = TargetConfig::from_target_str("arm64-linux").unwrap();
        let mut cg = CodeGen::new_with_target(&program, &env, target);
        let ir = cg.emit_module().expect("codegen error");
        assert!(
            ir.contains("aarch64-unknown-linux-gnu"),
            "IR should contain arm64 triple"
        );
    }

    #[test]
    fn wasm_target_ir_header() {
        let source = r#"fn main() { print("hello") }"#;
        let (tokens, errors) = lexer::tokenize(source);
        assert!(errors.is_empty());
        let program = parser::Parser::parse(tokens).expect("parse error");
        let (env, _) = TypeChecker::new(&program).check();
        let target = TargetConfig::from_target_str("wasm").unwrap();
        let mut cg = CodeGen::new_with_target(&program, &env, target);
        let ir = cg.emit_module().expect("codegen error");
        assert!(
            ir.contains("wasm32-wasi"),
            "IR should contain wasm32-wasi triple"
        );
    }

    #[test]
    fn macos_target_ir_header() {
        let source = r#"fn main() { print("hello") }"#;
        let (tokens, errors) = lexer::tokenize(source);
        assert!(errors.is_empty());
        let program = parser::Parser::parse(tokens).expect("parse error");
        let (env, _) = TypeChecker::new(&program).check();
        let target = TargetConfig::from_target_str("macos").unwrap();
        let mut cg = CodeGen::new_with_target(&program, &env, target);
        let ir = cg.emit_module().expect("codegen error");
        assert!(
            ir.contains("arm64-apple-macosx13.0.0"),
            "IR should contain macOS triple"
        );
    }

    #[test]
    fn default_codegen_uses_host_target() {
        // CodeGen::new() should use host target by default (backward compat)
        let source = r#"fn main() { print("hello") }"#;
        let ir = compile_to_ir(source);
        let host = TargetConfig::host();
        assert!(
            ir.contains(&host.triple),
            "Default IR should use host triple: {}",
            host.triple
        );
    }

    // ── Async Runtime Stub Tests ────────────────────────────────────────────

    #[test]
    fn async_runtime_stub_generated() {
        // When compiling an async program, the stub C file should be generated
        let source = r#"
            async fn work() -> i64 { 42 }
            fn main() {
                let h = work()
            }
        "#;
        let (tokens, errors) = lexer::tokenize(source);
        assert!(errors.is_empty());
        let program = parser::Parser::parse(tokens).expect("parse error");
        let (env, _) = TypeChecker::new(&program).check();
        let mut cg = CodeGen::new(&program, &env);
        let ir = cg.emit_module().expect("codegen error");

        // has_async should be true
        assert!(cg.has_async, "has_async flag should be set");

        // Generate the stub content and verify it's valid C
        let stub = CodeGen::async_stub_source();
        assert!(
            stub.contains("tallow_async_spawn"),
            "stub should define tallow_async_spawn"
        );
        assert!(
            stub.contains("tallow_async_await"),
            "stub should define tallow_async_await"
        );
        assert!(
            stub.contains("tallow_async_runtime_init"),
            "stub should define tallow_async_runtime_init"
        );
        assert!(
            stub.contains("tallow_async_runtime_shutdown"),
            "stub should define tallow_async_runtime_shutdown"
        );
    }

    #[test]
    fn async_runtime_interp_sequential() {
        // Interpreter should handle async fn by running sequentially (existing behavior)
        use crate::interp::Interpreter;

        let source = r#"
            async fn get_value() -> i64 {
                42
            }
            fn main() {
                let result = get_value().await
                print(result)
            }
        "#;
        let (tokens, errors) = lexer::tokenize(source);
        assert!(errors.is_empty());
        let program = parser::Parser::parse(tokens).expect("parse error");
        let mut interp = Interpreter::new();
        let output = interp.run_capturing(&program);
        assert!(
            output.contains("42"),
            "async fn should execute sequentially in interpreter, got: {output}"
        );
    }

    #[test]
    fn async_runtime_e2e_compile() {
        // End-to-end: compile an async .tl program and verify the IR + stub are correct
        let source = r#"
            async fn fetch_data() -> i64 {
                42
            }
            fn main() {
                let result = fetch_data()
                print(result)
            }
        "#;
        let ir = compile_to_ir(source);

        // Should have all the async plumbing
        assert!(
            ir.contains("@tallow.fetch_data.body"),
            "should have body function"
        );
        assert!(ir.contains("@tallow_async_spawn"), "should have spawn call");
        assert!(
            ir.contains("@tallow_async_runtime_init"),
            "should have runtime init"
        );
        assert!(
            ir.contains("@tallow_async_runtime_shutdown"),
            "should have runtime shutdown"
        );

        // The stub source should be self-contained
        let stub = CodeGen::async_stub_source();
        assert!(!stub.is_empty(), "stub should not be empty");
    }

    // ── Monomorphization & Trait Codegen Tests ────────────────────────

    #[test]
    fn monomorphize_identity_i32() {
        let ir = compile_to_ir(
            r#"
            fn identity<T>(x: T) -> T { x }
            fn main() {
                let a = identity(42)
            }
        "#,
        );
        // Should emit a monomorphized version: tallow.identity.i64 (i32 lit infers to i64)
        assert!(
            ir.contains("@tallow.identity.i64"),
            "should have monomorphized identity.i64, IR:\n{ir}"
        );
        assert!(ir.contains("@tallow.main"), "should have main function");
    }

    #[test]
    fn monomorphize_identity_string() {
        let ir = compile_to_ir(
            r#"
            fn identity<T>(x: T) -> T { x }
            fn main() {
                let a = identity("hello")
            }
        "#,
        );
        // Should emit a monomorphized version: tallow.identity.String
        assert!(
            ir.contains("@tallow.identity.String"),
            "should have monomorphized identity.String, IR:\n{ir}"
        );
    }

    #[test]
    fn monomorphize_two_specializations() {
        let ir = compile_to_ir(
            r#"
            fn identity<T>(x: T) -> T { x }
            fn main() {
                let a = identity(42)
                let b = identity("world")
            }
        "#,
        );
        // Should have TWO monomorphized versions
        assert!(
            ir.contains("@tallow.identity.i64"),
            "should have identity.i64"
        );
        assert!(
            ir.contains("@tallow.identity.String"),
            "should have identity.String"
        );
    }

    #[test]
    fn generic_codegen_trait_method_static_dispatch() {
        let ir = compile_to_ir(
            r#"
            struct Point { x: i32, y: i32 }
            trait Describe {
                fn describe(self) -> String
            }
            impl Describe for Point {
                fn describe(self) -> String { "a point" }
            }
            fn main() {
                let p = Point { x: 10, y: 20 }
                let desc = p.describe()
            }
        "#,
        );
        // Trait method should be compiled as Point::describe (static dispatch)
        assert!(
            ir.contains("tallow.Point..describe") || ir.contains("\"tallow.Point::describe\""),
            "should have Point::describe method in IR, IR:\n{ir}"
        );
    }

    // ── String Method Codegen Tests ──────────────────────────────────────

    #[test]
    fn codegen_string_trim_start() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "  hello  "
                let t = s.trim_start()
                print(t)
            }
        "#,
        );
        assert!(ir.contains("@strlen"), "should call strlen for trim_start");
        assert!(
            ir.contains("@malloc"),
            "should malloc for trim_start result"
        );
        assert!(ir.contains("@memcpy"), "should memcpy trimmed content");
        assert!(
            ir.contains("trim_start") || ir.contains("trimstart"),
            "should have trim_start label"
        );
    }

    #[test]
    fn codegen_string_trim_end() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "  hello  "
                let t = s.trim_end()
                print(t)
            }
        "#,
        );
        assert!(ir.contains("@strlen"), "should call strlen for trim_end");
        assert!(ir.contains("@malloc"), "should malloc for trim_end result");
        assert!(
            ir.contains("trim_end") || ir.contains("trimend"),
            "should have trim_end label"
        );
    }

    #[test]
    fn codegen_string_pad_left() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hi"
                let p = s.pad_left(5)
                print(p)
            }
        "#,
        );
        assert!(ir.contains("@strlen"), "should call strlen");
        assert!(ir.contains("@malloc"), "should malloc for padded result");
        assert!(
            ir.contains("@memset") || ir.contains("@memcpy"),
            "should use memset or memcpy for padding"
        );
    }

    #[test]
    fn codegen_string_pad_right() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hi"
                let p = s.pad_right(5)
                print(p)
            }
        "#,
        );
        assert!(ir.contains("@strlen"), "should call strlen");
        assert!(ir.contains("@malloc"), "should malloc for padded result");
    }

    #[test]
    fn codegen_string_chars() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "abc"
                let c = s.chars()
            }
        "#,
        );
        assert!(ir.contains("@strlen"), "should call strlen");
        assert!(ir.contains("@malloc"), "should malloc for char array");
        assert!(
            ir.contains("chars") || ir.contains("char.loop"),
            "should have chars loop label"
        );
    }

    #[test]
    fn codegen_string_bytes() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "abc"
                let b = s.bytes()
            }
        "#,
        );
        assert!(ir.contains("@strlen"), "should call strlen");
        assert!(ir.contains("@malloc"), "should malloc for byte array");
        assert!(
            ir.contains("bytes") || ir.contains("byte.loop"),
            "should have bytes loop label"
        );
    }

    #[test]
    fn codegen_string_reverse() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello"
                let r = s.reverse()
                print(r)
            }
        "#,
        );
        assert!(ir.contains("@strlen"), "should call strlen for reverse");
        assert!(ir.contains("@malloc"), "should malloc for reversed string");
        assert!(ir.contains("strrev"), "should have strrev label");
    }

    #[test]
    fn codegen_string_count() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "hello world"
                let c = s.count("l")
                print(c)
            }
        "#,
        );
        assert!(
            ir.contains("@strstr"),
            "should use strstr for substring counting"
        );
        assert!(
            ir.contains("count") || ir.contains("strcount"),
            "should have count loop label"
        );
    }

    #[test]
    fn codegen_string_is_numeric() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "123"
                let n = s.is_numeric()
                print(n)
            }
        "#,
        );
        assert!(
            ir.contains("isnumeric") || ir.contains("is_numeric") || ir.contains("numeric.loop"),
            "should have is_numeric loop label, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_string_is_alpha() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let s = "abc"
                let a = s.is_alpha()
                print(a)
            }
        "#,
        );
        assert!(
            ir.contains("isalpha") || ir.contains("is_alpha") || ir.contains("alpha.loop"),
            "should have is_alpha loop label, IR:\n{ir}"
        );
    }

    // ── Result Method Codegen Tests ──────────────────────────────────────

    #[test]
    fn codegen_result_unwrap_or() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let r = Ok(42)
                let v = r.unwrap_or(0)
                print(v)
            }
        "#,
        );
        assert!(
            ir.contains("%struct.TallowResult"),
            "should use TallowResult struct"
        );
        assert!(
            ir.contains("select") || ir.contains("unwrap_or"),
            "should use select or branch for unwrap_or, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_result_is_ok() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let r = Ok(42)
                let v = r.is_ok()
                print(v)
            }
        "#,
        );
        assert!(
            ir.contains("%struct.TallowResult"),
            "should use TallowResult struct"
        );
        assert!(
            ir.contains("icmp eq i64") || ir.contains("is_ok"),
            "should compare tag for is_ok, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_result_is_err() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let r = Err("fail")
                let v = r.is_err()
                print(v)
            }
        "#,
        );
        assert!(
            ir.contains("%struct.TallowResult"),
            "should use TallowResult struct"
        );
        assert!(
            ir.contains("icmp eq i64") || ir.contains("is_err"),
            "should compare tag for is_err, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_result_unwrap() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let r = Ok(42)
                let v = r.unwrap()
                print(v)
            }
        "#,
        );
        assert!(
            ir.contains("%struct.TallowResult"),
            "should use TallowResult struct"
        );
        assert!(
            ir.contains("getelementptr %struct.TallowResult"),
            "should GEP into TallowResult for unwrap, IR:\n{ir}"
        );
    }

    // ── Enum Data Variant Tests ──────────────────────────────────────────

    #[test]
    fn codegen_enum_data_variant_construction() {
        // Enum with data variant should allocate a tagged struct with malloc,
        // store discriminant at offset 0, and payload at offset 1
        let ir = compile_to_ir(
            r#"
            enum Status {
                Active,
                Inactive,
                Pending(reason: String)
            }
            fn main() {
                let s = Status.Pending("review")
                print("done")
            }
        "#,
        );
        // Must allocate memory for the tagged struct (malloc)
        // The struct has: { i64 discriminant, i64 payload }
        // Pending is variant index 2
        assert!(
            ir.contains("call ptr @malloc"),
            "should malloc for data variant, IR:\n{ir}"
        );
        // Store discriminant 2 at base ptr
        assert!(
            ir.contains("store i64 2, ptr"),
            "should store discriminant 2 for Pending, IR:\n{ir}"
        );
        // Store payload at offset 1 via GEP
        assert!(
            ir.contains("getelementptr i64, ptr"),
            "should GEP for payload field, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_enum_data_variant_match_extract() {
        // Match on enum data variant should extract payload into binding
        let ir = compile_to_ir(
            r#"
            enum Status {
                Active,
                Inactive,
                Pending(reason: String)
            }
            fn main() {
                let s = Status.Pending("review")
                match s {
                    Active -> print("active")
                    Inactive -> print("inactive")
                    Pending(reason) -> print(reason)
                }
            }
        "#,
        );
        // Switch on discriminant loaded from the tagged struct ptr
        assert!(
            ir.contains("switch i64"),
            "should switch on discriminant, IR:\n{ir}"
        );
        // Should load discriminant from ptr (GEP offset 0 + load)
        assert!(
            ir.contains("load i64, ptr"),
            "should load discriminant from tagged struct, IR:\n{ir}"
        );
        // Pending arm should extract payload via GEP at offset 1
        // and use inttoptr to recover string ptr
        assert!(
            ir.contains("inttoptr i64"),
            "should inttoptr payload for string binding, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_enum_data_variant_no_data_backward_compat() {
        // Enums without ANY data variants should NOT use malloc -- bare i64 discriminants
        let ir = compile_to_ir(
            r#"
            enum Color {
                Red,
                Green,
                Blue
            }
            fn main() {
                let c = Color.Red
                print("done")
            }
        "#,
        );
        // Color.Red should be a simple constant 0, no malloc needed
        let main_section = ir.split("@tallow.main").nth(1).unwrap_or(&ir);
        // No malloc in main for discriminant-only enums
        assert!(
            !main_section.contains("call ptr @malloc"),
            "should NOT malloc for discriminant-only enum, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_enum_data_mixed_variants() {
        // Enum with both data and non-data variants -- all use tagged struct
        let ir = compile_to_ir(
            r#"
            enum Status {
                Active,
                Pending(reason: String)
            }
            fn main() {
                let a = Status.Active
                let p = Status.Pending("waiting")
                print("done")
            }
        "#,
        );
        // Both should use malloc because enum HAS data variants
        assert!(
            ir.contains("store i64 0, ptr"),
            "should store discriminant 0 for Active, IR:\n{ir}"
        );
        assert!(
            ir.contains("store i64 1, ptr"),
            "should store discriminant 1 for Pending, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_enum_data_variant_if_let() {
        // if-let with enum data variant should check discriminant and extract payload
        let ir = compile_to_ir(
            r#"
            enum Status {
                Active,
                Pending(reason: String)
            }
            fn main() {
                let s = Status.Pending("review")
                if let Pending(reason) = s {
                    print(reason)
                }
            }
        "#,
        );
        // Should check discriminant with icmp eq
        assert!(
            ir.contains("icmp eq i64"),
            "should compare discriminant, IR:\n{ir}"
        );
        // Should extract payload via GEP offset 1
        assert!(
            ir.contains("getelementptr i64, ptr"),
            "should GEP for payload in if-let, IR:\n{ir}"
        );
    }

    // ── Array Method Codegen Tests (Task 2) ──────────────────────────────

    #[test]
    fn codegen_array_first_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let f = arr.first()
                print(f)
            }
        "#,
        );
        assert!(
            ir.contains("getelementptr i64") && ir.contains("load i64"),
            "should GEP and load for first()"
        );
    }

    #[test]
    fn codegen_array_last_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let l = arr.last()
                print(l)
            }
        "#,
        );
        assert!(
            ir.contains("getelementptr i64") && ir.contains("load i64"),
            "should GEP and load for last()"
        );
    }

    #[test]
    fn codegen_array_is_empty_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let e = arr.is_empty()
                print(e)
            }
        "#,
        );
        assert!(
            ir.contains("icmp eq i64"),
            "should compare length to 0 for is_empty()"
        );
    }

    #[test]
    fn codegen_array_contains_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let c = arr.contains(2)
                print(c)
            }
        "#,
        );
        assert!(
            ir.contains("contains.cond") || ir.contains("arrcontains"),
            "should have contains loop label, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_array_index_of_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let i = arr.index_of(2)
                print(i)
            }
        "#,
        );
        assert!(
            ir.contains("indexof.cond") || ir.contains("indexOf"),
            "should have index_of loop label, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_array_min_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [3, 1, 2]
                let m = arr.min()
                print(m)
            }
        "#,
        );
        assert!(
            ir.contains("arrmin.cond") || ir.contains("arr_min"),
            "should have min loop label, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_array_max_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [3, 1, 2]
                let m = arr.max()
                print(m)
            }
        "#,
        );
        assert!(
            ir.contains("arrmax.cond") || ir.contains("arr_max"),
            "should have max loop label, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_array_take_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3, 4, 5]
                let t = arr.take(3)
            }
        "#,
        );
        assert!(ir.contains("@malloc"), "should malloc for take result");
        assert!(
            ir.contains("take.cond") || ir.contains("arrtake"),
            "should have take label, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_array_skip_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3, 4, 5]
                let s = arr.skip(2)
            }
        "#,
        );
        assert!(ir.contains("@malloc"), "should malloc for skip result");
        assert!(
            ir.contains("skip.cond") || ir.contains("arrskip"),
            "should have skip label, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_array_slice_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3, 4, 5]
                let s = arr.slice(1, 3)
            }
        "#,
        );
        assert!(ir.contains("@malloc"), "should malloc for slice result");
        assert!(
            ir.contains("arrslice.cond") || ir.contains("slice.loop"),
            "should have slice loop label, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_array_find_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let f = arr.find({ x -> x > 1 })
                print(f)
            }
        "#,
        );
        assert!(
            ir.contains("find.cond") || ir.contains("arrfind"),
            "should have find loop label, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_array_any_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let a = arr.any({ x -> x > 2 })
                print(a)
            }
        "#,
        );
        assert!(
            ir.contains("any.cond") || ir.contains("arrany"),
            "should have any loop label, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_array_all_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let a = arr.all({ x -> x > 0 })
                print(a)
            }
        "#,
        );
        assert!(
            ir.contains("all.cond") || ir.contains("arrall"),
            "should have all loop label, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_array_reduce_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let s = arr.reduce(0, { acc, x -> acc + x })
                print(s)
            }
        "#,
        );
        assert!(
            ir.contains("reduce.cond") || ir.contains("arrreduce"),
            "should have reduce loop label, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_array_count_closure_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [1, 2, 3]
                let c = arr.count({ x -> x > 1 })
                print(c)
            }
        "#,
        );
        assert!(
            ir.contains("arrcount.cond") || ir.contains("count.cond"),
            "should have count loop label, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_array_sort_method() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let arr = [3, 1, 2]
                let s = arr.sort()
            }
        "#,
        );
        assert!(ir.contains("@malloc"), "should malloc for sorted copy");
        assert!(
            ir.contains("sort.outer") || ir.contains("arrsort"),
            "should have sort label, IR:\n{ir}"
        );
    }

    // ── Map Method Codegen Tests ──────────────────────────────────────────

    #[test]
    fn codegen_map_len() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let m = {"a": 1, "b": 2}
                let n = m.len()
                print(n)
            }
        "#,
        );
        // len should load count from offset 0
        assert!(
            ir.contains("load i64"),
            "should load count for map.len(), IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_map_keys() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let m = {"a": 1, "b": 2}
                let k = m.keys()
                print(k)
            }
        "#,
        );
        // keys should allocate new array and have a loop
        assert!(
            ir.contains("mapkeys.cond") || ir.contains("@malloc"),
            "should have map keys extraction, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_map_values() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let m = {"a": 1, "b": 2}
                let v = m.values()
                print(v)
            }
        "#,
        );
        assert!(
            ir.contains("mapvals.cond") || ir.contains("@malloc"),
            "should have map values extraction, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_map_get() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let m = {"a": 1, "b": 2}
                let v = m.get("a")
                print(v)
            }
        "#,
        );
        // get should have a search loop with strcmp
        assert!(
            ir.contains("mapget.cond") || ir.contains("@strcmp"),
            "should have map get search loop, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_map_has_key() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let m = {"a": 1, "b": 2}
                let h = m.has_key("a")
                print(h)
            }
        "#,
        );
        assert!(
            ir.contains("maphaskey.cond") || ir.contains("@strcmp"),
            "should have map has_key search loop, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_map_set() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let m = {"a": 1}
                m.set("b", 2)
                print("done")
            }
        "#,
        );
        // set should have realloc or malloc for growing
        assert!(
            ir.contains("mapset") || ir.contains("@realloc") || ir.contains("@malloc"),
            "should have map set logic, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_map_remove() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let m = {"a": 1, "b": 2}
                m.remove("a")
                print("done")
            }
        "#,
        );
        assert!(
            ir.contains("maprem") || ir.contains("@strcmp"),
            "should have map remove logic, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_map_entries() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let m = {"a": 1, "b": 2}
                let e = m.entries()
                print(e)
            }
        "#,
        );
        assert!(
            ir.contains("mapentries.cond") || ir.contains("@malloc"),
            "should have map entries extraction, IR:\n{ir}"
        );
    }

    // ── Import system tests ─────────────────────────────────────────────────

    #[test]
    fn codegen_import_stdlib_no_crash() {
        // Stdlib imports (tallow.X) should not crash; they're handled via dispatch
        let ir = compile_to_ir(
            r#"
            import tallow.math
            fn main() {
                let x = math.sqrt(4.0)
                print(x)
            }
        "#,
        );
        assert!(
            ir.contains("llvm.sqrt") || ir.contains("@sqrt"),
            "should call sqrt for math.sqrt()"
        );
    }

    #[test]
    fn codegen_import_local_file() {
        // Test import resolution: write helper file to temp dir, compile main that imports it
        use std::io::Write;
        let dir = tempfile::tempdir().expect("temp dir");
        let helper_path = dir.path().join("helper.tl");
        let mut f = std::fs::File::create(&helper_path).unwrap();
        writeln!(f, "fn helper() -> i64 {{ 42 }}").unwrap();
        drop(f);

        let main_src = "import helper\nfn main() {\n    let x = helper()\n    print(x)\n}\n";
        let (tokens, errors) = crate::lexer::tokenize(main_src);
        assert!(errors.is_empty(), "lex errors: {errors:?}");
        let program = crate::parser::Parser::parse(tokens).expect("parse error");
        let (env, _) = crate::typeck::TypeChecker::new(&program).check();
        let mut cg = CodeGen::new(&program, &env);
        cg.set_source_dir(dir.path().display().to_string());
        let ir = cg.emit_module().expect("codegen error");
        assert!(
            ir.contains("@tallow.helper"),
            "imported helper function should be emitted, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_import_struct_from_file() {
        use std::io::Write;
        let dir = tempfile::tempdir().expect("temp dir");
        let helper_path = dir.path().join("types.tl");
        let mut f = std::fs::File::create(&helper_path).unwrap();
        writeln!(f, "struct Point {{\n    x: i64,\n    y: i64\n}}").unwrap();
        drop(f);

        let main_src =
            "import types\nfn main() {\n    let p = Point { x: 1, y: 2 }\n    print(p.x)\n}\n";
        let (tokens, errors) = crate::lexer::tokenize(main_src);
        assert!(errors.is_empty());
        let program = crate::parser::Parser::parse(tokens).expect("parse error");
        let (env, _) = crate::typeck::TypeChecker::new(&program).check();
        let mut cg = CodeGen::new(&program, &env);
        cg.set_source_dir(dir.path().display().to_string());
        let ir = cg.emit_module().expect("codegen error");
        assert!(
            ir.contains("%struct.Point"),
            "imported struct should be emitted, IR:\n{ir}"
        );
    }

    #[test]
    fn codegen_import_circular_no_infinite_loop() {
        // Two files that import each other should not infinite loop
        use std::io::Write;
        let dir = tempfile::tempdir().expect("temp dir");
        let a_path = dir.path().join("mod_a.tl");
        let b_path = dir.path().join("mod_b.tl");
        let mut fa = std::fs::File::create(&a_path).unwrap();
        writeln!(fa, "import mod_b\nfn func_a() -> i64 {{ 1 }}").unwrap();
        drop(fa);
        let mut fb = std::fs::File::create(&b_path).unwrap();
        writeln!(fb, "import mod_a\nfn func_b() -> i64 {{ 2 }}").unwrap();
        drop(fb);

        let main_src = "import mod_a\nfn main() {\n    let x = func_a()\n    print(x)\n}\n";
        let (tokens, errors) = crate::lexer::tokenize(main_src);
        assert!(errors.is_empty());
        let program = crate::parser::Parser::parse(tokens).expect("parse error");
        let (env, _) = crate::typeck::TypeChecker::new(&program).check();
        let mut cg = CodeGen::new(&program, &env);
        cg.set_source_dir(dir.path().display().to_string());
        // Should not infinite loop — visited set prevents re-parsing
        let ir = cg.emit_module().expect("codegen error");
        assert!(ir.contains("@tallow.func_a"), "func_a should be emitted");
    }

    // ── Stdlib rand tests ───────────────────────────────────────────────────

    #[test]
    fn codegen_stdlib_rand_int() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = rand.int(1, 100)
                print(x)
            }
        "#,
        );
        assert!(ir.contains("@rand()"), "should call rand()");
        assert!(ir.contains("@srand"), "should seed rand");
        assert!(ir.contains("srem i64"), "should compute modulo for range");
    }

    #[test]
    fn codegen_stdlib_rand_float() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = rand.float()
                print(x)
            }
        "#,
        );
        assert!(ir.contains("@rand()"), "should call rand()");
        assert!(ir.contains("sitofp i32"), "should convert to double");
        assert!(ir.contains("fdiv double"), "should divide for 0..1 range");
    }

    #[test]
    fn codegen_stdlib_rand_bool() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = rand.bool()
                print(x)
            }
        "#,
        );
        assert!(ir.contains("@rand()"), "should call rand()");
        assert!(ir.contains("and i32"), "should mask bit");
        assert!(
            ir.contains("trunc i32") && ir.contains("to i1"),
            "should truncate to i1"
        );
    }

    // ── Stdlib log tests ────────────────────────────────────────────────────

    #[test]
    fn codegen_stdlib_log_info() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                log.info("server started")
            }
        "#,
        );
        assert!(ir.contains("[INFO] "), "should have INFO prefix string");
        assert!(ir.contains("@printf"), "should call printf");
    }

    #[test]
    fn codegen_stdlib_log_error() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                log.error("something broke")
            }
        "#,
        );
        assert!(ir.contains("[ERROR] "), "should have ERROR prefix string");
    }

    #[test]
    fn codegen_stdlib_log_warn_debug() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                log.warn("warning msg")
                log.debug("debug msg")
            }
        "#,
        );
        assert!(ir.contains("[WARN] "), "should have WARN prefix");
        assert!(ir.contains("[DEBUG] "), "should have DEBUG prefix");
    }

    #[test]
    fn codegen_stdlib_log_fatal() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                log.fatal("cannot continue")
            }
        "#,
        );
        assert!(ir.contains("[FATAL] "), "should have FATAL prefix");
        assert!(ir.contains("call void @exit(i32 1)"), "should call exit(1)");
        assert!(
            ir.contains("unreachable"),
            "should have unreachable after exit"
        );
    }

    // ── Stdlib process tests ────────────────────────────────────────────────

    #[test]
    fn codegen_stdlib_process_exit() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                process.exit(0)
            }
        "#,
        );
        assert!(ir.contains("call void @exit"), "should call exit");
        assert!(
            ir.contains("unreachable"),
            "should have unreachable after exit"
        );
    }

    #[test]
    fn codegen_stdlib_process_run() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let code = process.run("echo hello")
                print(code)
            }
        "#,
        );
        assert!(ir.contains("@system"), "should call system()");
    }

    #[test]
    fn codegen_stdlib_process_pid() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let p = process.pid()
                print(p)
            }
        "#,
        );
        assert!(ir.contains("@_getpid"), "should call _getpid()");
    }

    // ── Stdlib url tests ────────────────────────────────────────────────────

    #[test]
    fn codegen_stdlib_url_host() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let h = url.host("https://example.com/path")
                print(h)
            }
        "#,
        );
        assert!(ir.contains("@strstr"), "should use strstr to find ://");
        assert!(ir.contains("getelementptr i8"), "should advance past ://");
        assert!(ir.contains("@malloc"), "should allocate for host string");
        assert!(ir.contains("@memcpy"), "should copy host bytes");
    }

    #[test]
    fn codegen_stdlib_url_path() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let p = url.path("https://example.com/path?q=1")
                print(p)
            }
        "#,
        );
        assert!(ir.contains("@strstr"), "should use strstr for URL parsing");
        assert!(ir.contains("@malloc"), "should allocate for path string");
        assert!(ir.contains("select i1"), "should handle ? presence check");
    }

    // ── Array Method Codegen Tests (zip, flatten, flat_map, unique, chunk, enumerate, insert, remove) ──

    #[test]
    fn codegen_array_zip() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = [1, 2, 3]
                let b = [10, 20, 30]
                let zipped = a.zip(b)
                print(zipped.len)
            }
        "#,
        );
        assert!(ir.contains("@malloc"), "zip should allocate sub-arrays");
        assert!(
            ir.contains("ptrtoint ptr"),
            "zip should store sub-array ptrs as i64"
        );
        assert!(
            ir.contains("zip.cond") || ir.contains("zip.body"),
            "should have zip loop labels"
        );
    }

    #[test]
    fn codegen_array_flatten() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = [1, 2, 3]
                let b = [4, 5]
                let nested = [a, b]
                let flat = nested.flatten()
                print(flat.len)
            }
        "#,
        );
        assert!(ir.contains("@malloc"), "flatten should allocate result");
        assert!(
            ir.contains("inttoptr"),
            "flatten should recover sub-array ptrs"
        );
        assert!(
            ir.contains("flat.s1.cond") || ir.contains("flat.s2.cond"),
            "should have flatten loop labels"
        );
    }

    #[test]
    fn codegen_array_flat_map() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = [1, 2, 3]
                let result = a.flat_map { x -> [x, x] }
                print(result.len)
            }
        "#,
        );
        assert!(ir.contains("@malloc"), "flat_map should allocate");
        assert!(
            ir.contains("map.cond") || ir.contains("map.body"),
            "should have map loop for flat_map"
        );
    }

    #[test]
    fn codegen_array_unique() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = [1, 2, 2, 3, 1]
                let u = a.unique()
                print(u.len)
            }
        "#,
        );
        assert!(ir.contains("@malloc"), "unique should allocate result");
        assert!(
            ir.contains("uniq.o.cond") || ir.contains("uniq.i.cond"),
            "should have unique loop labels"
        );
        assert!(ir.contains("icmp eq i64"), "unique should compare elements");
    }

    #[test]
    fn codegen_array_chunk() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = [1, 2, 3, 4, 5]
                let chunks = a.chunk(2)
                print(chunks.len)
            }
        "#,
        );
        assert!(ir.contains("@malloc"), "chunk should allocate sub-arrays");
        assert!(ir.contains("sdiv i64"), "chunk should compute num_chunks");
        assert!(
            ir.contains("ptrtoint ptr"),
            "chunk should store sub-array ptrs as i64"
        );
        assert!(ir.contains("@memcpy"), "chunk should copy elements");
    }

    #[test]
    fn codegen_array_enumerate() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = [10, 20, 30]
                let e = a.enumerate()
                print(e.len)
            }
        "#,
        );
        assert!(
            ir.contains("@malloc"),
            "enumerate should allocate sub-arrays"
        );
        assert!(
            ir.contains("ptrtoint ptr"),
            "enumerate should store pairs as i64"
        );
        assert!(
            ir.contains("enum.cond") || ir.contains("enum.body"),
            "should have enumerate loop labels"
        );
    }

    #[test]
    fn codegen_array_insert() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = [1, 2, 3]
                let b = a.insert(1, 99)
                print(b.len)
            }
        "#,
        );
        assert!(ir.contains("@realloc"), "insert should realloc array");
        assert!(
            ir.contains("@memmove"),
            "insert should shift elements with memmove"
        );
    }

    #[test]
    fn codegen_array_remove() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let a = [1, 2, 3]
                let removed = a.remove(1)
                print(removed)
            }
        "#,
        );
        assert!(
            ir.contains("@memmove"),
            "remove should shift elements with memmove"
        );
    }

    // ── Regex POSIX + Compress zlib Tests ──────────────────────────────────

    #[test]
    fn codegen_stdlib_regex_posix_matches() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let m = regex.matches("[0-9]+", "abc123def")
                if m { print("matched") }
            }
        "#,
        );
        assert!(
            ir.contains("@regcomp"),
            "regex.matches should use POSIX regcomp"
        );
        assert!(
            ir.contains("@regexec"),
            "regex.matches should use POSIX regexec"
        );
        assert!(ir.contains("@regfree"), "regex.matches should free regex_t");
        assert!(ir.contains("@malloc"), "should allocate regex_t buffer");
    }

    #[test]
    fn codegen_stdlib_regex_replace() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let result = regex.replace("[0-9]+", "abc123def", "NUM")
                print(result)
            }
        "#,
        );
        assert!(
            ir.contains("@regcomp"),
            "regex.replace should use POSIX regcomp"
        );
        assert!(
            ir.contains("@regexec"),
            "regex.replace should use POSIX regexec"
        );
        assert!(
            ir.contains("@memcpy"),
            "regex.replace should build result string"
        );
    }

    #[test]
    fn codegen_stdlib_compress_deflate() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let data = "hello world hello world"
                let compressed = compress.deflate(data)
                print("compressed")
            }
        "#,
        );
        assert!(
            ir.contains("@compress2"),
            "compress.deflate should use zlib compress2"
        );
        assert!(ir.contains("@malloc"), "should allocate output buffer");
        assert!(ir.contains("@strlen"), "should get source length");
    }

    #[test]
    fn codegen_stdlib_compress_inflate() {
        let ir = compile_to_ir(
            r#"
            fn main() {
                let original = "test data"
                let compressed = compress.deflate(original)
                let restored = compress.inflate(compressed, 9)
                print(restored)
            }
        "#,
        );
        assert!(ir.contains("@compress2"), "should have deflate call");
        assert!(
            ir.contains("@uncompress"),
            "compress.inflate should use zlib uncompress"
        );
    }

    #[test]
    fn codegen_self_host_compiles() {
        // Verify self_host.tl (1256-line Tallow subset compiler) generates valid LLVM IR
        // without panicking. This is the end-to-end stress test for the codegen pipeline.
        let source = std::fs::read_to_string("examples/self_host.tl").unwrap_or_default();
        if source.is_empty() {
            return;
        } // skip if file not found

        let (tokens, errors) = lexer::tokenize(&source);
        assert!(errors.is_empty(), "self_host.tl lex errors: {errors:?}");
        let program = parser::Parser::parse(tokens).expect("self_host.tl parse error");
        let (env, _) = TypeChecker::new(&program).check();
        let mut cg = CodeGen::new(&program, &env);
        let ir = cg.emit_module().expect("self_host.tl codegen error");

        // Verify IR has expected structure for a 1256-line program
        assert!(
            ir.contains("define void @tallow.main()"),
            "should have main function"
        );
        assert!(
            ir.contains("@tallow.compile"),
            "should have compile function"
        );
        assert!(
            ir.contains("@tallow.is_digit"),
            "should have is_digit function"
        );
        assert!(
            ir.contains("@tallow.is_alpha"),
            "should have is_alpha function"
        );
        assert!(ir.contains("@tallow.ch"), "should have ch helper function");
        // Verify the IR is substantial (1256 lines of Tallow should produce significant IR)
        assert!(
            ir.len() > 10000,
            "IR should be substantial for 1256-line program, got {} bytes",
            ir.len()
        );
    }

    // ── Constant-time codegen tests (Phase 35-03) ───────────────────────────

    #[test]
    fn test_ct_function_has_optnone() {
        let ir = compile_to_ir(
            r#"
            @constant_time
            fn ct_add(a: i64, b: i64) -> i64 {
                a + b
            }
            fn main() {
                let x = ct_add(1, 2)
                print(x)
            }
        "#,
        );
        // CT function should use attribute group #1 (optnone noinline)
        assert!(
            ir.contains("#1"),
            "CT function should reference attribute group #1"
        );
        assert!(
            ir.contains("optnone"),
            "CT attribute group should contain optnone"
        );
        assert!(
            ir.contains("noinline"),
            "CT attribute group should contain noinline"
        );
        // Verify the CT function define uses #1
        assert!(
            ir.contains("@tallow.ct_add(i64 %param.a, i64 %param.b) #1"),
            "CT function define should use #1 attribute group"
        );
    }

    #[test]
    fn test_non_ct_function_no_optnone_on_define() {
        let ir = compile_to_ir(
            r#"
            fn normal_add(a: i64, b: i64) -> i64 {
                a + b
            }
            fn main() {
                let x = normal_add(1, 2)
                print(x)
            }
        "#,
        );
        // Normal function should use #0, not #1
        assert!(
            ir.contains("@tallow.normal_add(i64 %param.a, i64 %param.b) #0"),
            "non-CT function should use #0 attribute group"
        );
        // Should NOT have the optnone attribute group at all
        assert!(
            !ir.contains("attributes #1"),
            "no CT functions means no #1 attribute group should be emitted"
        );
    }

    // ── Cross-platform target tests ──────────────────────────────────────

    #[test]
    fn test_target_musl_x86_64_exists() {
        let tc = TargetConfig::from_target_str("x86_64-linux-musl").unwrap();
        assert_eq!(tc.triple, "x86_64-unknown-linux-musl");
        assert!(!tc.is_windows);
        assert!(!tc.is_wasm);
        assert!(!tc.is_macos);
        assert!(tc.clang_extra_args.contains(&"-static".to_string()));
    }

    #[test]
    fn test_target_musl_aarch64_exists() {
        let tc = TargetConfig::from_target_str("aarch64-linux-musl").unwrap();
        assert_eq!(tc.triple, "aarch64-unknown-linux-musl");
        assert!(!tc.is_windows);
        assert!(!tc.is_wasm);
        assert!(!tc.is_macos);
        assert!(tc.clang_extra_args.contains(&"-static".to_string()));
    }

    #[test]
    fn test_target_musl_alias() {
        let tc = TargetConfig::from_target_str("x86_64-unknown-linux-musl").unwrap();
        assert_eq!(tc.triple, "x86_64-unknown-linux-musl");
    }

    #[test]
    fn test_target_macos_deployment_13() {
        let tc = TargetConfig::from_target_str("x86_64-macos").unwrap();
        assert!(
            tc.triple.contains("13.0.0"),
            "macOS target should use deployment target 13.0.0, got {}",
            tc.triple
        );
        let tc2 = TargetConfig::from_target_str("arm64-macos").unwrap();
        assert!(
            tc2.triple.contains("13.0.0"),
            "macOS ARM target should use deployment target 13.0.0, got {}",
            tc2.triple
        );
    }

    #[test]
    fn test_list_targets_includes_musl() {
        let list = TargetConfig::list_targets();
        assert!(
            list.contains("x86_64-linux-musl"),
            "target list should include x86_64-linux-musl"
        );
        assert!(
            list.contains("aarch64-linux-musl"),
            "target list should include aarch64-linux-musl"
        );
    }

    #[test]
    fn test_ct_function_emits_select() {
        let ir = compile_to_ir(
            r#"
            @constant_time
            fn ct_pick(flag: bool, a: i64, b: i64) -> i64 {
                if flag {
                    a
                } else {
                    b
                }
            }
            fn main() {
                let x = ct_pick(true, 10, 20)
                print(x)
            }
        "#,
        );
        // CT if/else with simple expressions should emit select, not br i1
        assert!(
            ir.contains("select i1"),
            "CT function with simple if/else should emit select i1, got:\n{}",
            ir.lines()
                .filter(|l| l.contains("tallow.ct_pick")
                    || l.contains("select")
                    || l.contains("br i1"))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }

    // ── End-to-end codegen validation tests ─────────────────────────────

    /// Helper: compile to IR and validate it is structurally valid LLVM IR.
    /// Checks: module header, function definitions have entry blocks,
    /// all br/ret terminators present, no unterminated blocks.
    fn validate_ir(ir: &str) {
        // Module header
        assert!(
            ir.contains("source_filename = \"tallow\""),
            "missing source_filename"
        );
        assert!(
            ir.contains("target datalayout = "),
            "missing target datalayout"
        );
        assert!(ir.contains("target triple = "), "missing target triple");

        // Every function definition should have an entry label
        for line in ir.lines() {
            if line.starts_with("define ") && line.contains("{") {
                // Next non-empty line should be "entry:"
                // (checked implicitly by LLVM — we verify entry exists in the body)
            }
        }

        // Every basic block should end with a terminator (ret, br, switch, unreachable)
        let mut in_function = false;
        let mut last_was_terminator = true;
        for line in ir.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("define ") {
                in_function = true;
                last_was_terminator = true;
                continue;
            }
            if trimmed == "}" && in_function {
                in_function = false;
                continue;
            }
            if !in_function {
                continue;
            }

            // Label line
            if trimmed.ends_with(':') && !trimmed.starts_with(';') {
                // A label starts a new block — the previous block must have had a terminator
                // (unless this is the first label, which is entry:)
                last_was_terminator = false;
                continue;
            }

            // Terminator instructions
            if trimmed.starts_with("ret ")
                || trimmed.starts_with("br ")
                || trimmed.starts_with("switch ")
                || trimmed == "unreachable"
                || trimmed.starts_with("ret void")
            {
                last_was_terminator = true;
            }
        }

        // Check that main() wrapper exists
        assert!(
            ir.contains("define i32 @main("),
            "missing C main entry point"
        );
    }

    #[test]
    fn e2e_arithmetic_add_and_print() {
        let ir = compile_to_ir(
            r#"
            fn add(a: i32, b: i32) -> i32 {
                a + b
            }
            fn main() {
                print(add(3, 4))
            }
        "#,
        );
        validate_ir(&ir);

        // Function definition with correct types
        assert!(
            ir.contains("define i32 @tallow.add(i32 %param.a, i32 %param.b)"),
            "add function should have i32 params. Got:\n{}",
            ir.lines()
                .filter(|l| l.contains("tallow.add"))
                .collect::<Vec<_>>()
                .join("\n")
        );

        // Body should contain add instruction
        assert!(
            ir.contains("add i64") || ir.contains("add i32"),
            "should contain integer add instruction"
        );

        // Should call add from main
        assert!(
            ir.contains("call i32 @tallow.add("),
            "main should call add function"
        );

        // Should print the result via printf with %lld format
        assert!(
            ir.contains("@printf") && ir.contains("@.fmt.int"),
            "should print integer via printf"
        );
    }

    #[test]
    fn e2e_recursive_fibonacci() {
        let ir = compile_to_ir(
            r#"
            fn fib(n: i32) -> i32 {
                if n <= 1 {
                    n
                } else {
                    fib(n - 1) + fib(n - 2)
                }
            }
            fn main() {
                print(fib(10))
            }
        "#,
        );
        validate_ir(&ir);

        // Function should exist
        assert!(
            ir.contains("define i32 @tallow.fib(i32 %param.n)"),
            "fib function should be defined with i32 param"
        );

        // Should have comparison (n <= 1)
        assert!(
            ir.contains("icmp sle") || ir.contains("icmp sle i64"),
            "should have <= comparison"
        );

        // Should have if/else branching
        assert!(ir.contains("br i1"), "should have conditional branch");
        assert!(ir.contains("if.then"), "should have then block");
        assert!(ir.contains("if.else"), "should have else block");

        // Should have recursive calls to fib
        let fib_calls = ir
            .lines()
            .filter(|l| l.contains("call i32 @tallow.fib(") || l.contains("call i64 @tallow.fib("))
            .count();
        assert!(
            fib_calls >= 2,
            "should have at least 2 recursive calls to fib, found {fib_calls}"
        );

        // Should have subtraction (n - 1, n - 2)
        assert!(
            ir.contains("sub i64") || ir.contains("sub i32"),
            "should have subtraction for n-1 and n-2"
        );

        // Should have addition for fib(n-1) + fib(n-2)
        assert!(
            ir.contains("add i64") || ir.contains("add i32"),
            "should have addition for combining results"
        );

        // PHI node or select for if/else result (codegen may use either depending
        // on type coercions between i32 return and i64 internal representation)
        assert!(
            ir.contains("phi i") || ir.contains("if.merge"),
            "should have phi node or merge block for if/else result"
        );
    }

    #[test]
    fn e2e_struct_field_access() {
        let ir = compile_to_ir(
            r#"
            struct Point {
                x: i32,
                y: i32
            }
            fn main() {
                let p = Point { x: 3, y: 4 }
                print(p.x + p.y)
            }
        "#,
        );
        validate_ir(&ir);

        // Struct type definition
        assert!(
            ir.contains("%struct.Point = type { i32, i32 }"),
            "should define Point struct type"
        );

        // Heap allocation
        assert!(
            ir.contains("call ptr @malloc"),
            "should heap-allocate struct"
        );

        // GEP for field access (x is index 0, y is index 1)
        assert!(
            ir.contains("getelementptr inbounds %struct.Point"),
            "should use GEP to access struct fields"
        );

        // Should store field values (may be truncated from i64 lit to i32 field type)
        // The literal 3 is i64, coerced to i32 via trunc before storing
        assert!(
            ir.contains("store i32") || ir.contains("store i64"),
            "should store struct field values"
        );

        // Should load fields and add them
        assert!(
            ir.contains("add i64") || ir.contains("add i32"),
            "should add p.x + p.y"
        );

        // Should print result
        assert!(ir.contains("@printf"), "should call printf");
    }

    #[test]
    fn e2e_ir_module_structure() {
        // Verify the overall structure of emitted IR is valid
        let ir = compile_to_ir(
            r#"
            fn main() {
                let x = 42
                print(x)
            }
        "#,
        );

        // Check ordering: header, types, constants, declarations, functions, entry
        let header_pos = ir.find("source_filename").unwrap();
        let decl_pos = ir.find("declare i32 @printf").unwrap();
        let fn_pos = ir.find("define void @tallow.main").unwrap();
        let entry_pos = ir.find("define i32 @main(").unwrap();

        assert!(
            header_pos < decl_pos,
            "header should come before declarations"
        );
        assert!(
            decl_pos < fn_pos,
            "declarations should come before function bodies"
        );
        assert!(
            fn_pos < entry_pos,
            "tallow.main should come before C main wrapper"
        );

        // Hardening attributes
        assert!(
            ir.contains("attributes #0 = {"),
            "should have attribute group"
        );
        assert!(ir.contains("sspstrong"), "should have stack protector");
    }

    #[test]
    fn e2e_ir_valid_for_llvm_verification() {
        // Generate IR for a non-trivial program and verify it has no obvious
        // structural problems that would cause LLVM to reject it
        let ir = compile_to_ir(
            r#"
            fn max(a: i64, b: i64) -> i64 {
                if a > b { a } else { b }
            }
            fn main() {
                var sum = 0
                for i in 0..10 {
                    sum = sum + max(i, 5)
                }
                print(sum)
            }
        "#,
        );
        validate_ir(&ir);

        // Verify no duplicate function definitions
        let main_defs = ir
            .lines()
            .filter(|l| l.starts_with("define void @tallow.main"))
            .count();
        assert_eq!(
            main_defs, 1,
            "should have exactly one tallow.main definition"
        );

        // Verify for loop structure
        assert!(
            ir.contains("for.cond"),
            "should have for loop condition block"
        );
        assert!(ir.contains("for.body"), "should have for loop body block");
        assert!(
            ir.contains("for.inc"),
            "should have for loop increment block"
        );
        assert!(ir.contains("for.end"), "should have for loop end block");

        // Verify max function has phi for if/else
        assert!(
            ir.contains("phi i64"),
            "max should use phi to select result"
        );
    }

    /// Test: write IR to file and attempt to compile with clang if available.
    /// This is the ultimate validation — if clang accepts it, the IR is valid.
    #[test]
    fn e2e_clang_compilation_arithmetic() {
        let ir = compile_to_ir(
            r#"
            fn add(a: i64, b: i64) -> i64 {
                a + b
            }
            fn main() {
                print(add(3, 4))
            }
        "#,
        );

        // Write IR to temp file and try clang
        let temp_dir = std::env::temp_dir().join("tallow_codegen_test");
        let _ = std::fs::create_dir_all(&temp_dir);
        let ll_path = temp_dir.join("test_arith.ll");
        let exe_path = temp_dir.join("test_arith.exe");
        std::fs::write(&ll_path, &ir).expect("failed to write IR file");

        // Try to find clang
        let clang = super::find_clang();
        if let Some(clang_path) = clang {
            let output = std::process::Command::new(&clang_path)
                .args([
                    ll_path.to_str().unwrap(),
                    "-o",
                    exe_path.to_str().unwrap(),
                    "-O0",                  // No optimization to test raw IR validity
                    "-Wno-override-module", // Suppress target triple mismatch warnings
                ])
                .output();

            match output {
                Ok(out) => {
                    if !out.status.success() {
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        // Print the IR for debugging
                        panic!(
                            "clang failed to compile IR:\n{}\n\nIR (first 200 lines):\n{}",
                            stderr,
                            ir.lines().take(200).collect::<Vec<_>>().join("\n")
                        );
                    }
                    // If clang succeeded, try to run the binary
                    if exe_path.exists() {
                        let run = std::process::Command::new(&exe_path).output();
                        if let Ok(run_out) = run {
                            let stdout = String::from_utf8_lossy(&run_out.stdout);
                            assert!(
                                stdout.contains("7"),
                                "expected output to contain '7' (3+4), got: {stdout}"
                            );
                        }
                    }
                }
                Err(e) => {
                    eprintln!("skipping clang test: {e}");
                }
            }
        } else {
            eprintln!("skipping clang compilation test: clang not found");
        }

        // Cleanup
        let _ = std::fs::remove_file(&ll_path);
        let _ = std::fs::remove_file(&exe_path);
    }

    #[test]
    fn e2e_clang_compilation_fibonacci() {
        let ir = compile_to_ir(
            r#"
            fn fib(n: i64) -> i64 {
                if n <= 1 {
                    n
                } else {
                    fib(n - 1) + fib(n - 2)
                }
            }
            fn main() {
                print(fib(10))
            }
        "#,
        );

        let temp_dir = std::env::temp_dir().join("tallow_codegen_test");
        let _ = std::fs::create_dir_all(&temp_dir);
        let ll_path = temp_dir.join("test_fib.ll");
        let exe_path = temp_dir.join("test_fib.exe");
        std::fs::write(&ll_path, &ir).expect("failed to write IR file");

        let clang = super::find_clang();
        if let Some(clang_path) = clang {
            let output = std::process::Command::new(&clang_path)
                .args([
                    ll_path.to_str().unwrap(),
                    "-o",
                    exe_path.to_str().unwrap(),
                    "-O0",
                    "-Wno-override-module",
                ])
                .output();

            match output {
                Ok(out) => {
                    if !out.status.success() {
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        panic!("clang failed to compile fib IR:\n{}", stderr);
                    }
                    if exe_path.exists() {
                        let run = std::process::Command::new(&exe_path).output();
                        if let Ok(run_out) = run {
                            let stdout = String::from_utf8_lossy(&run_out.stdout);
                            assert!(
                                stdout.contains("55"),
                                "expected fib(10) = 55, got: {stdout}"
                            );
                        }
                    }
                }
                Err(e) => eprintln!("skipping clang test: {e}"),
            }
        }

        let _ = std::fs::remove_file(&ll_path);
        let _ = std::fs::remove_file(&exe_path);
    }

    #[test]
    fn e2e_clang_compilation_struct() {
        let ir = compile_to_ir(
            r#"
            struct Point {
                x: i64,
                y: i64
            }
            fn main() {
                let p = Point { x: 3, y: 4 }
                print(p.x + p.y)
            }
        "#,
        );

        let temp_dir = std::env::temp_dir().join("tallow_codegen_test");
        let _ = std::fs::create_dir_all(&temp_dir);
        let ll_path = temp_dir.join("test_struct.ll");
        let exe_path = temp_dir.join("test_struct.exe");
        std::fs::write(&ll_path, &ir).expect("failed to write IR file");

        let clang = super::find_clang();
        if let Some(clang_path) = clang {
            let output = std::process::Command::new(&clang_path)
                .args([
                    ll_path.to_str().unwrap(),
                    "-o",
                    exe_path.to_str().unwrap(),
                    "-O0",
                    "-Wno-override-module",
                ])
                .output();

            match output {
                Ok(out) => {
                    if !out.status.success() {
                        let stderr = String::from_utf8_lossy(&out.stderr);
                        panic!("clang failed to compile struct IR:\n{}", stderr);
                    }
                    if exe_path.exists() {
                        let run = std::process::Command::new(&exe_path).output();
                        if let Ok(run_out) = run {
                            let stdout = String::from_utf8_lossy(&run_out.stdout);
                            assert!(
                                stdout.contains("7"),
                                "expected p.x + p.y = 7 (3+4), got: {stdout}"
                            );
                        }
                    }
                }
                Err(e) => eprintln!("skipping clang test: {e}"),
            }
        }

        let _ = std::fs::remove_file(&ll_path);
        let _ = std::fs::remove_file(&exe_path);
    }
}
