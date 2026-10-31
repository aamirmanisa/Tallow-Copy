#!/usr/bin/env python3
"""Atlas — the front door, in the spec-sheet language.

Five doors, one register. The sheet is cream, the type is serif and mono, the rules
are hairlines, and every figure carries the date it was read.

Serves:
    /                 the register, five doors, one search
    /homes            Homes & Communities   (geo register)
    /retail           Retail & Business     (live: business types from the counter register)
    /market           Market                (geo register)
    /modisoft         Modisoft              (live: counters, periods, cities)
    /parcels          Parcels               (geo register)
    /search?q=        counters
    /store/<cc>_<sid> one counter
    /about /contact   method, limits, access
    /healthz          liveness + upstream state
"""
from __future__ import annotations

import datetime
import html
import json
import os
import re
import sqlite3
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import chrome
import dashboard

UPSTREAM = os.environ.get("ATLAS_UPSTREAM", "http://127.0.0.1:8091").rstrip("/")
PORT = int(os.environ.get("ATLAS_PORT", "8101"))
BIND = os.environ.get("ATLAS_BIND", "127.0.0.1")
DB_PATH = os.environ.get("ATLAS_DB", "/var/lib/atlas/frontend.sqlite3")
PREFIX = os.environ.get("ATLAS_PREFIX", "").rstrip("/")
CACHE_TTL = float(os.environ.get("ATLAS_CACHE_TTL", "60"))
HERE = os.path.dirname(os.path.abspath(__file__))
TPL = os.path.join(HERE, "templates")
STATIC = os.path.join(HERE, "assets")

# The last reading both registers were verified at. Shown whenever a register is
# unreachable; never replaced by an estimate.
GEO_LAST_VERIFIED = "2026-10-28"
# The land register is reachable through the reverse tunnel on 127.0.0.1:5433. It is
# queried read-only through psql (no driver in the stdlib), cached for fifteen minutes,
# and warmed at boot so a visitor never waits on a full scan.
GEO_PSQL = ["psql", "-h", "127.0.0.1", "-p", "5433", "-U", "aamir", "-d", "atlas_geo", "-tAc"]
GEO_SQL = """select json_build_object(
 'parcels', (select count(*) from cad_parcel),
 'owners', (select count(*) from cad_property_owner),
 'matches', (select count(*) from store_parcel),
 'types', (select json_agg(t) from (select prop_type_cd, count(*) n from cad_parcel group by 1 order by n desc limit 10) t),
 'counties', (select json_agg(z) from (
    select p.county_fips, coalesce(tc.name,'—') nm, count(*) n,
           coalesce(sum(p.land_value_cents),0) land,
           coalesce(sum(p.improvement_value_cents),0) impr,
           coalesce(sum(p.assessed_value_cents),0) av
    from cad_parcel p left join tx_county tc on tc.geoid = p.county_fips
    group by 1,2) z))"""
_geo: dict = {"at": 0.0, "data": None}
GEO_TTL = 900


def geo_stats() -> dict:
    now = time.time()
    if _geo["data"] and now - _geo["at"] < GEO_TTL:
        return _geo["data"]
    try:
        env = dict(os.environ, PGOPTIONS="-c statement_timeout=180000")
        out = subprocess.run(GEO_PSQL + [GEO_SQL], capture_output=True, text=True,
                             timeout=120, check=True, env=env).stdout.strip()
        data = json.loads(out)
    except Exception as exc:
        log(f"geo miss: {exc!r}")
        if _geo["data"]:
            return _geo["data"]
        raise
    _geo.update(at=now, data=data)
    return data


def geo_state() -> str:
    try:
        geo_stats()
        return "live"
    except Exception:
        return "offline"

_cache: dict[str, tuple[float, dict]] = {}
_lock = threading.Lock()


def log(msg: str) -> None:
    print(f"{time.strftime('%Y-%m-%dT%H:%M:%S')} {msg}", flush=True)


def upstream_json(path: str, ttl: float = CACHE_TTL) -> dict:
    now = time.time()
    with _lock:
        hit = _cache.get(path)
        if hit and now - hit[0] < ttl:
            return hit[1]
    try:
        req = urllib.request.Request(UPSTREAM + path, headers={"User-Agent": "atlas-frontend/1.0"})
        with urllib.request.urlopen(req, timeout=20) as r:
            data = json.loads(r.read().decode())
    except Exception as exc:
        log(f"upstream miss {path}: {exc!r}")
        with _lock:
            stale = _cache.get(path)
        if stale:
            return stale[1]
        raise
    with _lock:
        _cache[path] = (now, data)
    return data


def register() -> dict:
    """Dashboard payload, or the last good one. Raises only if nothing is known."""
    return upstream_json("/api/dashboard.json")


def register_state() -> str:
    try:
        register()
        return "live"
    except Exception:
        return "snapshot"


def register_gap() -> bool:
    """True when the register is unreachable AND nothing is cached to fall back on.

    register_state() cannot tell those apart (it reports "snapshot" for both), and a
    page that quotes register figures from an empty payload is a labelled gap only if
    it says so in its status code.
    """
    try:
        register()
        return False
    except Exception:
        return True


# ── formatting ───────────────────────────────────────────────────────────────
def esc(v) -> str:
    return html.escape("" if v is None else str(v))


def num(v) -> str:
    try:
        return f"{int(float(v)):,}"
    except (TypeError, ValueError):
        return "—"


def money(v) -> str:
    try:
        return f"${float(v):,.0f}"
    except (TypeError, ValueError):
        return "—"


def pct(v) -> str:
    try:
        return f"{float(v):.1f}%"
    except (TypeError, ValueError):
        return "—"


def short_date(s) -> str:
    try:
        return time.strftime("%d %b %Y", time.strptime(str(s)[:10], "%Y-%m-%d"))
    except (ValueError, TypeError):
        return "—"


def nice_date(s) -> str:
    if not s:
        return "—"
    try:
        return time.strftime("%d %B %Y", time.strptime(str(s)[:10], "%Y-%m-%d"))
    except ValueError:
        return str(s)


# ── derived register facts (all computed from the payload, never stored) ─────
def facts() -> dict:
    d = register()
    meta = d.get("meta") or {}
    stores = d.get("stores") or []
    cities = {s.get("city") for s in stores if s.get("city")}
    open_now = sum(1 for s in stores if not s.get("closed"))
    totals = meta.get("totals") or {}
    return {
        "meta": meta,
        "stores": stores,
        "mapped": meta.get("mapped") or len(stores),
        "cities": len(cities),
        "open": open_now,
        "anchor": meta.get("anchor_max") or "",
        "periods": meta.get("periods") or [],
        "totals": totals,
        "ytd": (totals.get("ytd") or {}).get("sales"),
    }


def city_rows(f: dict, limit: int = 12) -> list[tuple[str, float, int]]:
    agg: dict[str, list] = {}
    for s in f["stores"]:
        v = s.get("v") or []
        if len(v) < 9 or s.get("closed"):
            continue
        city = " ".join((s.get("city") or "").split())
        if not city:
            continue
        # The register stores whatever the operator typed: HOUSTON, Houston and houston
        # were three separate city totals. One city, one row.
        city = city.title()
        a = agg.setdefault(city, [0.0, 0])
        a[0] += float(v[8] or 0)
        a[1] += 1
    rows = sorted(((c, v[0], v[1]) for c, v in agg.items()), key=lambda r: -r[1])
    return rows[:limit]


