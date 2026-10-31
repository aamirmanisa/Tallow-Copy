#!/usr/bin/env python3
"""Locked chrome: shell extract, render_locked contract, homepage parity.

Run: python3 tests/test_chrome.py
Exit 0 = every gate passed. A gate that cannot run is a FAIL, never "clean".
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
FRONTEND = os.path.dirname(HERE)
sys.path.insert(0, FRONTEND)

import chrome  # noqa: E402
import dashboard  # noqa: E402

PORT = "/tmp/atlas-port"
PLACEHOLDER = re.compile(r"[{]{2}[A-Z0-9_]+[}]{2}")

# Minimal register shaped like /api/dashboard.json (fixture payload).
STORES = [
    {"key": "848120:159", "cc": "848120", "sid": "159", "name": "Alba Pit Stop", "city": "ALBA",
     "biz": "Retailer - Convenience Store", "zip": "75410", "closed": False, "anchor": "2026-10-22",
     "v": [3842.46, 3799.57, 3647.50, 3520.71, 30294.34, 29850.95, 129018.97, 126981.72,
           1284824.84, 1268774.54]},
    {"key": "161736:86", "cc": "161736", "sid": "86", "name": "Santa Fe Grocery", "city": "ALVIN",
     "biz": "Retailer - Grocery Store", "zip": "77511", "closed": False, "anchor": "2026-10-25",
     "v": [4100.0, 900.0, 4000.0, 880.0, 31000.0, 7000.0, 140000.0, 30000.0, 573355.68, 98000.0]},
    # closed=True but HAS a reading: the city roll-up must still count it.
    {"key": "900001:1", "cc": "900001", "sid": "1", "name": "Closed Mart", "city": "ALVIN",
     "biz": "Convenience Store", "zip": "77511", "closed": True, "anchor": "2026-10-20",
     "v": [10, 20, 30, 40, 50, 60, 70, 80, 900000.0, 100.0]},
]
TOTALS = {
    "live": {"sales": 7942.46, "gp": 4699.57, "n": 2},
    "yesterday": {"sales": 7647.50, "gp": 4400.71, "n": 2},
    "last_week": {"sales": 61294.34, "gp": 36850.95, "n": 2},
    "last_month": {"sales": 269018.97, "gp": 156981.72, "n": 2},
    "ytd": {"sales": 2800000.0, "gp": 1364774.54, "n": 3},
}
FACTS = {"stores": STORES, "totals": TOTALS, "anchor": "2026-10-25", "mapped": 3}

fails, passes = [], []


def gate(name, ok, detail=""):
    (passes if ok else fails).append(name)
    print(f"{'PASS' if ok else 'FAIL'}  {name}" + (f"  — {detail}" if detail and not ok else ""))


def md5(path):
    with open(path, "rb") as fh:
        return hashlib.md5(fh.read()).hexdigest()


def asset(name):
    with open(os.path.join(FRONTEND, "assets", name), encoding="utf-8") as fh:
        return fh.read()


def home_doc():
    built = dashboard.build({"stores": FACTS["stores"], "totals": FACTS["totals"],
                             "period": "month", "mapped": FACTS["mapped"],
                             "anchor": FACTS["anchor"]})
    # dashboard.py owns the numbers; the shell owns PREFIX/ANCHOR/YEAR. The body is
    # filled with the union so no placeholder survives into the document.
    body = chrome.render_body("dashboard.html", built=built, f=FACTS, prefix="")
    return chrome.render_locked(title="Atlas — Texas, on the record", description="d",
                                active="overview", body=body, f=FACTS, prefix="",
                                extra=built)


# 1 — locked.css is a byte copy
src_css = os.path.join(PORT, "locked.css")
if os.path.exists(src_css):
    gate("locked.css is byte-identical to /tmp/atlas-port/locked.css",
         md5(os.path.join(FRONTEND, "assets/locked.css")) == md5(src_css),
         "md5 mismatch")
else:
    gate("locked.css source present", False, f"{src_css} missing — cannot verify")

# 2 — shell owns no homepage markup
shell = chrome.read("shell.html")
for token in ('id="analytics"', 'id="revChart"', 'id="chartTabs"', 'Every counter',
              'id="liveFeed"', 'class="hero"'):
    gate(f"shell.html has no {token}", token not in shell)

dash_tpl = chrome.read("dashboard.html")
for token in ('id="analytics"', 'id="revChart"', 'id="chartTabs"', 'Every counter',
              'id="liveFeed"'):
    gate(f"dashboard.html carries {token}", token in dash_tpl)

# 3 — clicker body: sidebar + body, no leftover placeholders
clicker = chrome.render_locked(title="T", description="D", active="stores",
                               body='<p id="x">x</p>', f=FACTS, prefix="")
gate("clicker render has the sidebar", 'class="sidebar"' in clicker)
gate("clicker render has the inner body", '<p id="x">x</p>' in clicker)
left = PLACEHOLDER.findall(clicker)
gate("clicker render has zero {{PLACEHOLDERS}}", not left, repr(left[:5]))
gate("clicker render uses locked.css", "/assets/locked.css" in clicker)
gate("clicker render loads locked.js", "/assets/locked.js" in clicker)
gate("clicker render ships empty feed/chart JSON",
     '{"feed": [], "chart": []}' in clicker)

# nav active state
gate("active=stores marks only Stores",
     clicker.count('class="active" aria-current="page"') == 1
     and f'href="/stores" class="active" aria-current="page"' in clicker)
gate("active=overview marks the Overview link",
     chrome.render_locked(title="T", description="D", active="overview", body="",
                          f=FACTS, prefix="").count("aria-current") == 1)

# prefix honoured
pre = chrome.render_locked(title="T", description="D", active="about", body="",
                           f=FACTS, prefix="/atlas")
gate("PREFIX is applied to nav and assets",
     'href="/atlas/about"' in pre and '/atlas/assets/locked.css' in pre)

# 4 — home-shaped render
doc = home_doc()
for token in ("Every counter", 'id="revChart"', 'id="atlas-data"', "/assets/locked.js",
              'class="sidebar"', 'id="analytics"'):
    gate(f"home render carries {token}", token in doc)
gate("home render has no cream class=\"strip\"", 'class="strip"' not in doc)
left = PLACEHOLDER.findall(doc)
gate("home render has zero {{PLACEHOLDERS}}", not left, repr(left[:5]))
m = re.search(r'<script type="application/json" id="atlas-data">(.*?)</script>', doc, re.S)
payload_ok = False
if m:
    try:
        payload = json.loads(m.group(1))
        payload_ok = (len(payload.get("chart") or []) == 5
                      and len(payload.get("feed") or []) == 3)
    except Exception:
        payload_ok = False
gate("home #atlas-data parses to real feed+chart JSON", payload_ok)
gate("home has no inline JS (CSP script-src 'self')",
     not re.search(r"<script(?![^>]*(src=|type=\"application/json\"))", doc))

# 5 — locked.js null-guards
js = asset("locked.js")
gate("locked.js null-checks chartTabs before addEventListener",
     "var chartTabs = document.getElementById('chartTabs');" in js
     and "if(hasChart && chartTabs){" in js
     and "document.getElementById('chartTabs').addEventListener" not in js)
gate("locked.js null-checks topRanges", "var topRanges = document.getElementById('topRanges');" in js)
gate("locked.js keeps the #atlas-data JSON reader", "getElementById('atlas-data')" in js)
gate("locked.js guards the svg hover listener", "if(hasChart && hoverDot){" in js)

# 6 — closed cities are not dropped from the roll-up
built = dashboard.build({"stores": STORES, "totals": TOTALS, "anchor": "2026-10-25",
                         "mapped": 3})
gate("closed counters still counted in city roll-up", "Alvin" in built["CITY_LIST"])
gate("chart series covers all five periods",
     len(json.loads(built["CHART_SERIES"])) == 5)

# 7 — inner pages (/about, /search) on the same chrome
F = {"stores": STORES, "mapped": 3, "anchor": "2026-10-25"}
G = dashboard.glance({"stores": STORES, "mapped": 3})

about = chrome.render_locked(
    title="Atlas — about", description="method", active="about",
    body=chrome.render_body("pages/about.html", built=G, f=F, prefix=""),
    f=F, prefix="")
for token in ("locked.css", 'class="sidebar"', "What is never done here",
              "The counter register", "Corrections"):
    gate(f"about carries {token}", token in about)
gate("about has no class=\"strip\"", 'class="strip"' not in about)
gate("about has no /assets/app.css", "/assets/app.css" not in about)
gate("about active rail is 'about'", 'aria-current="page"' in about)
gate("about glance figures come from facts(), not literals",
     f"<b>{G['MAPPED']}</b>" in about and "<b>2,481</b>" not in about
     and "<b>2481</b>" not in about)
gate("about has zero {{PLACEHOLDERS}}", not PLACEHOLDER.findall(about),
     repr(PLACEHOLDER.findall(about)[:5]))
gate("about has no inline JS",
     not re.search(r"<script(?![^>]*(src=|type=\"application/json\"))", about))
gate("about links a correction route", 'href="/contact"' in about)


def search_doc(q, results):
    rows = "".join(
        f'<tr><td><a href="/store/{r["key"].replace(":", "_")}">{r["name"]}</a></td></tr>'
        for r in results)
    parts = []
    if q:
        parts.append(f'<section class="section"><div class="eyebrow">{len(results)} results</div></section>')
        if not rows:
            rows = '<tr><td colspan="3">No counter matches that.</td></tr>'
        parts.append(f'<section class="bento"><div class="card"><table><tbody>{rows}</tbody></table></div></section>')
    body = chrome.render_body("pages/search.html",
                              built={"Q": q, "RESULTS": "".join(parts)}, f=None, prefix="")
    return chrome.render_locked(title="Atlas — search", description="search",
                                active="", body=body, f=None, prefix="")


empty = search_doc("", [])
gate("empty-q search still renders the form", 'name="q"' in empty and 'action="/search"' in empty)
gate("empty-q search has no results table",
     "<table>" not in empty and 'href="/store/' not in empty)
gate("search carries locked.css and sidebar", "locked.css" in empty and 'class="sidebar"' in empty)
gate("search has no class=\"strip\" or /assets/app.css",
     'class="strip"' not in empty and "/assets/app.css" not in empty)
hit = search_doc("alvin", [{"key": "161736:86", "name": "Santa Fe Grocery"}])
gate("search hit links /store/ with underscore key", "/store/161736_86" in hit)
gate("search has zero {{PLACEHOLDERS}}", not PLACEHOLDER.findall(hit + empty),
     repr(PLACEHOLDER.findall(hit + empty)[:5]))
gate("search has no inline JS",
     not re.search(r"<script(?![^>]*(src=|type=\"application/json\"))", hit + empty))

print(f"\n{len(passes)} pass, {len(fails)} fail")
if fails:
    for f in fails:
        print(f"  FAILED: {f}")
    sys.exit(1)
sys.exit(0)
