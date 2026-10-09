//! `.tl` binding for the native copy engine (`crates/tallow-copy-engine`).
//!
//! This is a binding, not a second implementation: every byte moved, every file hashed, every
//! policy decision stays inside the engine. What it adds is what Tallow previously could not do -
//! plan a job, *inspect the plan*, and then execute it - which is the split the architecture
//! document describes: Tallow owns policy and orchestration, Rust owns scanning, planning, byte
//! movement, verification and metadata.
//!
//! Two design consequences worth stating:
//!
//! - **No hidden state.** The plan travels back to Tallow as an ordinary value (a struct holding
//!   the actions), so an interpreter can hold it, inspect it, compare it or drop it. Nothing is
//!   parked in a process-global registry, which is how the MLS group state used to leak between
//!   interpreters.
//! - **No bypass.** `execute` rebuilds a `CopyJob` from the record and hands it to the engine,
//!   which re-validates every policy. A plan hand-assembled in Tallow with an unsupported policy
//!   (say `verify: "manifest"`) fails exactly as a Rust-side caller would - see
//!   `tests/copy_engine_binding.rs`.

use super::StdlibResult;
use crate::interp::Value;
use std::path::PathBuf;
use tallow_copy_engine::{
    CopyAction, CopyActionKind, CopyJob, CopyMode, CopyPlan, CopyReport, CopyTimings, ErrorPolicy,
    LinkPolicy, MetadataPolicy, SkipPolicy, VerifyPolicy, execute as engine_execute,
    plan as engine_plan,
};

/// Routes `CopyEngine.<function>` calls. Registered in `src/stdlib/mod.rs`; both the exact-case
/// and lowercase module names are routed there because the interpreter normalises module names
/// before its first lookup.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "plan" => Some(do_plan(&args)),
        "execute" => Some(do_execute(&args)),
        "copy" => Some(do_copy(&args)),
        _ => None,
    }
}

// ── argument reading ──

fn arg_string(args: &[Value], index: usize) -> Option<String> {
    match args.get(index) {
        Some(value) => {
            let text = value.as_string();
            if text.is_empty() { None } else { Some(text) }
        }
        None => None,
    }
}

fn arg_i64(args: &[Value], index: usize) -> Option<i64> {
    match args.get(index) {
        Some(Value::Int(number)) => Some(*number as i64),
        Some(Value::Float(number)) => Some(*number as i64),
        _ => None,
    }
}

fn arg_bool(args: &[Value], index: usize) -> Option<bool> {
    match args.get(index) {
        Some(Value::Bool(flag)) => Some(*flag),
        _ => None,
    }
}

fn struct_fields(value: &Value) -> Option<&Vec<(String, Value)>> {
    match value {
        Value::Struct { fields, .. } => Some(fields),
        _ => None,
    }
}

fn field<'a>(fields: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    fields
        .iter()
        .rev()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
}

fn field_string(fields: &[(String, Value)], name: &str) -> String {
    field(fields, name)
        .map(|value| value.as_string())
        .unwrap_or_default()
}

fn field_i64(fields: &[(String, Value)], name: &str) -> i64 {
    match field(fields, name) {
        Some(Value::Int(number)) => *number as i64,
        Some(Value::Float(number)) => *number as i64,
        _ => 0,
    }
}

fn field_bool(fields: &[(String, Value)], name: &str) -> bool {
    matches!(field(fields, name), Some(Value::Bool(true)))
}

// ── policy parsing: every failure names the values that would have worked ──

fn unknown(kind: &str, value: &str, allowed: &[&str]) -> String {
    format!(
        "copy_engine: unknown {kind} '{value}'; expected one of {}",
        allowed.join(", ")
    )
}

fn parse_mode(value: &str) -> Result<CopyMode, String> {
    match value {
        "copy" => Ok(CopyMode::Copy),
        "mirror" => Ok(CopyMode::Mirror),
        "sync" => Ok(CopyMode::Sync),
        "verify" => Ok(CopyMode::Verify),
        "resume" => Ok(CopyMode::Resume),
        "dry_run" | "dry-run" => Ok(CopyMode::DryRun),
        other => Err(unknown(
            "mode",
            other,
            &["copy", "mirror", "sync", "verify", "resume", "dry_run"],
        )),
    }
}

