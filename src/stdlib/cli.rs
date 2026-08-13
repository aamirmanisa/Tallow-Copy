//! Standard library: `tallow.cli` contract/dispatch stubs.
//!
//! These functions provide type-checker contract dispatch so the compiler
//! accepts `cli.*` calls. Live runtime execution routes through the
//! interpreter (`src/interp.rs`) inline dispatch, not through this module.

use super::StdlibResult;
use crate::interp::Value;

/// Contract-level dispatch for `tallow.cli.*` functions.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        _ => None,
    }
}

/// Contract-level dispatch for `tallow.cli.*` struct methods.
pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let Value::Struct { name, .. } = object else {
        return None;
    };
    match name.as_str() {
        "App" => matches!(method, "name" | "version" | "description")
            .then(|| stub_method("App", method, args)),
        "Command" => {
            matches!(method, "name" | "help").then(|| stub_method("Command", method, args))
        }
        "Flag" => matches!(
            method,
            "name" | "short" | "long" | "help" | "required" | "default_value"
        )
        .then(|| stub_method("Flag", method, args)),
        "Context" => matches!(method, "command_name" | "args" | "flags")
            .then(|| stub_method("Context", method, args)),
        _ => None,
    }
}

fn stub(function: &str, _args: Vec<Value>) -> StdlibResult {
    Ok(Value::String(format!(
        "cli.{function} — stdlib contract dispatch; live execution routes through the interpreter"
    )))
}

fn stub_method(struct_name: &str, method: &str, _args: Vec<Value>) -> StdlibResult {
    Ok(Value::String(format!(
        "cli.{struct_name}.{method} — stdlib contract dispatch; live execution routes through the interpreter"
    )))
}
