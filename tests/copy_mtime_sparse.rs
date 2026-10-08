//! Regression coverage for the shared copy path in `stdlib::transfer`:
//!
//! 1. **mtime preservation** — `std::fs::copy` does not carry mtime across, so a
//!    tallow-written destination always looked "changed" and the size+mtime skip
//!    predicate in `copy` / `delta-sync` could never reach a warm no-op.
//! 2. **sparse preservation** — a sparse source must not be materialised into a
//!    fully-allocated destination.
//!
//! Both are exercised through the public dispatch surface (`transfer.fast_copy`),
//! which is the same path the CLI uses.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tallow::interp::Value;
use tallow::stdlib;

fn fast_copy(src: &std::path::Path, dst: &std::path::Path) {
    stdlib::dispatch(
        "transfer",
        "fast_copy",
        vec![
            Value::String(src.to_string_lossy().to_string()),
            Value::String(dst.to_string_lossy().to_string()),
        ],
    )
    .expect("transfer.fast_copy should route")
    .expect("transfer.fast_copy should succeed");
}

fn mtime_secs(path: &std::path::Path) -> u64 {
    std::fs::metadata(path)
        .expect("stat")
        .modified()
        .expect("mtime")
        .duration_since(UNIX_EPOCH)
        .expect("after epoch")
        .as_secs()
}

#[test]
fn fast_copy_preserves_source_mtime() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src.txt");
    let dst = tmp.path().join("dst.txt");
    std::fs::write(&src, b"mtime must survive the copy").unwrap();

    // Backdate the source to 2020-01-01 so a fresh destination mtime is unambiguous.
    let backdated = UNIX_EPOCH + Duration::from_secs(1_577_836_800);
    std::fs::OpenOptions::new()
        .write(true)
        .open(&src)
        .unwrap()
        .set_modified(backdated)
        .unwrap();

    fast_copy(&src, &dst);

    assert_eq!(
        mtime_secs(&dst),
        mtime_secs(&src),
        "destination mtime must match the source, otherwise the size+mtime skip \
         predicate can never reach a warm no-op"
    );
    assert_eq!(std::fs::read(&dst).unwrap(), b"mtime must survive the copy");
}

#[cfg(unix)]
#[test]
fn fast_copy_preserves_sparse_allocation() {
    use std::io::{Seek, SeekFrom, Write};
    use std::os::unix::fs::MetadataExt as _;

    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("sparse.bin");
    let dst = tmp.path().join("sparse-copy.bin");

    // 8 MiB logical file holding 4 KiB of data at each end.
    const LOGICAL: u64 = 8 * 1024 * 1024;
    {
        let mut f = std::fs::File::create(&src).unwrap();
        f.write_all(&[0xAB; 4096]).unwrap();
        f.seek(SeekFrom::Start(LOGICAL - 4096)).unwrap();
        f.write_all(&[0xCD; 4096]).unwrap();
        f.set_len(LOGICAL).unwrap();
    }

    fast_copy(&src, &dst);

    let meta = std::fs::metadata(&dst).unwrap();
    assert_eq!(meta.len(), LOGICAL, "logical size must be preserved");
    let allocated = meta.blocks().saturating_mul(512);
    println!("sparse copy allocated {allocated} B of {LOGICAL} B logical");
    // Run-granular hole detection: only the two 4 KiB data islands may be allocated.
    assert!(
        allocated <= LOGICAL / 64,
        "destination must stay tightly sparse: {allocated} bytes allocated of {LOGICAL} logical"
    );
    assert_eq!(
        std::fs::read(&src).unwrap(),
        std::fs::read(&dst).unwrap(),
        "sparse copy must be byte-identical"
    );
}

#[test]
fn fast_copy_still_copies_normal_files() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("plain.bin");
    let dst = tmp.path().join("plain-copy.bin");
    let payload: Vec<u8> = (0..64 * 1024u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(&src, &payload).unwrap();

    fast_copy(&src, &dst);

    assert_eq!(std::fs::read(&dst).unwrap(), payload);
    assert_eq!(mtime_secs(&dst), mtime_secs(&src));
}

#[test]
fn block_sync_file_reconstructs_through_streamed_delta() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("new.bin");
    let dst = tmp.path().join("old.bin");

    // 2 MiB deterministic base, with a 4 KiB patch in the middle of the new revision.
    let mut old = vec![0u8; 2 * 1024 * 1024];
    for (i, b) in old.iter_mut().enumerate() {
        *b = (i % 251) as u8;
    }
    std::fs::write(&dst, &old).unwrap();

    let mut new = old.clone();
    for b in new[1_000_000..1_004_096].iter_mut() {
        *b = 0xEE;
    }
    std::fs::write(&src, &new).unwrap();

    let result = stdlib::dispatch(
        "transfer",
        "block_sync_file",
        vec![
            Value::String(src.to_string_lossy().to_string()),
            Value::String(dst.to_string_lossy().to_string()),
        ],
    )
    .expect("block_sync_file should route")
    .expect("block_sync_file should succeed");

    assert_eq!(
        std::fs::read(&dst).unwrap(),
        new,
        "streamed delta apply must reconstruct the source byte-for-byte"
    );

    let Value::Struct { fields, .. } = &result else {
        panic!("expected BlockSyncResult struct");
    };
    let get = |k: &str| {
        fields
            .iter()
            .find(|(name, _)| name == k)
            .map(|(_, v)| v.as_string())
            .unwrap_or_default()
    };
    assert_eq!(get("method"), "block_delta");
    assert!(
        get("bytes_transferred").parse::<u64>().unwrap_or(u64::MAX) < 2 * 1024 * 1024 / 4,
        "delta should be far smaller than the file (was {})",
        get("bytes_transferred")
    );

    // The sibling temp file must not survive the run.
    let leftovers: Vec<_> = std::fs::read_dir(tmp.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.contains("tallow-sync-tmp"))
        .collect();
    assert!(leftovers.is_empty(), "temp files left behind: {leftovers:?}");
}
