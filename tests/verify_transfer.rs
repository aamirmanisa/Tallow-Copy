//! End-to-end coverage for `tallow audit-transfers`: the read-only comparison of a target against a
//! source.
//!
//! Beyond the numbers, these tests care about two things. First, that the answer comes from the same
//! skip rule a real transfer uses - so they build the "in sync" case by actually running
//! `tallow copy` and then auditing it, rather than by arranging files to look alike. Second, that
//! auditing is read-only, which is the only reason to prefer it over a sync.
//!
//! The one case that is deliberately asserting a LIMITATION is
//! `a_content_change_is_invisible_to_the_default_policy_and_caught_by_hashing`: it pins what size and
//! mtime cannot see, and that hashing can, so the caveat in the command's own help stays true.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::SystemTime;

/// A finished transfer to audit: three files, one of them nested.
fn build_source(root: &Path) {
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(root.join("keep.bin"), vec![1u8; 4096]).unwrap();
    fs::write(root.join("sub/nested.bin"), vec![2u8; 8192]).unwrap();
    fs::write(root.join("small.bin"), vec![3u8; 128]).unwrap();
}

fn run(args: &[&str]) -> (String, String, i32) {
    let output = Command::new(env!("CARGO_BIN_EXE_tallow"))
        .args(args)
        .output()
        .expect("run tallow");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.code().unwrap_or(-1),
    )
}

/// `tallow copy` first, so the "in sync" case is a real completed transfer with the timestamps it
/// would really have - not a hand-made tree that only looks identical under some other policy.
fn copy_then_audit(source: &Path, target: &Path, verify: &str) -> (String, String, i32) {
    let (_, stderr, code) = run(&[
        "copy",
        &source.to_string_lossy(),
        &target.to_string_lossy(),
    ]);
    assert_eq!(code, 0, "setup copy failed: {stderr}");
    run(&[
        "verify-transfer",
        "--source",
        &source.to_string_lossy(),
        "--target",
        &target.to_string_lossy(),
        "--verify",
        verify,
    ])
}

/// Substring check that ignores the report's column padding.
fn assert_contains(report: &str, expected: &str) {
    let flat = report.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains(&expected.split_whitespace().collect::<Vec<_>>().join(" ")),
        "expected {expected:?} in report:\n{report}"
    );
}

/// Relative path, size and modification time for everything under `root`.
fn snapshot(root: &Path) -> Vec<(String, u64, SystemTime)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, u64, SystemTime)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let relative = path
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .to_string();
            let metadata = entry.metadata().unwrap();
            if metadata.is_dir() {
                walk(base, &path, out);
            } else {
                out.push((
                    relative,
                    metadata.len(),
                    metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                ));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

#[test]
fn a_completed_transfer_audits_clean_and_exits_zero() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    build_source(&source);

    let (stdout, stderr, code) = copy_then_audit(&source, &target, "size");
    assert_eq!(code, 0, "an audited clean tree must exit 0; stderr: {stderr}");
    assert!(
        stdout.contains("result: in sync (nothing was written)"),
        "output: {stdout}"
    );
    assert_contains(&stdout, "matching 3 files");
}

#[test]
fn a_file_missing_from_the_target_is_reported_as_to_copy() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    build_source(&source);

    // Build the in-sync state first, then take one file away.
    let (_, stderr, code) = run(&[
        "copy",
        &source.to_string_lossy(),
        &target.to_string_lossy(),
    ]);
    assert_eq!(code, 0, "setup copy failed: {stderr}");
    fs::remove_file(target.join("sub/nested.bin")).unwrap();

    let (stdout, _, code) = run(&[
        "verify-transfer",
        "--source",
        &source.to_string_lossy(),
        "--target",
        &target.to_string_lossy(),
    ]);
    assert_eq!(code, 9, "differences must exit 9; output: {stdout}");
    assert_contains(&stdout, "to copy 1 files");
    assert!(stdout.contains("[to copy] sub/nested.bin"), "output: {stdout}");
    assert!(stdout.contains("result: 1 difference(s)"), "output: {stdout}");
}

#[test]
fn a_file_the_source_does_not_have_is_reported_as_extra() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    build_source(&source);

    let (_, stderr, code) = run(&[
        "copy",
        &source.to_string_lossy(),
        &target.to_string_lossy(),
    ]);
    assert_eq!(code, 0, "setup copy failed: {stderr}");
    fs::write(target.join("stray.bin"), vec![9u8; 64]).unwrap();

    let (stdout, _, code) = run(&[
        "verify-transfer",
        "--source",
        &source.to_string_lossy(),
        "--target",
        &target.to_string_lossy(),
    ]);
    assert_eq!(code, 9);
    assert_contains(&stdout, "extra 1 files");
    assert!(stdout.contains("[extra]   stray.bin"), "output: {stdout}");
}