fn parse_skip(value: &str) -> Result<SkipPolicy, String> {
    match value {
        "size_mtime" => Ok(SkipPolicy::SizeMtime),
        "size_mtime_hash" => Ok(SkipPolicy::SizeMtimeHash),
        "hash" => Ok(SkipPolicy::Hash),
        "manifest" => Ok(SkipPolicy::Manifest),
        other => Err(unknown(
            "skip policy",
            other,
            &["size_mtime", "size_mtime_hash", "hash", "manifest"],
        )),
    }
}

fn parse_verify(value: &str) -> Result<VerifyPolicy, String> {
    match value {
        "none" => Ok(VerifyPolicy::None),
        "size" => Ok(VerifyPolicy::Size),
        "sampled_hash" => Ok(VerifyPolicy::SampledHash),
        "full_hash" => Ok(VerifyPolicy::FullHash),
        "read_after_write" => Ok(VerifyPolicy::ReadAfterWrite),
        "manifest" => Ok(VerifyPolicy::Manifest),
        other => Err(unknown(
            "verify policy",
            other,
            &[
                "none",
                "size",
                "sampled_hash",
                "full_hash",
                "read_after_write",
                "manifest",
            ],
        )),
    }
}

fn parse_metadata(value: &str) -> Result<MetadataPolicy, String> {
    match value {
        "data_only" => Ok(MetadataPolicy::DataOnly),
        "timestamps" => Ok(MetadataPolicy::Timestamps),
        "attributes" => Ok(MetadataPolicy::Attributes),
        "security" => Ok(MetadataPolicy::Security),
        "owner" => Ok(MetadataPolicy::Owner),
        "all" => Ok(MetadataPolicy::All),
        other => Err(unknown(
            "metadata policy",
            other,
            &[
                "data_only",
                "timestamps",
                "attributes",
                "security",
                "owner",
                "all",
            ],
        )),
    }
}

fn parse_links(value: &str) -> Result<LinkPolicy, String> {
    match value {
        "skip" => Ok(LinkPolicy::Skip),
        "preserve" => Ok(LinkPolicy::Preserve),
        "follow" => Ok(LinkPolicy::Follow),
        other => Err(unknown(
            "link policy",
            other,
            &["skip", "preserve", "follow"],
        )),
    }
}

fn parse_errors(value: &str) -> Result<ErrorPolicy, String> {
    match value {
        "best_effort" => Ok(ErrorPolicy::BestEffort),
        "strict" => Ok(ErrorPolicy::Strict),
        other => Err(unknown("error policy", other, &["best_effort", "strict"])),
    }
}

fn name_of_mode(mode: &CopyMode) -> &'static str {
    match mode {
        CopyMode::Copy => "copy",
        CopyMode::Mirror => "mirror",
        CopyMode::Sync => "sync",
        CopyMode::Verify => "verify",
        CopyMode::Resume => "resume",
        CopyMode::DryRun => "dry_run",
    }
}

fn name_of_skip(policy: &SkipPolicy) -> &'static str {
    match policy {
        SkipPolicy::SizeMtime => "size_mtime",
        SkipPolicy::SizeMtimeHash => "size_mtime_hash",
        SkipPolicy::Hash => "hash",
        SkipPolicy::Manifest => "manifest",
    }
}

fn name_of_verify(policy: &VerifyPolicy) -> &'static str {
    match policy {
        VerifyPolicy::None => "none",
        VerifyPolicy::Size => "size",
        VerifyPolicy::SampledHash => "sampled_hash",
        VerifyPolicy::FullHash => "full_hash",
        VerifyPolicy::ReadAfterWrite => "read_after_write",
        VerifyPolicy::Manifest => "manifest",
    }
}

fn name_of_metadata(policy: &MetadataPolicy) -> &'static str {
    match policy {
        MetadataPolicy::DataOnly => "data_only",
        MetadataPolicy::Timestamps => "timestamps",
        MetadataPolicy::Attributes => "attributes",
        MetadataPolicy::Security => "security",
        MetadataPolicy::Owner => "owner",
        MetadataPolicy::All => "all",
    }
}

