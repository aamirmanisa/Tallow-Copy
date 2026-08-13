//! Standard library: `tallow.db` contract/dispatch stubs.
//!
//! These functions provide type-checker contract dispatch so the compiler
//! accepts `db.*` calls. Live runtime execution routes through the
//! interpreter (`src/interp.rs`) inline dispatch, not through this module.

use super::StdlibResult;
use crate::interp::Value;

/// Contract-level dispatch for `tallow.db.*` functions.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "connect" | "sqlite" | "sqlite_memory" => Some(stub(function, args)),
        _ => None,
    }
}

/// Contract-level dispatch for `tallow.db.*` struct methods.
pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let Value::Struct { name, .. } = object else {
        return None;
    };
    match name.as_str() {
        "Connection" => matches!(
            method,
            "query" | "execute" | "close" | "begin_transaction" | "table_exists"
        )
        .then(|| stub_method("Connection", method, args)),
        "Row" => matches!(
            method,
            "get" | "get_string" | "get_int" | "get_float" | "get_bool" | "columns" | "len"
        )
        .then(|| stub_method("Row", method, args)),
        "Transaction" => matches!(method, "commit" | "rollback")
            .then(|| stub_method("Transaction", method, args)),
        _ => None,
    }
}

fn stub(function: &str, _args: Vec<Value>) -> StdlibResult {
    Ok(Value::String(format!(
        "db.{function} — stdlib contract dispatch; live execution routes through the interpreter"
    )))
}

fn stub_method(struct_name: &str, method: &str, _args: Vec<Value>) -> StdlibResult {
    Ok(Value::String(format!(
        "db.{struct_name}.{method} — stdlib contract dispatch; live execution routes through the interpreter"
    )))
}
