//! Regression coverage for the sync safety guards (findings F1–F7 of the 2026-10 deep-dive
//! test protocol).
//!
//! Every guard here exists because an unsupervised run used to do something destructive or
//! report success for a failed transfer. They are exercised through the CLI binary, because
//! that is the surface the automation actually calls — the exit code IS the contract.
//!
//! Exit codes under test: `IO_ERROR = 5`, `USAGE_ERROR = 64`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const IO_ERROR: i32 = 5;
const USAGE_ERROR: i32 = 64;

/// Unique scratch directory, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let mut p = std::env::temp_dir();
        p.push(format!("tallow-guard-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).expect("create scratch dir");
        Scratch(p)
    }

    fn path(&self) -> &Path {
        &self.0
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

fn tallow(args: &[&Path]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_tallow"))
        .args(args)
        .output()
        .expect("run tallow")
}

fn tallow_str(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_tallow"))
        .args(args)
        .output()
        .expect("run tallow")
}

fn code(out: &std::process::Output) -> i32 {
    out.status.code().unwrap_or(-1)
}

fn combined(out: &std::process::Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn write(path: &Path, contents: &[u8]) {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).expect("create parent");
    }
    fs::write(path, contents).expect("write fixture");
}

fn make_tree(root: &Path, n: usize) {
    fs::create_dir_all(root).expect("create source tree");
    for i in 0..n {
        write(&root.join(format!("f{i}.bin")), &vec![b'x'; 256]);
    }
}

fn count_files(root: &Path) -> usize {
    fs::read_dir(root)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| e.path().is_file())
                .count()
        })
        .unwrap_or(0)
}

// ── F2/F4: a source that cannot be read is an error, never an empty tree ─────

#[test]
fn missing_source_is_an_error_not_an_empty_tree() {
    let s = Scratch::new("missing-src");
    let out = tallow(&[
        Path::new("delta-sync"),
        &s.join("does-not-exist"),
        &s.join("dst"),
    ]);
    assert_eq!(
        code(&out),
        IO_ERROR,
        "a missing source must not exit 0; got {} output={}",
        code(&out),
        combined(&out)
    );
    assert!(
        combined(&out).contains("does not exist"),
        "the error should name the missing source: {}",
        combined(&out)
    );
    // and it must not have created a destination out of nothing
    assert!(!s.join("dst").exists(), "no destination should be created");
}

#[test]
fn mirror_refuses_missing_source_and_leaves_destination_intact() {
    let s = Scratch::new("mirror-missing");
    let dst = s.join("dst");
    make_tree(&dst, 5);
    let out = tallow(&[
        Path::new("delta-sync"),
        &s.join("nope"),
        &dst,
        Path::new("--mirror"),
    ]);
    assert_ne!(code(&out), 0, "must refuse, not report success");
    assert_eq!(
        count_files(&dst),
        5,
        "a missing source must never erase the destination"
    );
}

// ── F3: an empty source must not erase a populated mirror ───────────────────

#[test]
fn mirror_refuses_empty_source_over_occupied_destination() {
    let s = Scratch::new("mirror-empty");
    let src = s.join("src");
    let dst = s.join("dst");
    fs::create_dir_all(&src).expect("empty source");
    make_tree(&dst, 5);

    let out = tallow(&[Path::new("delta-sync"), &src, &dst, Path::new("--mirror")]);
    assert_eq!(
        code(&out),
        USAGE_ERROR,
        "an empty-source mirror over data must be refused: {}",
        combined(&out)
    );
    assert_eq!(count_files(&dst), 5, "destination must be untouched");
    assert!(
        combined(&out).contains("allow-empty-source"),
        "the refusal must name the opt-in flag: {}",
        combined(&out)
    );
}

#[test]
fn mirror_proceeds_when_the_operator_opts_in_to_an_empty_source() {
    let s = Scratch::new("mirror-empty-optin");
    let src = s.join("src");
    let dst = s.join("dst");
    fs::create_dir_all(&src).expect("empty source");
    make_tree(&dst, 3);

    let out = tallow(&[
        Path::new("delta-sync"),
        &src,
        &dst,
        Path::new("--mirror"),
        Path::new("--allow-empty-source"),
    ]);
    assert_eq!(
        code(&out),
        0,
        "the explicit opt-in must proceed: {}",
        combined(&out)
    );
    assert_eq!(count_files(&dst), 0, "opt-in mirror is allowed to empty it");
}