fn name_of_links(policy: &LinkPolicy) -> &'static str {
    match policy {
        LinkPolicy::Skip => "skip",
        LinkPolicy::Preserve => "preserve",
        LinkPolicy::Follow => "follow",
    }
}

fn name_of_errors(policy: &ErrorPolicy) -> &'static str {
    match policy {
        ErrorPolicy::BestEffort => "best_effort",
        ErrorPolicy::Strict => "strict",
    }
}

fn name_of_action(kind: &CopyActionKind) -> &'static str {
    match kind {
        CopyActionKind::Copy => "copy",
        CopyActionKind::Skip => "skip",
        CopyActionKind::Verify => "verify",
        CopyActionKind::Delete => "delete",
        CopyActionKind::Mkdir => "mkdir",
        CopyActionKind::Metadata => "metadata",
        CopyActionKind::Error => "error",
    }
}

fn action_from_name(value: &str) -> Result<CopyActionKind, String> {
    match value {
        "copy" => Ok(CopyActionKind::Copy),
        "skip" => Ok(CopyActionKind::Skip),
        "verify" => Ok(CopyActionKind::Verify),
        "delete" => Ok(CopyActionKind::Delete),
        "mkdir" => Ok(CopyActionKind::Mkdir),
        "metadata" => Ok(CopyActionKind::Metadata),
        "error" => Ok(CopyActionKind::Error),
        other => Err(unknown(
            "action kind",
            other,
            &[
                "copy", "skip", "verify", "delete", "mkdir", "metadata", "error",
            ],
        )),
    }
}

// ── building a job from positional arguments ──

/// Positional job arguments, in the order the `.tl` declaration fixes them. Defaults mirror
/// `CopyJob::copy`, so a script that only passes source and destination gets an ordinary copy.
fn job_from_args(args: &[Value]) -> Result<CopyJob, String> {
    let source = arg_string(args, 0).ok_or("copy_engine: source is required")?;
    let destination = arg_string(args, 1).ok_or("copy_engine: destination is required")?;
    let mode = parse_mode(&arg_string(args, 2).unwrap_or_else(|| "copy".to_string()))?;
    let skip = parse_skip(&arg_string(args, 3).unwrap_or_else(|| "size_mtime".to_string()))?;
    let verify = parse_verify(&arg_string(args, 4).unwrap_or_else(|| "none".to_string()))?;
    let metadata = parse_metadata(&arg_string(args, 5).unwrap_or_else(|| "data_only".to_string()))?;
    let links = parse_links(&arg_string(args, 6).unwrap_or_else(|| "skip".to_string()))?;
    let errors = parse_errors(&arg_string(args, 7).unwrap_or_else(|| "strict".to_string()))?;
    // 0 means auto: the engine picks a stream count from the measured path class (same volume
    // or an SMB/CIFS mount -> 1, anything else -> 2). An explicit count is always kept.
    let threads = arg_i64(args, 8).unwrap_or(0).max(0) as usize;
    let dry_run = arg_bool(args, 9).unwrap_or(false);

    let mut job = CopyJob::copy(source, destination);
    job.mode = mode;
    job.skip = skip;
    job.verify = verify;
    job.metadata = metadata;
    job.link_policy = links;
    job.error_policy = errors;
    // Zero means auto: the engine resolves it from the walked tree (`recommended_threads_for_plan`)
    // and reports the resolved count back in the plan, so exactly one place owns that decision.
    job.threads = threads;
    job.dry_run = dry_run;
    Ok(job)
}

fn rebuild_job(fields: &[(String, Value)]) -> Result<CopyJob, String> {
    let source = field_string(fields, "source");
    let destination = field_string(fields, "destination");
    if source.is_empty() || destination.is_empty() {
        return Err("copy_engine: plan record is missing source or destination".to_string());
    }
    let mut job = CopyJob::copy(source, destination);
    job.mode = parse_mode(&field_string(fields, "mode"))?;
    job.skip = parse_skip(&field_string(fields, "skip"))?;
    job.verify = parse_verify(&field_string(fields, "verify"))?;
    job.metadata = parse_metadata(&field_string(fields, "metadata"))?;
    job.link_policy = parse_links(&field_string(fields, "links"))?;
    job.error_policy = parse_errors(&field_string(fields, "errors"))?;
    job.threads = field_i64(fields, "threads").max(1) as usize;
    job.dry_run = field_bool(fields, "dry_run");
    Ok(job)
}

