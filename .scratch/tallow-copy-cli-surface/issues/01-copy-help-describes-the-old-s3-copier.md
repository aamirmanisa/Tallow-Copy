Status: needs-triage

# `tallow copy --help` describes the old S3 copier, and the copy flags are not where users look

## Repro

```bash
target/release/tallow copy --help
target/release/tallow copy <some-tree> <some-new-dir>
```

## Observed

`--help` prints:

```
Fast file copy - supports s3://bucket/key URLs for cloud storage

Usage: tallow copy [OPTIONS] <SRC> <DST>
Options: -q, --quiet | -v, --verbose | --no-color | --parser-mode | --throughput-threads
```

That is the old object-store copier's text. The command actually copies **directories** through the
copy engine - running it on a tree prints `Directory detected - planning through the copy engine`.

The flags a user reaches for are not on `copy`:

- `--verify <mode>` belongs to `verify-transfer`
- `-j/--threads` belongs to `delta-sync` (default 0 = derive from path class and tree shape)
- `copy` itself exposes only `--resume`

Nothing in `--help` says so, and nothing states where Tallow Copy ends and the wider
TallowTransfer toolkit begins (`relay`, `speed-test`, `two-way-sync`, `watch`).

## Expected

`--help` describes what the command does today; either accept `--verify`/`-j` on `copy` or point at
the commands that own them; state the toolkit boundary somewhere user-visible.

## Why this matters more than a doc nit

An agent reading `src/main.rs` mis-mapped these flags twice while benchmarking. If reading the source
misleads, `--help` certainly will.
