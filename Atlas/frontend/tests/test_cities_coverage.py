#!/usr/bin/env python3
"""Cities + coverage on the locked chrome.

Run: python3 tests/test_cities_coverage.py
Exit 0 = every gate passed. A gate that cannot run is a FAIL, never "clean".
"""
from __future__ import annotations

import json
import os
import re
import sys
import threading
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
INLINE_JS = re.compile(r"<script(?![^>]*(src=|type=\"application/json\"))")

fails, passes = [], []


def gate(name, ok, detail=""):
    (passes if ok else fails).append(name)
    print(f"{'PASS' if ok else 'FAIL'}  {name}" + (f"  — {detail}" if detail and not ok else ""))


def facts_of(stores, anchor="2026-10-25", totals=None):
    return {
        "meta": {"mapped": len(stores)},
        "stores": stores,
        "mapped": len(stores),
        "cities": len({s.get("city") for s in stores if s.get("city")}),
        "open": sum(1 for s in stores if not s.get("closed")),
        "anchor": anchor,
        "periods": [],
        "totals": totals if totals is not None else fixture.META["totals"],
        "ytd": (totals if totals is not None else fixture.META["totals"])["ytd"]["sales"],
    }


def st(city, ytd, anchor="2026-10-25", closed=False, key=None, vlen=10):
    v = [0] * 10
    if vlen >= 9:
        v[8] = ytd
    key = key or f"{hash(city) % 900000 + 100000}:1"
    return {"key": key, "cc": key.split(":")[0], "sid": "1", "name": f"{city} Mart",
            "city": city, "biz": "Convenience Store", "zip": "77002",
            "closed": closed, "anchor": anchor, "v": v[:vlen]}


def render_cities(f):
    body = chrome.render_body("pages/cities.html", built=app.cities_built(f), f=f, prefix="")
    return chrome.render_locked(title="Atlas — cities", description="d",
                                active="cities", body=body, f=f, prefix="")


def render_coverage(f):
    body = chrome.render_body("pages/coverage.html", built=app.coverage_built(f), f=f, prefix="")
    return chrome.render_locked(title="Atlas — coverage", description="d",
                                active="coverage", body=body, f=f, prefix="")


F = facts_of(fixture.STORES)
cdoc = render_cities(F)
vdoc = render_coverage(F)

# ── 1. chrome on both routes ────────────────────────────────────────────────
for label, doc in (("cities", cdoc), ("coverage", vdoc)):
    gate(f"{label} carries locked.css", "/assets/locked.css" in doc)
    gate(f"{label} has the sidebar", 'class="sidebar"' in doc)
    gate(f"{label} has no class=\"strip\"", 'class="strip"' not in doc)
    gate(f"{label} has no /assets/app.css", "/assets/app.css" not in doc)
    gate(f"{label} has no inline JS", not INLINE_JS.search(doc))
    gate(f"{label} has zero {{{{PLACEHOLDERS}}}}", not PLACEHOLDER.findall(doc),
         repr(PLACEHOLDER.findall(doc)[:5]))
    # The shell owns exactly three: the Fraunces/Bricolage/DM Mono font link,
    # locked.css and atlas-utils.css. A fourth means this page added a CSS file.
    gate(f"{label} loads no external CSS beyond the shell's three", doc.count("stylesheet") == 3,
         f"count={doc.count('stylesheet')}")
    gate(f"{label} adds no CSS file of its own",
         not re.findall(r'rel="stylesheet"[^>]*href="/assets/(?!locked\.css|atlas-utils\.css)', doc))

# ── 2. exactly one active rail item, and it is the right one ───────────────
gate("/cities marks the cities rail", re.search(r'<a href="/cities" class="active" aria-current="page">', cdoc) is not None)
gate("/cities has exactly one active rail item", cdoc.count('aria-current="page"') == 1)
gate("/coverage marks the coverage rail", re.search(r'<a href="/coverage" class="active" aria-current="page">', vdoc) is not None)
gate("/coverage has exactly one active rail item", vdoc.count('aria-current="page"') == 1)

