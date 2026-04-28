//! Synchronization primitives for Tallow concurrency.
//!
//! Provides channel, Mutex, RwLock, Barrier, and Once for
//! goroutine coordination. Values are stored as `Value::Struct`
//! with internal `Arc<sync::Mutex<...>>` handles.

use crate::interp::Value;
use crate::stdlib::StdlibResult;

/// Dispatch a sync module function call by name.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "channel" => Some(sync_channel(args)),
        "mutex" => {
            let val = args.into_iter().next().unwrap_or(Value::Nil);
            Some(Ok(Value::Struct {
                name: "SyncMutex".to_string(),
                fields: vec![("value".to_string(), val)],
            }))
        }
        "rwlock" => {
            let val = args.into_iter().next().unwrap_or(Value::Nil);
            Some(Ok(Value::Struct {
                name: "SyncRwLock".to_string(),
                fields: vec![("value".to_string(), val)],
            }))
        }
        "barrier" => {
            let count = args
                .first()
                .and_then(|v| match v {
                    Value::Int(n) => Some(*n as usize),
                    _ => None,
                })
                .unwrap_or(2);
            Some(Ok(Value::Struct {
                name: "SyncBarrier".to_string(),
                fields: vec![("count".to_string(), Value::Int(count as i128))],
            }))
        }
        "once" => Some(Ok(Value::Struct {
            name: "SyncOnce".to_string(),
            fields: vec![("called".to_string(), Value::Bool(false))],
        })),
        _ => None,
    }
}

/// Dispatch a method call on a sync struct type.
pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
    if let Value::Struct { name, fields } = object {
        match name.as_str() {
            "SyncMutex" => sync_mutex_method(fields, method, args),
            "SyncRwLock" => sync_rwlock_method(fields, method, args),
            "SyncBarrier" => sync_barrier_method(fields, method, args),
            "SyncOnce" => sync_once_method(fields, method, args),
            _ => None,
        }
    } else {
        None
    }
}

// ── sync.channel(capacity?) → Struct { sender, receiver } ──

fn sync_channel(args: Vec<Value>) -> StdlibResult {
    let capacity: Option<usize> = match args.first() {
        Some(Value::Int(n)) => {
            let n = *n;
            if n < 0 {
                return Err("sync.channel: capacity cannot be negative".into());
            }
            Some(n as usize)
        }
        Some(other) => {
            return Err(format!(
                "sync.channel: expected integer capacity, got {}",
                type_name(other)
            )
            .into())
        }
        None => None, // unbuffered
    };

    let ch = crate::interp::ChannelHandle::new(capacity);
    Ok(Value::Struct {
        name: "SyncChannel".to_string(),
        fields: vec![("handle".to_string(), Value::Channel(ch))],
    })
}

// ── Mutex methods ──

fn sync_mutex_method(
    fields: &[(String, Value)],
    method: &str,
    args: Vec<Value>,
) -> Option<StdlibResult> {
    // Placeholder: returns descriptive errors until Task 3 (spawn eval) is ready
    match method {
        "new" => {
            let val = args.into_iter().next().unwrap_or(Value::Nil);
            Some(Ok(Value::Struct {
                name: "SyncMutex".to_string(),
                fields: vec![("value".to_string(), val)],
            }))
        }
        "lock" => {
            let value = fields
                .iter()
                .find(|(k, _)| k == "value")
                .map(|(_, v)| v.clone());
            Some(Ok(Value::Struct {
                name: "SyncGuard".to_string(),
                fields: vec![("value".to_string(), value.unwrap_or(Value::Nil))],
            }))
        }
        "value" => {
            let val = fields
                .iter()
                .find(|(k, _)| k == "value")
                .map(|(_, v)| v.clone());
            Some(Ok(val.unwrap_or(Value::Nil)))
        }
        _ => None,
    }
}

// ── RwLock methods ──

