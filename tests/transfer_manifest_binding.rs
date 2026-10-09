//! `Transfer.manifest_create` / `Transfer.manifest_check` - the script-level half of the engine's
//! manifest format.
//!
//! The CLI commands are covered by `tests/manifest_cli.rs`. This file covers the surface a Tallow script
//! reaches, and the two properties that make the binding worth having: it is reachable from `.tl` at all
//! (a declaration no dispatch arm answers is dead surface), and what it writes is the format the rest of
//! the toolchain reads, so a script can hand a manifest to the CLI or the app.
//!
//! It also pins the two cases a size comparison cannot see: a file that is missing, and a file whose
//! content changed without its length changing.

use std::fs;
use std::path::PathBuf;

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

fn scratch(tag: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("tallow-manifest-binding-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create scratch");
    path
}

fn program(root: &PathBuf, manifest: &PathBuf, body: &str) -> String {
    format!(
        r#"
import tallow.transfer

@legal(basis: .public_data, purpose: "manifest binding test")
@cra_class(.L1)
fn main() {{
{body}
}}
"#,
        body = body
            .replace("$ROOT", &format!("\"{}\"", root.display()))
            .replace("$MANIFEST", &format!("\"{}\"", manifest.display()))
    )
}

#[test]
fn a_script_writes_a_manifest_and_checks_a_tree_against_it() {
    let scratch = scratch("clean");
    let root = scratch.join("root");
    fs::create_dir_all(&root).expect("root");
    fs::write(root.join("a.txt"), "alpha").expect("write");
    fs::write(root.join("b.txt"), "beta").expect("write");
    let manifest = scratch.join("manifest.tsv");

    let output = run(&program(
        &root,
        &manifest,
        r#"    let entries = Transfer.manifest_create($ROOT, $MANIFEST)
    print("entries={entries}")
    print(Transfer.manifest_check($ROOT, $MANIFEST))"#,
    ))
    .expect("the script must run");
    let joined = output.join("\n");
    assert!(joined.contains("entries=2"), "both files must be recorded: {joined}");
    assert!(joined.contains("\"checked\":2"), "{joined}");
    assert!(joined.contains("\"clean\":true"), "{joined}");
    assert!(manifest.exists(), "the manifest must have been written");

    let _ = fs::remove_dir_all(&scratch);
}

#[test]
fn a_missing_file_and_a_same_size_change_are_both_caught() {
    let scratch = scratch("differences");
    let root = scratch.join("root");
    fs::create_dir_all(&root).expect("root");
    fs::write(root.join("kept.txt"), "same").expect("write");
    fs::write(root.join("gone.txt"), "deleted later").expect("write");
    fs::write(root.join("edited.txt"), "AAAA").expect("write");
    let manifest = scratch.join("manifest.tsv");

    run(&program(
        &root,
        &manifest,
        r#"    print(Transfer.manifest_create($ROOT, $MANIFEST))"#,
    ))
    .expect("create");

    fs::remove_file(root.join("gone.txt")).expect("remove");
    // Same length, different bytes: invisible to a size comparison, caught by the hash.
    fs::write(root.join("edited.txt"), "BBBB").expect("rewrite");

    let output = run(&program(
        &root,
        &manifest,
        r#"    print(Transfer.manifest_check($ROOT, $MANIFEST))"#,
    ))
    .expect("check");
    let joined = output.join("\n");
    assert!(joined.contains("\"clean\":false"), "{joined}");
    assert!(joined.contains("gone.txt"), "the missing file must be named: {joined}");
    assert!(
        joined.contains("edited.txt"),
        "a same-size change must still be caught: {joined}"
    );

    let _ = fs::remove_dir_all(&scratch);
}

#[test]
fn a_manifest_is_not_an_authority_to_delete_anything() {
    let scratch = scratch("extra");
    let root = scratch.join("root");
    fs::create_dir_all(&root).expect("root");
    fs::write(root.join("a.txt"), "alpha").expect("write");
    let manifest = scratch.join("manifest.tsv");

    run(&program(
        &root,
        &manifest,
        r#"    print(Transfer.manifest_create($ROOT, $MANIFEST))"#,
    ))
    .expect("create");
    fs::write(root.join("arrived-later.txt"), "not in the manifest").expect("write");

    let output = run(&program(
        &root,
        &manifest,
        r#"    print(Transfer.manifest_check($ROOT, $MANIFEST))"#,
    ))
    .expect("check");
    let joined = output.join("\n");
    assert!(joined.contains("arrived-later.txt"), "extra must be reported: {joined}");
    assert!(
        root.join("arrived-later.txt").exists(),
        "a manifest must never remove what it does not list"
    );

    let _ = fs::remove_dir_all(&scratch);
}
