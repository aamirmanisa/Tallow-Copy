#!/usr/bin/env python3
"""Stores list + counter detail on the locked chrome.

Run: python3 tests/test_stores.py
Exit 0 = every gate passed. A gate that cannot run is a FAIL, never "clean".

The templates are rendered the way app.py renders them, then the real route is
exercised over HTTP against a stub upstream, so both the template and the
Handler path are covered.
"""
from __future__ import annotations

import json
import os
import re
import sys
import threading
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
INLINE_JS = re.compile(r"<script(?![^>]*(src=|type=\"application/json\"))")

fails, passes = [], []


def gate(name, ok, detail=""):
    (passes if ok else fails).append(name)
    print(f"{'PASS' if ok else 'FAIL'}  {name}" + (f"  — {detail}" if detail and not ok else ""))


def fake_facts(stores, anchor="2026-10-25", mapped=None):
    cities = {s.get("city") for s in stores if s.get("city")}
    return {
        "meta": {"mapped": len(stores)},
        "stores": stores,
        "mapped": mapped if mapped is not None else len(stores),
        "cities": len(cities),
        "open": sum(1 for s in stores if not s.get("closed")),
        "anchor": anchor,
        "periods": [],
        "totals": fixture.META["totals"],
        "ytd": (fixture.META["totals"].get("ytd") or {}).get("sales"),
    }


def render_stores(f, q="", page_no=1):
    body = chrome.render_body("pages/stores.html",
                              built=app.stores_built(f, q, page_no), f=f, prefix="")
    return chrome.render_locked(title="Atlas — all counters", description="d",
                                active="stores", body=body, f=f, prefix="")


def render_store(rec):
    body = chrome.render_body("pages/store.html", built=app.store_built(rec), f=None, prefix="")
    return chrome.render_locked(title="Atlas — counter", description="d",
                                active="", body=body, f=None, prefix="")


F = fake_facts(fixture.STORES)
doc = render_stores(F)

# ── 1. chrome ───────────────────────────────────────────────────────────────
gate("stores carries locked.css", "/assets/locked.css" in doc)
gate("stores has the sidebar", 'class="sidebar"' in doc)
gate("stores has no class=\"strip\"", 'class="strip"' not in doc)
gate("stores has no /assets/app.css", "/assets/app.css" not in doc)
gate("stores has no inline JS", not INLINE_JS.search(doc))
gate("stores has zero {{PLACEHOLDERS}}", not PLACEHOLDER.findall(doc),
     repr(PLACEHOLDER.findall(doc)[:5]))

# ── 2. the rail marks Stores, exactly once ──────────────────────────────────
nav = re.search(r'<a href="/stores"([^>]*)>', doc)
gate("stores rail is active", bool(nav) and 'class="active"' in nav.group(1)
     and 'aria-current="page"' in nav.group(1), nav.group(1) if nav else "nav link missing")
gate("exactly one active rail item on /stores", doc.count('aria-current="page"') == 1,
     f"count={doc.count('aria-current=')}")

# ── 3. rows: v[8] / v[9], links, chips ──────────────────────────────────────
body = doc.split("<tbody>")[1].split("</tbody>")[0]
trs = re.findall(r"<tr>.*?</tr>", body, re.S)
gate("fixture page 1 has one row per counter", len(trs) == len(fixture.STORES),
     f"rows={len(trs)}")
gate("counter links use /store/cc_sid, no trailing slash",
     'href="/store/848120_159"' in body and 'href="/store/848120_159/"' not in body
     and 'href="/store/161736_86"' in body)
gate("YTD column is v[8] (Alba $1,284,825)", "$1,284,825" in body)
gate("YTD GP column is v[9] (Alba $1,268,775)", "$1,268,775" in body)
gate("open/closed is a chip", '<span class="chip warn">Closed</span>' in body
     and '<span class="chip ok">Open</span>' in body)
gate("closed counter sorted after open ones",
     body.index("Closed Mart") > body.index("Santa Fe Grocery"))
gate("only the genuinely-zero counter renders $0 (v[8]=0 is a real reading)",
     body.count('class="num">$0</td>') == 2)
norows = render_stores(fake_facts([{"key": "1:1", "name": "Bare", "city": "X",
                                    "closed": False, "v": []}]))
gate("a counter with an empty v renders —, never $0",
     'class="num">—</td>' in norows and 'class="num">$0' not in norows)

# ── 4. server pagination: never more than 100 rows ──────────────────────────
MANY = [{"key": f"{100000 + i}:{i}", "cc": str(100000 + i), "sid": str(i),
         "name": f"Counter {i:03d}", "city": "HOUSTON", "biz": "Retailer  - Grocery Store",
         "zip": "77002", "closed": False, "anchor": "2026-10-25",
         "v": [1, 1, 1, 1, 1, 1, 1, 1, float(i), 1.0]} for i in range(250)]
