//! The CLI half of resume: the engine has had `CopyMode::Resume` (and tests for it) for a while,
//! but nothing on the command line could select it, so an interrupted `tallow copy` had to start
//! over. These check the flag end to end, and that it is refused where it cannot work rather than
//! quietly ignored - which is the failure mode this codebase treats as a bug.

use std::fs;
use std::path::Path;
use std::process::Command;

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

fn dataset(root: &Path) -> Vec<u8> {
    fs::create_dir_all(root).unwrap();
    let content: Vec<u8> = (0..(2 * 1024 * 1024)).map(|index| (index % 251) as u8).collect();
    fs::write(root.join("big.bin"), &content).unwrap();
    fs::write(root.join("small.bin"), vec![3u8; 64]).unwrap();
    content
}

#[test]
fn a_resume_copy_completes_the_tree_from_a_staged_partial() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    let content = dataset(&source);

    // What an interrupted resume run leaves behind: the destination absent and its deterministic
    // partial holding the prefix that was already staged.
    fs::create_dir_all(&target).unwrap();
    let partial = target.join(".big.bin.tallow-partial");
    fs::write(&partial, &content[..1_000_000]).unwrap();

    let (stdout, stderr, code) = run(&[
        "copy",
        "--resume",
        &source.to_string_lossy(),
        &target.to_string_lossy(),
    ]);
    assert_eq!(code, 0, "resume copy failed: {stderr}");
    assert!(
        stderr.is_empty() || !stderr.contains("error:"),
        "stderr: {stderr}"
    );
    assert_eq!(
        fs::read(target.join("big.bin")).unwrap(),
        content,
        "the resumed file must be byte-exact"
    );
    assert_eq!(fs::read(target.join("small.bin")).unwrap(), vec![3u8; 64]);
    assert!(
        !partial.exists(),
        "the partial is consumed by the rename onto the destination"
    );
    // The progress and summary line is written to stderr by this command, so check the combined
    // output rather than assuming a stream.
    let combined = format!("{stdout}{stderr}");
    assert!(combined.contains("Copied:"), "output: {combined}");
}

#[test]
fn resume_is_refused_for_s3_paths_instead_of_being_ignored() {
    // The engine's resume mode continues a file from a sibling ON DISK, so the s3 branch can never
    // honour it. Silently accepting the flag there is exactly what this CLI refuses to do.
    let (_, stderr, code) = run(&[
        "copy",
        "--resume",
        "s3://bucket/key",
        "/tmp/nowhere-tallow-resume-test",
    ]);
    assert_eq!(code, 64, "stderr: {stderr}");
    assert!(stderr.contains("--resume applies to local paths only"), "stderr: {stderr}");
}

#[test]
fn a_plain_copy_is_unaffected_by_the_new_flag() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    let content = dataset(&source);

    let (_, stderr, code) = run(&[
        "copy",
        &source.to_string_lossy(),
        &target.to_string_lossy(),
    ]);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(fs::read(target.join("big.bin")).unwrap(), content);
    let leftovers: Vec<_> = fs::read_dir(&target)
        .unwrap()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| name.contains("tallow-partial") || name.contains("tallow-tmp"))
        .collect();
    assert!(leftovers.is_empty(), "stray siblings: {leftovers:?}");
}