// ── F1: a partial transfer must not report success ──────────────────────────

#[cfg(unix)]
#[test]
fn unreadable_source_file_makes_the_run_exit_nonzero() {
    use std::os::unix::fs::PermissionsExt;

    let s = Scratch::new("unreadable");
    let src = s.join("src");
    let dst = s.join("dst");
    make_tree(&src, 3);
    let locked = src.join("locked.bin");
    write(&locked, b"secret");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("chmod 000");

    // probe readability BEFORE restoring: the original ordering restored first, so the probe
    // always succeeded and this test silently skipped its assertion every run.
    let unreadable = fs::read(&locked).is_err();

    let out = tallow(&[Path::new("delta-sync"), &src, &dst]);

    // restore so a failure still leaves a removable fixture
    let _ = fs::set_permissions(&locked, fs::Permissions::from_mode(0o644));

    // a user with CAP_DAC_OVERRIDE (root) can read anything; say so rather than pass falsely
    if !unreadable {
        eprintln!("SKIPPED: this user can read mode-000 files, so the trigger is unavailable");
        return;
    }
    assert_eq!(
        code(&out),
        IO_ERROR,
        "a file that could not be transferred must not yield exit 0: {}",
        combined(&out)
    );
}

// ── F5: the resume journal records intent, not presence ─────────────────────

#[test]
fn resume_journal_does_not_skip_a_file_the_destination_lacks() {
    let s = Scratch::new("journal-absent");
    let src = s.join("src");
    let dst = s.join("dst");
    make_tree(&src, 5);

    // a journal that claims everything is done, while the destination is empty
    let mut journal = String::new();
    for i in 0..5 {
        let name = format!("f{i}.bin");
        let md = fs::metadata(src.join(&name)).expect("stat fixture");
        let mtime = md
            .modified()
            .expect("mtime")
            .duration_since(std::time::UNIX_EPOCH)
            .expect("epoch")
            .as_nanos();
        journal.push_str(&format!("{name}\t{}\t{mtime}\n", md.len()));
    }
    let jpath = s.join("job.journal");
    write(&jpath, journal.as_bytes());

    let out = tallow(&[
        Path::new("delta-sync"),
        &src,
        &dst,
        Path::new("--resume-journal"),
        &jpath,
    ]);
    assert_eq!(code(&out), 0, "run should succeed: {}", combined(&out));
    assert_eq!(
        count_files(&dst),
        5,
        "journalled-but-absent files must still be copied"
    );
}

#[test]
fn resume_journal_still_skips_files_that_are_actually_present() {
    let s = Scratch::new("journal-present");
    let src = s.join("src");
    let dst = s.join("dst");
    make_tree(&src, 4);
    let jpath = s.join("job.journal");

    // populate the destination first
    let first = tallow(&[
        Path::new("delta-sync"),
        &src,
        &dst,
        Path::new("--resume-journal"),
        &jpath,
    ]);
    assert_eq!(code(&first), 0, "seed run: {}", combined(&first));
    assert_eq!(count_files(&dst), 4);

    // a journal claiming all four are done, with the destination genuinely holding them
    let mut journal = String::new();
    for i in 0..4 {
        let name = format!("f{i}.bin");
        let md = fs::metadata(src.join(&name)).expect("stat fixture");
        let mtime = md
            .modified()
            .expect("mtime")
            .duration_since(std::time::UNIX_EPOCH)
            .expect("epoch")
            .as_nanos();
        journal.push_str(&format!("{name}\t{}\t{mtime}\n", md.len()));
    }
    write(&jpath, journal.as_bytes());

    let out = tallow(&[
        Path::new("delta-sync"),
        &src,
        &dst,
        Path::new("--resume-journal"),
        &jpath,
    ]);
    let text = combined(&out);
    assert_eq!(code(&out), 0, "resume run: {text}");
    assert!(
        text.contains("already completed"),
        "a genuine resume should report the skipped count: {text}"
    );
}