#[test]
fn a_content_change_is_invisible_to_the_default_policy_and_caught_by_hashing() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    build_source(&source);

    let (_, stderr, code) = run(&[
        "copy",
        &source.to_string_lossy(),
        &target.to_string_lossy(),
    ]);
    assert_eq!(code, 0, "setup copy failed: {stderr}");

    // Same length, different bytes, and the source's own modification time forced onto it - so the
    // cheap policy has nothing to notice.
    let changed = target.join("keep.bin");
    fs::write(&changed, vec![8u8; 4096]).unwrap();
    let source_mtime = fs::metadata(source.join("keep.bin"))
        .unwrap()
        .modified()
        .unwrap();
    fs::File::options()
        .write(true)
        .open(&changed)
        .unwrap()
        .set_modified(source_mtime)
        .unwrap();
    assert_eq!(
        fs::metadata(&changed).unwrap().modified().unwrap(),
        source_mtime,
        "the test must actually defeat the size+mtime rule it is documenting"
    );

    let (size_out, _, size_code) = run(&[
        "verify-transfer",
        "--source",
        &source.to_string_lossy(),
        "--target",
        &target.to_string_lossy(),
        "--verify",
        "size",
    ]);
    assert_eq!(
        size_code, 0,
        "size+mtime cannot see this change - that limitation is the point of this test: {size_out}"
    );

    let (hash_out, _, hash_code) = run(&[
        "verify-transfer",
        "--source",
        &source.to_string_lossy(),
        "--target",
        &target.to_string_lossy(),
        "--verify",
        "hash",
    ]);
    assert_eq!(hash_code, 9, "hashing must catch it: {hash_out}");
    assert!(hash_out.contains("[to copy] keep.bin"), "output: {hash_out}");
}

#[test]
fn auditing_writes_nothing_to_either_tree() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    build_source(&source);

    let (_, stderr, code) = run(&[
        "copy",
        &source.to_string_lossy(),
        &target.to_string_lossy(),
    ]);
    assert_eq!(code, 0, "setup copy failed: {stderr}");
    // Differences of every kind, so the audit has plenty it could have "fixed".
    fs::remove_file(target.join("small.bin")).unwrap();
    fs::write(target.join("stray.bin"), vec![9u8; 64]).unwrap();

    let before_source = snapshot(&source);
    let before_target = snapshot(&target);
    let (_, _, code) = run(&[
        "verify-transfer",
        "--source",
        &source.to_string_lossy(),
        "--target",
        &target.to_string_lossy(),
    ]);
    assert_eq!(code, 9);
    assert_eq!(before_source, snapshot(&source), "the source was touched");
    assert_eq!(before_target, snapshot(&target), "the target was touched");
}

#[test]
fn the_json_report_carries_the_same_verdict() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    build_source(&source);

    let (_, stderr, code) = run(&[
        "copy",
        &source.to_string_lossy(),
        &target.to_string_lossy(),
    ]);
    assert_eq!(code, 0, "setup copy failed: {stderr}");
    fs::write(target.join("stray.bin"), vec![9u8; 64]).unwrap();

    let (stdout, _, code) = run(&[
        "verify-transfer",
        "--source",
        &source.to_string_lossy(),
        "--target",
        &target.to_string_lossy(),
        "--json",
    ]);
    assert_eq!(code, 9);
    assert!(stdout.contains("\"clean\": false"), "output: {stdout}");
    assert!(stdout.contains("\"extraFiles\": 1"), "output: {stdout}");
    assert!(stdout.contains("\"stray.bin\""), "output: {stdout}");
}

#[test]
fn an_unknown_verify_mode_is_a_usage_error_and_nothing_else() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    build_source(&source);

    let (_, stderr, code) = run(&[
        "verify-transfer",
        "--source",
        &source.to_string_lossy(),
        "--target",
        &target.to_string_lossy(),
        "--verify",
        "vibes",
    ]);
    assert_eq!(code, 64, "stderr: {stderr}");
    assert!(stderr.contains("unknown --verify"), "stderr: {stderr}");
}

#[test]
fn the_library_answer_matches_the_command() {
    // The command is a thin wrapper; this pins the library half directly, including the shared rule
    // that a sync's own bookkeeping is not data.
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    build_source(&source);
    fs::create_dir_all(&target).unwrap();

    let audit = tallow::stdlib::transfer::audit_transfers(
        &source,
        &target,
        tallow_copy_engine::SkipPolicy::SizeMtime,
        "size",
        50,
    )
    .expect("audit");

    assert_eq!(audit.differing_files, 3, "an empty target is all to-copy");
    assert_eq!(audit.extra_files, 0);
    assert!(!audit.is_clean());
    assert_eq!(audit.differences(), 3);
    assert!(audit.to_human().contains("nothing was written"));

    // A sync database in the target is not the user's data and must not be reported as a difference.
    fs::write(target.join(".tallow-sync.db"), b"").unwrap();
    fs::write(target.join(".tallow-sync.db-wal"), b"").unwrap();
    let audit = tallow::stdlib::transfer::audit_transfers(
        &source,
        &target,
        tallow_copy_engine::SkipPolicy::SizeMtime,
        "size",
        50,
    )
    .expect("audit");
    assert_eq!(
        audit.extra_files, 0,
        "bookkeeping files must not count as extras: {:?}",
        audit.extra
    );
}
