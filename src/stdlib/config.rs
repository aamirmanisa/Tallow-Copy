//! Standard library: `tallow.config` contract/dispatch stubs.
//!
//! These functions provide type-checker contract dispatch so the compiler
//! accepts `config.*` calls. Live runtime execution routes through the
//! interpreter (`src/interp.rs`) inline dispatch, not through this module.

use super::StdlibResult;
use crate::interp::Value;

/// Contract-level dispatch for `tallow.config.*` functions.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "parse_toml" | "parse_yaml" | "parse_json" | "load" | "to_toml" | "to_yaml" => {
            Some(stub(function, args))
        }
        _ => None,
    }
}

/// Contract-level dispatch for `tallow.config.*` struct methods.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn stub(function: &str, _args: Vec<Value>) -> StdlibResult {
    Ok(Value::String(format!(
        "config.{function} — stdlib contract dispatch; live execution routes through the interpreter"
    )))
}

fn stub_method(struct_name: &str, method: &str, _args: Vec<Value>) -> StdlibResult {
    Ok(Value::String(format!(
        "config.{struct_name}.{method} — stdlib contract dispatch; live execution routes through the interpreter"
    )))
}
