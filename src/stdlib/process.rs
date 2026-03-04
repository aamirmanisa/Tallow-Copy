//! Standard library: `nixe.process` -- Process management.
//!
//! Note: This module is `crate::stdlib::process`, which is distinct from
//! `std::process`. Use fully qualified `std::process::Command` etc. when
//! implementing to avoid ambiguity.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.process.*` function call.
///
/// Functions already implemented inline in interp.rs (exec/run, exit, pid)
/// return None to fall through.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        // Implemented inline in interp.rs — fall through
        "exec" | "run" | "exit" | "pid" => None,
        // Not yet implemented
        "spawn" => Some(not_yet("process.spawn")),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.process` object (e.g., Process).
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn not_yet(name: &str) -> StdlibResult {
    Err(format!("{name} is not yet implemented"))
}
