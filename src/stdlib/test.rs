//! Standard library: `tallow.test` contract/dispatch stubs.
//!
//! These functions provide type-checker contract dispatch so the compiler
//! accepts `test.*` calls. Live runtime execution routes through the
//! interpreter (`src/interp.rs`) inline dispatch, not through this module.

use super::StdlibResult;
use crate::interp::Value;

/// Contract-level dispatch for `tallow.test.*` functions.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        _ => None,
        "assert" | "assert_eq" | "assert_ne" | "assert_ok" | "assert_err" | "assert_nil"
        | "assert_not_nil" | "assert_panics" | "assert_approx" => Some(stub(function, args)),
    }
}

/// Contract-level dispatch for `tallow.test.*` struct methods.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn stub(function: &str, _args: Vec<Value>) -> StdlibResult {
    Ok(Value::String(format!(
        "test.{function} — stdlib contract dispatch; live execution routes through the interpreter"
    )))
}

fn stub_method(struct_name: &str, method: &str, _args: Vec<Value>) -> StdlibResult {
    Ok(Value::String(format!(
        "test.{struct_name}.{method} — stdlib contract dispatch; live execution routes through the interpreter"
    )))
}
