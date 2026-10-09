//! `Transfer.verify_transfer` - the script-level half of `tallow verify-transfer`.
//!
//! The CLI command is covered by `tests/verify_transfer.rs`; this file covers the surface a Tallow
//! script reaches, and it checks the two properties that make the binding worth having:
//! it is reachable from `.tl` at all (a declaration that no dispatch arm answers would be dead
//! surface), and it is read-only in fact - an audit that finds differences must leave both trees
//! byte-identical to what they were before.

use std::fs;
use std::path::Path;

use tallow::interp::Interpreter;
use tallow::lexer;
use tallow::parser;
use tallow_copy_engine::{execute, plan, CopyJob, ErrorPolicy, MetadataPolicy};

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

fn audit_script(source: &Path, target: &Path, verify: &str) -> String {
    let program = format!(
        r#"
import tallow.transfer

@legal(basis: .public_data, purpose: "verify-transfer binding test")
@cra_class(.L1)
fn main() {{
    let audit = Transfer.verify_transfer("{src}", "{dst}", "{verify}")
    print(audit)
}}
"#,
        src = source.display(),
        dst = target.display(),
        verify = verify
    );
    let output = run(&program).expect("the script must run");
    output.join("\n")
}

/// A faithful target: produced by the engine itself, so mtimes match the source the way a real
/// transfer leaves them (the audit's default policy compares size and mtime).
fn copy_faithfully(source: &Path, target: &Path) {
    let mut job = CopyJob::copy(source, target);
    job.metadata = MetadataPolicy::Timestamps;
    job.error_policy = ErrorPolicy::BestEffort;
    let report = execute(&plan(job).unwrap());
    assert!(report.errors.is_empty(), "setup copy errors: {:?}", report.errors);
}

#[test]
fn a_script_can_audit_a_transfer_and_the_audit_is_read_only() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("alpha.bin"), vec![7u8; 4096]).unwrap();
    fs::write(source.join("beta.bin"), vec![9u8; 2048]).unwrap();
    copy_faithfully(&source, &target);

    // 1. A faithful copy audits clean.
    let clean = audit_script(&source, &target, "size");
    assert!(clean.contains("\"clean\":true"), "expected a clean audit, got: {clean}");

    // 2. Break it two ways: a file whose size no longer matches, and a file only the target has.
    fs::write(target.join("beta.bin"), vec![9u8; 1024]).unwrap();
    fs::write(target.join("extra.bin"), vec![1u8; 512]).unwrap();

    let before_source: Vec<Vec<u8>> = ["alpha.bin", "beta.bin"]
        .iter()
        .map(|name| fs::read(source.join(name)).unwrap())
        .collect();
    let before_target: Vec<Vec<u8>> = ["alpha.bin", "beta.bin", "extra.bin"]
        .iter()
        .map(|name| fs::read(target.join(name)).unwrap())
        .collect();

    let dirty = audit_script(&source, &target, "size");
    assert!(dirty.contains("\"clean\":false"), "expected a dirty audit, got: {dirty}");
    assert!(dirty.contains("\"differingFiles\":1"), "expected 1 differing file, got: {dirty}");
    assert!(dirty.contains("\"extraFiles\":1"), "expected 1 extra file, got: {dirty}");

    // 3. The audit reported differences and still changed nothing on either side.
    let after_source: Vec<Vec<u8>> = ["alpha.bin", "beta.bin"]
        .iter()
        .map(|name| fs::read(source.join(name)).unwrap())
        .collect();
    let after_target: Vec<Vec<u8>> = ["alpha.bin", "beta.bin", "extra.bin"]
        .iter()
        .map(|name| fs::read(target.join(name)).unwrap())
        .collect();
    assert_eq!(before_source, after_source, "the audit must not touch the source");
    assert_eq!(before_target, after_target, "the audit must not touch the target");
}

#[test]
fn an_unknown_verify_mode_is_refused_rather_than_defaulted() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&target).unwrap();
    let outcome = run(&format!(
        r#"
import tallow.transfer

@legal(basis: .public_data, purpose: "verify-transfer binding test")
@cra_class(.L1)
fn main() {{
    let audit = Transfer.verify_transfer("{src}", "{dst}", "guess")
    print(audit)
}}
"#,
        src = source.display(),
        dst = target.display()
    ));
    let message = format!("{outcome:?}");
    assert!(
        message.contains("size") && (message.contains("hash") || message.contains("unknown")),
        "an unknown verify mode must be refused with the accepted list, got: {message}"
    );
}
