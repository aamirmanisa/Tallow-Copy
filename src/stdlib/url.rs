//! Standard library: `nixe.url` -- URL parsing/manipulation.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.url.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        "parse" => Some(not_yet("url.parse")),
        "encode" => Some(not_yet("url.encode")),
        "decode" => Some(not_yet("url.decode")),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.url` object (e.g., UrlParts).
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn not_yet(name: &str) -> StdlibResult {
    Err(format!("{name} is not yet implemented"))
}