# ── 3. cities: closed included, case collapsed ──────────────────────────────
MIXED = [
    st("HOUSTON", 100.0, key="1:1"),
    st("Houston", 200.0, key="2:1"),
    st("houston", 300.0, key="3:1"),
    st("Dallas", 50.0, key="4:1"),
]
# one store with no reading at all, one with no city
NOREAD = st("Austin", 0.0, key="5:1", vlen=4)
NOCITY = dict(st("", 999.0, key="6:1"), city="")
FM = facts_of(MIXED + [NOREAD, NOCITY], totals={"ytd": {"sales": 650.0, "gp": 1, "n": 4}})
rows = app.city_league(FM)
by_city = {c: (v, n) for c, v, n in rows}
gate("HOUSTON/Houston/houston collapse to one city",
     list(by_city).count("Houston") == 1 and "HOUSTON" not in by_city and "houston" not in by_city,
     repr(list(by_city)))
gate("collapsed Houston sums all three readings (600)",
     by_city.get("Houston", (0, 0))[0] == 600.0, str(by_city.get("Houston")))
gate("collapsed Houston counts 3 counters", by_city.get("Houston", (0, 0))[1] == 3)
gate("city with len(v)<9 is skipped", "Austin" not in by_city, repr(list(by_city)))
gate("store with no city is skipped", "" not in by_city)
gate("cities ranked by YTD desc", [c for c, _v, _n in rows] == ["Houston", "Dallas"],
     repr([c for c, _v, _n in rows]))

# closed stores are included
CLOSED = facts_of(fixture.STORES)
alvin = {c: (v, n) for c, v, n in app.city_league(CLOSED)}["Alvin"]
gate("a closed counter is still aggregated (Alvin = 2 counters)", alvin[1] == 2, str(alvin))
gate("closed counter's v[8] is included (Alvin = 573,355.68)",
     round(alvin[0], 2) == 573355.68, str(alvin))

# sum of city YTD equals sum of included v[8]
allinc = [s for s in CLOSED["stores"] if (s.get("city") or "").strip() and len(s.get("v") or []) >= 9]
want = sum(float((s["v"][8] or 0)) for s in allinc)
got = sum(v for _c, v, _n in app.city_league(CLOSED))
gate("city YTD sum == sum of included v[8]", round(want, 2) == round(got, 2), f"want={want} got={got}")
gate("counters across cities == included store count",
     sum(n for _c, _v, n in app.city_league(CLOSED)) == len(allinc))

# share uses totals.ytd.sales
built = app.cities_built(CLOSED)
gate("share is city_ytd / totals.ytd.sales (Alba 69.1%)", built["TOP_SHARE"] == "69.1%", built["TOP_SHARE"])
gate("YTD total renders as $1,858,181", built["YTD_TOTAL"] == "$1,858,181", built["YTD_TOTAL"])
gate("city count is 2 on the fixture", built["CITY_COUNT"] == "2", built["CITY_COUNT"])
gate("median city YTD is $929,090", built["MEDIAN"] == "$929,090", built["MEDIAN"])

# share with no totals never divides by zero
ZERO = facts_of(fixture.STORES, totals={"ytd": {"sales": 0.0, "gp": 0, "n": 0}})
gate("zero YTD total yields — share, no division error",
     app.cities_built(ZERO)["TOP_SHARE"] == "—", app.cities_built(ZERO)["TOP_SHARE"])

# top-10 bars and table markup
MANY = [st(f"CITY{i:03d}", float(1000 - i), key=f"{200000 + i}:1") for i in range(25)]
MDOC = render_cities(facts_of(MANY))
gate("bars are capped at 10", MDOC.count('class="bar-row"') == 10, str(MDOC.count('class="bar-row"')))
gate("bars use data-w, never an inline width (CSP)",
     "data-w=" in MDOC and "style=" not in MDOC)
