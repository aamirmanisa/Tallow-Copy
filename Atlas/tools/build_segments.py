"""Aggregate counters by business type and by ZIP3 territory.

Both cuts have complete coverage on the dashboard payload (2,481/2,481 counters carry
a biz value and a ZIP), so neither needs an "unknown" bucket to look complete. The
label normalisation is deliberate: the feed carries 'Retailer - Convenience Store' and
'Convenience Store' with inconsistent spacing ('Retailer  - Smoke Shop' has two spaces),
so labels are collapsed on whitespace or the same trade splits into two rows.

Sales only. Gross profit is withheld for the same reason as everywhere else in Atlas:
the per-store GP field does not survive reconciliation.

Usage: python3 build_segments.py [--json out.json]
"""
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

DASH = Path("/opt/txstore/data/dashboard.json")
YTD = 8  # index of the ytd sales value in each store's v[] array


def _ytd(s):
    v = s.get("v") or []
    try:
        return float(v[YTD] or 0) if len(v) >= 9 else 0.0
    except (TypeError, ValueError):
        return 0.0


def _norm_label(x):
    """Collapse whitespace and drop a leading 'Retailer - ' prefix.

    The feed labels the same trade both ways: 'Retailer - Convenience Store' (2,170
    counters) and 'Convenience Store' (132). Left alone, one trade splits into two rows
    and the smaller one reads as a distinct category at 5% of the fleet.
    Whitespace runs are collapsed too ('Retailer  - Smoke Shop' has two spaces).
    """
    s = re.sub(r"\s+", " ", (x or "").strip())
    return re.sub(r"^Retailer\s*-\s*", "", s, flags=re.I)


def _cut(stores, keyfn):
    agg = defaultdict(lambda: {"n": 0, "s": 0.0, "open": 0, "cited": 0})
    for s in stores:
        k = keyfn(s)
        if not k:
            continue
        a = agg[k]
        a["n"] += 1
        a["s"] += _ytd(s)
        if not s.get("closed"):
            a["open"] += 1
        if _ytd(s) > 0:
            a["cited"] += 1
    return agg


def _rows(agg, total, limit=None):
    items = sorted(agg.items(), key=lambda kv: -kv[1]["s"])
    if limit:
        items = items[:limit]
    return [{
        "label": k,
        "counters": a["n"],
        "open_flagged": a["open"],
        "sales": round(a["s"], 2),
        "share_pct": round(a["s"] / total * 100, 2) if total else 0.0,
        "avg_sales": round(a["s"] / a["cited"], 2) if a["cited"] else 0.0,
        "reporting": a["cited"],
    } for k, a in items]


def build():
    d = json.load(open(DASH))
    stores = d.get("stores") or []
    meta = d.get("meta") or {}
    total = sum(_ytd(s) for s in stores)

    biz = _cut(stores, lambda s: _norm_label(s.get("biz")) or "Unspecified")
    zip3 = _cut(stores, lambda s: (s.get("zip") or "")[:3] or "")

    return {
        "anchor": meta.get("anchor_max"),
        "generated_at": meta.get("generated_at"),
        "counters": len(stores),
        "total_sales": round(total, 2),
        "business_types": _rows(biz, total),
        "territories": _rows(zip3, total),
        "zip5_count": len({s.get("zip") for s in stores if s.get("zip")}),
        "city_count": len({_norm_label(s.get("city")).upper() for s in stores if s.get("city")}),
    }


def main():
    out = build()
    print(f"anchor {out['anchor']}  counters {out['counters']}  total ${out['total_sales']:,.2f}")
    print(f"\nbusiness types ({len(out['business_types'])}):")
    for r in out["business_types"]:
        print(f"  {r['label'][:34]:36} {r['counters']:>5} counters  ${r['sales']:>14,.0f}  {r['share_pct']:>5.1f}%")
    print(f"\nterritories: {len(out['territories'])} zip3 regions, top 5:")
    for r in out["territories"][:5]:
        print(f"  {r['label']:6} {r['counters']:>5} counters  ${r['sales']:>14,.0f}  {r['share_pct']:>5.1f}%")
    for i, a in enumerate(sys.argv):
        if a == "--json":
            Path(sys.argv[i + 1]).write_text(json.dumps(out, indent=1))
            print(f"\nwrote {sys.argv[i + 1]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
