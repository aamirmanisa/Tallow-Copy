#!/usr/bin/env python3
"""Self-test for the department taxonomy coverage gate.

Guards the bug that made the gate report a permanent 100% pass: a percent value
reaching `compute()`, which works in fractions, so the loop never breaks.

    python3 tools/test_dept_coverage.py
"""
from __future__ import annotations

import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from dept_coverage import compute  # noqa: E402


def test_fraction_floor_breaks_the_loop() -> None:
    """A fraction floor must exclude rare names, not admit everything."""
    rows = [("BIG", 60), ("MID", 30), ("SMALL", 10), ("RARE", 1), ("RARER", 1)]
    total = sum(c for _, c in rows)
    r = compute(rows, 0.95)
    assert r["slots_covered"] < total, (
        f"floor never tripped: covered {r['slots_covered']} of {total} "
        f"(min_stores={r['min_stores']})"
    )
    assert r["names_excluded"] > 0, "nothing was frozen as Other"


def test_percent_floor_reproduces_the_bug() -> None:
    """Passing 95 instead of 0.95 must be visibly wrong, not silently clean.

    This documents the failure mode rather than asserting it is fine: if this
    ever stops producing 100% coverage, the unit confusion has changed and the
    guard in main() may no longer be needed.
    """
    rows = [("BIG", 60), ("MID", 30), ("SMALL", 10), ("RARE", 1)]
    total = sum(c for _, c in rows)
    r = compute(rows, 95.0)
    assert r["slots_covered"] == total, (
        "expected the percent-vs-fraction mix-up to admit every row"
    )


def test_cli_converts_percent() -> None:
    """End-to-end: the CLI at 95% must not report 100% coverage."""
    out = subprocess.run(
        [sys.executable, str(HERE / "dept_coverage.py"), "--json"],
        capture_output=True, text=True, timeout=120,
    )
    assert out.returncode == 0, f"gate failed: {out.stderr}"
    import json
    r = json.loads(out.stdout)
    assert r["coverage_pct"] <= 100.0
    assert r["names_excluded"] > 0, (
        f"gate froze nothing — reporting {r['coverage_pct']}% with "
        f"{r['names_covered']} names admitted. Unit bug is back."
    )
    assert r["min_stores"] > 0, "min_stores unset: floor never triggered"


def test_floor_out_of_range_rejected() -> None:
    out = subprocess.run(
        [sys.executable, str(HERE / "dept_coverage.py"), "--floor", "500"],
        capture_output=True, text=True, timeout=120,
    )
    assert out.returncode == 2, f"out-of-range floor accepted (exit {out.returncode})"


def main() -> int:
    tests = [v for k, v in sorted(globals().items()) if k.startswith("test_")]
    failed = 0
    for t in tests:
        try:
            t()
            print(f"PASS  {t.__name__}")
        except AssertionError as e:
            failed += 1
            print(f"FAIL  {t.__name__}: {e}")
    print(f"\n{len(tests) - failed}/{len(tests)} passed")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
