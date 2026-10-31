#!/usr/bin/env python3
"""Modisoft door on the locked chrome.

Run: python3 tests/test_modisoft.py
Exit 0 = every gate passed. A gate that cannot run is a FAIL, never "clean".

The page is rendered the way app.py renders it (facts() -> rendered tables ->
chrome.render_body -> chrome.render_locked); the live server path is exercised on
top of that with a stub upstream, so the gates cover the real route as well as
the template.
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


def fake_facts(stores, totals, anchor="2026-10-25", mapped=None):
    cities = {s.get("city") for s in stores if s.get("city")}
    return {
        "meta": {"mapped": len(stores)},
        "stores": stores,
        "mapped": mapped if mapped is not None else len(stores),
        "cities": len(cities),
        "open": sum(1 for s in stores if not s.get("closed")),
        "anchor": anchor,
        "periods": list((totals or {}).keys()),
        "totals": totals or {},
        "ytd": ((totals or {}).get("ytd") or {}).get("sales"),
    }


def render_modisoft(f, attempt=""):
    """Exactly what app.modisoft_page builds, minus the HTTP plumbing."""
    built = {
        "MAPPED": app.num(f["mapped"]), "CITIES": app.num(f["cities"]),
        "OPEN": app.num(f["open"]),
        "TOTAL_ROWS": app.modisoft_period_rows(f),
        "CITY_ROWS": app.modisoft_city_rows(f),
        "ATTEMPT": attempt,
    }
    body = chrome.render_body("pages/modisoft.html", built=built, f=f, prefix="")
    return chrome.render_locked(
        title="Atlas — Modisoft", description="Every counter, one record each.",
        active="modisoft", body=body, f=f, prefix="")


# ── 1. the fixture itself: two cities, one of them with a closed counter ─────
F = fake_facts(fixture.STORES, fixture.META["totals"], anchor=fixture.META["anchor_max"],
               mapped=fixture.META["mapped"])
doc = render_modisoft(F, attempt=app.attempt_note())

gate("fixture really has two cities", F["cities"] == 2, f"cities={F['cities']}")

# ── 2. chrome is the locked shell, not the cream sheet ───────────────────────
gate("modisoft carries locked.css", "/assets/locked.css" in doc)
gate("modisoft has the sidebar", 'class="sidebar"' in doc)
gate("modisoft has no class=\"strip\"", 'class="strip"' not in doc)
gate("modisoft has no /assets/app.css", "/assets/app.css" not in doc)
gate("no inline JS (CSP script-src 'self')", not INLINE_JS.search(doc))
gate("no leftover {{PLACEHOLDERS}}", not PLACEHOLDER.findall(doc), repr(PLACEHOLDER.findall(doc)[:5]))

# ── 3. the rail marks the Modisoft door ──────────────────────────────────────
nav = re.search(r'<a href="/modisoft"([^>]*)>', doc)
gate("modisoft rail is active", bool(nav) and 'class="active"' in nav.group(1)
     and 'aria-current="page"' in nav.group(1), nav.group(1) if nav else "nav link missing")
gate("exactly one active rail item", doc.count('aria-current="page"') == 1,
     f"count={doc.count('aria-current=\"page\"')}")

# ── 4. hero: Door 04, figures from facts(), never literals ───────────────────
gate("hero eyebrow names Door 04", re.search(r'class="eyebrow">[^<]*Door 04', doc) is not None)
gate("hero h1 keeps the door's promise", "Every counter" in doc and "one record each" in doc)
gate("lede carries mapped/cities/open/anchor",
     all(x in doc for x in ("3 counters mapped", "2 cities", "2 open now", "25 October 2026")),
     "hero figures missing")
gate("no mockup literals leak in", "2,481" not in doc and "585" not in doc)

# ── 5. three KPI cards, from facts() ─────────────────────────────────────────
gate("three .card.third KPI cards", doc.count('class="card third') == 3,
     f"count={doc.count('class=\"card third')}")
for label, value in (("Counters mapped", "3"), ("Cities", "2"), ("Open now", "2")):
    ok = re.search(rf'{label}</div>\s*<div class="k-num">\s*<?[^<]*>?\s*{value}\b', doc.replace("\n", " "))
    gate(f"KPI {label} = {value} from facts()", bool(ok))

# ── 6. period roll-up table ─────────────────────────────────────────────────
gate("period roll-up has a table", 'id="periods"' in doc and "<table" in doc)
gate("period table includes Year to date", "Year to date" in doc)
period_body = doc.split('id="periods"')[1].split("</table>")[0]
rows = re.findall(r'<tr><td>([^<]+)</td>', period_body)
gate("one row per period in totals()", len(rows) == len(F["totals"]),
     f"rows={rows}")
gate("period figures are the fixture's, not literals",
     "$1,858,181" in period_body and "$7,942" in period_body)
gate("period table has no city rows",
     "Alba" not in period_body and "Alvin" not in period_body)

# ── 7. cities-by-YTD table ──────────────────────────────────────────────────
gate("cities-by-YTD table exists", 'id="cities"' in doc)
city_body = doc.split('id="cities"')[1].split("</table>")[0] if 'id="cities"' in doc else ""
gate("city table is non-empty with two cities",
     "Alba" in city_body and "Alvin" in city_body, city_body[:200])
city_trs = re.findall(r"<tr>", city_body.split("<tbody>")[-1])
gate("city rows count what city_rows() computes",
     len(city_trs) == len(app.city_rows(F, 15)),
     f"rows={len(city_trs)} expected={len(app.city_rows(F, 15))}")
gate("city YTD figures are the fixture's",
     "$1,284,825" in city_body and "$573,356" in city_body)

# ── 7b. register down: still the locked chrome, labelled gap, 503 ───────────
saved_facts = app.facts
app.facts = lambda: (_ for _ in ()).throw(RuntimeError("register unreachable"))
try:
    doc_down, code_down = app.modisoft_page(None)
finally:
    app.facts = saved_facts
gate("register down still returns locked chrome", 'class="sidebar"' in doc_down
     and "/assets/locked.css" in doc_down)
gate("register down reports 503", code_down == 503, f"code={code_down}")
gate("register down renders no literal figures", "$1,858,181" not in doc_down)
gate("register down has zero {{PLACEHOLDERS}}", not PLACEHOLDER.findall(doc_down))

# ── 8. attempt note injects ─────────────────────────────────────────────────
gate("empty attempt note leaves no gap markup", "Last scheduled refresh attempt" not in doc)
NOTE = ('<p class="note">Last scheduled refresh attempt: <strong>30 October 2026</strong> — '
        "fetch timed out. The figures below are the last reading that was actually fetched, "
        "not a rebuild.</p>")
withnote = render_modisoft(F, attempt=NOTE)
gate("attempt_note HTML still injects", NOTE in withnote)
gate("attempt note lands inside the page, not after the chrome",
     withnote.index("Last scheduled refresh attempt") > withnote.index('class="sidebar"')
     and withnote.index("Last scheduled refresh attempt") < withnote.rindex("</main>"))

# ── 9. the counters link out ────────────────────────────────────────────────
gate("links every counter to /stores", 'href="/stores"' in doc and "3 counters" in doc)
gate("hero search form still goes to /search",
     'action="/search"' in doc and 'name="q"' in doc)

# ── 10. real route over HTTP against a stub upstream ────────────────────────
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
saved_upstream = app.UPSTREAM
app.UPSTREAM = f"http://127.0.0.1:{stub.server_address[1]}"
app._cache.clear()  # module-level TTL cache; a stale entry would hide the stub


class Proxy(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        doc, code = app.modisoft_page(self)
        raw = doc.encode()
        self.send_response(code)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)


srv = ThreadingHTTPServer(("127.0.0.1", 0), Proxy)
threading.Thread(target=srv.serve_forever, daemon=True).start()
try:
    with urllib.request.urlopen(f"http://127.0.0.1:{srv.server_address[1]}/modisoft", timeout=10) as r:
        live = r.read().decode()
        live_code = r.status
    gate("GET /modisoft is 200 through the real route", live_code == 200, f"code={live_code}")
    gate("live route body is the locked chrome", 'class="sidebar"' in live and "/assets/locked.css" in live)
    gate("live route has the active Modisoft rail", re.search(r'<a href="/modisoft" class="active" aria-current="page">', live) is not None)
    gate("live route period table includes Year to date", "Year to date" in live)
    gate("live route city table is non-empty", "Alvin" in live.split('id="cities"')[1].split("</table>")[0]
         if 'id="cities"' in live else False)
    gate("live route has zero {{PLACEHOLDERS}}", not PLACEHOLDER.findall(live),
         repr(PLACEHOLDER.findall(live)[:5]))
finally:
    srv.shutdown()
    stub.shutdown()
    app.UPSTREAM = saved_upstream

print(f"\n{len(passes)} pass, {len(fails)} fail")
if fails:
    for f in fails:
        print(f"  FAILED: {f}")
    sys.exit(1)
sys.exit(0)
