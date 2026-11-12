#!/usr/bin/env python3
"""Subset the Atlas map glyph PBFs to the ranges the label set can actually request.

WHY THIS EXISTS
    Each Noto Sans variant ships 64 Unicode ranges (0-16383). MEASURED on the live
    map: only 0-255 is ever fetched for the Texas label set, yet the client paid
    233 KB across three fonts on every visit. The other 63 ranges per font are
    dead weight.

WHAT IT DOES
    For each fontstack directory, drop every range file that no label can request
    and keep only the kept set. It does NOT re-encode the PBFs: trimming the byte
    ranges inside a PBF risks corrupting the glyph table for no benefit, and the
    win here is network requests plus disk, not the size of one 76 KB file.

WHAT IT DOES NOT DO
    It does not touch the source tree. It writes a NEW tree next to it and prints
    the comparison, so the operator can diff sizes before switching anything over.
    The original is never modified.

USAGE
    subset_glyphs.py <src-glyphs-dir> <dst-glyphs-dir> [--keep 0-255,256-511]

Exit codes: 0 ok, 1 bad input, 2 nothing to do.
"""
from __future__ import annotations

import argparse
import os
import shutil
import sys

DEFAULT_KEEP = ["0-255"]


def parse_keep(spec: str) -> list[str]:
    out = []
    for part in spec.split(","):
        part = part.strip()
        if not part:
            continue
        if "-" not in part:
            raise ValueError(f"range must look like 0-255, got {part!r}")
        lo, hi = part.split("-", 1)
        int(lo), int(hi)  # validate
        out.append(f"{int(lo)}-{int(hi)}")
    if not out:
        raise ValueError("no ranges given")
    return out


def human(n: float) -> str:
    v = float(n)
    for unit in ("B", "KB", "MB", "GB"):
        if v < 1024 or unit == "GB":
            return f"{v:.0f}{unit}" if unit == "B" else f"{v:.1f}{unit}"
        v /= 1024.0
    return f"{v:.1f}GB"


def tree_size(root: str) -> tuple[int, int]:
    total = 0
    count = 0
    for dirpath, _dirnames, filenames in os.walk(root):
        for fn in filenames:
            try:
                total += os.path.getsize(os.path.join(dirpath, fn))
                count += 1
            except OSError:
                pass
    return total, count


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("src")
    ap.add_argument("dst")
    ap.add_argument("--keep", default=",".join(DEFAULT_KEEP),
                    help=f"comma-separated ranges to keep (default: {','.join(DEFAULT_KEEP)})")
    args = ap.parse_args(argv)

    if not os.path.isdir(args.src):
        print(f"error: source is not a directory: {args.src}", file=sys.stderr)
        return 1

    try:
        keep = set(parse_keep(args.keep))
    except ValueError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    fonts = [d for d in sorted(os.listdir(args.src))
             if os.path.isdir(os.path.join(args.src, d))]
    if not fonts:
        print(f"error: no fontstack directories under {args.src}", file=sys.stderr)
        return 1

    if os.path.exists(args.dst):
        print(f"error: destination already exists: {args.dst}", file=sys.stderr)
        return 1

    os.makedirs(args.dst)
    kept_total = 0
    dropped_total = 0
    missing = []

    print(f"keeping ranges: {', '.join(sorted(keep))}")
    for font in fonts:
        sdir = os.path.join(args.src, font)
        ddir = os.path.join(args.dst, font)
        os.makedirs(ddir, exist_ok=True)

        ranges = [f for f in os.listdir(sdir) if f.endswith(".pbf")]
        kept = 0
        for fn in ranges:
            stem = fn[:-4]
            if stem in keep:
                src_p = os.path.join(sdir, fn)
                dst_p = os.path.join(ddir, fn)
                shutil.copy2(src_p, dst_p)
                kept_total += os.path.getsize(src_p)
                kept += 1
            else:
                try:
                    dropped_total += os.path.getsize(os.path.join(sdir, fn))
                except OSError:
                    pass

        for want in keep:
            if not os.path.exists(os.path.join(sdir, want + ".pbf")):
                missing.append(f"{font}/{want}.pbf")

        print(f"  {font:24s} kept {kept:2d}/{len(ranges):2d} ranges")

    if missing:
        print("\nWARNING: these expected range files are absent in the source:", file=sys.stderr)
        for m in missing:
            print(f"  {m}", file=sys.stderr)

    src_bytes, src_count = tree_size(args.src)
    dst_bytes, dst_count = tree_size(args.dst)
    print(f"\nsource      {src_count:5d} files {human(src_bytes):>9s}")
    print(f"subset      {dst_count:5d} files {human(dst_bytes):>9s}")
    if src_bytes:
        print(f"reduction   {100.0 * (1 - dst_bytes / src_bytes):.1f}% of files on disk")

    if dst_bytes == 0:
        print("error: subset is empty", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