// ── value construction ──

fn action_value(action: &CopyAction) -> Value {
    Value::Struct {
        name: "CopyEngineAction".to_string(),
        fields: vec![
            (
                "kind".to_string(),
                Value::String(name_of_action(&action.kind).to_string()),
            ),
            (
                "source".to_string(),
                Value::String(
                    action
                        .source
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_default(),
                ),
            ),
            (
                "destination".to_string(),
                Value::String(action.destination.display().to_string()),
            ),
            (
                "relative_path".to_string(),
                Value::String(action.relative_path.display().to_string()),
            ),
            ("bytes".to_string(), Value::Int(action.bytes as i128)),
            ("reason".to_string(), Value::String(action.reason.clone())),
        ],
    }
}

fn plan_value(plan: &CopyPlan) -> Value {
    // What the engine knows about how this file set wants to travel; see `CopyPlan::bundling_hint`.
    let hint = plan.bundling_hint();
    Value::Struct {
        name: "CopyEnginePlan".to_string(),
        fields: vec![
            (
                "source".to_string(),
                Value::String(plan.job.source.display().to_string()),
            ),
            (
                "destination".to_string(),
                Value::String(plan.job.destination.display().to_string()),
            ),
            (
                "mode".to_string(),
                Value::String(name_of_mode(&plan.job.mode).to_string()),
            ),
            (
                "skip".to_string(),
                Value::String(name_of_skip(&plan.job.skip).to_string()),
            ),
            (
                "verify".to_string(),
                Value::String(name_of_verify(&plan.job.verify).to_string()),
            ),
            (
                "metadata".to_string(),
                Value::String(name_of_metadata(&plan.job.metadata).to_string()),
            ),
            (
                "links".to_string(),
                Value::String(name_of_links(&plan.job.link_policy).to_string()),
            ),
            (
                "errors".to_string(),
                Value::String(name_of_errors(&plan.job.error_policy).to_string()),
            ),
            ("threads".to_string(), Value::Int(plan.job.threads as i128)),
            ("dry_run".to_string(), Value::Bool(plan.job.dry_run)),
            (
                "total_files".to_string(),
                Value::Int(plan.total_files as i128),
            ),
            (
                "total_bytes".to_string(),
                Value::Int(plan.total_bytes as i128),
            ),
            (
                "skipped_files".to_string(),
                Value::Int(plan.skipped_files as i128),
            ),
            (
                "delete_files".to_string(),
                Value::Int(plan.delete_files as i128),
            ),
            (
                "plan_ms".to_string(),
                Value::Int(plan.timings.plan_ms as i128),
            ),
            (
                "small_files".to_string(),
                Value::Int(hint.small_files as i128),
            ),
            (
                "small_file_bytes".to_string(),
                Value::Int(hint.small_file_bytes as i128),
            ),
            (
                "bundle_recommended".to_string(),
                Value::Bool(hint.bundle_recommended),
            ),
            (
                "actions".to_string(),
                Value::Array(plan.actions.iter().map(action_value).collect()),
            ),
        ],
    }
}

fn report_value(report: &CopyReport) -> Value {
    Value::Struct {
        name: "CopyEngineReport".to_string(),
        fields: vec![
            (
                "copied_files".to_string(),
                Value::Int(report.copied_files as i128),
            ),
            (
                "skipped_files".to_string(),
                Value::Int(report.skipped_files as i128),
            ),
            (
                "verified_files".to_string(),
                Value::Int(report.verified_files as i128),
            ),
            (
                "deleted_files".to_string(),
                Value::Int(report.deleted_files as i128),
            ),
            (
                "bytes_copied".to_string(),
                Value::Int(report.bytes_copied as i128),
            ),
            (
                "worker_threads_used".to_string(),
                Value::Int(report.worker_threads_used as i128),
            ),
            (
                "plan_ms".to_string(),
                Value::Int(report.timings.plan_ms as i128),
            ),
            (
                "copy_ms".to_string(),
                Value::Int(report.timings.copy_ms as i128),
            ),
            (
                "verify_ms".to_string(),
                Value::Int(report.timings.verify_ms as i128),
            ),
            (
                "total_ms".to_string(),
                Value::Int(report.timings.total_ms() as i128),
            ),
            (
                "errors".to_string(),
                Value::Array(
                    report
                        .errors
                        .iter()
                        .map(|error| {
                            Value::String(format!(
                                "{:?}: {}{}",
                                error.category,
                                error.message,
                                error
                                    .path
                                    .as_ref()
                                    .map(|path| format!(" ({})", path.display()))
                                    .unwrap_or_default()
                            ))
                        })
                        .collect(),
                ),
            ),
        ],
    }
}

