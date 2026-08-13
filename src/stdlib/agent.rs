//! Standard library: `tallow.agent` contract/dispatch stubs.
//!
//! These functions provide type-checker contract dispatch so the compiler
//! accepts `agent.*` calls. Live runtime execution routes through the
//! interpreter (`src/interp.rs`) inline dispatch, not through this module.

use super::StdlibResult;
use crate::interp::Value;

/// Contract-level dispatch for `tallow.agent.*` functions.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "spawn" | "spawn_agent" | "await_all" | "await_any" | "parallel_map" | "current_stats" => {
            Some(stub(function, args))
        }
        _ => None,
    }
}

/// Contract-level dispatch for `tallow.agent.*` struct methods.
pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
    let Value::Struct { name, .. } = object else {
        return None;
    };
    match name.as_str() {
        "Playbook" => matches!(method, "compile" | "execute" | "validate")
            .then(|| stub_method("Playbook", method, args)),
        "Alert" => matches!(method, "create" | "triage" | "escalate")
            .then(|| stub_method("Alert", method, args)),
        _ => None,
    }
}

fn stub(function: &str, _args: Vec<Value>) -> StdlibResult {
    Ok(Value::String(format!(
        "agent.{function} — stdlib contract dispatch; live execution routes through the interpreter"
    )))
}

fn stub_method(struct_name: &str, method: &str, _args: Vec<Value>) -> StdlibResult {
    Ok(Value::String(format!(
        "agent.{struct_name}.{method} — stdlib contract dispatch; live execution routes through the interpreter"
    )))
}
