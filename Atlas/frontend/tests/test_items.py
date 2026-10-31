#!/usr/bin/env python3
"""Items on the locked chrome: flatten/rank, table cap, gap card, live HTTP.

Run: python3 tests/test_items.py
Exit 0 = every gate passed. A gate that cannot run is a FAIL, never "clean".

The fixture carries a 3-row /api/items.json stub, so these gates never need the
1.7 MB live payload. One gate that DOES use the live payload runs only when
/tmp/items.json exists (written by the port card's probe); otherwise it is
skipped-by-name and reported as UNKNOWN, never counted as a pass.
"""
from __future__ import annotations

import io
import json
import os
import re
import sys
import threading
import tokenize
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
FRONTEND = os.path.dirname(HERE)
sys.path.insert(0, FRONTEND)
sys.path.insert(0, HERE)

import app  # noqa: E402
import chrome  # noqa: E402
import fixture  # noqa: E402

PLACEHOLDER = re.compile(r"[{]{2}[A-Z0-9_]+[}]{2}")

fails, passes, unknown = [], [], []


def gate(name, ok, detail=""):
    (passes if ok else fails).append(name)
    print(f"{'PASS' if ok else 'FAIL'}  {name}" + (f"  — {detail}" if detail and not ok else ""))


def skip(name, why):
    unknown.append(name)
    print(f"UNKNOWN  {name}  — {why}")


def render(payload, f=None):
    built = app.items_built(payload) if payload is not None else dict(app.ITEMS_GAP)
    body = chrome.render_body("pages/items.html", built=built, f=f, prefix="")
    return chrome.render_locked(title="Atlas — items", description="d",
                                active="items", body=body, f=f, prefix="")


def rows_of(doc):
    return doc.split("<tbody>")[1].split("</tbody>")[0].count("<tr>")


# ── 1. flatten + rank rule (contracts.md §3) ────────────────────────────────
flat = app.items_flatten(fixture.ITEMS)
names = [r["name"] for r in flat]
gate("flatten ranks by revenue desc", flat and names[0] == "BAR ONLY ITEM", names[:3])
gate("flatten keeps only items[] names (per_store-only name dropped)",
     "Off Ranking" not in names, str(names))
gate("counters is the per-store ROW count, not unique keys",
     next(r for r in flat if r["name"] == "Sample Item")["stores"] == 2)
# Recomputed from per_store pct_change, never items[].delta_pct (+41.5 in fixture).
sample = next(r for r in flat if r["name"] == "Sample Item")
gate("change recomputed from pct_change, not items[].delta_pct",
     abs(sample["change"] - 1.3513) < 0.01 and abs(sample["change"] - 41.5) > 1,
     str(sample["change"]))
gate("pct_change null -> change None (blank, not 0.0)",
     next(r for r in flat if r["name"] == "Fixture Item")["change"] is None)
gate("revenue is the summed per-store revenue",
     abs(sample["revenue"] - 250.0) < 1e-6)

# Grouping is EXACT: MARLBORO GOLD KS BOX and MARL GOLD KING BOX rank separately.
case_pl = {"meta": {"stores_with_items": 1, "stores_total": 1, "items": 3},
           "items": [{"name": "MARLBORO GOLD KS BOX", "revenue": 10.0},
                     {"name": "Marl GOLD KING BOX", "revenue": 5.0},
                     {"name": "Wrong Sum", "revenue": 999.0}],
           "per_store": {"1:1": [
               {"name": "MARLBORO GOLD KS BOX", "revenue": 10.0, "units": 1, "pct_change": None},
               {"name": "Marl GOLD KING BOX", "revenue": 5.0, "units": 1, "pct_change": None},
               {"name": "Wrong Sum", "revenue": 100.0, "units": 1, "pct_change": None}]}}
cp = app.items_flatten(case_pl)
gate("names are grouped case-sensitively (no case-fold)",
     [r["name"] for r in cp] == ["MARLBORO GOLD KS BOX", "Marl GOLD KING BOX"],
     str([r["name"] for r in cp]))
gate("revenue disagreeing with items[].revenue by >$1 is dropped",
     "Wrong Sum" not in [r["name"] for r in cp])

# Cap: 250 ranked names with agreeing per_store rows must yield exactly 200.
big_items = [{"name": f"item {i:03d}", "revenue": float(1000 - i)} for i in range(250)]
big_pl = {"meta": {"stores_with_items": 1, "stores_total": 1, "items": 250},
          "items": big_items,
          "per_store": {"1:1": [{"name": it["name"], "revenue": it["revenue"],
                                 "units": 1, "pct_change": None} for it in big_items]}}
