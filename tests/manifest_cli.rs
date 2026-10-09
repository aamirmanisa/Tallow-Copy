//! `tallow manifest-create` / `manifest-verify`: a tree recorded once, proved later.
//!
//! The load-bearing case is the same-size edit. A manifest that recorded only sizes would call it a
//! match, which is precisely the failure a manifest exists to prevent, so it is asserted here rather
//! than assumed. The last test runs the *script* implementation against a CLI-written manifest: two
//! implementations of one format is the drift risk, and the only honest way to check it is to make them
//! read each other's files.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("tallow-manifest-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("tree/nested")).unwrap();
        fs::write(path.join("tree/alpha.txt"), b"alpha contents").unwrap();
        fs::write(path.join("tree/nested/beta.txt"), b"beta contents").unwrap();
        Scratch(path)
    }
    fn tree(&self) -> PathBuf {
        self.0.join("tree")
    }
    fn manifest(&self) -> PathBuf {
        self.0.join("manifest.tsv")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn tallow(args: &[&str]) -> (String, i32) {
    let output = Command::new(env!("CARGO_BIN_EXE_tallow"))
        .args(args)
        .output()
        .expect("run tallow");
    (
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
        output.status.code().unwrap_or(-1),
    )
}

fn create(scratch: &Scratch) -> (String, i32) {
    tallow(&[
        "manifest-create",
        &scratch.tree().to_string_lossy(),
        "--out",
        &scratch.manifest().to_string_lossy(),
    ])
}

fn verify(scratch: &Scratch) -> (String, i32) {
    tallow(&[
        "manifest-verify",
        &scratch.tree().to_string_lossy(),
        "--manifest",
        &scratch.manifest().to_string_lossy(),
    ])
}

#[test]
fn create_then_verify_is_clean() {
    let scratch = Scratch::new("clean");
    let (created, code) = create(&scratch);
    assert_eq!(code, 0, "{created}");
    assert!(created.contains("recorded 2 file(s)"), "{created}");
    let text = fs::read_to_string(scratch.manifest()).unwrap();
    assert!(text.starts_with("# nixe manifest v1"), "{text}");

    let (verified, code) = verify(&scratch);
    assert_eq!(code, 0, "a matching tree verifies clean: {verified}");
    assert!(verified.contains("checked 2 file(s)"), "{verified}");
    assert!(verified.contains("clean"), "{verified}");
}

#[test]
fn an_edit_that_keeps_the_size_fails_verification() {
    let scratch = Scratch::new("same-size");
    create(&scratch);
    // Same length as "beta contents", different bytes.
    fs::write(scratch.tree().join("nested/beta.txt"), b"BETA contents").unwrap();
    let (output, code) = verify(&scratch);
    assert_ne!(code, 0, "drift must not exit zero: {output}");
    assert!(output.contains("CHANGED") && output.contains("nested/beta.txt"), "{output}");
}

#[test]
fn a_missing_file_fails_and_an_extra_one_does_not() {
    let scratch = Scratch::new("missing-extra");
    create(&scratch);

    fs::write(scratch.tree().join("stray.txt"), b"not recorded").unwrap();
    let (output, code) = verify(&scratch);
    assert_eq!(code, 0, "an extra file is reported, not a failure: {output}");
    assert!(output.contains("EXTRA") && output.contains("stray.txt"), "{output}");
    assert!(
        scratch.tree().join("stray.txt").exists(),
        "verification must never delete an extra file"
    );

    fs::remove_file(scratch.tree().join("alpha.txt")).unwrap();
    let (output, code) = verify(&scratch);
    assert_ne!(code, 0, "a missing file is drift: {output}");
    assert!(output.contains("MISSING") && output.contains("alpha.txt"), "{output}");
}

#[test]
fn a_manifest_cannot_reach_outside_the_tree() {
    let scratch = Scratch::new("escape");
    fs::write(
        scratch.manifest(),
        "# nixe manifest v1\n../../etc/passwd\t13\tdeadbeef\n",
    )
    .unwrap();
    let (output, code) = verify(&scratch);
    assert_ne!(code, 0, "a path outside the tree must be refused: {output}");
    assert!(output.contains("outside the tree") || output.contains("error"), "{output}");
}

#[test]
fn a_missing_manifest_is_an_error_not_a_pass() {
    let scratch = Scratch::new("no-manifest");
    let (output, code) = verify(&scratch);
    assert_ne!(code, 0, "a missing manifest must not read as a clean tree: {output}");
    assert!(output.contains("error"), "{output}");
}

/// One format, two implementations - so each must read the other's file. The script writes, the CLI
/// verifies, and then a tamper is caught through the script's own reader too.
#[test]
fn the_script_and_the_cli_agree_on_the_format() {
    let scratch = Scratch::new("interop");
    let manifest = scratch.manifest();
    let output = Command::new(env!("CARGO_BIN_EXE_tallow"))
        .args(["run", "scripts/nixe-manifest.tl"])
        .env("MANIFEST_MODE", "create")
        .env("MANIFEST_ROOT", scratch.tree())
        .env("MANIFEST_FILE", &manifest)
        .output()
        .expect("run the manifest script");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code().unwrap_or(-1), 0, "{text}");
    assert!(text.contains("STATUS=created"), "{text}");

    let (verified, code) = verify(&scratch);
    assert_eq!(code, 0, "the CLI must read a manifest the script wrote: {verified}");
    assert!(verified.contains("checked 2 file(s)"), "{verified}");

    // ...and the script must reach the same verdict on a tree the CLI can see is tampered.
    fs::write(scratch.tree().join("alpha.txt"), b"ALPHA CONTENTS").unwrap();
    let (verified, code) = verify(&scratch);
    assert_ne!(code, 0, "{verified}");
    let output = Command::new(env!("CARGO_BIN_EXE_tallow"))
        .args(["run", "scripts/nixe-manifest.tl"])
        .env("MANIFEST_MODE", "verify")
        .env("MANIFEST_ROOT", scratch.tree())
        .env("MANIFEST_FILE", &manifest)
        .output()
        .expect("run the manifest script");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(text.contains("STATUS=drift"), "the script must see the same drift: {text}");
}