gate("bars use the locked ufill-N gradient classes", "bar-fill ufill-0" in MDOC)
trows = re.findall(r"<tr>", cdoc.split("<tbody>")[1].split("</tbody>")[0])
gate("cities table has one row per city", len(trows) == 2, f"rows={len(trows)}")
gate("cities table names both cities", "Alba" in cdoc and "Alvin" in cdoc)

# ── 4. coverage histogram ───────────────────────────────────────────────────
COV = [
    st("A", 1.0, anchor="2026-10-25", key="1:1"),   # same day
    st("A", 1.0, anchor="2026-10-24", key="2:1"),   # 1 day
    st("A", 1.0, anchor="2026-10-23", key="3:1"),   # 2 days
    st("A", 1.0, anchor="2026-10-18", key="4:1"),   # 7 days
    st("A", 1.0, anchor="2026-10-15", key="5:1"),   # 10 days
    st("A", 1.0, anchor="2026-10-05", key="6:1"),   # 20 days
    st("A", 1.0, anchor="2026-09-01", key="7:1"),   # 54 days
    st("A", 1.0, anchor="2026-01-01", key="8:1"),   # 297 days
]
NEVER = dict(st("A", 0.0, key="9:1"), anchor=None)
NOFIELD = dict(st("A", 0.0, key="10:1"))
NOFIELD.pop("anchor")
CF = facts_of(COV + [NEVER, NOFIELD])
bk = {label: n for label, n, _c in app.coverage_buckets(CF)}
gate("bucket: Same day == 1", bk["Same day"] == 1, str(bk))
gate("bucket: 1–2 days behind == 2", bk["1–2 days behind"] == 2, str(bk))
gate("bucket: 3–7 days behind == 1", bk["3–7 days behind"] == 1, str(bk))
gate("bucket: 8–14 days behind == 1", bk["8–14 days behind"] == 1, str(bk))
gate("bucket: 15–30 days behind == 1", bk["15–30 days behind"] == 1, str(bk))
gate("bucket: 31–90 days behind == 1", bk["31–90 days behind"] == 1, str(bk))
gate("bucket: More than 90 days behind == 1", bk["More than 90 days behind"] == 1, str(bk))
gate("bucket: null anchor goes to No anchor date", bk["No anchor date"] == 2, str(bk))
gate("bucket: missing anchor key goes to No anchor date too", bk["No anchor date"] == 2, str(bk))
gate("buckets partition every store exactly once", sum(bk.values()) == len(CF["stores"]),
     f"{sum(bk.values())} vs {len(CF['stores'])}")
gate("8 buckets in live order",
     [l for l, _n, _c in app.coverage_buckets(CF)] ==
     ["Same day", "1–2 days behind", "3–7 days behind", "8–14 days behind",
      "15–30 days behind", "31–90 days behind", "More than 90 days behind", "No anchor date"])

# closed is never a freshness filter
CL = facts_of([dict(st("A", 1.0, anchor="2026-10-25", key="1:1"), closed=True)])
gate("closed counters stay in the histogram", sum(n for _l, n, _c in app.coverage_buckets(CL)) == 1)

cb = app.coverage_built(F)
gate("coverage KPI mapped == 3", cb["TOTAL"] == "3", cb["TOTAL"])
gate("coverage KPI newest == 1 (only the 10-25 counter)", cb["NEWEST"] == "1", cb["NEWEST"])
gate("coverage KPI trailing == 2", cb["TRAILING"] == "2", cb["TRAILING"])
gate("coverage table has 8 rows", vdoc.split("<tbody>")[1].split("</tbody>")[0].count("<tr>") == 8)
gate("coverage row chips are ok/warn", '<span class="chip ok">Same day</span>' in vdoc
     and 'class="chip warn"' in vdoc)

# ── 5. no invented numbers: the page never calls /api/coverage ──────────────
src = open(os.path.join(FRONTEND, "app.py"), encoding="utf-8").read()
# The prose may name the endpoint it deliberately does not use (a comment and a
# docstring both do), so the gate is on executable code: tokenise app.py and drop
# comments and string literals, then look for the request path.
import io
import tokenize

