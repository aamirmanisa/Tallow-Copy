//! Standard library: `tallow.log` -- Structured logging (privacy-aware).

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `tallow.log.*` function call.
///
/// All log functions (info, warn, error, debug, fatal) are implemented inline
/// in interp.rs — return None to fall through.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        // Implemented inline in interp.rs — fall through
        "info" | "warn" | "error" | "debug" | "fatal" => None,
        _ => None,
    }
}

/// Dispatch a method call on a `tallow.log` object.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}
