"""Build the SKU explorer artifact from captured item-movement records.

Source: /opt/txstore/data/items.json — per-store top-mover rows from the public io-df
surface. It is not a SKU catalogue (8,646 names over 1,345 of 2,485 counters, 12 rows
per store), so this artifact exposes it as a movers table and says so.

Field trust, established by reconciliation rather than assumption:
  revenue    reconciled exactly: sum of per-store revenue == top-level revenue
             ($180,215.00 both ways for "2743 - super loteria"). Trusted.
  pct_change round-trips at store level: cur / (1+p/100) reproduces the stated pct.
             Trusted.
  up / down  NOT trusted. 24 of 200 rows have up+down != stores, and the split
             contradicts the sign of delta_pct on 31 of 176 rows ("Dr Pepper 20oz"
             reports +1.5% while 21 stores are up and 69 down). Dropped entirely.

Usage: python3 build_sku.py [--json out.json]
"""
import json
import sys
from collections import defaultdict
from pathlib import Path

SRC = Path("/opt/txstore/data/items.json")


def build():
    d = json.load(open(SRC))
    meta = d.get("meta") or {}
    per_store = d.get("per_store") or {}
    top = d.get("items") or []

    agg = defaultdict(lambda: {"revenue": 0.0, "units": 0.0, "stores": 0, "prior": 0.0})
    for store, rows in per_store.items():
        for r in rows:
            name = (r.get("name") or "").strip()
            if not name:
                continue
            rev = float(r.get("revenue") or 0)
            pct = r.get("pct_change")
            a = agg[name]
            a["revenue"] += rev
            a["units"] += float(r.get("units") or 0)
            a["stores"] += 1
            # Reconstruct the prior-period revenue from the store's own pct so the
            # fleet change is derived, not read off the untrusted top-level field.
            if pct is not None and float(pct) > -100:
                a["prior"] += rev / (1 + float(pct) / 100)

    # Only names the top level also publishes are ranked, so every figure shown has a
    # second source that reconciles to it.
    # Measure the up/down defect rather than hardcoding it, so the page states what the
    # data actually does on the run that built it.
    all_rows = len(top)
    broken = sum(1 for x in top
                 if (x.get("up") or 0) + (x.get("down") or 0) != (x.get("stores") or 0))
    contra = sum(1 for x in top
                 if (x.get("up") or 0) + (x.get("down") or 0) == (x.get("stores") or 0)
                 and x.get("delta_pct") is not None
                 and ((x["delta_pct"] > 0) != ((x.get("up") or 0) > (x.get("down") or 0))))

    by_name = {x.get("name"): x for x in top}
    ranked = []
    for name, a in agg.items():
        if name not in by_name:
            continue
        t = by_name[name]
        if abs(a["revenue"] - float(t.get("revenue") or 0)) > 1.0:
            continue  # disagreeing rows are dropped, not averaged
        change = ((a["revenue"] - a["prior"]) / a["prior"] * 100) if a["prior"] else None
        ranked.append({
            "name": name,
            "revenue": round(a["revenue"], 2),
            "units": round(a["units"], 1),
            "stores": a["stores"],
            "change_pct": round(change, 1) if change is not None else None,
        })
    ranked.sort(key=lambda r: -r["revenue"])

    return {
        "source_stores": meta.get("stores_with_items"),
        "fleet_stores": meta.get("stores_total"),
        "distinct_names": meta.get("items"),
        "rows": ranked[:60],
        "ranked_count": len(ranked),
        "months": meta.get("months") or [],
        "rows_total": all_rows,
        "rows_updown_broken": broken,
        "rows_change_contradicted": contra,
    }


def main():
    out = build()
    print(f"stores with items {out['source_stores']}/{out['fleet_stores']}")
    print(f"distinct names {out['distinct_names']}, reconciled+ranked {out['ranked_count']}")
    print(f"months: {out['months']}")
    print("\ntop movers by revenue:")
    for r in out["rows"][:10]:
        ch = f"{r['change_pct']:+.1f}%" if r["change_pct"] is not None else "—"
        print(f"  {r['name'][:34]:36} ${r['revenue']:>12,.0f} {ch:>9} {r['stores']:>4} stores")
    for i, a in enumerate(sys.argv):
        if a == "--json":
            Path(sys.argv[i + 1]).write_text(json.dumps(out, indent=1))
            print(f"\nwrote {sys.argv[i + 1]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
