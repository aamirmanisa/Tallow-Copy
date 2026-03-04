//! Standard library: `nixe.regex` -- Regular expressions.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.regex.*` function call.
///
/// Functions already implemented inline in interp.rs (is_match, find, replace)
/// return None to fall through.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        // Implemented inline in interp.rs — fall through
        "is_match" | "find" | "replace" => None,
        // Not yet implemented
        "new" => Some(not_yet("regex.new")),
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
