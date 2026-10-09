//! Standard library: `tallow.fs` -- Filesystem operations.

use super::StdlibResult;
use crate::interp::Value;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::UNIX_EPOCH;

// ══════════════════════════════════════════════════════════════════
// Global watcher registry
// ══════════════════════════════════════════════════════════════════

static WATCHER_ID_COUNTER: LazyLock<Mutex<u64>> = LazyLock::new(|| Mutex::new(0));

fn next_watcher_id() -> u64 {
    let mut counter = WATCHER_ID_COUNTER.lock().unwrap();
    *counter += 1;
    *counter
}

struct WatcherEntry {
    _watcher: notify::RecommendedWatcher,
    events: std::sync::Arc<Mutex<Vec<FsEvent>>>,
}

#[derive(Clone, Debug)]
struct FsEvent {
    kind: String,
    path: String,
}

static WATCHERS: LazyLock<Mutex<HashMap<u64, WatcherEntry>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Dispatch a `tallow.fs.*` function call.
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

        // Declared in stdlib/fs.tl but never bound, so every one of these was a runtime error the
        // moment a script called it: `undefined function: fs.<name>`. Found by probing each declared
        // native rather than by reading the declaration list, because static matching cannot tell a
        // bound name from an unbound one here (aliases, inline interpreter handling, method dispatch).
        "read_bytes" => Some(do_read_bytes(args)),

        "file_size" => Some(do_file_size(args)),
        "append_file" => Some(do_append_file(args)),
        "create_file" => Some(do_create_file(args)),
        "delete_file" => Some(do_delete_file(args)),
        "remove_dir" => Some(do_remove_dir(args)),
        "remove_dir_all" => Some(do_remove_dir_all(args)),
        "read_lines" => Some(do_read_lines(args)),
        "temp_dir" => Some(do_temp_dir(args)),

        // Filesystem watching
        "watch" => Some(do_watch(args)),
        "watch_poll" => Some(do_watch_poll(args)),
        "watch_stop" => Some(do_watch_stop(args)),

        // Async I/O (transparent fallback to sync on non-io_uring platforms)
        "read_file_async" => Some(do_read_file(args)),
        "write_file_async" => Some(do_write_file(args)),

        _ => None,
    }
}

/// Dispatch a method call on a `tallow.fs` object (e.g., FileInfo, FsWatcher).
pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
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
        if name == "FsWatcher" {
            // Extract watcher ID from fields
            let watcher_id = fields
                .iter()
                .find(|(k, _)| k == "id")
                .and_then(|(_, v)| match v {
                    Value::Int(n) => Some(*n as u64),
                    _ => None,
                });
            match method {
                "poll" => {
                    if let Some(id) = watcher_id {
                        return Some(do_watch_poll(vec![Value::Int(id as i128)]));
                    }
                    return Some(Err("FsWatcher.poll: missing watcher id".into()));
                }
                "stop" => {
                    if let Some(id) = watcher_id {
                        return Some(do_watch_stop(vec![Value::Int(id as i128)]));
                    }
                    return Some(Err("FsWatcher.stop: missing watcher id".into()));
                }
                _ => {
                    // Field accessor fallback
                    for (field_name, field_value) in fields {
                        if field_name == method {
                            return Some(Ok(field_value.clone()));
                        }
                    }
                    return Some(Err(format!("FsWatcher has no method '{method}'")));
                }
            }
        }
    }
    let _ = args;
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

/// Resolve the first argument as a path, the way every other fs native does.
fn path_arg(args: &[Value], who: &str) -> Result<String, String> {
    match args.first() {
        Some(Value::String(s)) => Ok(s.clone()),
        _ => Err(format!("fs.{who}: expected string path argument")),
    }
}

