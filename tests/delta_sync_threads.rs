//! `delta-sync`'s worker count: the default is now "derive it", and the derivation reads the source
//! tree rather than a fixed number.
//!
//! Why this needs its own test: the old default of eight was measured wrong at both ends of the range
//! (eight threads beat one on a local small-file tree, 868 vs 440 MiB/s, while eight were ~6x slower
//! than one for large files, 581 vs 3556 MiB/s, and ~26% slower over CIFS, 35 vs 47 MB/s). Asserting
//! that the CLI now reports a derived count - and which count - is what keeps a fixed number from
//! creeping back in.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("tallow-delta-threads-{tag}-{}", std::process::id()));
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

fn small_file_tree(root: &Path, count: usize) {
    fs::create_dir_all(root).unwrap();
    for index in 0..count {
        fs::write(root.join(format!("f{index:03}.bin")), vec![1u8; 4096]).unwrap();
    }
}

fn large_file_tree(root: &Path) {
    fs::create_dir_all(root).unwrap();
    for index in 0..2 {
        fs::write(root.join(format!("big{index}.bin")), vec![2u8; 4 * 1024 * 1024]).unwrap();
    }
}

fn derived_threads(output: &str) -> Option<usize> {
    let marker = "threads derived: ";
    let start = output.find(marker)? + marker.len();
    output[start..]
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

fn expected_small_file_threads() -> usize {
    let cores = std::thread::available_parallelism().map(|c| c.get()).unwrap_or(1);
    cores.clamp(1, 4)
}

#[test]
fn the_default_worker_count_is_derived_from_the_tree() {
    let scratch = Scratch::new("default");
    let source = scratch.join("source");
    let target = scratch.join("target");
    small_file_tree(&source, 80);

    let (output, code) = run(&[
        Path::new("delta-sync"),
        source.as_path(),
        target.as_path(),
    ]);
    assert_eq!(code, 0, "output: {output}");
    let derived = derived_threads(&output).unwrap_or_else(|| panic!("no derivation reported: {output}"));
    assert_eq!(
        derived,
        expected_small_file_threads(),
        "a local tree of small files must use the small-file count, not a fixed 8: {output}"
    );
}

#[test]
fn a_tree_without_small_files_keeps_the_path_class_baseline() {
    let scratch = Scratch::new("large");
    let source = scratch.join("source");
    let target = scratch.join("target");
    large_file_tree(&source);

    let (output, code) = run(&[
        Path::new("delta-sync"),
        source.as_path(),
        target.as_path(),
        Path::new("-j"),
        Path::new("0"),
    ]);
    assert_eq!(code, 0, "output: {output}");
    assert_eq!(
        derived_threads(&output),
        Some(1),
        "a local volume of large files must not be handed eight workers: {output}"
    );
}

#[test]
fn an_explicit_thread_count_still_wins() {
    let scratch = Scratch::new("explicit");
    let source = scratch.join("source");
    let target = scratch.join("target");
    small_file_tree(&source, 80);

    let (output, code) = run(&[
        Path::new("delta-sync"),
        source.as_path(),
        target.as_path(),
        Path::new("-j"),
        Path::new("3"),
    ]);
    assert_eq!(code, 0, "output: {output}");
    assert!(
        derived_threads(&output).is_none(),
        "an explicit count must not be second-guessed: {output}"
    );
    assert!(output.contains("3 threads") || output.contains("3 worker"), "output: {output}");
}
