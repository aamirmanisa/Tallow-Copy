//! Standard library: `nixe.math` -- Math utilities.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.math.*` function call.
///
/// Functions already implemented inline in interp.rs (sin, cos, sqrt, pow, abs,
/// floor, ceil, min, max, log, pi, e) return None to fall through. Only truly
/// unimplemented functions return not_yet().
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        // Implemented inline in interp.rs — fall through
        "sin" | "cos" | "sqrt" | "pow" | "abs" | "floor" | "ceil" | "min" | "max" | "log"
        | "pi" | "e" => None,
        // Not yet implemented — intercept with descriptive error
        "tan" => Some(not_yet("math.tan")),
        "round" => Some(not_yet("math.round")),
        "log2" => Some(not_yet("math.log2")),
        "log10" => Some(not_yet("math.log10")),
        "tau" => Some(not_yet("math.tau")),
        "infinity" => Some(not_yet("math.infinity")),
        "nan" => Some(not_yet("math.nan")),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.math` object.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn not_yet(name: &str) -> StdlibResult {
    Err(format!("{name} is not yet implemented"))
}
