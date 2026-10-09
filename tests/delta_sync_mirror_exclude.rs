//! `delta-sync --mirror` must never delete a file that the exclusion rules cover.
//!
//! Mirror deletes target entries the source does not have. Exclusions remove entries from the SOURCE
//! SCAN, so the delete decision - `!scanned_source.contains(rel)` - treats every excluded file as
//! absent and deletes it from the target. The CLI's own contract says "delete target files not present
//! in source"; an excluded file IS present in the source, so deleting it is both destructive and a
//! contradiction of what the command says it does.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("tallow-mirror-exclude-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Scratch(path)
    }
    fn join(&self, rel: &str) -> PathBuf {
        self.0.join(rel)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(args: &[&Path]) -> (String, i32) {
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

fn write(path: &Path, contents: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

/// A source and a faithful target, so anything the target has and the source lacks is a genuine
/// orphan - the only thing mirror is entitled to delete.
fn mirrored_pair(scratch: &Scratch) -> (PathBuf, PathBuf) {
    let source = scratch.join("source");
    let target = scratch.join("target");
    for rel in ["keep.txt", "app.log", "nested/deep.txt", "nested/other.log"] {
        write(&source.join(rel), b"same");
        write(&target.join(rel), b"same");
    }
    (source, target)
}

#[test]
fn an_excluded_file_present_in_the_source_is_not_deleted_from_the_target() {
    let scratch = Scratch::new("pattern");
    let (source, target) = mirrored_pair(&scratch);
    // A real orphan, which mirror IS entitled to delete.
    write(&target.join("orphan.txt"), b"stale");

    let (output, code) = run(&[
        Path::new("delta-sync"),
        source.as_path(),
        target.as_path(),
        Path::new("--mirror"),
        Path::new("--exclude"),
        Path::new("*.log"),
    ]);
    assert_eq!(code, 0, "output: {output}");

    assert!(
        source.join("app.log").exists(),
        "the source must never be modified"
    );
    assert!(
        target.join("app.log").exists(),
        "an excluded file that exists in the source must not be deleted from the target: {output}"
    );
    assert!(
        target.join("nested/other.log").exists(),
        "the rule applies at any depth: {output}"
    );
    assert!(
        !target.join("orphan.txt").exists(),
        "mirror must still delete a genuine orphan: {output}"
    );
    assert!(target.join("keep.txt").exists(), "output: {output}");
}

#[test]
fn an_excluded_directory_is_not_emptied_from_the_target() {
    let scratch = Scratch::new("dir");
    let (source, target) = mirrored_pair(&scratch);
    // A directory excluded by name, present on both sides with identical content.
    for rel in ["cache/a.bin", "cache/b.bin"] {
        write(&source.join(rel), b"cached");
        write(&target.join(rel), b"cached");
    }
    write(&target.join("orphan.txt"), b"stale");

    let (output, code) = run(&[
        Path::new("delta-sync"),
        source.as_path(),
        target.as_path(),
        Path::new("--mirror"),
        Path::new("--exclude-dir"),
        Path::new("cache"),
    ]);
    assert_eq!(code, 0, "output: {output}");

    assert!(
        target.join("cache/a.bin").exists() && target.join("cache/b.bin").exists(),
        "excluding a directory must not turn it into a deletion target: {output}"
    );
    assert!(
        !target.join("orphan.txt").exists(),
        "mirror must still delete a genuine orphan: {output}"
    );
}

#[test]
fn a_dry_run_reports_no_deletions_for_excluded_entries() {
    let scratch = Scratch::new("dry-run");
    let (source, target) = mirrored_pair(&scratch);

    let (output, code) = run(&[
        Path::new("delta-sync"),
        source.as_path(),
        target.as_path(),
        Path::new("--mirror"),
        Path::new("--dry-run"),
        Path::new("--exclude"),
        Path::new("*.log"),
    ]);
    assert_eq!(code, 0, "output: {output}");
    assert!(
        target.join("app.log").exists(),
        "a dry run must not delete anything either: {output}"
    );
}
