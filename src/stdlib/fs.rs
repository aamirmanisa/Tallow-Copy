//! Standard library: `nixe.fs` -- Filesystem operations.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.fs.*` function call.
///
/// Functions already implemented inline in interp.rs (exists, is_file, is_dir,
/// read, write, append, copy, mkdir, delete/remove, list_dir/readdir) return
/// None to fall through. Only truly unimplemented functions return not_yet().
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let _ = args;
    match function {
        // Implemented inline in interp.rs — fall through
        "exists" | "is_file" | "is_dir" | "read" | "write" | "append" | "copy" | "mkdir"
        | "delete" | "remove" | "list_dir" | "readdir" => None,
        // Not yet implemented — intercept with descriptive error
        "read_file" => Some(not_yet("fs.read_file")),
        "write_file" => Some(not_yet("fs.write_file")),
        "rename" => Some(not_yet("fs.rename")),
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
