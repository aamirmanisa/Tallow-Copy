//! Standard library: `tallow.legal` — @legal runtime + audit log generation.
//!
//! The `tallow.legal` module declares a broad GDPR / CRA / NIS2 / DORA /
//! EU-AI-Act surface in `stdlib/legal.tl`. This dispatch recognizes the
//! declared functions so scripts type-check, and returns an honest error
//! explaining that the automated compliance engine must be wired to the
//! audit-log backend — it does not return fake placeholder values.

use super::StdlibResult;
use crate::interp::Value;

/// Contract-level dispatch for `tallow.legal.*` functions.
pub fn dispatch(function: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    match function {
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
        | "erasure_request"
        | "ai_inference_log_create"
        | "ai_inference_log_entry"
        | "ai_inference_log_verify"
        | "ai_inference_log_export"
        | "human_approval_request"
        | "model_provenance_create"
        | "model_provenance_set"
        | "model_provenance_attest"
        | "model_provenance_verify"
        | "model_provenance_export" => Some(Err(legal_not_implemented(function))),
        _ => None,
    }
}

/// Contract-level dispatch for `tallow.legal.*` struct methods.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

fn legal_not_implemented(function: &str) -> String {
    format!(
        "legal.{function}: the automated compliance engine is not wired in \
         stdlib dispatch; route this call through the host audit-log backend \
         (audit JSON is written by the compiler's @legal pass)"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognized_functions_are_honest_errors() {
        assert!(matches!(
            dispatch("log_audit", vec![]),
            Some(Err(_))
        ));
        assert!(matches!(
            dispatch("dora_classify", vec![]),
            Some(Err(_))
        ));
    }

    #[test]
    fn unknown_functions_none() {
        assert!(dispatch("not_a_real_fn", vec![]).is_none());
    }
}
