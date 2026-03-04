//! Standard library: `nixe.fs` -- Filesystem operations.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.fs.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        "read_file" => Some(not_yet("fs.read_file")),
        "write_file" => Some(not_yet("fs.write_file")),
        "exists" => Some(not_yet("fs.exists")),
        "is_file" => Some(not_yet("fs.is_file")),
        "is_dir" => Some(not_yet("fs.is_dir")),
        "mkdir" => Some(not_yet("fs.mkdir")),
        "list_dir" => Some(not_yet("fs.list_dir")),
        "copy" => Some(not_yet("fs.copy")),
        "rename" => Some(not_yet("fs.rename")),
        "remove" => Some(not_yet("fs.remove")),
        "stat" => Some(not_yet("fs.stat")),
        "temp_file" => Some(not_yet("fs.temp_file")),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.fs` object (e.g., FileInfo).
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn not_yet(name: &str) -> StdlibResult {
    Err(format!("{name} is not yet implemented"))
}
