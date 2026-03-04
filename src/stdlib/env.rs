//! Standard library: `nixe.env` -- Environment variables.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.env.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        "get" => Some(not_yet("env.get")),
        "set" => Some(not_yet("env.set")),
        "all" => Some(not_yet("env.all")),
        "cwd" => Some(not_yet("env.cwd")),
        "home" => Some(not_yet("env.home")),
        "args" => Some(not_yet("env.args")),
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
