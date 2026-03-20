//! Standard library: `tallow.url` -- URL parsing/manipulation.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `tallow.url.*` function call.
///
/// All url functions (parse, encode, decode) are implemented inline in
/// interp.rs — return None to fall through.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        // Implemented inline in interp.rs — fall through
        "parse" | "encode" | "decode" => None,
        _ => None,
    }
}

/// Dispatch a method call on a `tallow.url` object (e.g., UrlParts).
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}