// ── F6: never write through a symlinked directory inside the destination ────

#[cfg(unix)]
#[test]
fn symlinked_destination_directory_is_refused() {
    let s = Scratch::new("symlink-dest");
    let src = s.join("src");
    let dst = s.join("dst");
    let outside = s.join("OUTSIDE");
    fs::create_dir_all(src.join("sub")).expect("src/sub");
    fs::create_dir_all(&dst).expect("dst");
    fs::create_dir_all(&outside).expect("outside");
    write(&src.join("sub/evil.bin"), b"must not escape");
    std::os::unix::fs::symlink(&outside, dst.join("sub")).expect("symlink");

    let out = tallow(&[Path::new("delta-sync"), &src, &dst]);
    assert_ne!(code(&out), 0, "writing through a symlink must be refused");
    assert!(
        !outside.join("evil.bin").exists(),
        "nothing may be written outside the destination tree"
    );
}

// ── F7: --report must not clobber a foreign file ────────────────────────────

#[test]
fn report_refuses_to_overwrite_a_file_that_is_not_a_report() {
    let s = Scratch::new("report-clobber");
    let src = s.join("src");
    make_tree(&src, 3);
    let important = s.join("important.txt");
    write(&important, b"this file matters");

    let out = tallow(&[
        Path::new("delta-sync"),
        &src,
        &s.join("dst"),
        Path::new("--report"),
        &important,
    ]);
    assert_eq!(
        code(&out),
        USAGE_ERROR,
        "must refuse to clobber: {}",
        combined(&out)
    );
    assert_eq!(
        fs::read(&important).expect("read back"),
        b"this file matters",
        "the existing file must be untouched"
    );
}

#[test]
fn report_can_be_regenerated_over_an_existing_report() {
    let s = Scratch::new("report-regen");
    let src = s.join("src");
    make_tree(&src, 3);
    let report = s.join("nightly.json");

    let first = tallow(&[
        Path::new("delta-sync"),
        &src,
        &s.join("dst1"),
        Path::new("--report"),
        &report,
    ]);
    assert_eq!(code(&first), 0, "first report: {}", combined(&first));

    let second = tallow(&[
        Path::new("delta-sync"),
        &src,
        &s.join("dst2"),
        Path::new("--report"),
        &report,
    ]);
    assert_eq!(
        code(&second),
        0,
        "regenerating our own report must stay allowed: {}",
        combined(&second)
    );
    let body = fs::read_to_string(&report).expect("read report");
    assert!(
        body.contains("tallow.transfer.report.v1"),
        "the report should carry its schema marker"
    );
}

// ── mirror + resume journal must cooperate, not fight ───────────────────────
// Flagged during the campaign as never tested, and it is the combination the nightly job's
// MIRROR_DELETES=yes setting makes load-bearing: a resumed run must still perform deletions
// without mistaking already-synced files for work it has yet to do.

#[test]
fn mirror_and_resume_journal_cooperate() {
    let s = Scratch::new("mirror-journal");
    let src = s.join("src");
    let dst = s.join("dst");
    make_tree(&src, 5);
    let jpath = s.join("job.journal");

    // seed: a mirror run establishes the destination and clears its journal
    let first = tallow(&[
        Path::new("delta-sync"),
        &src,
        &dst,
        Path::new("--mirror"),
        Path::new("--resume-journal"),
        &jpath,
    ]);
    assert_eq!(code(&first), 0, "seed mirror: {}", combined(&first));
    assert_eq!(count_files(&dst), 5, "seed should place all five");

    // a stale file appears in the destination; mirroring must remove it
    write(&dst.join("stale.bin"), b"should be deleted");
    assert_eq!(count_files(&dst), 6);

    let second = tallow(&[
        Path::new("delta-sync"),
        &src,
        &dst,
        Path::new("--mirror"),
        Path::new("--resume-journal"),
        &jpath,
    ]);
    assert_eq!(code(&second), 0, "mirror run: {}", combined(&second));
    assert!(
        !dst.join("stale.bin").exists(),
        "a mirror run must still delete: {}",
        combined(&second)
    );
    for i in 0..5 {
        assert!(
            dst.join(format!("f{i}.bin")).exists(),
            "f{i}.bin must survive a resumed mirror run"
        );
    }
}