def biz_rows(f: dict) -> list[tuple[str, int, int]]:
    agg: dict[str, list] = {}
    for s in f["stores"]:
        b = (s.get("biz") or "Unclassified").replace("  ", " ").strip() or "Unclassified"
        a = agg.setdefault(b, [0, 0])
        a[0] += 1
        if not s.get("closed"):
            a[1] += 1
    return sorted(((b, v[0], v[1]) for b, v in agg.items()), key=lambda r: -r[1])


PERIOD_LABEL = {
    "live": "Latest day",
    "yesterday": "Yesterday",
    "last_week": "Last 7 days",
    "last_month": "Last month",
    "ytd": "Year to date",
}

SECTIONS = {
    "homes": {
        "n": "01", "label": "Homes & Communities", "short": "Homes", "behind": "Land register · buildings and the parcels they sit on", "route": "/homes",
        "h1": "Nine million buildings, <em>on the record.</em>",
        "covers": "Residential stock, county by county: buildings, their footprint, the parcel they sit on and the year the county reappraised.",
        "will": ["Buildings per county, with the share of parcels that carry one",
                 "Housing stock by decade, where the appraisal district publishes it",
                 "Communities as plats, not as marketing names"],
        "needs": "a building-footprint table, which this register does not yet carry",
    },
    "retail": {
        "n": "02", "label": "Retail & Business", "short": "Retail", "behind": "Counter register · business types and open outlets", "route": "/retail",
        "h1": "Businesses, <em>and their outlets.</em>",
        "covers": "What trades where: the counter register read by business type, plus receipts the state publishes monthly.",
        "will": ["Business types and open outlets, live from the counter register",
                 "Mixed-beverage receipts by month, once the receipts feed is attached",
                 "Lottery and tobacco permits, county by county"],
        "needs": "the counter register (live) and atlas_geo for permit and receipt joins",
    },
    "market": {
        "n": "03", "label": "Market", "short": "Market", "behind": "Land register · appraised value of land and buildings", "route": "/market",
        "h1": "What the land under <em>the store is worth.</em>",
        "covers": "Land and building value per parcel, the owners who hold the most store sites, and how value splits between dirt and structure.",
        "will": ["Land versus building value for every counter site",
                 "Owners with the most sites, deduplicated per entity",
                 "Value per square foot, by county"],
        "needs": "atlas_geo — appraisal values joined to parcels",
    },
    "modisoft": {
        "n": "04", "label": "Modisoft", "short": "Modisoft", "behind": "Counter register · sales and gross profit per department", "route": "/modisoft",
        "h1": "Every counter the state can see, <em>one record each.</em>",
        "covers": "The counter register itself: sales and gross profit per department, per period, read from the operator's own till.",
        "will": [],
        "needs": "the counter register (live)",
    },
    "parcels": {
        "n": "05", "label": "Parcels", "short": "Parcels", "behind": "Land register · every parcel, 253 counties", "route": "/parcels",
        "h1": "Eight million parcels, <em>253 counties.</em>",
        "covers": "The cadastral base: every parcel the appraisal districts publish, with its county, its account number and its appraised value.",
        "will": ["Parcels per county, with the appraisal district named",
                 "Counters matched to the parcel they trade on",
                 "Parcel-to-counter matches, so a store can be walked back to its land"],
        "needs": "atlas_geo — the parcel table and its geometry",
    },
}


def fill(template: str, **ctx) -> str:
    out = template
    for k, v in ctx.items():
        out = out.replace("{{%s}}" % k, str(v))
    return out


def read(name: str) -> str:
    with open(os.path.join(TPL, name), encoding="utf-8") as fh:
        return fh.read()


def page(template: str, *, title: str, description: str, active: str, body: str,
         state: str = "live", anchor: str = "", status: int = 200) -> tuple[str, int]:
    shell = read("base.html")
    tabs = []
    for key, s in SECTIONS.items():
        cls = ' class="tab"' if key != active else ' class="tab" aria-current="page"'
        short = s.get("short") or s["label"]
        tabs.append(
            f'<a href="{PREFIX}{s["route"]}"{cls}>'
            f'<span class="t-full">{esc(s["label"])}</span>'
            f'<span class="t-short" aria-hidden="true">{esc(short)}</span></a>')
    doc = fill(
        shell,
        title=esc(title),
        description=esc(description),
        body=body,
        tabs="".join(tabs),
        state=state,
        state_label={"live": "Register live", "snapshot": "Snapshot", "offline": "Register offline"}.get(state, state),
        anchor=esc(nice_date(anchor) if anchor else "—"),
        home=f"{PREFIX}/",
        year=time.strftime("%Y"),
    )
    if PREFIX:
        for attr in ('href="/', 'src="/', 'action="/'):
            doc = doc.replace(attr, attr[:-1] + PREFIX + "/")
    return doc, status


# ── pages ───────────────────────────────────────────────────────────────────
def home_page(self):
    """The locked homepage: dashboard.html MAIN wrapped in the shared chrome.

    If the register is unreachable and nothing is cached, the body is still built
    (from empty data, so every figure is a labelled gap rather than an estimate),
    the chrome still renders, and the status is 503.
    """
    try:
        f = facts()
    except Exception:
        f = None
    built = dashboard.build({
        "stores": (f or {}).get("stores") or [],
        "totals": (f or {}).get("totals") or {},
        "period": "month",
        "mapped": (f or {}).get("mapped") or 0,
        "anchor": (f or {}).get("anchor") or "",
    })
    body = chrome.render_body("dashboard.html", built=built, f=f, prefix=PREFIX)
    doc = chrome.render_locked(
        title="Atlas — Texas, on the record" if f else "Atlas — Texas counter register",
        description="Five doors, one register: counters, parcels, homes, market and receipts.",
        active="overview", body=body, f=f, prefix=PREFIX, extra=built)
    return doc, (200 if f else 503)


def key_path(key) -> str:
    """The register keys counters as cc:sid; the public URL is cc_sid."""
    return ("" if key is None else str(key)).replace(":", "_")


def slug_of(name: str, city: str) -> str:
    raw = f"{name} {city}".lower()
    return re.sub(r"[^a-z0-9]+", "-", raw).strip("-")


def slug_index() -> dict:
    try:
        f = facts()
    except Exception:
        return {}
    out = {}
    for s in f["stores"]:
        out.setdefault(slug_of(s.get("name") or "", s.get("city") or ""), s.get("key"))
    return out


LEGACY = {
    "/index.html": "/",
    "/stores.html": "/stores",
    "/modisoft.html": "/modisoft",
    "/homes.html": "/homes",
    "/retail.html": "/retail",
    "/market.html": "/market",
    "/parcels.html": "/parcels",
    "/modisoft-store.html": "/stores",
}