fn do_read_bytes(args: Vec<Value>) -> StdlibResult {
    // `Bytes` is a real runtime value (`Value::Bytes`, with `.len` and its own rendering), so this
    // hands back exactly the bytes on disk rather than a lossy string. The earlier claim that there was
    // no byte-string variant came from reading a truncated view of the enum, not from the enum.
    let path = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Ok(Value::Err(Box::new(Value::String(
            "fs.read_bytes: expected string path argument".to_string(),
        )))),
    };
    // Declared `-> Result<Bytes>`, so an unreadable file is a value the script can handle, not a fatal
    // runtime error. (The older fs natives abort instead; harmonising them is a separate change.)
    match std::fs::read(&path) {
        Ok(bytes) => Ok(Value::Bytes(bytes)),
        Err(e) => Ok(Value::Err(Box::new(Value::String(format!(
            "fs.read_bytes: {e}"
        ))))),
    }
}

fn do_file_size(args: Vec<Value>) -> StdlibResult {
    let path = path_arg(&args, "file_size")?;
    std::fs::metadata(&path)
        .map(|meta| Value::Int(meta.len() as i128))
        .map_err(|e| format!("fs.file_size: {e}"))
}

fn do_append_file(args: Vec<Value>) -> StdlibResult {
    let path = path_arg(&args, "append_file")?;
    let content = match args.get(1) {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("fs.append_file: expected string content as second argument".into()),
    };
    if let Some(parent) = std::path::Path::new(&path).parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    use std::io::Write;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut file| file.write_all(content.as_bytes()))
        .map(|_| Value::Nil)
        .map_err(|e| format!("fs.append_file: {e}"))
}

fn do_create_file(args: Vec<Value>) -> StdlibResult {
    let path = path_arg(&args, "create_file")?;
    if let Some(parent) = std::path::Path::new(&path).parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    std::fs::File::create(&path)
        .map(|_| Value::Nil)
        .map_err(|e| format!("fs.create_file: {e}"))
}

fn do_delete_file(args: Vec<Value>) -> StdlibResult {
    let path = path_arg(&args, "delete_file")?;
    std::fs::remove_file(&path)
        .map(|_| Value::Nil)
        .map_err(|e| format!("fs.delete_file: {e}"))
}

fn do_remove_dir(args: Vec<Value>) -> StdlibResult {
    let path = path_arg(&args, "remove_dir")?;
    std::fs::remove_dir(&path)
        .map(|_| Value::Nil)
        .map_err(|e| format!("fs.remove_dir: {e}"))
}

fn do_remove_dir_all(args: Vec<Value>) -> StdlibResult {
    let path = path_arg(&args, "remove_dir_all")?;
    std::fs::remove_dir_all(&path)
        .map(|_| Value::Nil)
        .map_err(|e| format!("fs.remove_dir_all: {e}"))
}

fn do_read_lines(args: Vec<Value>) -> StdlibResult {
    let path = path_arg(&args, "read_lines")?;
    std::fs::read_to_string(&path)
        .map(|text| {
            Value::Array(
                text.lines()
                    .map(|line| Value::String(line.to_string()))
                    .collect(),
            )
        })
        .map_err(|e| format!("fs.read_lines: {e}"))
}

fn do_temp_dir(args: Vec<Value>) -> StdlibResult {
    let _ = args;
    Ok(Value::String(
        std::env::temp_dir().to_string_lossy().into_owned(),
    ))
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
    let filename = format!("tallow_tmp_{}_{}", std::process::id(), unique);
    let path = tmp_dir.join(filename);
    std::fs::File::create(&path).map_err(|e| format!("fs.temp_file: {e}"))?;
    Ok(Value::String(path.to_string_lossy().to_string()))
}

// ══════════════════════════════════════════════════════════════════
// Filesystem Watching (STDX-01)
// ══════════════════════════════════════════════════════════════════

