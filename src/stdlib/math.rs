//! Standard library: `nixe.math` -- Math utilities.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.math.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        "sin" => Some(not_yet("math.sin")),
        "cos" => Some(not_yet("math.cos")),
        "tan" => Some(not_yet("math.tan")),
        "sqrt" => Some(not_yet("math.sqrt")),
        "pow" => Some(not_yet("math.pow")),
        "abs" => Some(not_yet("math.abs")),
        "floor" => Some(not_yet("math.floor")),
        "ceil" => Some(not_yet("math.ceil")),
        "round" => Some(not_yet("math.round")),
        "min" => Some(not_yet("math.min")),
        "max" => Some(not_yet("math.max")),
        "log" => Some(not_yet("math.log")),
        "log2" => Some(not_yet("math.log2")),
        "log10" => Some(not_yet("math.log10")),
        "pi" => Some(not_yet("math.pi")),
        "e" => Some(not_yet("math.e")),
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
