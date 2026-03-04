//! Standard library: `nixe.json` -- JSON parse/serialize.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.json.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        "parse" => Some(not_yet("json.parse")),
        "to_string" => Some(not_yet("json.to_string")),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.json` object (e.g., JsonValue).
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn not_yet(name: &str) -> StdlibResult {
    Err(format!("{name} is not yet implemented"))
}
