//! Standard library: `nixe.net` -- Networking (sockets, DNS, TLS).

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.net.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        "connect" => Some(not_yet("net.connect")),
        "listen" => Some(not_yet("net.listen")),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.net` object.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn not_yet(name: &str) -> StdlibResult {
    Err(format!("{name} is not yet implemented"))
}
