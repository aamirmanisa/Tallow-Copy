//! End-to-end tests for the Tallow-side copy engine binding: `CopyEngine.plan` /
//! `.execute` / `.copy` in `src/stdlib/copy_engine.rs`.
//!
//! These run real Tallow source through the interpreter, against a real temp directory, and
//! check the filesystem afterwards - not just the returned records. The point of the binding is
//! that a script can plan a job, INSPECT the plan, and only then execute it, which is the split
//! the architecture document claims but could not previously deliver.
//!
//! On the bypass question: a Tallow script cannot smuggle an unsupported policy past the engine.
//! A plan produced by `CopyEngine.plan` was already validated; one assembled by hand in Tallow
//! would have to be a struct record the binding rebuilds and re-validates, and anything else
//! (an anonymous record) is refused outright with a clear message. The Rust-side hand-built
//! `CopyPlan` path is covered separately by the engine's own
//! `execute_rejects_a_hand_built_plan_with_an_unsupported_policy`.

use std::fs;

use tallow::interp::Interpreter;
use tallow::lexer;
use tallow::parser;

fn parse_program(source: &str) -> tallow::ast::Program {
    let (tokens, lex_errors) = lexer::tokenize(source);
    assert!(lex_errors.is_empty(), "lex errors: {lex_errors:?}");
    parser::Parser::parse(tokens).expect("parse error")
}

fn run(source: &str) -> Result<Vec<String>, String> {
    let program = parse_program(source);
    let mut interpreter = Interpreter::new();
    match interpreter.run(&program) {
        Ok(_) => Ok(interpreter.output),
        Err(error) => Err(format!("{error}")),
    }
}

fn dataset(root: &std::path::Path) {
    fs::create_dir_all(root).unwrap();
    fs::write(root.join("alpha.bin"), vec![7u8; 4096]).unwrap();
    fs::write(root.join("beta.bin"), vec![9u8; 2048]).unwrap();
}

#[test]
fn a_tallow_script_plans_inspects_and_executes_a_copy() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let destination = tmp.path().join("destination");
    dataset(&source);

    let program = format!(
        r#"
import tallow.transfer

@legal(basis: .public_data, purpose: "copy engine binding test")
@cra_class(.L1)
fn main() {{
    let plan = CopyEngine.plan("{src}", "{dst}", "copy", "size_mtime", "size", "data_only", "skip", "strict", 2)
    print("planned=" + plan.total_files.to_string())
    print("planned_bytes=" + plan.total_bytes.to_string())
    print("actions=" + plan.actions.len.to_string())
    print("mode=" + plan.mode)
    print("dry_run=" + plan.dry_run.to_string())

    let report = CopyEngine.execute(plan)
    print("copied=" + report.copied_files.to_string())
    print("copied_bytes=" + report.bytes_copied.to_string())
    print("verified=" + report.verified_files.to_string())
    print("failures=" + report.errors.len.to_string())
    print("plan_ms_known=" + report.total_ms.to_string())
}}
"#,
        src = source.display(),
        dst = destination.display()
    );

    let output = run(&program).expect("script should run");
    let joined = output.join("\n");

    // The plan is inspectable from Tallow before anything moves.
    assert!(joined.contains("planned=2"), "output: {joined}");
    assert!(joined.contains("planned_bytes=6144"), "output: {joined}");
    assert!(joined.contains("actions="), "output: {joined}");
    assert!(joined.contains("mode=copy"), "output: {joined}");
    assert!(joined.contains("dry_run=false"), "output: {joined}");

    // And it describes the real work: the bytes are on disk, not merely reported.
    assert!(joined.contains("copied=2"), "output: {joined}");
    assert!(joined.contains("copied_bytes=6144"), "output: {joined}");
    // verify=size performs a real length comparison per copied file, so it counts as verified
    // work: 2 files. (A job with verify=none reports 0 here instead.)
    assert!(
        joined.contains("verified=2"),
        "verify=size should count two verified files, output: {joined}"
    );
    assert!(joined.contains("failures=0"), "output: {joined}");
    assert_eq!(fs::read(destination.join("alpha.bin")).unwrap().len(), 4096);
    assert_eq!(fs::read(destination.join("beta.bin")).unwrap().len(), 2048);
}