BIG = fake_facts(MANY)
big_doc = render_stores(BIG)
big_rows = re.findall(r"<tr>", big_doc.split("<tbody>")[1].split("</tbody>")[0])
gate("250 counters render exactly 100 rows on page 1", len(big_rows) == 100,
     f"rows={len(big_rows)}")
gate("pagination says 3 pages", "page 1 of 3" in big_doc, big_doc[:0])
gate("page 1 has NO Previous link", "← Previous" not in big_doc)
gate("page 1 has a Next link", "Next →" in big_doc)
p2 = render_stores(BIG, "", 2)
p2_rows = re.findall(r"<tr>", p2.split("<tbody>")[1].split("</tbody>")[0])
gate("page 2 also ≤ 100 rows", len(p2_rows) == 100, f"rows={len(p2_rows)}")
gate("page 2 has Previous and Next", "← Previous" in p2 and "Next →" in p2)
p3 = render_stores(BIG, "", 3)
p3_rows = re.findall(r"<tr>", p3.split("<tbody>")[1].split("</tbody>")[0])
gate("page 3 carries the remaining 50", len(p3_rows) == 50, f"rows={len(p3_rows)}")
gate("page 3 has no Next link", "Next →" not in p3)
gate("out-of-range page clamps to the last page",
     len(re.findall(r"<tr>", render_stores(BIG, "", 99).split("<tbody>")[1].split("</tbody>")[0])) == 50)

# ── 5. the q filter survives ────────────────────────────────────────────────
q_doc = render_stores(F, "alba")
q_body = q_doc.split("<tbody>")[1].split("</tbody>")[0]
gate("q=alba matches only Alba", "Alba Pit Stop" in q_body and "Santa Fe Grocery" not in q_body)
gate("q is echoed into the filter input", 'value="alba"' in q_doc)
z_doc = render_stores(F, "77511")
gate("q matches on ZIP", "Santa Fe Grocery" in z_doc and "Alba Pit Stop" not in z_doc)
gate("a miss shows an empty-state row, not a blank table",
     "No counter matches that" in render_stores(F, "zzzz").split("<tbody>")[1])

# ── 6. store detail ────────────────────────────────────────────────────────
sdoc = render_store(fixture.STORE)
gate("store carries locked.css and sidebar",
     "/assets/locked.css" in sdoc and 'class="sidebar"' in sdoc)
gate("store has no class=\"strip\" or /assets/app.css",
     'class="strip"' not in sdoc and "/assets/app.css" not in sdoc)
gate("store has no inline JS", not INLINE_JS.search(sdoc))
gate("store has zero {{PLACEHOLDERS}}", not PLACEHOLDER.findall(sdoc),
     repr(PLACEHOLDER.findall(sdoc)[:5]))
gate("store detail marks NO rail item active (no ACT)", sdoc.count('aria-current="page"') == 0,
     f"count={sdoc.count('aria-current=')}")
gate("hero names the counter and city", "Alba Pit Stop" in sdoc and "ALBA" in sdoc)
gate("hero carries the declared business type", "Retailer - Convenience Store" in sdoc)
gate("hero carries the key in cc_sid form", "848120_159" in sdoc and "848120:159" not in sdoc)
gate("hero carries coordinates", "32.79" in sdoc and "-95.63" in sdoc)
gate("hero carries the anchor date", "22 October 2026" in sdoc)
gate("hero carries a state chip", '<span class="chip ok">Open</span>' in sdoc)
gate("cards: latest day / last 30 / YTD margin",
     "$1,284,825" in sdoc and "98.8%" in sdoc)
period_tbl = sdoc.split('id="periods"')[1].split("</table>")[0]
gate("period table lists both fixture periods",
     "Year to date" in period_tbl and "Last month" in period_tbl)
gate("period table shows the real window", "2026-01-01 → 2026-10-22" in period_tbl)
dept_tbl = sdoc.split('id="departments"')[1].split("</table>")[0]
gate("dept table lists the top line", "CIG PACK" in dept_tbl)
gate("dept table adds the remainder and period total",
     "Other lines (0)" in dept_tbl and "Period total" in dept_tbl)
gate("dept remainder closes to the period total ($492,325)",
     "$492,325" in dept_tbl and "$1,284,825" in dept_tbl, dept_tbl[-400:])
closed = dict(fixture.STORE, closed=True)
gate("a closed record carries the closed chip",
     '<span class="chip warn">Closed</span>' in render_store(closed))


def many_depts(n, total):
    """n department lines that add up to `total`."""
    each = total / n
    return {"key": "848120:159", "name": "Big Counter", "city": "ALBA", "biz": "Grocery",
            "lat": 1.0, "lon": 2.0, "anchor_date": "2026-10-22", "periods": {"ytd": {
                "sales": total, "gp": total / 2, "gp_pct": 50.0, "units": 1,
                "period_start": "2026-01-01", "period_end": "2026-10-22",
                "departments": [{"department": f"DEPT {i}", "sales": each, "share": 5.0}
                                for i in range(14)]}}}