def section_page(self, key: str):
    s = SECTIONS[key]
    state = "live" if key in ("retail", "modisoft", "parcels", "market") else geo_state()
    if key == "modisoft":
        return modisoft_page(self)
    if key == "retail":
        return retail_page(self)
    if key == "parcels":
        return parcels_page(self)
    if key == "market":
        return market_page(self)
    body = fill(read("section.html"),
                n=s["n"], h1=s["h1"], covers=esc(s["covers"]), needs=esc(s["needs"]),
                will="".join(f"<li>{esc(x)}</li>" for x in s["will"]),
                last=esc(nice_date(GEO_LAST_VERIFIED)))
    return page("section.html", title=f"Atlas — {s['label']}", description=s["covers"],
                active=key, body=body, state=state)


def attempt_note() -> str:
    """What the last scheduled refresh attempt did. Empty when it succeeded or never ran."""
    try:
        with open("/var/lib/atlas/last-register-attempt.json") as fh:
            a = json.load(fh)
    except Exception:
        return ""
    if a.get("ok"):
        return ""
    when = nice_date(str(a.get("at", ""))[:10])
    return (f'<p class="note">Last scheduled refresh attempt: <strong>{esc(when)}</strong> — '
            f'{esc(a.get("detail") or "failed")}. The figures below are the last reading that '
            f'was actually fetched, not a rebuild.</p>')


def modisoft_period_rows(f: dict) -> str:
    return "".join(
        f'<tr><td>{esc(PERIOD_LABEL.get(k, k))}</td><td class="num">{money(v.get("sales"))}</td>'
        f'<td class="num">{money(v.get("gp"))}</td><td class="num">{pct((v.get("gp") or 0) / (v.get("sales") or 1) * 100)}</td>'
        f'<td class="num">{num(v.get("n"))}</td></tr>'
        for k, v in (f.get("totals") or {}).items()
    )


def modisoft_city_rows(f: dict, limit: int = 15) -> str:
    return "".join(
        f'<tr><td>{esc(c)}</td><td class="num">{money(sales)}</td><td class="num">{num(n)}</td></tr>'
        for c, sales, n in city_rows(f, limit)
    )


def modisoft_page(self):
    """Door 04 on the locked chrome: period roll-up + cities by YTD, register payload."""
    try:
        f = facts()
    except Exception:
        f = None
    built = {
        "MAPPED": num((f or {}).get("mapped") or 0),
        "CITIES": num((f or {}).get("cities") or 0),
        "OPEN": num((f or {}).get("open") or 0),
        "TOTAL_ROWS": modisoft_period_rows(f) if f else "",
        "CITY_ROWS": modisoft_city_rows(f) if f else "",
        "ATTEMPT": attempt_note(),
    }
    body = chrome.render_body("pages/modisoft.html", built=built, f=f, prefix=PREFIX)
    doc = chrome.render_locked(title="Atlas — Modisoft", description="Every counter, one record each.",
                               active="modisoft", body=body, f=f, prefix=PREFIX)
    return doc, (503 if f is None or register_gap() else 200)


def retail_page(self):
    state = register_state()
    try:
        f = facts()
    except Exception:
        return page("section.html", title="Atlas — Retail & Business", description="Business types",
                    active="retail", state="offline", body="<p>Register unreachable.</p>", status=503)
    rows = "".join(
        f'<tr><td>{esc(b)}</td><td class="num">{num(total)}</td><td class="num">{num(open_n)}</td>'
        f'<td class="num">{pct(open_n / total * 100 if total else 0)}</td></tr>'
        for b, total, open_n in biz_rows(f)
    )
    body = fill(read("retail.html"), rows=rows, mapped=num(f["mapped"]), open=num(f["open"]),
                anchor=esc(nice_date(f["anchor"])))
    return page("retail.html", title="Atlas — Retail & Business",
                description="What trades where, read from the counter register.",
                active="retail", body=body, state=state, anchor=f["anchor"])


def geo_offline(self, key: str):
    """The land register did not answer: publish the door with an explicit gap."""
    s = SECTIONS[key]
    body = fill(read("section.html"), n=s["n"], h1=s["h1"], covers=esc(s["covers"]),
                needs=esc(s["needs"]),
                will="".join(f"<li>{esc(x)}</li>" for x in s["will"]),
                last=esc(nice_date(GEO_LAST_VERIFIED)))
    return page("section.html", title=f"Atlas — {s['label']}", description=s["covers"],
                active=key, body=body, state="offline")


def _county_rows(rows, key, limit=12):
    return sorted(rows, key=lambda r: -float(r.get(key) or 0))[:limit]


def parcels_page(self):
    try:
        g = geo_stats()
    except Exception:
        return geo_offline(self, "parcels")
    counties = g.get("counties") or []
    live = len([c for c in counties if c.get("n")])
    rows = "".join(
        f'<tr><td>{esc(c.get("nm"))}</td><td class="num">{num(c.get("n"))}</td>'
        f'<td class="num">{esc(c.get("county_fips"))}</td></tr>'
        for c in _county_rows(counties, "n"))
    body = fill(read("parcels.html"),
                parcels=num(g.get("parcels")), counties=num(live), owners=num(g.get("owners")),
                matches=num(g.get("matches")), rows=rows, last=esc(nice_date(GEO_LAST_VERIFIED)))
    return page("parcels.html", title="Atlas — Parcels",
                description="Every parcel the appraisal districts publish, county by county.",
                active="parcels", body=body, state="live", anchor=GEO_LAST_VERIFIED)


def market_page(self):
    try:
        g = geo_stats()
    except Exception:
        return geo_offline(self, "market")
    counties = g.get("counties") or []
    land = sum(float(c.get("land") or 0) for c in counties) / 100
    impr = sum(float(c.get("impr") or 0) for c in counties) / 100
    total = land + impr
    rows = "".join(
        f'<tr><td>{esc(c.get("nm"))}</td>'
        f'<td class="num">{money(float(c.get("land") or 0) / 100)}</td>'
        f'<td class="num">{money(float(c.get("impr") or 0) / 100)}</td>'
        f'<td class="num">{money(float(c.get("av") or 0) / 100)}</td></tr>'
        for c in _county_rows(counties, "av", 10))
    body = fill(read("market.html"), land=money(land), impr=money(impr), total=money(total),
                land_pct=pct(land / total * 100 if total else 0), rows=rows,
                parcels=num(g.get("parcels")), last=esc(nice_date(GEO_LAST_VERIFIED)))
    return page("market.html", title="Atlas — Market",
                description="Land and building value, parcel by parcel.",
                active="market", body=body, state="live", anchor=GEO_LAST_VERIFIED)


# The `v` contract (vault/Data & Endpoints.md): ten numbers, [net_sales, gross_profit]
# per period for live, yesterday, last_week, last_month, ytd. Indexing is
# periodIndex * 2 (+1 for gross profit), so YTD sales is v[8] and YTD GP is v[9].
# Wrong index renders $0 with no error — it was the first bug in the Atlas UI build.
V_YTD_SALES = 8
V_YTD_GP = 9
STORES_PER_PAGE = 100


