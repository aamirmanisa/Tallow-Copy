Status: ready-for-agent

# `verify-transfer --verify hash` is ~7x slower than `rsync -rc` on a many-small-file tree

## Repro

20,000 files x 20 KiB (391 MB), warm cache, same filesystem, median of three:

```bash
rsync -rc --dry-run src/ dst/
tallow verify-transfer --source src --target dst --verify hash
```

## Observed

| Command | Median |
| --- | --- |
| `rsync -rc --dry-run` | 0.305 s |
| `tallow verify-transfer --verify hash` | 2.256 s |

rsync is ~7.4x faster - while using the **slower** hash (MD5 against BLAKE3). That points at per-file
overhead rather than the algorithm. `verify-transfer` exposes no thread flag, while `delta-sync`
does (`-j`), and `-j 4` measurably helps the copy path (485 vs 414 MB/s on a clone-free 2 GiB copy).

## Expected

Parallelise the per-file hash pass, or explain where the time goes.

## Note

The copy paths are fine: clone-free, the engine is 1.76x rsync single-threaded and 2.06x at `-j 4`.
This is the one head-to-head row it loses.

## Comments

**Partially addressed 2026-10-09** (commit 774300f). `audit_trees` pinned `job.threads = 1`,
so the hash pass ran serially; it now derives the count through
`recommended_threads_for_tree_path`, the same derivation a copy uses.

Same 20,000-file pair, median of three: **2.256 s -> 1.456 s (-35%)**.

Still open. `rsync -rc --dry-run` measures 0.381 s on the same pair, so the gap is ~3.8x
(down from ~7.4x). What remains looks like per-file planner overhead rather than the hash:
the audit builds a full plan where rsync runs a tight checksum loop.