/// Turn a plan *record* back into an engine plan. Public contract is the record the engine's own
/// `plan()` produced, but a hand-written one is accepted too and validated downstream - which is
/// the point: Tallow can compose plans, and the engine still has the last word.
fn plan_from_record(fields: &[(String, Value)]) -> Result<CopyPlan, String> {
    let job = rebuild_job(fields)?;
    let actions_value = field(fields, "actions").ok_or("copy_engine: plan has no actions")?;
    let action_values = match actions_value {
        Value::Array(items) => items,
        _ => return Err("copy_engine: plan actions must be a list".to_string()),
    };
    let mut actions = Vec::with_capacity(action_values.len());
    for action in action_values {
        let action_fields = struct_fields(action)
            .ok_or("copy_engine: each action must be a CopyEngineAction record")?;
        let kind = action_from_name(&field_string(action_fields, "kind"))?;
        let source = field_string(action_fields, "source");
        actions.push(CopyAction {
            kind,
            source: if source.is_empty() {
                None
            } else {
                Some(PathBuf::from(source))
            },
            destination: PathBuf::from(field_string(action_fields, "destination")),
            relative_path: PathBuf::from(field_string(action_fields, "relative_path")),
            bytes: field_i64(action_fields, "bytes").max(0) as u64,
            reason: field_string(action_fields, "reason"),
        });
    }

    Ok(CopyPlan {
        job,
        total_files: field_i64(fields, "total_files").max(0) as u64,
        total_bytes: field_i64(fields, "total_bytes").max(0) as u64,
        skipped_files: field_i64(fields, "skipped_files").max(0) as u64,
        delete_files: field_i64(fields, "delete_files").max(0) as u64,
        actions,
        timings: CopyTimings {
            plan_ms: field_i64(fields, "plan_ms").max(0) as u64,
            ..CopyTimings::default()
        },
    })
}

// ── the three entry points ──

fn do_plan(args: &[Value]) -> StdlibResult {
    let job = job_from_args(args)?;
    let plan = engine_plan(job).map_err(|error| {
        format!(
            "copy_engine.plan: {:?}: {}{}",
            error.category,
            error.message,
            error
                .path
                .as_ref()
                .map(|path| format!(" ({})", path.display()))
                .unwrap_or_default()
        )
    })?;
    Ok(plan_value(&plan))
}

fn do_execute(args: &[Value]) -> StdlibResult {
    let value = args
        .first()
        .ok_or("copy_engine.execute: requires a plan produced by CopyEngine.plan")?;
    let fields = struct_fields(value)
        .ok_or("copy_engine.execute: requires a CopyEnginePlan record, not a scalar")?;
    let plan = plan_from_record(fields)?;
    // The engine re-validates the policies here, so a plan assembled by hand in Tallow cannot
    // smuggle past what a Rust caller would be refused.
    let report = engine_execute(&plan);
    Ok(report_value(&report))
}

fn do_copy(args: &[Value]) -> StdlibResult {
    let job = job_from_args(args)?;
    let plan = engine_plan(job).map_err(|error| {
        format!(
            "copy_engine.copy: {:?}: {}{}",
            error.category,
            error.message,
            error
                .path
                .as_ref()
                .map(|path| format!(" ({})", path.display()))
                .unwrap_or_default()
        )
    })?;
    let report = engine_execute(&plan);
    Ok(report_value(&report))
}