fn do_watch(args: Vec<Value>) -> StdlibResult {
    use notify::{RecursiveMode, Watcher};

    let path = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("fs.watch: expected string path argument".into()),
    };

    let events: std::sync::Arc<Mutex<Vec<FsEvent>>> =
        std::sync::Arc::new(Mutex::new(Vec::new()));
    let events_clone = events.clone();

    let mut watcher = notify::recommended_watcher(move |res: Result<notify::Event, notify::Error>| {
        if let Ok(event) = res {
            let kind = match event.kind {
                notify::EventKind::Create(_) => "create",
                notify::EventKind::Modify(_) => "modify",
                notify::EventKind::Remove(_) => "remove",
                _ => return, // ignore access/other events
            };
            for p in &event.paths {
                if let Ok(mut evts) = events_clone.lock() {
                    evts.push(FsEvent {
                        kind: kind.to_string(),
                        path: p.to_string_lossy().to_string(),
                    });
                }
            }
        }
    })
    .map_err(|e| format!("fs.watch: failed to create watcher: {e}"))?;

    watcher
        .watch(std::path::Path::new(&path), RecursiveMode::Recursive)
        .map_err(|e| format!("fs.watch: failed to watch path '{path}': {e}"))?;

    let id = next_watcher_id();
    WATCHERS.lock().unwrap().insert(
        id,
        WatcherEntry {
            _watcher: watcher,
            events,
        },
    );

    Ok(Value::Struct {
        name: "FsWatcher".to_string(),
        fields: vec![
            ("id".to_string(), Value::Int(id as i128)),
            ("path".to_string(), Value::String(path)),
        ],
    })
}

fn do_watch_poll(args: Vec<Value>) -> StdlibResult {
    let id = match args.first() {
        Some(Value::Int(n)) => *n as u64,
        _ => return Err("fs.watch_poll: expected watcher id (int) argument".into()),
    };

    let watchers = WATCHERS.lock().unwrap();
    let entry = match watchers.get(&id) {
        Some(e) => e,
        None => return Err(format!("fs.watch_poll: no watcher with id {id}")),
    };

    let mut events = entry.events.lock().unwrap();
    let result: Vec<Value> = events
        .drain(..)
        .map(|evt| {
            Value::Struct {
                name: "FsEvent".to_string(),
                fields: vec![
                    ("kind".to_string(), Value::String(evt.kind)),
                    ("path".to_string(), Value::String(evt.path)),
                ],
            }
        })
        .collect();

    Ok(Value::Array(result))
}