// ── the happy path must stay boring ─────────────────────────────────────────

#[test]
fn ordinary_sync_still_succeeds_and_verifies() {
    let s = Scratch::new("happy");
    let src = s.join("src");
    let dst = s.join("dst");
    make_tree(&src, 20);

    let out = tallow(&[Path::new("delta-sync"), &src, &dst, Path::new("--verify")]);
    assert_eq!(code(&out), 0, "plain sync: {}", combined(&out));
    assert_eq!(count_files(&dst), 20, "every file should land");

    // content must match byte for byte
    for i in 0..20 {
        let name = format!("f{i}.bin");
        assert_eq!(
            fs::read(src.join(&name)).expect("src"),
            fs::read(dst.join(&name)).expect("dst"),
            "{name} differs"
        );
    }

    // a second run is a no-op
    let again = tallow(&[Path::new("delta-sync"), &src, &dst]);
    assert_eq!(code(&again), 0, "re-run: {}", combined(&again));
    assert!(
        combined(&again).contains("Files copied:  0"),
        "a warm re-run should copy nothing: {}",
        combined(&again)
    );
}

#[test]
fn allow_dest_refuses_outside_its_prefix() {
    let s = Scratch::new("allow-dest");
    let src = s.join("src");
    make_tree(&src, 2);
    let allowed = s.join("allowed");
    let outside = s.join("outside");
    fs::create_dir_all(&allowed).expect("allowed");
    fs::create_dir_all(&outside).expect("outside");

    let ok = tallow(&[
        Path::new("delta-sync"),
        &src,
        &allowed.join("dst"),
        Path::new("--allow-dest"),
        &allowed,
    ]);
    assert_eq!(code(&ok), 0, "permitted target: {}", combined(&ok));

    let bad = tallow(&[
        Path::new("delta-sync"),
        &src,
        &outside.join("dst"),
        Path::new("--allow-dest"),
        &allowed,
    ]);
    assert_eq!(
        code(&bad),
        USAGE_ERROR,
        "target outside the prefix must be refused: {}",
        combined(&bad)
    );
}

// keep `tallow_str` referenced so the helper is available for future guard tests
#[test]
fn cli_help_lists_the_governance_flags() {
    let out = tallow_str(&["delta-sync", "--help"]);
    let text = combined(&out);
    for flag in [
        "--allow-empty-source",
        "--resume-journal",
        "--report",
        "--max-rate-mbps",
        "--allow-dest",
    ] {
        assert!(text.contains(flag), "help should document {flag}");
    }
}

// ── The sync's own state file must never travel as content ──────────────────

#[test]
fn the_sync_state_database_is_not_copied_to_the_peer() {
    let scratch = Scratch::new("sync-state-db");
    let source = scratch.join("source");
    let target = scratch.join("target");
    make_tree(&source, 2);
    // The two-way sync's state database, living in the source tree.
    write(&source.join(".tallow-sync.db"), b"");
    fs::create_dir_all(&target).expect("create target");

    let out = tallow(&[
        Path::new("delta-sync"),
        source.as_path(),
        target.as_path(),
    ]);
    assert_eq!(code(&out), 0, "{}", combined(&out));

    assert!(
        target.join("f0.bin").is_file(),
        "the content files must still be copied: {}",
        combined(&out)
    );
    assert!(
        !target.join(".tallow-sync.db").exists(),
        "the sync's own state database must not be shipped to the peer: {}",
        combined(&out)
    );
}

// ── An unimplemented flag must refuse, not silently do nothing ──────────────

