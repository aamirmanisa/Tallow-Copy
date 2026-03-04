//! Standard library: `nixe.log` -- Structured logging (privacy-aware).

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.log.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        "info" => Some(not_yet("log.info")),
        "warn" => Some(not_yet("log.warn")),
        "error" => Some(not_yet("log.error")),
        "debug" => Some(not_yet("log.debug")),
        "fatal" => Some(not_yet("log.fatal")),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.log` object.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn not_yet(name: &str) -> StdlibResult {
    Err(format!("{name} is not yet implemented"))
}
