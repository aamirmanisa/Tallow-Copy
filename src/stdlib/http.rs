//! Standard library: `nixe.http` -- HTTP client/server.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.http.*` function call.
///
/// Functions already implemented inline in interp.rs (get, post, put, delete,
/// Client, Server) return None to fall through.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        // Implemented inline in interp.rs — fall through
        "get" | "post" | "put" | "delete" | "Client" | "Server" => None,
        // Not yet implemented
        "server" => Some(not_yet("http.server")),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.http` object (e.g., HttpClient).
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn not_yet(name: &str) -> StdlibResult {
    Err(format!("{name} is not yet implemented"))
}