#[test]
fn the_vss_flag_is_refused_rather_than_ignored() {
    let scratch = Scratch::new("vss-flag");
    let source = scratch.join("source");
    let target = scratch.join("target");
    make_tree(&source, 1);
    fs::create_dir_all(&target).expect("create target");

    let out = tallow_str(&[
        "delta-sync",
        source.to_str().unwrap(),
        target.to_str().unwrap(),
        "--vss",
    ]);
    assert_eq!(code(&out), USAGE_ERROR, "{}", combined(&out));
    assert!(
        combined(&out).contains("--vss is not implemented"),
        "the refusal must say why: {}",
        combined(&out)
    );
    assert!(
        !target.join("f0.bin").exists(),
        "a refused flag must leave the target untouched: {}",
        combined(&out)
    );
}

#[test]
fn a_symlinked_directory_inside_the_destination_cannot_delete_outside_it() {
    // The catastrophe this pins: mirror walks the destination looking for entries to delete. If that
    // walk followed a symlinked directory, an orphaned link inside the target would turn into
    // deletions somewhere else on the disk entirely. The walk uses lstat on purpose - this test is
    // what stops a future refactor to a following `fs::metadata()` from going unnoticed.
    let scratch = Scratch::new("mirror-symlink-escape");
    let source = scratch.join("source");
    let destination = scratch.join("destination");
    let outside = scratch.join("outside");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&destination).unwrap();
    fs::create_dir_all(&outside).unwrap();
    write(&source.join("keep.txt"), b"keep");
    write(&destination.join("keep.txt"), b"keep");
    write(&outside.join("precious.txt"), b"not yours to delete");
    std::os::unix::fs::symlink(&outside, destination.join("escape")).unwrap();

    let out = tallow(&[
        Path::new("delta-sync"),
        source.as_path(),
        destination.as_path(),
        Path::new("--mirror"),
    ]);
    assert_eq!(code(&out), 0, "{}", combined(&out));

    assert!(
        outside.join("precious.txt").exists(),
        "mirror followed a symlinked directory out of the destination and deleted outside it"
    );
    assert!(
        !destination.join("escape").exists(),
        "the orphaned link is a destination entry with no source counterpart, so it is deleted"
    );
    assert!(source.join("keep.txt").exists(), "the source is never touched");
}

#[test]
fn an_orphaned_symlink_to_a_file_is_removed_as_a_link() {
    // Deleting the link must not delete its target - the other half of the same safety property.
    let scratch = Scratch::new("mirror-orphan-link");
    let source = scratch.join("source");
    let destination = scratch.join("destination");
    let outside = scratch.join("outside");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&destination).unwrap();
    fs::create_dir_all(&outside).unwrap();
    write(&source.join("keep.txt"), b"keep");
    write(&destination.join("keep.txt"), b"keep");
    write(&outside.join("target.txt"), b"survive me");
    std::os::unix::fs::symlink(outside.join("target.txt"), destination.join("link.txt")).unwrap();

    let out = tallow(&[
        Path::new("delta-sync"),
        source.as_path(),
        destination.as_path(),
        Path::new("--mirror"),
    ]);
    assert_eq!(code(&out), 0, "{}", combined(&out));
    assert!(!destination.join("link.txt").exists(), "the orphaned link should be deleted");
    assert!(
        outside.join("target.txt").exists(),
        "removing a link must never remove what it points at"
    );
}

#[test]
fn mirror_deletes_only_inside_the_destination() {
    let scratch = Scratch::new("mirror-containment");
    let source = scratch.join("source");
    let destination = scratch.join("destination");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&destination).unwrap();
    write(&source.join("keep.txt"), b"keep");
    write(&destination.join("keep.txt"), b"keep");
    write(&destination.join("stale.txt"), b"gone");
    let sibling = scratch.join("outside.txt");
    write(&sibling, b"a file next to the destination");

    let out = tallow(&[
        Path::new("delta-sync"),
        source.as_path(),
        destination.as_path(),
        Path::new("--mirror"),
    ]);
    assert_eq!(code(&out), 0, "{}", combined(&out));
    assert!(!destination.join("stale.txt").exists(), "an orphan inside the target is deleted");
    assert!(sibling.exists(), "nothing outside the destination may be deleted");
    assert!(source.join("keep.txt").exists(), "the source is never touched");
}