big = app.items_flatten(big_pl)
gate("flatten caps at 200 rows", len(big) == 200, str(len(big)))
gate("cap keeps the highest revenue", big[0]["name"] == "item 000" and big[-1]["name"] == "item 199")

# ── 2. items_built: KPIs come from meta, denominator is the items publisher's ─
b = app.items_built(fixture.ITEMS)
gate("KPI items ranked", b["RANKED"] == "3", b["RANKED"])
gate("KPI counters covered", b["COVERED"] == "2", b["COVERED"])
gate("KPI coverage is % of counters, not of the catalogue",
     b["COVERAGE"] == "66.7%" and b["STORES_TOTAL"] == "3", f"{b['COVERAGE']} / {b['STORES_TOTAL']}")
gate("coverage denominator ignores any dashboard mapped count",
     app.items_built(dict(fixture.ITEMS), f={"mapped": 2481})["COVERAGE"] == "66.7%")
gate("html-escapes an item name from JSON", "&lt;script&gt;x" in app.items_built(
    {"meta": {"stores_with_items": 1, "stores_total": 1},
     "items": [{"name": "<script>x", "revenue": 5.0}],
     "per_store": {"1:1": [{"name": "<script>x", "revenue": 5.0, "pct_change": None}]}})["ROWS"])

# ── 3. the template: ≤200 rows, no placeholders, no app.css, ACT_ITEMS ──────
doc = render(fixture.ITEMS)
gate("rendered page has zero {{PLACEHOLDERS}}", not PLACEHOLDER.findall(doc),
     repr(PLACEHOLDER.findall(doc)[:5]))
gate("rendered page carries locked.css", "/assets/locked.css" in doc)
gate("rendered page ships no /assets/app.css", "/assets/app.css" not in doc)
gate("rendered page has no class=strip", 'class="strip' not in doc)
gate("rendered page marks the items rail active",
     re.search(r'<a href="/items" class="active" aria-current="page">', doc) is not None)
gate("exactly one active rail item", doc.count('aria-current="page"') == 1,
     str(doc.count('aria-current="page"')))
gate("voice: 'This is not a SKU catalogue'", "This is not a SKU catalogue" in doc)
gate("table has 3 fixture rows", rows_of(doc) == 3, str(rows_of(doc)))
gate("table header carries Item/Revenue/Units/Change/Counters",
     all(h in doc for h in (">Item<", ">Revenue<", ">Units<", ">Change<", ">Counters<")))
gate("no inline <style>/<script> block", "<style" not in doc and
     not re.search(r"<script(?![^>]*(src=|type=\"application/json\"))", doc))
big_doc = render(big_pl)
gate("rendered table is ≤200 rows on a 250-name payload", rows_of(big_doc) <= 200,
     str(rows_of(big_doc)))
gate("fixture names appear only because they came from JSON",
     "2543 - super loteria" not in doc and "super loteria" not in render(None) and
     "super loteria" not in open(os.path.join(FRONTEND, "app.py"), encoding="utf-8").read())

# ── 4. gap card: a failed items fetch is one labelled gap, 200, no invented SKUs ─
saved_facts = app.facts
gap_doc = render(None)
gate("gap page returns the locked chrome", 'class="sidebar"' in gap_doc and "/assets/locked.css" in gap_doc)
gate("gap page has zero {{PLACEHOLDERS}}", not PLACEHOLDER.findall(gap_doc))
gate("gap page publishes no item rows", 'class="num">1</td>' not in gap_doc and
     "Sample Item" not in gap_doc)
gate("gap page labels the gap", "items register is unreachable" in gap_doc)
gate("gap page invents no SKU names", "super loteria" not in gap_doc and "Marlboro" not in gap_doc)