big_store = render_store(many_depts(14, 1_000_000.0))
big_dept = big_store.split('id="departments"')[1].split("</table>")[0]
gate("dept table caps at ten lines", "DEPT 9" in big_dept and "DEPT 10" not in big_dept)
gate("remainder = 4 lines, $285,714",
     "Other lines (4)" in big_dept and "$285,714" in big_dept, big_dept[-300:])
gate("departments table is labelled with its period",
     "Department mix · Year to date" in big_store, big_dept[:0])

# ── 7. real routes over HTTP against a stub upstream ───────────────────────
class Stub(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        if self.path.startswith("/api/store/"):
            name = self.path[len("/api/store/"):].removesuffix(".json")
            body = json.dumps(fixture.STORE if name == "848120_159"
                              else {"error": "not found"}).encode()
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


class Proxy(BaseHTTPRequestHandler):
    """app.Handler's routing, minus the access log."""
    routes = None

    def log_message(self, *a):
        pass

    def do_GET(self):
        import urllib.parse as up
        parsed = up.urlparse(self.path)
        q = up.parse_qs(parsed.query)
        path = parsed.path.rstrip("/") or "/"
        if path == "/stores":
            doc, code = app.stores_page(self, (q.get("q") or [""])[0].strip(),
                                        int((q.get("page") or ["1"])[0] or 1))
        elif path.startswith("/store/"):
            doc, code = app.store_page(self, path[len("/store/"):])
        else:
            doc, code = app.not_found_page()
        raw = doc.encode()
        self.send_response(code)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)


srv = ThreadingHTTPServer(("127.0.0.1", 0), Proxy)
threading.Thread(target=srv.serve_forever, daemon=True).start()
BASE = f"http://127.0.0.1:{srv.server_address[1]}"


def get(path):
    try:
        with urllib.request.urlopen(BASE + path, timeout=10) as r:
            return r.status, r.read().decode()
    except urllib.error.HTTPError as exc:
        return exc.code, exc.read().decode()


try:
    code, live = get("/stores")
    gate("GET /stores is 200", code == 200, f"code={code}")
    gate("live /stores is the locked chrome",
         'class="sidebar"' in live and "/assets/locked.css" in live)
    gate("live /stores marks the Stores rail",
         re.search(r'<a href="/stores" class="active" aria-current="page">', live) is not None)
    gate("live /stores rows ≤ 100",
         len(re.findall(r"<tr>", live.split("<tbody>")[1].split("</tbody>")[0])) <= 100)
    gate("live /stores shows the fixture YTD from v[8]", "$1,284,825" in live)

    code, detail = get("/store/848120_159")
    gate("GET /store/848120_159 is 200", code == 200, f"code={code}")
    gate("known fixture key renders Alba Pit Stop", "Alba Pit Stop" in detail)
    gate("detail page has no active rail item", 'aria-current="page"' not in detail)
    gate("detail page is the locked chrome",
         'class="sidebar"' in detail and "/assets/locked.css" in detail)

    code, colon = get("/store/848120:159")
    gate("colon form normalises to the underscore wire key",
         code == 200 and "Alba Pit Stop" in colon, f"code={code}")

    code, _ = get("/store/999999_1")
    gate("unknown key that the register does not know is 404", code == 404, f"code={code}")

    code, _ = get("/store/not-a-key")
    gate("malformed key is 404", code == 404, f"code={code}")

    code, nf = get("/store/nope")
    gate("404 is still the locked chrome, not the cream sheet",
         'class="sidebar"' in nf and 'class="strip"' not in nf, f"code={code}")
    gate("404 has zero {{PLACEHOLDERS}}", not PLACEHOLDER.findall(nf))
finally:
    srv.shutdown()
    stub.shutdown()
    app.UPSTREAM = saved_upstream

# ── 8. register down: labelled gap, still the chrome ───────────────────────
saved_facts = app.facts
app.facts = lambda: (_ for _ in ()).throw(RuntimeError("register unreachable"))
saved_register = app.register
app.register = lambda: (_ for _ in ()).throw(RuntimeError("register unreachable"))
try:
    down_doc, down_code = app.stores_page(None)
finally:
    app.facts = saved_facts
    app.register = saved_register
gate("register down still returns the locked chrome",
     'class="sidebar"' in down_doc and "/assets/locked.css" in down_doc)
gate("register down reports 503", down_code == 503, f"code={down_code}")
gate("register down publishes no counter rows", "Alba Pit Stop" not in down_doc)
gate("register down has zero {{PLACEHOLDERS}}", not PLACEHOLDER.findall(down_doc))

print(f"\n{len(passes)} pass, {len(fails)} fail")
if fails:
    for f in fails:
        print(f"  FAILED: {f}")
    sys.exit(1)
sys.exit(0)
