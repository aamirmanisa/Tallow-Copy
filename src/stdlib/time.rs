//! Standard library: `nixe.time` -- Time, duration, timezone.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.time.*` function call.
///
/// Functions already implemented inline in interp.rs (now, monotonic) return
/// None to fall through.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        // Implemented inline in interp.rs — fall through
        "now" | "monotonic" => None,
        // Not yet implemented
        "sleep" => Some(not_yet("time.sleep")),
        "parse" => Some(not_yet("time.parse")),
        "format" => Some(not_yet("time.format")),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.time` object (e.g., Timestamp, Duration).
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn not_yet(name: &str) -> StdlibResult {
    Err(format!("{name} is not yet implemented"))
}