fn do_watch_stop(args: Vec<Value>) -> StdlibResult {
    let id = match args.first() {
        Some(Value::Int(n)) => *n as u64,
        _ => return Err("fs.watch_stop: expected watcher id (int) argument".into()),
    };

    let removed = WATCHERS.lock().unwrap().remove(&id);
    if removed.is_some() {
        Ok(Value::Bool(true))
    } else {
        Err(format!("fs.watch_stop: no watcher with id {id}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fs_watch_create_stop() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().to_string_lossy().to_string();

        // Create watcher
        let result = do_watch(vec![Value::String(path.clone())]);
        assert!(result.is_ok(), "watch should succeed: {:?}", result);

        let watcher = result.unwrap();
        let id = match &watcher {
            Value::Struct { name, fields } => {
                assert_eq!(name, "FsWatcher");
                match &fields.iter().find(|(k, _)| k == "id").unwrap().1 {
                    Value::Int(n) => *n,
                    _ => panic!("expected Int id"),
                }
            }
            _ => panic!("expected Struct"),
        };

        // Stop watcher
        let stop = do_watch_stop(vec![Value::Int(id)]);
        assert!(stop.is_ok());
    }

    #[test]
    fn test_fs_watch_poll_events() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().to_string_lossy().to_string();

        // Create watcher
        let watcher = do_watch(vec![Value::String(path.clone())]).unwrap();
        let id = match &watcher {
            Value::Struct { fields, .. } => {
                match &fields.iter().find(|(k, _)| k == "id").unwrap().1 {
                    Value::Int(n) => *n,
                    _ => panic!("expected Int id"),
                }
            }
            _ => panic!("expected Struct"),
        };

        // Write a file to trigger events
        let test_file = tmp.path().join("test_event.txt");
        std::fs::write(&test_file, "hello").unwrap();

        // Give the watcher time to detect the event
        std::thread::sleep(std::time::Duration::from_millis(500));

        // Poll events
        let poll_result = do_watch_poll(vec![Value::Int(id)]);
        assert!(poll_result.is_ok(), "poll should succeed: {:?}", poll_result);

        let events = match poll_result.unwrap() {
            Value::Array(arr) => arr,
            _ => panic!("expected Array"),
        };

        // We should have at least one event (create or modify)
        assert!(
            !events.is_empty(),
            "should have at least one event after writing a file"
        );

        // Verify event structure
        for event in &events {
            match event {
                Value::Struct { name, fields } => {
                    assert_eq!(name, "FsEvent");
                    assert!(fields.iter().any(|(k, _)| k == "kind"));
                    assert!(fields.iter().any(|(k, _)| k == "path"));
                }
                _ => panic!("expected FsEvent struct"),
            }
        }

        // Cleanup
        do_watch_stop(vec![Value::Int(id)]).unwrap();
    }

    #[test]
    fn test_fs_watch_poll_empty() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().to_string_lossy().to_string();

        let watcher = do_watch(vec![Value::String(path)]).unwrap();
        let id = match &watcher {
            Value::Struct { fields, .. } => {
                match &fields.iter().find(|(k, _)| k == "id").unwrap().1 {
                    Value::Int(n) => *n,
                    _ => panic!("expected Int id"),
                }
            }
            _ => panic!("expected Struct"),
        };

        // Poll immediately -- should be empty
        let poll_result = do_watch_poll(vec![Value::Int(id)]).unwrap();
        match poll_result {
            Value::Array(arr) => assert!(arr.is_empty(), "poll immediately should return empty"),
            _ => panic!("expected Array"),
        }

        do_watch_stop(vec![Value::Int(id)]).unwrap();
    }

    #[test]
    fn test_read_file_async_fallback() {
        // read_file_async falls back to sync read_file
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let path = tmp.path().to_string_lossy().to_string();
        std::fs::write(&path, "async fallback test").unwrap();

        let result = dispatch("read_file_async", vec![Value::String(path)]);
        assert!(result.is_some());
        let value = result.unwrap().unwrap();
        match value {
            Value::String(s) => assert_eq!(s, "async fallback test"),
            _ => panic!("expected String"),
        }
    }

    #[test]
    fn declared_fs_natives_are_bound_and_round_trip() {
        // stdlib/fs.tl declared natives that had no binding at all, so a script only found out at
        // runtime: "undefined function: fs.file_size". Each one below is now exercised end to end, so
        // the declaration and the binding cannot drift apart silently again.
        let dir = std::env::temp_dir().join(format!("tallow-fs-natives-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("round.txt");
        let path = |p: &std::path::Path| Value::String(p.to_string_lossy().into_owned());

        assert!(dispatch("create_file", vec![path(&file)]).is_some());
        assert!(dispatch("append_file", vec![path(&file), Value::String("a\n".into())]).is_some());
        assert!(dispatch("append_file", vec![path(&file), Value::String("b\n".into())]).is_some());
        match dispatch("read_lines", vec![path(&file)]) {
            Some(Ok(Value::Array(lines))) => assert_eq!(lines.len(), 2, "two appended lines"),
            other => panic!("read_lines: {other:?}"),
        }
        match dispatch("file_size", vec![path(&file)]) {
            Some(Ok(Value::Int(size))) => assert_eq!(size, 4, "a\\nb\\n is four bytes"),
            other => panic!("file_size: {other:?}"),
        }
        assert!(dispatch("temp_dir", vec![]).is_some());
        assert!(dispatch("delete_file", vec![path(&file)]).is_some());
        assert!(!file.exists(), "delete_file must remove the file");
        assert!(dispatch("remove_dir_all", vec![path(&dir)]).is_some());
        assert!(!dir.exists(), "remove_dir_all must remove the tree");
    }
}
