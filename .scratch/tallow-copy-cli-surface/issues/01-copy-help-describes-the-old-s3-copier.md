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

## Comments

**Partly retracted 2026-10-09 - the S3 half is not stale.** Re-tested against the built CLI rather
than against the help text alone:

```
$ tallow copy s3://nonexistent-bucket-xyz/key /tmp/s3probe
Downloading s3://nonexistent-bucket-xyz/key -> /tmp/s3probe
error: cloud: AWS_ACCESS_KEY_ID not set - export AWS_ACCESS_KEY_ID=<key>
```

That is live routing, not leftover text: `src/main.rs` carries a `-- S3 URL routing --` block with
`parse_s3_url` and a `src_is_s3`/`dst_is_s3` dispatch, and it guards the interaction properly -
`--resume` on an S3 path is refused as a usage error because the S3 branch never reaches the engine's
partial-sibling path, rather than being accepted and silently ignored.

What survives is smaller, and is the real question: `--parser-mode` and `--throughput-threads` are
compiler-pipeline flags (rayon for the compiler, parse-error policy) that also appear under
`copy --help`, where neither does anything for a file copy. Whether global flags should keep appearing
on every subcommand is a surface decision, so this stays `needs-triage`.

The original wording ("describes the old S3 copier") was my inference from the doc comment, not a
measurement. The measurement contradicts it.