def _v(s: dict, i: int):
    """One reading from the ten-number contract; None when the counter has no reading."""
    v = s.get("v") or []
    return v[i] if len(v) > i else None


def store_row_html(s: dict) -> str:
    """One counter as a table row: year to date from v[8], gross profit from v[9]."""
    closed = bool(s.get("closed"))
    chip = '<span class="chip warn">Closed</span>' if closed else '<span class="chip ok">Open</span>'
    biz = (s.get("biz") or "—").replace("  ", " ").strip() or "—"
    return (
        f'<tr><td><a href="{PREFIX}/store/{esc(key_path(s.get("key")))}">{esc(s.get("name"))}</a></td>'
        f'<td>{esc(s.get("city"))}</td><td>{esc(biz)}</td>'
        f'<td class="num">{esc(s.get("zip") or "—")}</td>'
        f'<td class="num">{money(_v(s, V_YTD_SALES))}</td>'
        f'<td class="num">{money(_v(s, V_YTD_GP))}</td>'
        f'<td>{chip}</td></tr>')


def stores_built(f: dict, q: str = "", page_no: int = 1) -> dict:
    """Every placeholder pages/stores.html declares, from the register.

    Server-paginated a hundred to a page: the register holds thousands of counters
    and the page never dumps them all.
    """
    rows_all = f["stores"]
    if q:
        needle = q.lower()
        rows_all = [s for s in rows_all
                    if needle in (s.get("name") or "").lower()
                    or needle in (s.get("city") or "").lower()
                    or needle in (s.get("zip") or "")]

    def sort_key(s):
        return (0 if not s.get("closed") else 1, -float(_v(s, V_YTD_SALES) or 0))

    rows_all = sorted(rows_all, key=sort_key)
    pages_total = max(1, (len(rows_all) + STORES_PER_PAGE - 1) // STORES_PER_PAGE)
    page_no = max(1, min(page_no, pages_total))
    chunk = rows_all[(page_no - 1) * STORES_PER_PAGE: page_no * STORES_PER_PAGE]
    tail = f"&q={esc(q)}" if q else ""
    prev_link = (f'<a href="{PREFIX}/stores?page={page_no - 1}{tail}">← Previous</a>'
                 if page_no > 1 else "")
    next_link = (f'<a href="{PREFIX}/stores?page={page_no + 1}{tail}">Next →</a>'
                 if page_no < pages_total else "")
    empty = ('<tr><td colspan="7">No counter matches that. Try a city, a street or a store number.</td></tr>'
             if not chunk else "")
    return {
        "ROWS": "".join(store_row_html(s) for s in chunk),
        "EMPTY": empty,
        "TOTAL": num(len(rows_all)),
        "SHOWN": num(len(chunk)),
        "OPEN": num(f.get("open") or 0),
        "Q": esc(q),
        "Q_NOTE": f' “{esc(q)}”' if q else "",
        "PAGE": num(page_no),
        "PAGES": num(pages_total),
        "PREV": prev_link,
        "NEXT": next_link,
    }


def stores_page(self, q: str = "", page_no: int = 1):
    """Door: every counter, one row each, on the locked chrome."""
    try:
        f = facts()
    except Exception:
        f = None
    built = stores_built(f, q, page_no) if f else {
        "ROWS": "", "TOTAL": "—", "SHOWN": "0", "OPEN": "—", "Q": esc(q),
        "Q_NOTE": f' “{esc(q)}”' if q else "", "PAGE": "1", "PAGES": "1",
        "PREV": "", "NEXT": "", "EMPTY": '<tr><td colspan="7">The register is unreachable; '
                                         'no counter rows are published.</td></tr>'}
    body = chrome.render_body("pages/stores.html", built=built, f=f, prefix=PREFIX)
    doc = chrome.render_locked(title="Atlas — all counters",
                               description="Every counter on the register, one row each.",
                               active="stores", body=body, f=f, prefix=PREFIX)
    return doc, (503 if f is None or register_gap() else 200)


# ── /cities ──────────────────────────────────────────────────────────────────
def city_league(f: dict) -> list[tuple[str, float, int]]:
    """One city, one row: [(city, ytd_sales, counters)] by sales desc.

    INCLUDE closed. Closing today is a trading-hour state, not a missing reading;
    filtering on it dropped Houston from 14.5% to 5.4% and the city count from 585
    to 186 in the homepage era. Skip only a missing city or a short reading.
    """
    agg: dict[str, list] = {}
    for s in f["stores"]:
        v = s.get("v") or []
        if len(v) < 9:
            continue
        # HOUSTON, Houston and houston are one city: collapse before counting.
        city = " ".join((s.get("city") or "").split()).title()
        if not city:
            continue
        a = agg.setdefault(city, [0.0, 0])
        a[0] += float(v[V_YTD_SALES] or 0)
        a[1] += 1
    return sorted(((c, x[0], x[1]) for c, x in agg.items()), key=lambda r: (-r[1], r[0]))


def _short_money(v) -> str:
    """Compact money for a narrow bar cell: $370.7M / $2.55B / $1,284,825."""
    try:
        n = float(v)
    except (TypeError, ValueError):
        return "—"
    if n >= 1e9:
        return f"${n / 1e9:,.2f}B"
    if n >= 1e6:
        return f"${n / 1e6:,.1f}M"
    return f"${n:,.0f}"


def _median(vals: list[float]) -> float:
    """Median of a list of numbers; 0.0 when there is nothing to take it of."""
    if not vals:
        return 0.0
    s = sorted(vals)
    mid = len(s) // 2
    return s[mid] if len(s) % 2 else (s[mid - 1] + s[mid]) / 2


CITY_BARS = 10


def cities_built(f: dict) -> dict:
    """Every placeholder pages/cities.html declares, from the register."""
    rows = city_league(f)
    totals = f.get("totals") or {}
    ytd_total = float((totals.get("ytd") or {}).get("sales") or 0)
    counted = sum(n for _, _, n in rows)

    def share(v: float) -> str:
        return pct(v / ytd_total * 100) if ytd_total else "—"

    top_city, top_ytd, top_n = rows[0] if rows else ("—", 0.0, 0)
    bars = ""
    if rows:
        peak = rows[0][1] or 1.0
        for i, (city, ytd, _n) in enumerate(rows[:CITY_BARS]):
            # Same markup as the locked dashboard bars: width as data-w (CSP drops
            # inline style), gradient as one of the five locked fill classes.
            w = max(2, min(100, int(round(ytd / peak * 100))))
            bars += (f'<div class="bar-row"><span class="name">{esc(city)}</span>'
                     f'<div class="bar-track"><div class="bar-fill ufill-{i % 5}" data-w="{w}"></div></div>'
                     f'<span class="val">{_short_money(ytd)}</span></div>')
    body_rows = "".join(
        f'<tr><td class="num">{i}</td><td>{esc(city)}</td><td class="num">{num(n)}</td>'
        f'<td class="num">{money(ytd)}</td><td class="num">{share(ytd)}</td>'
        f'<td><span class="chip ok">Counted</span></td></tr>'
        for i, (city, ytd, n) in enumerate(rows, 1))
    empty = ('<tr><td colspan="6">The register returned no city readings; '
             'no city rows are published.</td></tr>' if not body_rows else "")
    return {
        "ROWS": body_rows,
        "BARS": bars,
        "EMPTY": empty,
        "TOTAL": num(counted),
        "CITY_COUNT": num(len(rows)),
        "YTD_TOTAL": money(ytd_total),
        "TOP_CITY": esc(top_city),
        "TOP_SHARE": share(top_ytd),
        "MEDIAN": money(_median([r[1] for r in rows])),
    }


def cities_page(self):
    """City league: every city, one row, aggregated from the register."""
    try:
        f = facts()
    except Exception:
        f = None
    built = cities_built(f) if f else {
        "ROWS": "", "BARS": "", "TOTAL": "—", "CITY_COUNT": "—", "YTD_TOTAL": "—",
        "TOP_CITY": "—", "TOP_SHARE": "—", "MEDIAN": "—",
        "EMPTY": '<tr><td colspan="6">The register is unreachable; no city rows are published.</td></tr>',
    }
    body = chrome.render_body("pages/cities.html", built=built, f=f, prefix=PREFIX)
    doc = chrome.render_locked(title="Atlas — cities",
                               description="Where the money is, city by city, on the counter register.",
                               active="cities", body=body, f=f, prefix=PREFIX)
    return doc, (503 if f is None or register_gap() else 200)


# ── /coverage ────────────────────────────────────────────────────────────────
# Live bucket labels, in order. (label, low, high) inclusive age in days.
COVERAGE_BUCKETS = (
    ("Same day", 0, 0),
    ("1–2 days behind", 1, 2),
    ("3–7 days behind", 3, 7),
    ("8–14 days behind", 8, 14),
    ("15–30 days behind", 15, 30),
    ("31–90 days behind", 31, 90),
    ("More than 90 days behind", 91, None),
)
NEVER_LABEL = "No anchor date"


def coverage_buckets(f: dict) -> list[tuple[str, int, str]]:
    """[(label, counters, chip)] partitioning facts()["stores"] by anchor age.

    Source is the register payload ONLY — /api/coverage is not called (intel 8096
    answers 503). Closed is never a filter here: freshness and trading hours are
    different questions. A missing anchor is the never-read bucket, not a zero.
    """
    stores = f.get("stores") or []
    anchor_max = f.get("anchor") or ""
    try:
        newest = datetime.date.fromisoformat(str(anchor_max)[:10])
    except ValueError:
        newest = None
    counts: dict[str, int] = {label: 0 for label, _lo, _hi in COVERAGE_BUCKETS}
    counts[NEVER_LABEL] = 0
    for s in stores:
        raw = s.get("anchor")
        if not raw or newest is None:
            counts[NEVER_LABEL] += 1
            continue
        try:
            age = (newest - datetime.date.fromisoformat(str(raw)[:10])).days
        except ValueError:
            counts[NEVER_LABEL] += 1
            continue
        if age < 0:
            age = 0
        for label, lo, hi in COVERAGE_BUCKETS:
            if age >= lo and (hi is None or age <= hi):
                counts[label] += 1
                break
        else:
            counts[NEVER_LABEL] += 1

    out = []
    for label, _lo, _hi in COVERAGE_BUCKETS:
        chip = "ok" if label == "Same day" else "warn"
        out.append((label, counts[label], chip))
    out.append((NEVER_LABEL, counts[NEVER_LABEL], "warn"))
    return out


def coverage_built(f: dict) -> dict:
    """Every placeholder pages/coverage.html declares, from the register."""
    stores = f.get("stores") or []
    buckets = coverage_buckets(f)
    total = len(stores)
    newest_n = buckets[0][1]

    def share(n: int) -> str:
        return pct(n / total * 100) if total else "—"

    peak = max((n for _l, n, _c in buckets), default=0) or 1
    bars = ""
    for i, (label, n, _chip) in enumerate(buckets):
        w = max(2, min(100, int(round(n / peak * 100))))
        bars += (f'<div class="bar-row"><span class="name">{esc(label)}</span>'
                 f'<div class="bar-track"><div class="bar-fill ufill-{i % 5}" data-w="{w}"></div></div>'
                 f'<span class="val">{num(n)}</span></div>')
    body_rows = "".join(
        f'<tr><td>{esc(label)}</td><td class="num">{num(n)}</td>'
        f'<td class="num">{share(n)}</td><td><span class="chip {chip}">{esc(label)}</span></td></tr>'
        for label, n, chip in buckets)
    empty = ('<tr><td colspan="4">The register returned no counters; '
             'no coverage rows are published.</td></tr>' if not total else "")
    return {
        "ROWS": body_rows,
        "BARS": bars,
        "EMPTY": empty,
        "TOTAL": num(total),
        "NEWEST": num(newest_n),
        "TRAILING": num(total - newest_n),
    }


def coverage_page(self):
    """How fresh the estate is: every counter in exactly one anchor bucket."""
    try:
        f = facts()
    except Exception:
        f = None
    built = coverage_built(f) if f else {
        "ROWS": "", "BARS": "", "TOTAL": "—", "NEWEST": "—", "TRAILING": "—",
        "EMPTY": '<tr><td colspan="4">The register is unreachable; no coverage rows are published.</td></tr>',
    }
    body = chrome.render_body("pages/coverage.html", built=built, f=f, prefix=PREFIX)
    doc = chrome.render_locked(title="Atlas — coverage",
                               description="How fresh every counter's last reading is.",
                               active="coverage", body=body, f=f, prefix=PREFIX)
    return doc, (503 if f is None or register_gap() else 200)


# ── /items ───────────────────────────────────────────────────────────────────
# The register publishes top movers per counter, never a SKU catalogue. /api/items.json
# is ~1.7 MB, so it is fetched once through upstream_json's TTL cache and flattened in
# memory; no row triggers a fetch. State shape and the flatten rule are pinned to
# tests/contracts.md §3 (measured against the live /items page: leading row +0.9%,
# then +126.1, −4.1, −11.3).
ITEMS_TOP = 200


def items_flatten(payload: dict) -> list[dict]:
    """Rank items by revenue from the per-store movement rows (contracts.md §3).

    Rule, in order: walk every (store_key, rows) in per_store; group by the EXACT
    name (no case-fold); revenue/units sum; stores is the row count, not distinct
    keys; prior is recovered as revenue/(1 + pct/100) whenever pct_change is not
    None and > -100; keep only names that also appear in items[] AND whose summed
    revenue agrees with items[].revenue within $1; change is recomputed from those
    sums, never items[].delta_pct; sort by revenue desc and cap at 200.

    An item absent from items[] is dropped rather than ranked, because that is what
    makes the table ≤200 rows without inventing a ranking of 8,646 names.
    """
    ranked = payload.get("items") or []
    per_store = payload.get("per_store") or {}
    keep = {it.get("name"): it for it in ranked if it.get("name")}
    if not keep:
        return []

    agg: dict[str, list] = {}
    for rows in per_store.values():
        for row in rows or []:
            name = row.get("name")
            if name not in keep:
                continue
            rev = float(row.get("revenue") or 0)
            a = agg.setdefault(name, [0.0, 0.0, 0, 0.0])  # revenue, units, rows, prior
            a[0] += rev
            a[1] += float(row.get("units") or 0)
            a[2] += 1
            p = row.get("pct_change")
            if p is not None and float(p) > -100:
                a[3] += rev / (1 + float(p) / 100)

    out = []
    for name, it in keep.items():
        a = agg.get(name)
        if not a:
            continue
        # build_sku drops names whose summed revenue disagrees with the ranking row.
        if abs(a[0] - float(it.get("revenue") or 0)) > 1:
            continue
        change = (a[0] - a[3]) / a[3] * 100 if a[3] else None
        out.append({"name": name, "revenue": a[0], "units": a[1],
                    "stores": a[2], "change": change})
    out.sort(key=lambda r: -r["revenue"])
    return out[:ITEMS_TOP]


def _change_cell(v) -> str:
    """+0.9% / −4.1% / blank. Blank, never 0.0%, when no prior figure exists."""
    if v is None:
        return ""
    try:
        return f"{float(v):+.1f}%"
    except (TypeError, ValueError):
        return ""


def items_built(payload: dict, f: dict | None = None) -> dict:
    """Every placeholder pages/items.html declares, from the items payload only.

    Counters covered is meta.stores_with_items and the denominator is
    meta.stores_total — the items publisher's own pair (2,485), never merged with
    the dashboard's `mapped` (2,481): mixing the two denominators is the trap
    contracts.md §3 flags.
    """
    meta = payload.get("meta") or {}
    rows = items_flatten(payload)
    covered_n = int(meta.get("stores_with_items") or 0)
    total_n = int(meta.get("stores_total") or 0)
    coverage = pct(covered_n / total_n * 100) if total_n else "—"

    body_rows = ""
    for i, r in enumerate(rows, 1):
        body_rows += (f'<tr><td class="num">{i}</td><td>{esc(r["name"])}</td>'
                      f'<td class="num">{money(r["revenue"])}</td>'
                      f'<td class="num">{num(r["units"])}</td>'
                      f'<td class="num">{_change_cell(r["change"])}</td>'
                      f'<td class="num">{num(r["stores"])}</td></tr>')
    if not rows:
        empty = ('<tr><td colspan="6">The items register returned no ranked rows; '
                 'nothing is published rather than a guess.</td></tr>')
    else:
        empty = ""
    lead = rows[0] if rows else None
    return {
        "ROWS": body_rows,
        "EMPTY": empty,
        "RANKED": num(len(rows)),
        "COVERED": num(covered_n),
        "STORES_TOTAL": num(total_n),
        "COVERAGE": coverage,
        "NAMES": num(meta.get("items")),
        "LEADING": esc(lead["name"]) if lead else "—",
        "LEADING_REV": money(lead["revenue"]) if lead else "—",
    }


items_gap = [
    ("ROWS", '<tr><td colspan="6">The items register is unreachable; no item rows are published.</td></tr>'),
    ("EMPTY", ""), ("RANKED", "—"), ("COVERED", "—"), ("STORES_TOTAL", "—"),
    ("COVERAGE", "—"), ("NAMES", "—"), ("LEADING", "—"), ("LEADING_REV", "—"),
]
ITEMS_GAP = dict(items_gap)


def items_page(self):
    """Top movers by revenue: one fetch, flattened in memory, ≤200 rows."""
    try:
        payload = upstream_json("/api/items.json")
        built = items_built(payload)
    except Exception:
        payload, built = None, dict(ITEMS_GAP)
    try:
        f = facts()
    except Exception:
        f = None
    body = chrome.render_body("pages/items.html", built=built, f=f, prefix=PREFIX)
    doc = chrome.render_locked(title="Atlas — items",
                               description="What individual items actually sell: top movers by revenue.",
                               active="items", body=body, f=f, prefix=PREFIX)
    return doc, 200  # items failure is a labelled gap, never a 5xx (task spec)


def sitemap_doc(self) -> str:
    base = "https://atlas.manisahome.com"
    paths = ["/", "/homes", "/retail", "/market", "/modisoft", "/parcels", "/stores", "/items", "/cities", "/coverage", "/about", "/contact"]
    try:
        f = facts()
        paths += [f"/store/{key_path(s.get('key'))}" for s in f["stores"] if s.get("key")]
    except Exception:
        pass
    urls = "".join(f"<url><loc>{base}{p}</loc></url>" for p in paths)
    return ('<?xml version="1.0" encoding="UTF-8"?>'
            '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">' + urls + "</urlset>")


def search_page(self, q: str):
    results = []
    if q:
        try:
            data = upstream_json("/api/search?q=" + urllib.parse.quote(q))
            results = data.get("results") or []
        except Exception:
            results = []
    rows = "".join(
        f'<tr><td><a href="{PREFIX}/store/{esc(key_path(r.get("key")))}">{esc(r.get("name"))}</a></td>'
        f'<td>{esc(r.get("city"))}</td><td class="num">{esc(r.get("key"))}</td></tr>'
        for r in results
    )
    if q and not rows:
        rows = '<tr><td colspan="3">No counter matches that. Try a city, a street or a store number.</td></tr>'
    # Empty q is the form only: no heading, no table, no phantom "0 results".
    parts = []
    if q:
        parts.append(f'<section class="section"><div class="eyebrow">{num(len(results))} results</div>'
                     f'<h2 class="u240bf92">Matched on name, city or counter key.</h2></section>')
        parts.append('<section class="bento"><div class="card ucc781ba reveal">'
                     "<table><thead><tr><th>Counter</th><th>City</th>"
                     '<th class="num">Key</th></tr></thead>'
                     f"<tbody>{rows}</tbody></table></div></section>")
    body = chrome.render_body("pages/search.html", built={"Q": esc(q), "RESULTS": "".join(parts)},
                              f=None, prefix=PREFIX)
    doc = chrome.render_locked(title=f"Atlas — search “{q}”" if q else "Atlas — search",
                               description="Search the counter register.",
                               active="", body=body, f=None, prefix=PREFIX)
    return doc, (503 if register_gap() else 200)


def not_found_page() -> tuple[str, int]:
    """404 on the same chrome: one wrap in render_locked, no new 404 design."""
    body = ('<section class="section"><p class="eyebrow">404</p>'
            '<h1>That page is <em>not on the sheet.</em></h1>'
            f'<p class="lede"><a href="{PREFIX}/">Back to the register →</a></p></section>')
    try:
        f = facts()
    except Exception:
        f = None
    return chrome.render_locked(title="Atlas — not found", description="Not found",
                                active="", body=body, f=f, prefix=PREFIX), 404


def _store_key(key) -> str:
    """Public URL is cc_sid; the metrics endpoint reads a cc_sid.json file.

    vault/Data & Endpoints.md: a colon returns {"error":"not found"}, so the key is
    normalised to the underscore form before it is put on the wire.
    """
    return (key or "").replace(":", "_")


def store_period_rows(periods: dict) -> str:
    return "".join(
        f'<tr><td>{esc(PERIOD_LABEL.get(k, k))}</td><td class="num">{money((v or {}).get("sales"))}</td>'
        f'<td class="num">{money((v or {}).get("gp"))}</td><td class="num">{pct((v or {}).get("gp_pct"))}</td>'
        f'<td class="num">{num((v or {}).get("units"))}</td>'
        f'<td class="mono">{esc((v or {}).get("period_start"))} → {esc((v or {}).get("period_end"))}</td></tr>'
        for k, v in periods.items() if isinstance(v, dict)
    )


def store_dept_rows(live: dict) -> tuple[str, str]:
    """Top ten department lines + the remainder + the period total.

    Returns (body rows, the period label those lines belong to).
    """
    label = PERIOD_LABEL.get(live.get("_period") or "", live.get("_period") or "year to date")
    depts_all = sorted(live.get("departments") or [], key=lambda d: -float(d.get("sales") or 0))
    top = depts_all[:10]
    dsum = sum(float(d.get("sales") or 0) for d in top)
    total = float(live.get("sales") or 0)
    rest = total - dsum
    rows = "".join(
        f'<tr><td>{esc(d.get("department"))}</td><td class="num">{money(d.get("sales"))}</td>'
        f'<td class="num">{pct(d.get("share"))}</td></tr>'
        for d in top
    )
    if top and rest > 0.5:
        rows += (f'<tr class="rest"><td>Other lines ({max(0, len(depts_all) - len(top))})</td>'
                 f'<td class="num">{money(rest)}</td><td class="num">—</td></tr>'
                 f'<tr class="rest"><td>Period total</td><td class="num">{money(total)}</td>'
                 '<td class="num">—</td></tr>')
    return rows, label


def store_built(rec: dict) -> dict:
    """Every placeholder pages/store.html declares, from one metric record."""
    periods = {k: v for k, v in (rec.get("periods") or {}).items() if isinstance(v, dict)}
    live_key = "ytd" if "ytd" in periods else ("last_month" if "last_month" in periods else "")
    live = dict(periods.get(live_key) or {})
    live["_period"] = live_key
    dept_rows, dept_label = store_dept_rows(live)

    def card(period_key: str, field: str) -> str:
        v = periods.get(period_key)
        return money(v.get(field)) if v else "—"

    ytd = periods.get("ytd") or {}
    return {
        "NAME": esc(rec.get("name") or "Unnamed counter"),
        "CITY": esc(rec.get("city") or "—"),
        "BIZ": esc((rec.get("biz") or "Declared type not published").replace("  ", " ").strip()),
        "KEY": esc(_store_key(rec.get("key"))),
        "LAT": esc(rec.get("lat") if rec.get("lat") is not None else "—"),
        "LON": esc(rec.get("lon") if rec.get("lon") is not None else "—"),
        "ANCHOR": esc(nice_date(rec.get("anchor_date"))),
        "STATE_CHIP": ('<span class="chip warn">Closed</span>' if rec.get("closed")
                       else '<span class="chip ok">Open</span>'),
        "OPEN_LABEL": "marked closed by the register" if rec.get("closed") else "not marked closed",
        # Cards: latest day, last 30, YTD margin — all from the record's own periods.
        "LATEST": card("live", "sales"),
        "LAST30": card("last_month", "sales"),
        "MARGIN": pct(ytd.get("gp_pct")),
        "PERIOD_ROWS": store_period_rows(periods),
        "DEPT_ROWS": dept_rows,
        "DEPT_PERIOD": esc(dept_label),
    }


def store_page(self, key: str):
    if not re.fullmatch(r"\d{3,8}[:_]\d{1,6}", key or ""):
        return not_found_page()
    wire = _store_key(key)
    try:
        rec = upstream_json(f"/api/store/{wire}.json")
    except Exception:
        return not_found_page()
    if not isinstance(rec, dict) or not rec or rec.get("error"):
        return not_found_page()
    body = chrome.render_body("pages/store.html", built=store_built(rec), f=None, prefix=PREFIX)
    doc = chrome.render_locked(title=f"Atlas — {rec.get('name') or 'counter'}",
                               description="One counter record: sales and gross profit by period.",
                               active="", body=body, f=None, prefix=PREFIX)
    return doc, 200


def about_page(self):
    """Method page: static copy, glance figures from the register (never literals)."""
    try:
        f = facts()
    except Exception:
        f = None
    built = dashboard.glance({
        "stores": (f or {}).get("stores") or [],
        "mapped": (f or {}).get("mapped") or 0,
    })
    body = chrome.render_body("pages/about.html", built=built, f=f, prefix=PREFIX)
    doc = chrome.render_locked(title="Atlas — about",
                               description="What Atlas reads, and what it does not claim.",
                               active="about", body=body, f=f, prefix=PREFIX)
    return doc, (503 if register_gap() else 200)


def contact_page(self, sent: bool = False, error: str = ""):
    body = fill(read("contact.html"), action=f"{PREFIX}/contact", sent="1" if sent else "",
                error=esc(error))
    return page("contact.html", title="Atlas — request access", description="Ask for access to the register.",
                active="", body=body)


ERRORS = {
    "name": "A name is needed on the request.",
    "email": "That email address does not look complete.",
    "message": "Say a little more — eight characters at least.",
    "rate": "Too many requests from this address in the last hour.",
}

EMAIL_RE = re.compile(r"^[^@\s]+@[^@\s]+\.[A-Za-z]{2,}$")


def init_db() -> None:
    d = os.path.dirname(DB_PATH)
    if d:
        os.makedirs(d, exist_ok=True)
    con = sqlite3.connect(DB_PATH)
    con.execute("""CREATE TABLE IF NOT EXISTS inquiries(
        id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT, email TEXT, county TEXT,
        reason TEXT, message TEXT, ip TEXT, created_at TEXT DEFAULT CURRENT_TIMESTAMP)""")
    con.commit()
    con.close()


def rate_ok(ip: str, limit: int = 5, window: int = 3600) -> bool:
    con = sqlite3.connect(DB_PATH)
    n = con.execute("SELECT count(*) FROM inquiries WHERE ip=? AND created_at > datetime('now', ?)",
                    (ip, f"-{window} seconds")).fetchone()[0]
    con.close()
    return n < limit


def save_inquiry(name, email, county, reason, message, ip) -> int:
    con = sqlite3.connect(DB_PATH)
    cur = con.execute("INSERT INTO inquiries(name,email,county,reason,message,ip) VALUES(?,?,?,?,?,?)",
                      (name, email, county, reason, message, ip))
    con.commit()
    rowid = int(cur.lastrowid or 0)
    con.close()
    return rowid


class Handler(BaseHTTPRequestHandler):
    server_version = "atlas-frontend"
    sys_version = ""

    def _headers(self, code: int, ctype: str, length: int, cache: str = "no-store") -> None:
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(length))
        self.send_header("Cache-Control", cache)
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "strict-origin-when-cross-origin")
        self.send_header("X-Frame-Options", "DENY")
        self.send_header("Content-Security-Policy",
                         "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; "
                         "img-src 'self' data:; form-action 'self'; frame-ancestors 'none'; base-uri 'none'")
        self.end_headers()

    def _html(self, doc: str, code: int = 200) -> None:
        raw = doc.encode()
        self._headers(code, "text/html; charset=utf-8", len(raw))
        self.wfile.write(raw)

    def _json(self, payload: dict, code: int = 200) -> None:
        raw = json.dumps(payload).encode()
        self._headers(code, "application/json", len(raw))
        self.wfile.write(raw)

    def _redirect(self, location: str, code: int = 303) -> None:
        self.send_response(code)
        self.send_header("Location", location)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def log_message(self, format, *args):
        log(f'{self.address_string()} {format % args}')

    def do_HEAD(self):
        self.do_GET(head=True)

    def do_GET(self, head: bool = False):
        parsed = urllib.parse.urlparse(self.path)
        raw = parsed.path or "/"
        q = urllib.parse.parse_qs(parsed.query)
        if raw == "/healthz":
            return self.health()
        if PREFIX:
            if raw == PREFIX:
                return self._redirect(PREFIX + "/", 301)
            if raw == PREFIX + "/":
                path = "/"
            elif raw.startswith(PREFIX + "/"):
                path = raw[len(PREFIX):]
            elif raw == "/":
                return self._redirect(PREFIX + "/", 302)
            else:
                return self.not_found()
            path = path.rstrip("/") or "/"
        else:
            path = raw.rstrip("/") or "/"

        if path.startswith("/assets/"):
            return self.static(path[len("/assets/"):])
        if path == "/internal/warm":
            # Called by the 06:00 overview job after the register is rebuilt. Loopback only:
            # dropping the cache is cheap but it should never be reachable from the internet.
            if self.client_address[0] not in ("127.0.0.1", "::1"):
                return self.not_found()
            with _lock:
                _cache.clear()
            log("cache cleared by internal warm")
            return self._json({"ok": True, "cleared": True})
        if path in LEGACY:
            return self._redirect(PREFIX + LEGACY[path], 301)
        if path.startswith("/stores/"):
            slug = path[len("/stores/"):].removesuffix(".html")
            target = slug_index().get(slug)
            return self._redirect(PREFIX + (f"/store/{key_path(target)}" if target else "/stores"), 301)
        if path == "/sitemap.xml":
            return self.sitemap()
        if path == "/stores":
            doc, code = stores_page(self, (q.get("q") or [""])[0].strip(),
                                    int((q.get("page") or ["1"])[0] or 1))
        elif path == "/":
            doc, code = home_page(self)
        elif path in ("/homes", "/retail", "/market", "/modisoft", "/parcels"):
            doc, code = section_page(self, path[1:])
        elif path == "/search":
            doc, code = search_page(self, (q.get("q") or [""])[0].strip())
        elif path == "/cities":
            doc, code = cities_page(self)
        elif path == "/coverage":
            doc, code = coverage_page(self)
        elif path == "/items":
            doc, code = items_page(self)
        elif path.startswith("/store/"):
            doc, code = store_page(self, path[len("/store/"):])
        elif path == "/about":
            doc, code = about_page(self)
        elif path == "/contact":
            doc, code = contact_page(self, sent="sent" in q, error=(q.get("error") or [""])[0])
        else:
            return self.not_found()
        return self._html(doc, code)

    def do_POST(self):
        parsed = urllib.parse.urlparse(self.path)
        target = parsed.path.rstrip("/")
        if PREFIX and target.startswith(PREFIX):
            target = target[len(PREFIX):] or "/"
        if target != "/contact":
            return self.not_found()
        length = int(self.headers.get("Content-Length") or 0)
        if length <= 0 or length > 20000:
            return self._redirect(PREFIX + "/contact?error=message")
        form = urllib.parse.parse_qs(self.rfile.read(length).decode("utf-8", "replace"))
        field = lambda k: (form.get(k) or [""])[0].strip()[:400]
        ip = self.client_address[0]
        if not rate_ok(ip):
            return self._redirect(PREFIX + "/contact?error=rate")
        if field("website"):
            return self._redirect(PREFIX + "/contact?sent=1")
        name, email = field("name"), field("email")
        message = (form.get("message") or [""])[0].strip()[:4000]
        if not name:
            return self._redirect(PREFIX + "/contact?error=name")
        if not EMAIL_RE.match(email):
            return self._redirect(PREFIX + "/contact?error=email")
        if len(message) < 8:
            return self._redirect(PREFIX + "/contact?error=message")
        rowid = save_inquiry(name, email, field("county"), field("reason"), message, ip)
        log(f"inquiry #{rowid} stored")
        return self._redirect(PREFIX + "/contact?sent=1")

    def static(self, rel: str):
        safe = os.path.normpath(rel).lstrip("/")
        if safe.startswith("..") or "/../" in safe:
            return self.not_found()
        full = os.path.join(STATIC, safe)
        if not os.path.isfile(full):
            return self.not_found()
        ctype = {"css": "text/css; charset=utf-8", "js": "text/javascript; charset=utf-8",
                 "svg": "image/svg+xml", "woff2": "font/woff2"}.get(safe.rsplit(".", 1)[-1], "application/octet-stream")
        with open(full, "rb") as fh:
            raw = fh.read()
        self._headers(200, ctype, len(raw), cache="public, max-age=86400")
        self.wfile.write(raw)

    def sitemap(self):
        raw = sitemap_doc(self).encode()
        self._headers(200, "application/xml", len(raw), cache="public, max-age=3600")
        self.wfile.write(raw)

    def health(self):
        state = register_state()
        try:
            f = facts()
            payload = {"ok": True, "service": "atlas-frontend", "data_source": state,
                       "upstream": UPSTREAM, "mapped": f["mapped"], "cities": f["cities"],
                       "anchor_max": f["anchor"], "geo": geo_state(),
                       "geo_last_verified": GEO_LAST_VERIFIED}
        except Exception as exc:
            payload = {"ok": False, "service": "atlas-frontend", "data_source": "offline",
                       "upstream": UPSTREAM, "error": str(exc)[:160]}
        self._json(payload, 200 if payload["ok"] else 503)

    def not_found(self):
        body = '<h1>That page is not on the sheet.</h1><p><a href="%s/">Back to the register</a></p>' % PREFIX
        doc, _ = page("404.html", title="Atlas — not found", description="Not found", active="",
                      body=body, state="live", status=404)
        self._html(doc, 404)


def warm_forever() -> None:
    while True:
        time.sleep(max(15.0, CACHE_TTL * 0.6))
        try:
            register()
        except Exception as exc:
            log(f"warm failed: {exc}")
        try:
            geo_stats()
        except Exception as exc:
            log(f"geo warm failed: {exc}")


def main() -> int:
    init_db()
    threading.Thread(target=warm_forever, daemon=True).start()
    httpd = ThreadingHTTPServer((BIND, PORT), Handler)
    log(f"atlas frontend on http://{BIND}:{PORT} → {UPSTREAM}")
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        pass
    return 0


if __name__ == "__main__":
    sys.exit(main())