_tok = []
for _t in tokenize.generate_tokens(io.StringIO(src).readline):
    if _t.type in (tokenize.COMMENT, tokenize.STRING):
        continue
    _tok.append(_t.string)
_code = " ".join(_tok)
gate("app.py never calls /api/coverage", "/api/coverage" not in _code)
gate("coverage reads facts()[\"stores\"] only",
     "stores = f.get(\"stores\") or []" in src)
gate("cities aggregation skips closed-filtering",
     'if s.get("closed")' not in src.split("def city_league")[1].split("def ")[0])

# ── 6. over real HTTP against the stub upstream ─────────────────────────────
class Stub(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        body = json.dumps({"meta": fixture.META, "stores": fixture.STORES}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


stub = ThreadingHTTPServer(("127.0.0.1", 0), Stub)
threading.Thread(target=stub.serve_forever, daemon=True).start()
saved = app.UPSTREAM
app.UPSTREAM = f"http://127.0.0.1:{stub.server_address[1]}"
app._cache.clear() if hasattr(app, "_cache") else None

srv = ThreadingHTTPServer(("127.0.0.1", 0), app.Handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()
base = f"http://127.0.0.1:{srv.server_address[1]}"


def get(path):
    try:
        with urllib.request.urlopen(base + path, timeout=10) as r:
            return r.status, r.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", "replace")


for path, rail in (("/cities", "/cities"), ("/coverage", "/coverage")):
    code, html_doc = get(path)
    gate(f"GET {path} == 200", code == 200, f"code={code}")
    gate(f"GET {path} has no unfilled placeholders", not PLACEHOLDER.findall(html_doc),
         repr(PLACEHOLDER.findall(html_doc)[:5]))
    gate(f"GET {path} carries locked.css", "/assets/locked.css" in html_doc)
    gate(f"GET {path} ships no /assets/app.css", "/assets/app.css" not in html_doc)
    gate(f"GET {path} marks its own rail active",
         re.search(rf'<a href="{rail}" class="active" aria-current="page">', html_doc) is not None)
    gate(f"GET {path} has exactly one active rail item", html_doc.count('aria-current="page"') == 1,
         str(html_doc.count('aria-current="page"')))

code, ch = get("/cities")
gate("live /cities shows Alba as leading city", "Alba" in ch)
gate("live /cities prints the register YTD total", "$1,858,181" in ch)
code, vh = get("/coverage")
gate("live /coverage prints 3 mapped", "3" in vh)
gate("live /coverage names the never-read bucket", "No anchor date" in vh)

srv.shutdown()
stub.shutdown()
app.UPSTREAM = saved

# ── 7. register down: labelled gap, still the chrome ────────────────────────
saved_facts = app.facts
app.facts = lambda: (_ for _ in ()).throw(RuntimeError("register unreachable"))
app._cache.clear()  # a warm cache legitimately serves the last good payload
try:
    for name, fn in (("cities", app.cities_page), ("coverage", app.coverage_page)):
        dpage, dcode = fn(None)
        gate(f"{name} register down still returns the locked chrome",
             'class="sidebar"' in dpage and "/assets/locked.css" in dpage)
        gate(f"{name} register down reports 503", dcode == 503, f"code={dcode}")
        gate(f"{name} register down has zero {{PLACEHOLDERS}}", not PLACEHOLDER.findall(dpage))
        # No data rows at all — only the "register is unreachable" row. (The copy
        # names Houston, so a text scan for a city name proves nothing.)
        gate(f"{name} register down publishes no counter rows",
             "<tbody>" in dpage and dpage.split("<tbody>")[1].split("</tbody>")[0].count("<tr>") == 0)
finally:
    app.facts = saved_facts

print(f"\n{len(passes)} pass, {len(fails)} fail")
if fails:
    for f in fails:
        print(f"  FAILED: {f}")
    sys.exit(1)
sys.exit(0)
