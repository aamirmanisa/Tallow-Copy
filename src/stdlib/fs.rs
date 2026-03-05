//! Standard library: `nixe.fs` -- Filesystem operations.

use super::StdlibResult;
use crate::interp::Value;
use std::time::UNIX_EPOCH;

/// Dispatch a `nixe.fs.*` function call.
///
/// Functions already implemented inline in interp.rs (exists, is_file, is_dir,
/// read, write, append, copy, mkdir, delete/remove, list_dir/readdir) return
/// None to fall through. Only truly unimplemented functions return not_yet().
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        // Implemented inline in interp.rs — fall through
        "exists" | "is_file" | "is_dir" | "read" | "write" | "append" | "copy" | "mkdir"
        | "delete" | "remove" | "list_dir" | "readdir" => None,

        "read_file" => Some(do_read_file(args)),
        "write_file" => Some(do_write_file(args)),
        "rename" => Some(do_rename(args)),
        "stat" => Some(do_stat(args)),
        "temp_file" => Some(do_temp_file(args)),
        _ => None,
    }
}

/// Dispatch a method call on a `nixe.fs` object (e.g., FileInfo).
pub fn dispatch_method(object: &Value, method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    if let Value::Struct { name, fields } = object {
        if name == "FileInfo" {
            // Look up the field by method name (field accessor pattern)
            for (field_name, field_value) in fields {
                if field_name == method {
                    return Some(Ok(field_value.clone()));
                }
            }
            return Some(Err(format!("FileInfo has no field '{method}'")));
        }
    }
    None
}

// ── Implementations ──────────────────────────────────────────────────────────

fn do_read_file(args: Vec<Value>) -> StdlibResult {
    let path = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("fs.read_file: expected string path argument".into()),
    };
    std::fs::read_to_string(&path).map(Value::String).map_err(|e| format!("fs.read_file: {e}"))
}

fn do_write_file(args: Vec<Value>) -> StdlibResult {
    let path = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("fs.write_file: expected string path as first argument".into()),
    };
    let content = match args.get(1) {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("fs.write_file: expected string content as second argument".into()),
    };
    // Auto-create parent directories (key difference from fs.write)
    if let Some(parent) = std::path::Path::new(&path).parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    std::fs::write(&path, &content).map(|_| Value::Nil).map_err(|e| format!("fs.write_file: {e}"))
}

fn do_rename(args: Vec<Value>) -> StdlibResult {
    let src = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("fs.rename: expected string source path as first argument".into()),
    };
    let dst = match args.get(1) {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("fs.rename: expected string destination path as second argument".into()),
    };
    std::fs::rename(&src, &dst).map(|_| Value::Nil).map_err(|e| format!("fs.rename: {e}"))
}

fn do_stat(args: Vec<Value>) -> StdlibResult {
    let path = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("fs.stat: expected string path argument".into()),
    };
    let meta = std::fs::metadata(&path).map_err(|e| format!("fs.stat: {e}"))?;
    let size = meta.len() as i128;
    let modified_at = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i128)
        .unwrap_or(0);
    let is_file = meta.is_file();
    let is_dir = meta.is_dir();

    Ok(Value::Struct {
        name: "FileInfo".to_string(),
        fields: vec![
            ("size".to_string(), Value::Int(size)),
            ("modified_at".to_string(), Value::Int(modified_at)),
            ("is_file".to_string(), Value::Bool(is_file)),
            ("is_dir".to_string(), Value::Bool(is_dir)),
        ],
    })
}

fn do_temp_file(args: Vec<Value>) -> StdlibResult {
    let _ = args;
    let tmp_dir = std::env::temp_dir();
    let unique = rand::random::<u32>();
    let filename = format!("nixe_tmp_{}_{}", std::process::id(), unique);
    let path = tmp_dir.join(filename);
    std::fs::File::create(&path).map_err(|e| format!("fs.temp_file: {e}"))?;
    Ok(Value::String(path.to_string_lossy().to_string()))
}
