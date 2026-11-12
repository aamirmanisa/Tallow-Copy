"""Fleet department aggregation from captured per-store records.

Reads /opt/txstore/data/metrics/*.json and aggregates department sales across the
fleet for one period.

Three properties are enforced, each because the raw feed violates it:

1. Canonical families. The feed carries "BEER" and "Beer", "Soda" and "SODA" as
   distinct rows; summing raw names understates every family by roughly half.
   Names are passed through dept_taxonomy.classify() first.
2. One anchor. Each store carries its own period anchor and they are spread over
   months, so a naive fleet sum mixes 2023 with 2026. Stores are filtered to a
   single anchor date (the modal one) and the rest are reported, not folded in.
3. No gross profit. Per-store GP from this feed is unusable (measured: cigarettes
   at 98% GP, and a fleet YTD GP% that comes out at -2.5e7%). Sales only.

Usage: python3 dept_fleet.py [period] [--json out.json]
"""
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
try:
    from dept_taxonomy import classify
except Exception:  # taxonomy must not silently become a no-op
    raise SystemExit("dept_taxonomy.py not importable; refusing to aggregate raw names")

METRICS = Path("/opt/txstore/data/metrics")
PERIODS = ("live", "yesterday", "last_week", "last_month", "ytd")


def load(period):
    rows, dropped = [], Counter()
    for f in METRICS.glob("*.json"):
        try:
            d = json.load(open(f))
        except Exception:
            dropped["unreadable"] += 1
            continue
        p = (d.get("periods") or {}).get(period)
        if not p:
            dropped["no such period"] += 1
            continue
        deps = p.get("departments") or []
        if not deps:
            dropped["no departments"] += 1
            continue
        part = sum(float(x.get("sales") or 0) for x in deps)
        total = float(p.get("sales") or 0)
        if total and abs(part - total) > max(1.0, total * 0.02):
            dropped["parts != total"] += 1
            continue
        rows.append((d, p, deps))
    return rows, dropped


def anchor_of(rows):
    c = Counter(p.get("anchor_date") for _, p, _ in rows if p.get("anchor_date"))
    return c.most_common(1)[0][0] if c else None


def main():
    period = sys.argv[1] if len(sys.argv) > 1 and not sys.argv[1].startswith("--") else "ytd"
    if period not in PERIODS:
        print(f"period must be one of {PERIODS}", file=sys.stderr)
        return 2
    rows, dropped = load(period)
    anchor = anchor_of(rows)
    on_anchor = [(d, p, deps) for d, p, deps in rows if p.get("anchor_date") == anchor]
    excluded_anchor = len(rows) - len(on_anchor)

    agg = defaultdict(lambda: {"sales": 0.0, "units": 0.0, "stores": 0, "raw": set()})
    for d, p, deps in on_anchor:
        for x in deps:
            raw = (x.get("department") or "").strip()
            if not raw:
                continue
            fam = classify(raw)
            a = agg[fam]
            a["sales"] += float(x.get("sales") or 0)
            a["units"] += float(x.get("units") or 0)
            a["stores"] += 1
            a["raw"].add(raw)

    total = sum(a["sales"] for a in agg.values())
    ranked = sorted(agg.items(), key=lambda kv: -kv[1]["sales"])
    out = {
        "period": period,
        "anchor": anchor,
        "stores_read": len(on_anchor),
        "stores_excluded_anchor": excluded_anchor,
        "stores_dropped": dict(dropped),
        "families": len(agg),
        "total_sales": round(total, 2),
        "rows": [
            {
                "family": fam,
                "sales": round(a["sales"], 2),
                "share_pct": round(a["sales"] / total * 100, 1) if total else 0.0,
                "stores": a["stores"],
                "raw_names": len(a["raw"]),
                "avg_sales": round(a["sales"] / a["stores"], 2) if a["stores"] else 0.0,
            }
            for fam, a in ranked
        ],
    }
    print(f"period={period} anchor={anchor} stores_read={len(on_anchor)} "
          f"excluded_anchor={excluded_anchor} dropped={dict(dropped)}")
    print(f"families={len(agg)}  total_sales=${total:,.2f}")
    print("\ntop families by sales:")
    for r in out["rows"][:14]:
        print(f"  {r['family'][:24]:26} ${r['sales']:>13,.0f}  {r['share_pct']:>5.1f}%  "
              f"{r['stores']:>4} slots  {r['raw_names']:>3} raw names")
    for i, a in enumerate(sys.argv):
        if a == "--json":
            Path(sys.argv[i + 1]).write_text(json.dumps(out, indent=1))
            print(f"\nwrote {sys.argv[i + 1]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
