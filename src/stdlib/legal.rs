//! Standard library: `tallow.legal` contract/dispatch stubs.
//!
//! These functions provide type-checker contract dispatch so the compiler
//! accepts `legal.*` calls. Live runtime execution routes through the
//! interpreter (`src/interp.rs`) inline dispatch, not through this module.

use super::StdlibResult;
use crate::interp::Value;

/// Contract-level dispatch for `tallow.legal.*` functions.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        _ => None,
        "log_audit"
        | "read_audit_log"
        | "generate_report"
        | "check_compliance"
        | "cra_audit"
        | "nis2_audit"
        | "dora_incident_new"
        | "dora_classify"
        | "dora_report"
        | "pia_generate"
        | "consent_register"
        | "consent_check"
        | "retention_schedule"
        | "data_map_generate"
        | "scc_generate"
        | "dpia_generate"
        | "breach_notify"
        | "subject_access_request"
        | "erasure_request" => Some(stub(function, args)),
    }
}

/// Contract-level dispatch for `tallow.legal.*` struct methods.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn stub(function: &str, _args: Vec<Value>) -> StdlibResult {
    Ok(Value::String(format!(
        "legal.{function} — stdlib contract dispatch; live execution routes through the interpreter"
    )))
}

fn stub_method(struct_name: &str, method: &str, _args: Vec<Value>) -> StdlibResult {
    Ok(Value::String(format!(
        "legal.{struct_name}.{method} — stdlib contract dispatch; live execution routes through the interpreter"
    )))
}