# ── 5. over real HTTP against the stub upstream ─────────────────────────────
class Stub(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        if self.path.startswith("/api/items.json"):
            body = json.dumps(fixture.ITEMS).encode()
        else:
            body = json.dumps({"meta": fixture.META, "stores": fixture.STORES}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


stub = ThreadingHTTPServer(("127.0.0.1", 0), Stub)
threading.Thread(target=stub.serve_forever, daemon=True).start()
saved_upstream = app.UPSTREAM
app.UPSTREAM = f"http://127.0.0.1:{stub.server_address[1]}"
app._cache.clear()

srv = ThreadingHTTPServer(("127.0.0.1", 0), app.Handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()
base = f"http://127.0.0.1:{srv.server_address[1]}"


def get(path):
    try:
        with urllib.request.urlopen(base + path, timeout=10) as r:
            return r.status, r.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", "replace")


code, html_doc = get("/items")
gate("GET /items == 200", code == 200, f"code={code}")
gate("GET /items has zero {{PLACEHOLDERS}}", not PLACEHOLDER.findall(html_doc))
gate("GET /items carries locked.css, no app.css",
     "/assets/locked.css" in html_doc and "/assets/app.css" not in html_doc)
gate("GET /items marks the items rail active",
     re.search(r'<a href="/items" class="active" aria-current="page">', html_doc) is not None)
gate("GET /items shows the fixture leader", "BAR ONLY ITEM" in html_doc)
gate("GET /items prints coverage 66.7% of counters", "66.7%" in html_doc)
# One fetch, not one per row: the TTL cache holds exactly one items entry.
gate("GET /items fetched the payload once (cache has /api/items.json)",
     "/api/items.json" in app._cache)

srv.shutdown()
stub.shutdown()
app.UPSTREAM = saved_upstream
app._cache.clear()

# ── 6. items down over HTTP: 200 + the gap card, never a 5xx or invented rows ─
app.UPSTREAM = "http://127.0.0.1:1"  # nothing listens here
srv2 = ThreadingHTTPServer(("127.0.0.1", 0), app.Handler)
threading.Thread(target=srv2.serve_forever, daemon=True).start()
base2 = f"http://127.0.0.1:{srv2.server_address[1]}"
try:
    with urllib.request.urlopen(base2 + "/items", timeout=10) as r:
        gcode, gdoc = r.status, r.read().decode("utf-8", "replace")
except urllib.error.HTTPError as e:
    gcode, gdoc = e.code, e.read().decode("utf-8", "replace")
gate("items unreachable still returns HTTP 200", gcode == 200, f"code={gcode}")
gate("items unreachable renders exactly one labelled-gap card",
     gdoc.count("<table>") == 1 and "items register is unreachable" in gdoc)
gate("items unreachable publishes no item rows", "Sample Item" not in gdoc and
     'class="num">1</td>' not in gdoc)
srv2.shutdown()
app._cache.clear()
app.UPSTREAM = saved_upstream

# ── 7. source gates: no new CSS, no /api/coverage, single app.py route ──────
src = open(os.path.join(FRONTEND, "app.py"), encoding="utf-8").read()
_tok = []
for _t in tokenize.generate_tokens(io.StringIO(src).readline):
    if _t.type in (tokenize.COMMENT, tokenize.STRING):
        continue
    _tok.append(_t.string)
_code = " ".join(_tok)
gate("app.py calls /api/items.json exactly once from items_page",
     src.count('upstream_json("/api/items.json")') == 1,
     str(src.count('upstream_json("/api/items.json")')))
gate("items_page never calls /api/coverage", "/api/coverage" not in _code)
gate("router has exactly one /items branch", src.count('elif path == "/items"') == 1)
gate("no new stylesheet was added for items",
     not os.path.exists(os.path.join(FRONTEND, "assets", "items.css")))
tpl = open(os.path.join(FRONTEND, "templates", "pages", "items.html"), encoding="utf-8").read()
gate("items template adds no inline style attribute", "style=" not in tpl)
gate("items template adds no new <style> block", "<style" not in tpl)

# ── 8. live payload parity (skipped, not passed, when the probe file is absent) ─
live_path = "/tmp/items.json"
if os.path.exists(live_path) and os.path.getsize(live_path) > 1_000_000:
    live = json.load(open(live_path, encoding="utf-8"))
    lf = app.items_flatten(live)
    gate("live payload: 200 rows", len(lf) == 200, str(len(lf)))
    gate("live payload: leading row matches contracts.md (+0.9% on 2743 - super loteria)",
         lf[0]["name"] == "2743 - super loteria" and abs(lf[0]["change"] - 0.9) < 0.05,
         f"{lf[0]['name']} {lf[0]['change']}")
    gate("live payload: rows 2-4 recomputed change match the live page",
         [round(r["change"], 1) for r in lf[1:4]] == [126.1, -4.1, -11.3],
         str([round(r["change"], 1) for r in lf[1:4]]))
    gate("live payload: Marlboro Special Select shows 50 counters, not 27",
         next(r for r in lf if r["name"] == "Marlboro Special Select")["stores"] == 50)
    gate("live payload: exactly 8 rows have blank change",
         sum(1 for r in lf if r["change"] is None) == 8)
else:
    skip("live payload parity (200 rows / +0.9, +126.1, −4.1, −11.3 / 50 counters)",
         f"{live_path} absent or too small — not measured this run")

print(f"\n{len(passes)} pass, {len(fails)} fail, {len(unknown)} unknown")
if fails:
    for f in fails:
        print(f"  FAILED: {f}")
    sys.exit(1)
sys.exit(0)
