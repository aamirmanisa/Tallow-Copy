//! Standard library: `nixe.regex` -- Regular expressions.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.regex.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        "new" => Some(not_yet("regex.new")),
        "is_match" => Some(not_yet("regex.is_match")),
        "find" => Some(not_yet("regex.find")),
        "replace" => Some(not_yet("regex.replace")),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.regex` object (e.g., Regex).
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn not_yet(name: &str) -> StdlibResult {
    Err(format!("{name} is not yet implemented"))
}
