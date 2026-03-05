//! Standard library: `nixe.env` -- Environment variables.

use super::StdlibResult;
use crate::interp::Value;

/// Dispatch a `nixe.env.*` function call.
///
/// Functions already implemented inline in interp.rs (get, cwd, home, args)
/// return None to fall through.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        // Implemented inline in interp.rs — fall through
        "get" | "cwd" | "home" | "args" => None,

        "set" => {
            let name = match args.first() {
                Some(Value::String(s)) => s.clone(),
                _ => return Some(Err("env.set expects (name: String, value: String)".into())),
            };
            let value = match args.get(1) {
                Some(Value::String(s)) => s.clone(),
                _ => return Some(Err("env.set expects (name: String, value: String)".into())),
            };
            // SAFETY: set_var is unsafe since Rust 1.78 due to potential data races
            // in multi-threaded programs. The Nixe interpreter is single-threaded.
            unsafe {
                std::env::set_var(&name, &value);
            }
            Some(Ok(Value::Nil))
        }

        "all" => {
            let pairs: Vec<(Value, Value)> = std::env::vars()
                .map(|(k, v)| (Value::String(k), Value::String(v)))
                .collect();
            Some(Ok(Value::Map(pairs)))
        }

        _ => None,
    }
}

/// Dispatch a method call on a `nixe.env` object.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}
