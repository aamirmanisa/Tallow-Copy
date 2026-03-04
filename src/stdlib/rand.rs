//! Standard library: `nixe.rand` -- CSPRNG.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.rand.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        "bytes" => Some(not_yet("rand.bytes")),
        "u64" => Some(not_yet("rand.u64")),
        "range" => Some(not_yet("rand.range")),
        "uuid" => Some(not_yet("rand.uuid")),
        "token" => Some(not_yet("rand.token")),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.rand` object.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn not_yet(name: &str) -> StdlibResult {
    Err(format!("{name} is not yet implemented"))
}