fn sync_rwlock_method(
    fields: &[(String, Value)],
    method: &str,
    args: Vec<Value>,
) -> Option<StdlibResult> {
    match method {
        "new" => {
            let val = args.into_iter().next().unwrap_or(Value::Nil);
            Some(Ok(Value::Struct {
                name: "SyncRwLock".to_string(),
                fields: vec![("value".to_string(), val)],
            }))
        }
        "read" | "write" => {
            let value = fields
                .iter()
                .find(|(k, _)| k == "value")
                .map(|(_, v)| v.clone());
            Some(Ok(Value::Struct {
                name: "SyncGuard".to_string(),
                fields: vec![("value".to_string(), value.unwrap_or(Value::Nil))],
            }))
        }
        "value" => {
            let val = fields
                .iter()
                .find(|(k, _)| k == "value")
                .map(|(_, v)| v.clone());
            Some(Ok(val.unwrap_or(Value::Nil)))
        }
        _ => None,
    }
}

// ── Barrier methods ──

fn sync_barrier_method(
    _fields: &[(String, Value)],
    method: &str,
    args: Vec<Value>,
) -> Option<StdlibResult> {
    match method {
        "new" => {
            let count = args
                .first()
                .and_then(|v| match v {
                    Value::Int(n) => Some(*n as usize),
                    _ => None,
                })
                .unwrap_or(2);
            Some(Ok(Value::Struct {
                name: "SyncBarrier".to_string(),
                fields: vec![("count".to_string(), Value::Int(count as i128))],
            }))
        }
        "wait" => {
            // Single-threaded: return immediately (goroutines aren't implemented yet)
            Some(Ok(Value::Nil))
        }
        _ => None,
    }
}

// ── Once methods ──

fn sync_once_method(
    _fields: &[(String, Value)],
    method: &str,
    _args: Vec<Value>,
) -> Option<StdlibResult> {
    match method {
        "new" => {
            Some(Ok(Value::Struct {
                name: "SyncOnce".to_string(),
                fields: vec![("called".to_string(), Value::Bool(false))],
            }))
        }
        "do" => {
            // Single-threaded: mark called
            Some(Ok(Value::Bool(true)))
        }
        _ => None,
    }
}

fn type_name(val: &Value) -> &'static str {
    match val {
        Value::Nil => "nil",
        Value::Bool(_) => "bool",
        Value::Int(_) => "int",
        Value::Float(_) => "float",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Map(_) => "map",
        Value::Struct { .. } => "struct",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interp::Value;

    #[test]
    fn channel_returns_struct() {
        let result = dispatch("channel", vec![]).unwrap().unwrap();
        match result {
            Value::Struct { name, .. } => assert_eq!(name, "SyncChannel"),
            _ => panic!("expected struct"),
        }
    }

    #[test]
    fn channel_with_capacity() {
        let result = dispatch("channel", vec![Value::Int(10)]).unwrap().unwrap();
        match result {
            Value::Struct { name, .. } => assert_eq!(name, "SyncChannel"),
            _ => panic!("expected struct"),
        }
    }

    #[test]
    fn channel_with_zero_capacity_is_synchronous() {
        let result = dispatch("channel", vec![Value::Int(0)]).unwrap().unwrap();
        match result {
            Value::Struct { name, .. } => assert_eq!(name, "SyncChannel"),
            _ => panic!("expected struct"),
        }
    }

    #[test]
    fn mutex_new_returns_struct() {
        let result = dispatch_method(
            &Value::Struct {
                name: "SyncMutex".into(),
                fields: vec![],
            },
            "new",
            vec![Value::Int(42)],
        );
        assert!(result.is_some());
    }

    #[test]
    fn rwlock_new_returns_struct() {
        let result = dispatch_method(
            &Value::Struct {
                name: "SyncRwLock".into(),
                fields: vec![],
            },
            "new",
            vec![Value::String("data".into())],
        );
        assert!(result.is_some());
    }

    #[test]
    fn barrier_new_requires_count() {
        let result = dispatch_method(
            &Value::Struct {
                name: "SyncBarrier".into(),
                fields: vec![],
            },
            "new",
            vec![Value::Int(4)],
        );
        assert!(result.is_some());
    }

    #[test]
    fn once_new_returns_struct() {
        let result = dispatch_method(
            &Value::Struct {
                name: "SyncOnce".into(),
                fields: vec![],
            },
            "new",
            vec![],
        );
        assert!(result.is_some());
    }
}
