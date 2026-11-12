#!/usr/bin/env python3
"""Atlas — department taxonomy coverage gate.

Pins a frequency floor: map the raw department names that actually matter to the
fleet, and freeze the rest as "Other". A coverage percentage is not accuracy, so
this also emits the exact boundary — the last few names included and the first
few excluded — so the floor can be reviewed rather than trusted.

    python3 dept_coverage.py               # report floor at 95% of store-slots
    python3 dept_coverage.py --floor 97    # different floor
    python3 dept_coverage.py --json        # machine-readable
"""
from __future__ import annotations

import argparse
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from dept_taxonomy import classify  # noqa: E402

SNAPSHOT = pathlib.Path(__file__).resolve().parents[1] / "data" / "snapshot.json"


def load(path: pathlib.Path) -> list[tuple[str, int]]:
    d = json.load(open(path))
    m = d["meta"]
    return list(zip(m["dept_names"], m["dept_counts"]))


def compute(rows: list[tuple[str, int]], floor: float) -> dict:
    total = sum(int(c or 0) for _, c in rows)
    # Rank by store-slot coverage: the names that appear in the most stores first.
    ranked = sorted(rows, key=lambda r: -int(r[1] or 0))
    cum = 0
    covered: list[tuple[str, int, str]] = []
    min_stores = 0
    for name, c in ranked:
        c = int(c or 0)
        # The floor is a minimum STORE COUNT, not a cumulative share: stop before
        # the first name that would take the running total past `floor`. Names at
        # or above `min_stores` are in scope; everything rarer is frozen as Other.
        # (Pre-check semantics matter: this must be evaluated before adding c,
        # otherwise the boundary name is admitted and nothing is ever excluded.)
        if cum and (cum + c) / total > floor:
            min_stores = c
            break
        cum += c
        covered.append((name, c, classify(name)))
    excluded = [(n, int(c or 0), classify(n)) for n, c in ranked[len(covered):]]
    return {
        "total_slots": total,
        "total_names": len(rows),
        "floor": floor,
        "min_stores": min_stores,
        "names_covered": len(covered),
        "slots_covered": cum,
        "coverage_pct": round(cum / total * 100, 2) if total else 0.0,
        "other_slots_in_covered": sum(c for _, c, f in covered if f == "Other"),
        "other_pct_in_covered": round(
            sum(c for _, c, f in covered if f == "Other") / cum * 100, 2
        ) if cum else 0.0,
        "boundary_in": covered[-5:],
        "boundary_out": excluded[:5],
        "names_excluded": len(excluded),
        "slots_excluded": total - cum,
        "families": _families(covered),
    }


def _families(covered: list[tuple[str, int, str]]) -> dict[str, dict[str, int]]:
    agg: dict[str, dict[str, int]] = {}
    for name, c, fam in covered:
        e = agg.setdefault(fam, {"names": 0, "slots": 0})
        e["names"] += 1
        e["slots"] += c
    return dict(sorted(agg.items(), key=lambda kv: -kv[1]["slots"]))


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--floor", type=float, default=95.0)
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--snapshot", type=pathlib.Path, default=SNAPSHOT)
    a = ap.parse_args()
    if not a.snapshot.exists():
        print(f"snapshot not found: {a.snapshot}", file=sys.stderr)
        return 2
    if not 0 < a.floor <= 100:
        print(f"--floor must be a percentage in (0, 100], got {a.floor}", file=sys.stderr)
        return 2

    # The CLI speaks percent (95); compute() works in fractions (0.95). Converting
    # here matters: passing 95.0 through means `cum/total > 95` is never true, the
    # loop never breaks, and the gate silently reports 100% coverage forever.
    r = compute(load(a.snapshot), a.floor / 100)
    if a.json:
        out = {k: v for k, v in r.items() if k not in ("boundary_in", "boundary_out")}
        print(json.dumps(out, indent=2, ensure_ascii=False))
        return 0

    print(f"floor                : {r['floor'] * 100:g}% of store-slots")
    print(f"names mapped         : {r['names_covered']:,} of {r['total_names']:,}")
    print(f"store-slots covered  : {r['slots_covered']:,} of {r['total_slots']:,} "
          f"({r['coverage_pct']}%)")
    print(f"frozen as 'Other'    : {r['names_excluded']:,} names, "
          f"{r['slots_excluded']:,} slots ({r['slots_excluded'] / r['total_slots'] * 100:.2f}%)")
    print(f"'Other' inside scope: {r['other_slots_in_covered']:,} slots "
          f"({r['other_pct_in_covered']}% of covered)")
    print("\n--- floor boundary (review these) ---")
    print("last included:")
    for name, c, fam in r["boundary_in"]:
        print(f"  {c:>4}  {name!r:38} -> {fam}")
    print("first excluded:")
    for name, c, fam in r["boundary_out"]:
        print(f"  {c:>4}  {name!r:38} -> {fam}")
    print("\n--- families within scope ---")
    print(f"{'family':32} {'names':>6} {'slots':>8} {'share':>7}")
    for fam, e in r["families"].items():
        share = e["slots"] / r["slots_covered"] * 100 if r["slots_covered"] else 0
        print(f"{fam:32} {e['names']:>6} {e['slots']:>8,} {share:>6.1f}%")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
