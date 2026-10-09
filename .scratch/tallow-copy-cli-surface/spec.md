# Tallow Copy: CLI surface and verification ergonomics

Scope: the `tallow` CLI's Tallow Copy surface, as observed while benchmarking it against rsync.

Findings below were produced from a release build of this tree (8m11s `cargo build --release --bin
tallow`), on a btrfs workstation, with each claim reproduced by hand. Nothing here changes engine
behaviour; the first is a documentation/design question, the rest are defects.

Related: `docs/benchmarks/results-2026-10-09-linux-btrfs.md` (the measurements that surfaced them),
and the published mirror of that record at https://aamirmanisa.github.io/tallow-copy/
