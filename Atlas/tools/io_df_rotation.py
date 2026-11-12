#!/usr/bin/env python3
"""Probe every io-df endpoint the policy allows, and rotate to the next when one fails.

Policy source of truth: Atlas/config/modisoft-endpoints.yaml (`allow`). Anything under
`deny` is never called from here, however tempting — the rationale is recorded there.

Rotation is per *need*, not per endpoint: endpoints are not interchangeable, but several
needs have more than one provider. The ladder for each need is tried in order and the
first that answers wins, with the winner recorded so the caller never has to guess which
source a number came from.

Usage:
  python3 io_df_rotation.py --probe [--stores 3]
  python3 io_df_rotation.py --need period_totals --cc 848120 --sid 159
"""
import argparse
import json
import sys
import time
import urllib.error
import urllib.request

BASE = "https://io-df-api-prod.modisoft.com"
UA = "atlas-probe/1.0"

# The five endpoints currently permitted by config/modisoft-endpoints.yaml.
ALLOWED = {
    "sales-by-week": "/sales-by-week?num_weeks=43&refresh=off",
    "sales-by-department": "/sales-by-department?group_by=department&refresh=off",
    "inventory-product-performance": "/inventory/{cc}/product-performance",
    "fuel-summary": "/fuel/summary",
    "fuel-hourly-demand": "/fuel/hourly-demand",
}

# Need -> ordered providers. First one that answers wins.
ROTATION = {
    "period_totals": ["sales-by-week", "sales-by-department"],
    "department_mix": ["sales-by-department", "sales-by-week"],
    "sku": ["inventory-product-performance"],
    "fuel": ["fuel-summary", "fuel-hourly-demand"],
}

TEST_STORES = [("848120", "159"), ("161736", "86"), ("315580", "85")]


def call(slug, cc, sid, extra=""):
    path = ALLOWED[slug]
    q = f"client_code={cc}&store_id={sid}"
    if "{cc}" in path:
        path = path.replace("{cc}", cc)
    url = f"{BASE}{path}{'&' if '?' in path else '?'}{q}{extra}"
    t0 = time.time()
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    try:
        with urllib.request.urlopen(req, timeout=25) as r:
            body = r.read()
            ms = int((time.time() - t0) * 1000)
            return {"slug": slug, "status": r.status, "ms": ms, "bytes": len(body),
                    "ok": True, "note": body[:70].decode("utf-8", "replace")}
    except urllib.error.HTTPError as e:
        body = e.read()[:120].decode("utf-8", "replace")
        return {"slug": slug, "status": e.code, "ms": int((time.time() - t0) * 1000),
                "bytes": len(body), "ok": False, "note": body}
    except Exception as e:
        return {"slug": slug, "status": 0, "ms": int((time.time() - t0) * 1000),
                "bytes": 0, "ok": False, "note": repr(e)[:100]}


def probe(stores=3):
    print(f"probing {len(ALLOWED)} allowed endpoints x {stores} stores\n")
    rows = {}
    for slug in ALLOWED:
        rows[slug] = [call(slug, cc, sid) for cc, sid in TEST_STORES[:stores]]
        r = rows[slug]
        ok = sum(1 for x in r if x["ok"])
        print(f"{slug:30} ok={ok}/{len(r)}  " +
              "  ".join(f"{x['status']}/{x['ms']}ms" for x in r))
        for x in r:
            if not x["ok"]:
                print(f"    {x['note'][:110]}")
    return rows


def rotate(need, cc, sid, extra=""):
    """Try each provider for this need in order; return the first that answers."""
    tried = []
    for slug in ROTATION[need]:
        r = call(slug, cc, sid, extra)
        tried.append({"slug": slug, "status": r["status"]})
        if r["ok"]:
            print(f"{need}: {slug} answered ({r['status']}, {r['ms']}ms, {r['bytes']}B)")
            return slug, r
        print(f"{need}: {slug} failed ({r['status']}) — trying next")
    print(f"{need}: no provider answered; tried {tried}")
    return None, None


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--probe", action="store_true")
    ap.add_argument("--stores", type=int, default=3)
    ap.add_argument("--need")
    ap.add_argument("--cc", default="848120")
    ap.add_argument("--sid", default="159")
    a = ap.parse_args()
    if a.probe:
        rows = probe(max(1, min(a.stores, len(TEST_STORES))))
        alive = [s for s in rows if any(x["ok"] for x in rows[s])]
        print("\nalive:", alive or "none")
        sys.exit(0 if alive else 1)
    if a.need:
        if a.need not in ROTATION:
            sys.exit(f"unknown need {a.need}; known: {sorted(ROTATION)}")
        slug, _ = rotate(a.need, a.cc, a.sid)
        sys.exit(0 if slug else 1)
    ap.print_help()
