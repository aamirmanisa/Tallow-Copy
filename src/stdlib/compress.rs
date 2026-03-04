//! Standard library: `nixe.compress` -- gzip/zstd/brotli compression.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.compress.*` function call.
///
/// Functions already implemented inline in interp.rs (gzip/deflate,
/// gunzip/inflate) return None to fall through.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        // Implemented inline in interp.rs — fall through
        "gzip" | "deflate" | "gunzip" | "inflate" => None,
        // Not yet implemented
        "zstd" => Some(not_yet("compress.zstd")),
        "unzstd" => Some(not_yet("compress.unzstd")),
        "brotli" => Some(not_yet("compress.brotli")),
        "unbrotli" => Some(not_yet("compress.unbrotli")),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.compress` object.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn not_yet(name: &str) -> StdlibResult {
    Err(format!("{name} is not yet implemented"))
}