#[test]
fn a_dry_run_plan_reports_work_and_writes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let destination = tmp.path().join("destination");
    dataset(&source);

    let program = format!(
        r#"
import tallow.transfer

@legal(basis: .public_data, purpose: "copy engine binding test")
@cra_class(.L1)
fn main() {{
    let plan = CopyEngine.plan("{src}", "{dst}", "dry_run")
    print("planned=" + plan.total_files.to_string())
    let report = CopyEngine.execute(plan)
    print("copied=" + report.copied_files.to_string())
}}
"#,
        src = source.display(),
        dst = destination.display()
    );

    let output = run(&program).expect("script should run");
    let joined = output.join("\n");
    assert!(joined.contains("planned=2"), "output: {joined}");
    assert!(joined.contains("copied=0"), "output: {joined}");
    assert!(
        !destination.exists(),
        "a dry run must not create the destination"
    );
}

#[test]
fn an_unsupported_policy_is_refused_through_the_binding() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    dataset(&source);
    let destination = tmp.path().join("destination");

    // `verify: "manifest"` is a real enum value that this build refuses. It must fail loudly
    // rather than quietly degrading to a hash.
    let program = format!(
        r#"
import tallow.transfer

@legal(basis: .public_data, purpose: "copy engine binding test")
@cra_class(.L1)
fn main() {{
    let plan = CopyEngine.plan("{src}", "{dst}", "copy", "size_mtime", "manifest")
    print("unreachable=" + plan.total_files.to_string())
}}
"#,
        src = source.display(),
        dst = destination.display()
    );

    let error = run(&program).expect_err("an unsupported policy must fail");
    assert!(
        error.contains("Unsupported") || error.contains("manifest"),
        "error should name the refusal: {error}"
    );
}

#[test]
fn an_unknown_policy_name_lists_the_valid_values() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    dataset(&source);
    let destination = tmp.path().join("destination");

    let program = format!(
        r#"
import tallow.transfer

@legal(basis: .public_data, purpose: "copy engine binding test")
@cra_class(.L1)
fn main() {{
    let plan = CopyEngine.plan("{src}", "{dst}", "teleport")
    print("unreachable")
}}
"#,
        src = source.display(),
        dst = destination.display()
    );

    let error = run(&program).expect_err("an unknown mode must fail");
    assert!(
        error.contains("unknown mode") && error.contains("dry_run"),
        "the error should name the valid values: {error}"
    );
}

#[test]
fn a_script_asking_for_auto_threads_gets_the_derived_count_and_an_explicit_one_is_kept() {
    // `threads = 0` means auto, and the answer needs the walk (it depends on how many small files
    // are in the tree), so the engine resolves it during `plan` - which is why a script sees a
    // concrete number coming back rather than having to derive it itself.
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    fs::create_dir_all(&source).unwrap();
    for index in 0..80u8 {
        fs::write(source.join(format!("f{index}.bin")), vec![index; 4096]).unwrap();
    }
    let destination = tmp.path().join("destination");

    let program = format!(
        r#"
import tallow.transfer

@legal(basis: .public_data, purpose: "copy engine binding test")
@cra_class(.L1)
fn main() {{
    let auto = CopyEngine.plan("{src}", "{dst}", "copy", "size_mtime", "size", "data_only", "skip", "strict", 0)
    print("auto_threads=" + auto.threads.to_string())
    let fixed = CopyEngine.plan("{src}", "{dst}", "copy", "size_mtime", "size", "data_only", "skip", "strict", 3)
    print("fixed_threads=" + fixed.threads.to_string())
    print("small_files=" + auto.small_files.to_string())
}}
"#,
        src = source.display(),
        dst = destination.display()
    );

    let output = run(&program).expect("script should run");
    let joined = output.join("\n");

    // The cap and this machine's core count are read here rather than hard-coded, so this asserts
    // the rule instead of one machine's number.
    let expected = std::thread::available_parallelism()
        .map(|cores| cores.get())
        .unwrap_or(1)
        .clamp(1, tallow_copy_engine::SMALL_FILE_THREADS);
    assert!(
        joined.contains(&format!("auto_threads={expected}")),
        "a local small-file tree should plan {expected} workers, output: {joined}"
    );
    assert!(
        joined.contains("fixed_threads=3"),
        "an explicit count must survive untouched, output: {joined}"
    );
    assert!(
        joined.contains("small_files=80"),
        "the derivation is keyed to the small-file count, output: {joined}"
    );
    assert!(!destination.exists(), "planning must not write anything");
}
