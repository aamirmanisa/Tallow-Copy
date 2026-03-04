//! Standard library: `nixe.compress` -- gzip/zstd/brotli compression.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.compress.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        "gzip" => Some(not_yet("compress.gzip")),
        "gunzip" => Some(not_yet("compress.gunzip")),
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
