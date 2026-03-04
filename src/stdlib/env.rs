//! Standard library: `nixe.env` -- Environment variables.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.env.*` function call.
///
/// Functions already implemented inline in interp.rs (get, cwd, home, args)
/// return None to fall through.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        // Implemented inline in interp.rs — fall through
        "get" | "cwd" | "home" | "args" => None,
        // Not yet implemented
        "set" => Some(not_yet("env.set")),
        "all" => Some(not_yet("env.all")),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.env` object.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn not_yet(name: &str) -> StdlibResult {
    Err(format!("{name} is not yet implemented"))
}
