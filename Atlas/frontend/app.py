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

import datetime as dt
import glob
import html
import dashboard
import dashboard_v2
import maplinks as _maps
import shellpage
import shellpage_v2
import hashlib
import json
import gzip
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

UPSTREAM = os.environ.get("ATLAS_UPSTREAM", "http://127.0.0.1:8091").rstrip("/")
PORT = int(os.environ.get("ATLAS_PORT", "8101"))
BIND = os.environ.get("ATLAS_BIND", "127.0.0.1")
DB_PATH = os.environ.get("ATLAS_DB", "/var/lib/atlas/frontend.sqlite3")
PREFIX = os.environ.get("ATLAS_PREFIX", "").rstrip("/")
# Legacy generated pages from the earlier build; published only as a method
# footnote so the three counter counts are never confused for one another.
def legacy_count() -> int:
    """Pages left on disk by the retired static build.

    Was a typed constant (2850) that matched nothing: the directory holds 2,496 .html
    files. Counted rather than asserted, and it degrades to 0 if the directory is gone
    instead of preserving a figure for a build that no longer exists.
    """
    # No bare except here: an exception means the count could not be taken, and publishing
    # 0 would read as "the build left nothing behind". Walk, and let a real failure surface
    # as None so the page can say the measure is unavailable.
    if not os.path.isdir(LEGACY_DIR):
        return None
    return sum(1 for _r, _d, files in os.walk(LEGACY_DIR)
               for f in files if f.endswith(".html"))


LEGACY_DIR = "/opt/atlas/site"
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


# ── formatting ───────────────────────────────────────────────────────────────
def esc(v) -> str:
    return html.escape("" if v is None else str(v))


def num(v) -> str:
    try:
        return f"{int(float(v)):,}"
    except (TypeError, ValueError):
        return "—"


def qint(q, key, default=1, lo=1, hi=None):
    """Read a numeric query parameter without ever raising.

    The query string is attacker-controlled: /stores?page=abc reached a bare int()
    and 502'd the whole page; so did page=3.5 and every other non-integer. A value
    that will not parse falls back to `default`, and the result is clamped to
    [lo, hi] so an absurd page number degrades to a real page instead of an error.
    Only the first occurrence of a repeated key is read, which is what every
    caller of parse_qs here already assumes.
    """
    try:
        out = int(str((q.get(key) or [""])[0]).strip())
    except (TypeError, ValueError, IndexError):
        out = default
    if out < lo:
        out = lo
    if hi is not None and out > hi:
        out = hi
    return out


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


def city_name(s) -> str:
    """One city, one spelling. The register stores whatever the operator typed —
    "HOUSTON", "Houston", "Missouri city" — and stray whitespace, so a raw set()
    counts 836 spellings for 585 actual places. Collapse whitespace, then title-case.
    Defined once so every page groups identically."""
    return " ".join((s.get("city") or "").split()).title()


# ── derived register facts (all computed from the payload, never stored) ─────
def dept_lines() -> dict:
    """Distinct department-line counts, computed by txstore/export_lines.py.

    Never typed by hand: the figure depends on which counters are in scope, and a
    hand-typed value silently goes stale as the estate grows.
    """
    try:
        with open(os.path.join(HERE, "dept_lines.json"), encoding="utf-8") as fh:
            return json.load(fh)
    except Exception:
        return {}


def _nonzero_reporting(stores) -> int:
    """Counters that reported at least one NON-ZERO figure in any period.

    meta.with_metrics counts any slot that is not None (2,465), which includes counters
    that reported a literal 0.00. The /coverage tile promised "at least one non-zero
    figure", so it now counts that, and the two figures are no longer interchangeable.
    """
    n = 0
    for st in stores:
        v = st.get("v") or []
        if any(x not in (None, 0) for x in v):
            n += 1
    return n


def facts() -> dict:
    d = register()
    meta = d.get("meta") or {}
    stores = d.get("stores") or []
    cities = {city_name(s) for s in stores if city_name(s)}
    # `closed` is a discovery-census artifact, not a trading state (measured
    # 2026-11-03: 1,946 stores flagged closed reported real sales). The builder
    # normalises this into meta.open; recomputing from the raw flag here silently
    # overrode that fix and kept the page at "462 trading now". Only fall back to
    # the flag for artifacts predating meta.open.
    open_now = meta.get("open")
    if open_now is None:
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
        if len(v) < 9:
            continue
        city = city_name(s)
        if not city:
            continue
        # The register stores whatever the operator typed: HOUSTON, Houston and houston
        # were three separate city totals. One city, one row.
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
        # Owner decision 2026-11-01: /homes is deferred to a later build, so the
        # headline is restored to its original wording and left untouched.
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


def _theme_href(handler, current: str) -> str:
    """Link back to the page the reader is on, carrying the opposite theme."""
    try:
        here = handler.path.split("?")[0]
    except Exception:
        here = f"{PREFIX}/"
    if not here.startswith("/"):
        here = f"{PREFIX}/"
    target = "light" if current == "dark" else "dark"
    return f"{PREFIX}/theme?set={target}&to={urllib.parse.quote(here, safe='/')}"


def canonical_url(handler) -> str:
    """Absolute URL of the page being served, query string dropped.

    Bug 5 (2026-11-01): og:url has to name this page, not the site, and `page()`
    already receives the handler, so it is read from the request rather than passed
    down by every one of the twenty-odd page builders. Falls back to the site root
    when there is no request (offline render, tests).
    """
    base = "https://atlas.manisahome.com"
    try:
        here = urllib.parse.urlsplit(handler.path).path or "/"
    except Exception:
        here = "/"
    if not here.startswith("/"):
        here = "/" + here
    if PREFIX and here.startswith(PREFIX):
        here = here[len(PREFIX):] or "/"
    if here != "/" and not here.endswith("/") and "." not in here.rsplit("/", 1)[-1]:
        here += "/"
    return base + here


def _asset_v(name: str) -> str:
    """Short content hash for cache-busting. Long max-age on /assets/ is only safe
    once the URL changes whenever the bytes do (measured failure: a theme added to
    app.css stayed invisible because browsers held the old copy for a day)."""
    try:
        with open(os.path.join(HERE, "assets", name), "rb") as fh:
            return hashlib.sha1(fh.read()).hexdigest()[:10]
    except Exception:
        return "0"


def _theme(handler) -> str:
    """light | dark, from the ?theme= switch or the persisted cookie.

    Default is light: an existing reader's site must not change appearance
    because a theme system was added. The switch sets the cookie and redirects
    back to the same path, so the URL stays clean and the choice survives.
    """
    try:
        cookie = handler.headers.get("Cookie") or ""
    except Exception:
        cookie = ""
    pref = ""
    for part in cookie.split(";"):
        k, _, v = part.strip().partition("=")
        if k == "atlas_theme":
            pref = v.strip().lower()
    return "dark" if pref == "dark" else "light"


AUTH_ME = "http://127.0.0.1:8092/auth/me"


def _current_account(handler, timeout=1.2):
    """Who is signed in, resolved server-side.

    The page and the auth service share atlas.manisahome.com, so the browser sends
    atlas_session with every frontend request. Ask auth to validate it rather than reading the
    DB from here: one source of truth for session expiry, revocation and disabled accounts.

    Any failure returns None. The shell then renders an empty slot, never a guessed one.
    """
    try:
        raw = (handler.headers.get("Cookie") or "") if handler else ""
    except Exception:
        return None
    tok = ""
    for part in raw.split(";"):
        k, _, v = part.strip().partition("=")
        if k == "atlas_session":
            tok = v.strip()
            break
    if not tok:
        return None
    try:
        req = urllib.request.Request(
            AUTH_ME, headers={"Cookie": "atlas_session=" + tok, "Accept": "application/json"})
        with urllib.request.urlopen(req, timeout=timeout) as r:
            if r.status != 200:
                return None
            data = json.loads(r.read().decode("utf-8"))
        return (data or {}).get("user")
    except Exception:
        return None

ADMIN_ROLES = ("owner", "admin")


def is_admin(handler) -> bool:
    """True only for a signed-in owner or admin account.

    Store identity (key + coordinates) is withheld from ordinary users; this is the
    single predicate that decides it, so the store page and the map can never
    disagree about who counts as an admin. Resolved server-side through the auth
    service - never from a client-supplied marker. Any failure, timeout or missing
    session reads as not-admin, which is the safe direction: a broken auth service
    makes the fields disappear, it never leaks them.
    """
    try:
        acct = _current_account(handler)
        return bool(acct) and (acct.get("role") or "") in ADMIN_ROLES
    except Exception:
        return False


# ── redesign: editorial header for inner pages ──────────────────────────────
# Fragments open with <p class="eyebrow">..</p><h1>..</h1> and were dropped into
# the old shell's body slot. The redesign gives that header its own band, so those
# two leading elements are lifted into .ph. Matched on the fragment's own markup,
# so no per-page template edit is needed and a copy change cannot break it.
_EYEBROW_RE = re.compile(r'\s*<p class="eyebrow">(.*?)</p>\s*', re.S)
_H1_RE = re.compile(r'\s*<h1[^>]*>(.*?)</h1>\s*', re.S)


def _ph(body):
    """Wrap a route body in the redesign page container."""
    if not body:
        return '<div class="page"></div>'
    head = ""
    rest = body
    m1 = _EYEBROW_RE.match(rest)
    if m1:
        head += '<p class="eyebrow">%s</p>' % m1.group(1)
        rest = rest[m1.end():]
    m2 = _H1_RE.match(rest)
    if m2:
        head += "<h1>%s</h1>" % m2.group(1)
        rest = rest[m2.end():]
    if not head:
        return '<div class="page">%s</div>' % body
    return '<div class="page"><div class="ph">%s</div>%s</div>' % (head, rest)



def _ticker_items(f):
    """The ticker band's items, built from the same register facts every page loads.

    Inner routes previously shipped an empty ticker: dashboard.build() only ever
    built one for the homepage, and page() passed nothing. The band therefore
    rendered as a bare black strip with nothing scrolling in it.
    """
    try:
        stores = f.get("stores") or []
        totals = f.get("totals") or {}
        ytd = totals.get("ytd") or {}
        ytd_total = float(ytd.get("sales") or 0)
        cities = {}
        for st in stores:
            v = st.get("v") or []
            city = city_name(st)
            if not city or len(v) < 9:
                continue
            a = cities.setdefault(city, [0.0, 0])
            a[0] += float(v[8] or 0)
            a[1] += 1
        rows = sorted(((c, x[0], x[1]) for c, x in cities.items()), key=lambda r: -r[1])
        items = []
        for c, val, n in rows[:4]:
            items.append('<div class="ticker-item"><i></i> %s \u00b7 %s counters \u00b7 '
                         '<b>$%.1fM</b></div>' % (c, format(n, ","), val / 1e6))
        if ytd_total:
            items.append('<div class="ticker-item"><i></i> Network YTD '
                         '<b>$%.2fB</b></div>' % (ytd_total / 1e9))
        if rows:
            share = 100.0 * rows[0][1] / ytd_total if ytd_total else 0
            items.append('<div class="ticker-item"><i></i> %s share '
                         '<b>%.1f%%</b></div>' % (rows[0][0], share))
        items.append('<div class="ticker-item"><i></i> Counters '
                     '<b>%s</b></div>' % format(int(f.get("mapped") or 0), ","))
        items.append('<div class="ticker-item"><i></i> Cities <b>%s</b></div>'
                     % format(len(rows), ","))
        return "".join(items)
    except Exception:
        return ""


def page(template: str, *, title: str, description: str, active: str, body: str,
         state: str = "live", anchor: str = "", status: int = 200,
         handler=None) -> tuple[str, int]:
    """Render the shell. `handler` is optional: pages render without a request
    (offline fallbacks, tests) and simply fall back to the light theme."""
    # Every non-dashboard route renders inside the LOCKED dashboard shell
    # (templates/shell.html): same rail, topbar, ticker and footer as the
    # homepage, with this route's own markup in the body slot. The old
    # base.html shell is left untouched on disk as the rollback path.
    if os.path.exists(os.path.join(TPL, "shell.html")):
        # W2.5 (2026-10-31): was `or "overview"`, which turned every unowned route
        # (/contact, /search, /about's siblings, 404, /store/<id>) into Overview and made the
        # rail claim it there. An empty section now stays empty so no tab is marked.
        sec = (active or "").strip("/").split("/")[0]
        f = {}
        try:
            f = facts()
        except Exception:
            f = {}
        # REDESIGN 2026-10-31: sidebar shell replaced by the horizontal masthead
        # shell. templates/shell.html stays on disk untouched as the rollback path.
        return shellpage_v2.render(
            f, sec, _ph(body),
            status=status,
            anchor_text=nice_date(f.get("anchor") or ""),
            ticker=_ticker_items(f),
            title=esc(title), description=esc(description),
            account=_current_account(handler),
            canonical=canonical_url(handler),
            asset_v=shellpage_v2._v(HERE)), status
    shell = read("base.html")
    current = TAB_OWNER.get(active, "") if active else ""
    tabs = []
    for key, s in SECTIONS.items():
        cls = ' class="tab" aria-current="page"' if key == current else ' class="tab"'
        short = s.get("short") or s["label"]
        tabs.append(
            f'<a href="{PREFIX}{s["route"]}"{cls}>'
            f'<span class="t-full">{esc(s["label"])}</span>'
            f'<span class="t-short">{esc(short)}</span></a>')
    doc = fill(
        shell,
        title=esc(title),
        description=esc(description),
        body=body,
        tabs="".join(tabs),
        theme=_theme(handler),
        theme_color="#141719" if _theme(handler) == "dark" else "#EFE9DC",
        theme_next="light" if _theme(handler) == "dark" else "dark",
        theme_icon="☀" if _theme(handler) == "dark" else "☾",
        theme_href=_theme_href(handler, _theme(handler)),
        state=state,
        state_label={"live": "Register live", "snapshot": "Snapshot", "offline": "Register offline"}.get(state, state),
        anchor=esc(nice_date(anchor) if anchor else "—"),
        home=f"{PREFIX}/",
        year=time.strftime("%Y"),
        css_v=_asset_v("app.css"),
        icon_v=_asset_v("favicon.svg"),
        og_url=('<meta property="og:url" content="%s">' % html.escape(canonical_url(handler), quote=True))
               if handler is not None else "",
    )
    if PREFIX:
        for attr in ('href="/', 'src="/', 'action="/'):
            doc = doc.replace(attr, attr[:-1] + PREFIX + "/")
    return doc, status



# ── tab ownership ────────────────────────────────────────────────────────────
# Which top-level tab owns a route. A page belongs to the section it sits under,
# and a data cut (cities, departments, items, segments, coverage, export) belongs
# to Modisoft because that is the register it reads from. Routes absent here are
# owned by no tab, so no tab claims `aria-current` on them: home, /about,
# /contact, /search, /theme and every /store/<id>/ page.
TAB_OWNER = {
    "/modisoft": "modisoft", "/stores": "modisoft", "/method": "modisoft",
    "/coverage": "modisoft", "/cities": "modisoft", "/departments": "modisoft",
    "/items": "modisoft", "/segments": "modisoft", "/export": "modisoft",
}

# ── method page ─────────────────────────────────────────────────────────────
# Every figure on this page is a count read from the same register the rest of
# the site uses, or a literal about the build. Nothing here is illustrative.
def method_page(self):
    try:
        f = facts()
    except Exception:
        return not_found_page()
    meta = f.get("meta") or {}
    # Department mapping coverage is produced by tools/dept_coverage.py and
    # written to data/dept_coverage.json in the project, then deployed beside the
    # frontend. If it is absent we say so rather than printing a plausible figure.
    cov_path = os.path.join(HERE, "dept_coverage.json")
    try:
        with open(cov_path, encoding="utf-8") as fh:
            cov = json.load(fh)
    except Exception:
        cov = {}
    dept_slots = cov.get("slots_covered")
    frozen = cov.get("names_excluded")
    families = cov.get("families")
    if cov:
        dept_note = (
            f"Mapping covers {num(dept_slots)} of {num(cov.get('total_slots'))} department "
            f"slots across the fleet, and the remaining {num(frozen)} names — each used by a "
            f"single counter — are frozen as <em>Other</em> rather than guessed at."
        )
    else:
        dept_note = ("Mapping coverage is not published on this build: the coverage "
                     "artifact was not deployed, so no figure is shown rather than a stale one.")
    body = fill(
        read("method.html"),
        anchor=esc(nice_date(f["anchor"])),
        legacy=(num(_lc) if (_lc := legacy_count()) is not None else "unavailable"),
        mapped=num(f["mapped"]),
        with_metrics=num(meta.get("with_metrics") or 0),
        dept_note=dept_note,
        families=num(len(families)) if families else "an unpublished number of",
    )
    return page("method.html", title="Atlas — method",
                description="Where every number on Atlas comes from: sources, periods, counts, and what is withheld.",
                active="/method", body=body, state=register_state(), anchor=f["anchor"], handler=self)




# ── coverage / health ───────────────────────────────────────────────────────
# Freshness is computed here from each counter's own anchor date rather than
# reusing the register's single summary flag. That flag uses a 14-day threshold
# and answers "has this counter stopped reporting?", which is a different
# question from "is this counter current?" — publishing it as the freshness
# headline would overstate recency by an order of magnitude.
STALE_DAYS = 14  # mirrors the register's own threshold; kept only for the note


def _anchor_lag_days(anchor: str, latest: str):
    try:
        a = dt.date.fromisoformat(anchor)
        b = dt.date.fromisoformat(latest)
    except Exception:
        return None
    return (b - a).days


def coverage_page(self):
    try:
        f = facts()
    except Exception:
        return not_found_page()
    stores = f.get("stores") or []
    latest = f.get("anchor") or ""
    meta = f.get("meta") or {}

    bands = [(0, 0, "Same day"), (1, 2, "1–2 days behind"), (3, 7, "3–7 days behind"),
             (8, 14, "8–14 days behind"), (15, 30, "15–30 days behind"),
             (31, 90, "31–90 days behind"), (91, 10 ** 9, "More than 90 days behind")]
    counts = {label: 0 for _, _, label in bands}
    lags = []
    no_anchor = 0
    for s in stores:
        lag = _anchor_lag_days(s.get("anchor") or "", latest) if latest else None
        if lag is None or lag < 0:
            no_anchor += 1
            continue
        lags.append(lag)
        for lo, hi, label in bands:
            if lo <= lag <= hi:
                counts[label] += 1
                break

    total = len(stores)
    same_day = counts["Same day"]
    rows = []
    for _, _, label in bands:
        c = counts[label]
        share = f"{c / total * 100:.1f}%" if total else "—"
        rows.append(f'<tr><td>{label}</td><td class="num">{num(c)}</td>'
                    f'<td class="num">{share}</td></tr>')
    if no_anchor:
        rows.append(f'<tr><td>No anchor date</td><td class="num">{num(no_anchor)}</td>'
                    f'<td class="num">{no_anchor / total * 100:.1f}%</td></tr>')

    stale14 = sum(1 for lag in lags if lag > STALE_DAYS)
    behind1 = sum(1 for lag in lags if lag > 1)
    # The dominant trailing cluster is named explicitly so a build artefact is not
    # read as thousands of separate problems.
    cluster_n, cluster_days = 0, 0
    if lags:
        from collections import Counter
        common = Counter(lags).most_common(2)
        for days_, n_ in common:
            if days_ > 1 and n_ > cluster_n:
                cluster_n, cluster_days = n_, days_

    body = fill(
        read("coverage.html"),
        anchor=esc(nice_date(latest)),
        mapped=num(f["mapped"]),
        same_day=num(same_day),
        open=num(f.get("open") or 0),
        with_metrics=num(_nonzero_reporting(f["stores"])),
        lag_rows="".join(rows),
        stale14=num(stale14),
        behind1=num(behind1),
        no_anchor=num(no_anchor),
        no_metrics=num(sum(1 for s in stores if not any(s.get("v") or []))),
        closed=num(sum(1 for s in stores if s.get("closed"))),
        cluster_n=num(cluster_n),
        cluster_days=num(cluster_days),
    )
    return page("coverage.html", title="Atlas — coverage",
                description="How many counters are current, how far behind the rest are, and what the register's stale flag means.",
                active="/coverage", body=body, state=register_state(), anchor=latest, handler=self)




# ── city league ─────────────────────────────────────────────────────────────
# City names arrive in mixed case (836 raw spellings for 585 cities), so they are
# grouped upper-case or a city is invented every time a feed changes capitalisation.
# The open/closed flag is NOT used as a filter: 2,009 of 2,032 flag-closed counters
# still report sales in the last week, so excluding them would drop ~84% of revenue
# from a page that claims to show where the money is. Flags are surfaced, not trusted.
def _ytd(r):
    v = r.get("v") or []
    try:
        return float(v[8] or 0) if len(v) >= 9 else 0.0
    except (TypeError, ValueError):
        return 0.0


def _money(x):
    if x >= 1e9:
        return f"${x / 1e9:,.2f}bn"
    if x >= 1e6:
        return f"${x / 1e6:,.1f}M"
    if x >= 1e3:
        return f"${x / 1e3:,.0f}k"
    return f"${x:,.0f}"


def cities_page(self):
    try:
        f = facts()
    except Exception:
        return not_found_page()
    stores = f.get("stores") or []
    latest = f.get("anchor") or ""

    agg = {}
    raw_names = set()
    for s in stores:
        raw = (s.get("city") or "").strip()
        if raw:
            raw_names.add(raw)
        key = raw.upper()
        if not key:
            continue
        a = agg.setdefault(key, {"n": 0, "s": 0.0, "open": 0})
        a["n"] += 1
        a["s"] += _ytd(s)
        if not s.get("closed"):
            a["open"] += 1

    grand = sum(a["s"] for a in agg.values())
    ranked = sorted(agg.items(), key=lambda kv: -kv[1]["s"])
    rows = []
    for i, (city, a) in enumerate(ranked[:40], 1):
        share = f"{a['s'] / grand * 100:.1f}%" if grand else "—"
        rows.append(f"<tr><td class=\"num\">{i}</td><td>{esc(city.title())}</td>"
                    f"<td class=\"num\">{num(a['n'])}</td>"
                    f"<td class=\"num\">{_money(a['s'])}</td>"
                    f"<td class=\"num\">{share}</td></tr>")

    vals = sorted(a["s"] for a in agg.values())
    median = vals[len(vals) // 2] if vals else 0

    closed_rows = [s for s in stores if s.get("closed")]
    # dashboard.json `v` holds ten slots: [0..4] are live/yesterday/last_week/last_month/ytd
    # for THIS year and [5..9] repeat them for the prior year. This line used to read [6],
    # the prior-year last_week, while the sentence beside it says "in the last week" — it
    # published 2,009 where this year's figure is 2,005 (caught 2026-11-01).
    _IDX_LAST_WEEK = 2
    closed_trading = sum(
        1 for s in closed_rows
        if (_v := s.get("v") or []) and len(_v) > _IDX_LAST_WEEK
        and _v[_IDX_LAST_WEEK] not in (None, 0))
    closed_sales = sum(_ytd(s) for s in closed_rows)
    hou = agg.get("HOUSTON", {"n": 0, "open": 0, "s": 0})

    body = fill(
        read("cities.html"),
        anchor=esc(nice_date(latest)),
        mapped=num(len(stores)),
        city_count=num(len(agg)),
        raw_city_count=num(len(raw_names)),
        total=_money(grand),
        lead_city=esc(ranked[0][0].title()) if ranked else "—",
        lead_share=f"{ranked[0][1]['s'] / grand * 100:.1f}%" if grand else "—",
        median=_money(median),
        city_rows="".join(rows),
        closed_n=num(len(closed_rows)),
        closed_share=f"{closed_sales / grand * 100:.0f}%" if grand else "—",
        closed_trading=num(closed_trading),
        hou_open=num(hou["open"]),
        hou_total=num(hou["n"]),
        no_metrics=num(sum(1 for s in stores if not any(s.get("v") or []))),
    )
    return page("cities.html", title="Atlas — cities",
                description="Counters grouped by city and ranked by year-to-date sales, with the open/closed flag shown rather than trusted.",
                active="/cities", body=body, state=register_state(), anchor=latest, handler=self)




# ── departments ─────────────────────────────────────────────────────────────
# Reads the artifact produced by /opt/txstore/dept_fleet.py rather than re-aggregating
# in the request path. Two families are filtered out of the ranking: tax/tender
# buckets are accounting lines (sales tax, tender types) not merchandise, and Other is
# the frozen long tail. Both are stated on the page with their sizes.
PERIOD_LABEL = {"live": "today", "yesterday": "yesterday", "last_week": "last week",
                "last_month": "last month", "ytd": "year to date"}


def _fam_money(x):
    if x >= 1e6:
        return f"${x / 1e6:,.1f}M"
    if x >= 1e3:
        return f"${x / 1e3:,.0f}k"
    return f"${x:,.0f}"


def departments_page(self):
    try:
        with open(os.path.join(HERE, "dept_fleet.json"), encoding="utf-8") as fh:
            d = json.load(fh)
    except Exception as e:
        log(f"departments artifact unreadable: {e!r}")
        return not_found_page()
    rows = d.get("rows") or []
    # Exact family names: a substring test for "Tax" also matched
    # "Grocery (taxable / exempt)", which is real grocery revenue and must rank.
    tax = [r for r in rows if r.get("family") == "Tender & adjustment"]
    other = [r for r in rows if r.get("family") == "Other"]
    kept = [r for r in rows if r not in tax and r not in other]
    kept_total = sum(r["sales"] for r in kept)
    body_rows = []
    # Bug 8 (2026-11-01): this was kept[:24], which silently dropped the two smallest
    # families (Drinks · coffee $6.4M, Food · bakery $2.4M) while the page's "Product
    # sales" figure is computed over all 26 kept families -- so the visible rows summed
    # to $8.8M less than the headline total. Every kept family is listed; the table is a
    # plain scrolling <tbody> with no height cap, so the full list costs nothing.
    for i, r in enumerate(kept, 1):
        share = f"{r['sales'] / kept_total * 100:.1f}%" if kept_total else "—"
        body_rows.append(
            f"<tr><td class=\"num\">{i}</td><td>{esc(r['family'])}</td>"
            f"<td class=\"num\">{_fam_money(r['sales'])}</td>"
            f"<td class=\"num\">{share}</td>"
            f"<td class=\"num\">{num(r['stores'])}</td>"
            f"<td class=\"num\">{_fam_money(r['avg_sales'])}</td></tr>")
    # Bug 7 (2026-11-01): raw_names was summed from dept_fleet.json's per-row raw_names
    # (8,159). That file lists the raw names the mapper saw while building families, not
    # the register's distinct till-name count; dept_coverage.json states that count
    # directly as total_names (7,856) and is the artifact /coverage is built from, so the
    # two pages now quote the same figure. Fall back to the fleet sum only if the
    # coverage artifact is unreadable.
    try:
        with open(os.path.join(HERE, "dept_coverage.json"), encoding="utf-8") as fh:
            raw_total = int(json.load(fh).get("total_names") or 0)
    except Exception:
        raw_total = 0
    if not raw_total:
        raw_total = sum(r.get("raw_names", 0) for r in rows)
    per = d.get("period", "ytd")
    body = fill(
        read("depts.html"),
        period_label=PERIOD_LABEL.get(per, per),
        anchor=esc(nice_date(d.get("anchor") or "")),
        stores=num(d.get("stores_read") or 0),
        excluded=num(d.get("stores_excluded_anchor") or 0),
        # Bug 7 (2026-11-01): was num(len(kept)) = 26, because `kept` drops Tax & tender
        # and Other. The mapping really does resolve to 28 families (dept_fleet.json
        # families=28, dept_coverage.json families=28) and the two excluded buckets are
        # described in full on the same page, so the headline now states 28.
        families=num(d.get("families") or len(rows)),
        raw_names=num(raw_total),
        total=_fam_money(kept_total),
        lead=esc(kept[0]["family"]) if kept else "—",
        lead_share=f"{kept[0]['sales'] / kept_total * 100:.1f}%" if kept and kept_total else "—",
        fam_rows="".join(body_rows),
        tax_total=_fam_money(sum(r["sales"] for r in tax)),
        tax_slots=num(sum(r["stores"] for r in tax)),
        other_total=_fam_money(sum(r["sales"] for r in other)),
        other_names=num(sum(r.get("raw_names", 0) for r in other)),
    )
    return page("depts.html", title="Atlas — departments",
                description="Department sales across the fleet, mapped from raw till names to canonical families.",
                active="/departments", body=body, state=register_state(), anchor=d.get("anchor"), handler=self)




# ── items ───────────────────────────────────────────────────────────────────
# Artifact built by /opt/txstore/build_sku.py. The up/down counter fields from the
# register are dropped there (they disagree with the stated change on 31 of 176 rows);
# the constants below are the measured extent of that defect and are asserted by the
# builder, not recomputed here.
def items_page(self):
    try:
        with open(os.path.join(HERE, "sku.json"), encoding="utf-8") as fh:
            d = json.load(fh)
    except Exception as e:
        log(f"items artifact unreadable: {e!r}")
        return not_found_page()
    rows = d.get("rows") or []
    ranked = d.get("ranked_count") or len(rows)
    stores = d.get("source_stores") or 0
    # Bug 2 (2026-11-01): the denominator read sku.json's fleet_stores (2,485), which the
    # items feed carried as len(by_key) at build time. The register's mapped count is
    # 2,481 -- the same number /coverage, /retail and the homepage publish -- so 2,485
    # made /items disagree with every other page about how many counters exist. The
    # artifact is not hand-edited; the denominator is taken from facts() at render time,
    # which is always the live mapped count. Fall back to the artifact only offline.
    fleet = d.get("fleet_stores") or 0
    try:
        mapped_now = int(facts()["mapped"] or 0)
    except Exception:
        mapped_now = 0
    if mapped_now:
        fleet = mapped_now
    # What the page actually shows, and what the ranking pass covered. The old copy published
    # ranked_count (200) as if it were the table's length; the table renders 30 and the
    # artifact holds 60 (caught 2026-11-01).
    PAGE_ROWS = 30
    shown = min(len(rows), PAGE_ROWS)
    per_counter = (f"{ranked / stores:.2f}" if stores else "—")
    body_rows = []
    for i, r in enumerate(rows[:30], 1):
        ch = r.get("change_pct")
        mark = "" if ch is None else f"{ch:+.1f}%"
        # CSP (2026-11-01): an inline style= attribute is DROPPED by style-src 'self'
        # (no 'unsafe-inline', no hash), so every gain and loss rendered in the default
        # rgb(23,19,16) and the Change column read identically. The classes below carry
        # the intent in the stylesheet instead. The old literals #0a7d3c / #a11c1c were
        # never design tokens; .chg-up / .chg-down resolve to the existing --sage / --clay.
        cls = "num"
        if ch is not None:
            cls += " chg-up" if ch > 0 else (" chg-down" if ch < 0 else " chg-flat")
        body_rows.append(
            f"<tr><td class=\"num\">{i}</td><td>{esc(r['name'])}</td>"
            f"<td class=\"num\">{_fam_money(r['revenue'])}</td>"
            f"<td class=\"{cls}\">{mark}</td>"
            f"<td class=\"num\">{num(r['stores'])}</td></tr>")
    months = d.get("months") or []
    month_txt = f"{months[0]} to {months[-1]}" if months else "several months"
    body = fill(
        read("sku.html"),
        ranked=num(ranked),
        shown=num(shown),
        per_counter=per_counter,
        names=num(d.get("distinct_names") or 0),
        stores=num(stores),
        fleet=num(fleet),
        cov=f"{(stores / fleet * 100):.0f}" if fleet else "0",
        lead=esc(rows[0]["name"]) if rows else "—",
        lead_rev=_fam_money(rows[0]["revenue"]) if rows else "—",
        # An empty feed rendered a header row above nothing, which reads as a broken
        # page rather than an empty one. sku.json is the authority on emptiness; when
        # it carries no rows we say so once, spanning every column.
        item_rows=("".join(body_rows) if body_rows else
                   '<tr><td colspan="5">No item rows in this extract. The feed the '
                   'items page is built from carried no records, so there is nothing '
                   'to rank yet — this is an empty extract, not a failed load.</td></tr>'),
        broken=num(d.get("rows_updown_broken") or 0),
        all_rows=num(d.get("rows_total") or 0),
        contra=num(d.get("rows_change_contradicted") or 0),
        months=esc(month_txt),
        # D2 (2026-11-01): the ranking had no date anywhere. The artifact now carries one
        # (derived from items.json's newest aggregated month) and the page states it.
        anchor=esc(nice_date(d.get("anchor") or "")),
    )
    return page("sku.html", title="Atlas — items",
                description="Top-moving items ranked by revenue, with the change recomputed from per-store figures.",
                active="/items", body=body, state=register_state(), anchor="", handler=self)




# ── segments ────────────────────────────────────────────────────────────────
# Artifact from /opt/txstore/build_segments.py. Both cuts (business type, ZIP3
# territory) cover all counters and sum to the same year-to-date total; the page
# states that rather than implying either cut is partial.
def segments_page(self):
    try:
        with open(os.path.join(HERE, "segments.json"), encoding="utf-8") as fh:
            d = json.load(fh)
    except Exception as e:
        log(f"segments artifact unreadable: {e!r}")
        return not_found_page()
    biz = d.get("business_types") or []
    terr = d.get("territories") or []
    counters = d.get("counters") or 0

    def rows(items, limit=None):
        out = []
        for r in (items[:limit] if limit else items):
            out.append(
                f"<tr><td>{esc(r['label'])}</td>"
                f"<td class=\"num\">{num(r['counters'])}</td>"
                f"<td class=\"num\">{_fam_money(r['sales'])}</td>"
                f"<td class=\"num\">{r['share_pct']:.1f}%</td>"
                f"<td class=\"num\">{_fam_money(r['avg_sales'])}</td></tr>")
        return "".join(out)

    lead = biz[0] if biz else {"label": "—", "share_pct": 0, "counters": 0}
    total = d.get("total_sales") or 0
    reporting = sum(r.get("reporting", 0) for r in biz)
    body = fill(
        read("segments.html"),
        anchor=esc(nice_date(d.get("anchor") or "")),
        counters=num(counters),
        total=_fam_money(total),
        biz_count=num(len(biz)),
        terr_count=num(len(terr)),
        zip5=num(d.get("zip5_count") or 0),
        lead_biz=esc(lead["label"]),
        lead_biz_share=f"{lead['share_pct']:.1f}%",
        lead_biz_counters=num(lead.get("counters", 0)),
        biz_rows=rows(biz),
        terr_rows=rows(terr, limit=20),
        reporting=num(reporting),
    )
    return page("segments.html", title="Atlas — segments",
                description="Counters cut by business type and by ZIP territory, both covering the full register.",
                active="/segments", body=body, state=register_state(), anchor=d.get("anchor"), handler=self)



# ── pages ───────────────────────────────────────────────────────────────────
def home_page(self):
    state = register_state()
    try:
        f = facts()
    except Exception:
        return page("home.html", title="Atlas \u2014 Texas counter register",
                    description="The counter register, read from the till.", active="",
                    body="<p>Register unreachable and no reading cached.</p>", state="offline",
                    status=503)
    q = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query)
    period = (q.get("p") or ["month"])[0]
    if period not in ("today", "week", "month", "ytd"):
        period = "month"
    ctx = {
        "PREFIX": PREFIX,
        "title": "Atlas \u2014 Texas counter register",
        "description": "The counter register, read from the till.",
        "ANCHOR": esc(nice_date(f["anchor"])),
        "MAPPED": num(f["mapped"]),
        # Normalise before counting: the register stores city names in mixed case and
        # with stray whitespace ("MISSOURI CITY" / "Missouri City" / "Missouri city"),
        # which a raw set() counts as three separate cities. 836 raw spellings are 585
        # actual places. dashboard.py already applies this rule for its city rows, so
        # the page printed both numbers at once (585 in the hero copy, 836 here).
        # Verified against the live payload 2026-10-31: raw=836, normalised=585.
        "CITIES": num(len({city_name(s) for s in f["stores"] if city_name(s)})),
        "OPEN": num(f["open"]),
        "MAPPED_RAW": f["mapped"],
        "ASSET_V": shellpage.asset_version(HERE),
        "P_MONTH": "on" if period == "month" else "",
        "P_YTD": "on" if period == "ytd" else "",
        "prefix": PREFIX,
        "anchor": nice_date(f["anchor"]),
        "mapped": f["mapped"],
        "mapped_raw": f["mapped"],
        "stores": f["stores"],
        "totals": f["totals"],
        "period": period,
    }
    # W2.5 (2026-10-31): the homepage sets the rail's active state here, not through
    # shellpage._active(). Emit aria-current with class="active" so the visual and semantic
    # states cannot diverge - the rail exposed 0 aria-current attributes site-wide before this.
    for k in ("OVERVIEW", "STORES", "CITIES", "MODISOFT", "ITEMS", "COVERAGE", "ABOUT"):
        ctx["ACT_" + k] = (' class="active" aria-current="page"' if k == "OVERVIEW" else "")
    # Account slot for the homepage. This route fills dashboard.html from its own ctx rather
    # than shellpage.render, so the placeholder has to be resolved here too - otherwise the
    # literal {{ACCOUNT_SLOT}} shipped to the browser (caught 2026-10-31).
    ctx["ACCOUNT_SLOT"] = shellpage._account_slot(_current_account(self))
    # REDESIGN 2026-10-31: the homepage body is rebuilt for the horizontal shell
    # (templates/dashboard_v2.html + dashboard_v2.py). dashboard.build() still owns every
    # figure; only the markup shape changes. templates/dashboard.html is untouched on disk.
    ctx["_account"] = _current_account(self)
    return dashboard_v2.body(ctx, shellpage_v2, shellpage_v2._v(HERE)), 200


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
                active=key, body=body, state=state, handler=self)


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


def modisoft_page(self):
    state = register_state()
    try:
        f = facts()
    except Exception:
        return page("section.html", title="Atlas — Modisoft", description="Counter register",
                    active="modisoft", state="offline",
                    body="<p>The counter register is unreachable and no reading is cached.</p>", status=503, handler=self)
    totals = "".join(
        f'<tr><td>{esc(PERIOD_LABEL.get(k, k))}</td><td class="num">{money(v.get("sales"))}</td>'
        f'<td class="num">{money(v.get("gp"))}</td><td class="num">{pct((v.get("gp") or 0) / (v.get("sales") or 1) * 100)}</td>'
        f'<td class="num">{num(v.get("n"))}</td></tr>'
        for k, v in f["totals"].items()
    )
    cities = "".join(
        f'<tr><td>{esc(c)}</td><td class="num">{money(sales)}</td><td class="num">{num(n)}</td></tr>'
        for c, sales, n in city_rows(f, 15)
    )
    body = fill(read("modisoft.html"),
                mapped=num(f["mapped"]), cities=num(f["cities"]), open=num(f["open"]),
                anchor=esc(nice_date(f["anchor"])), total_rows=totals, city_rows=cities,
                search_action=f"{PREFIX}/search", attempt=attempt_note())
    return page("modisoft.html", title="Atlas — Modisoft", description="Every counter, one record each.",
                active="/modisoft", body=body, state=state, anchor=f["anchor"], handler=self)


def retail_page(self):
    state = register_state()
    try:
        f = facts()
    except Exception:
        return page("section.html", title="Atlas — Retail & Business", description="Business types",
                    active="retail", state="offline", body="<p>Register unreachable.</p>", status=503, handler=self)
    rows = "".join(
        f'<tr><td>{esc(b)}</td><td class="num">{num(total)}</td><td class="num">{num(open_n)}</td>'
        f'<td class="num">{pct(open_n / total * 100 if total else 0)}</td></tr>'
        for b, total, open_n in biz_rows(f)
    )
    body = fill(read("retail.html"), rows=rows, mapped=num(f["mapped"]), open=num(f["open"]),
                anchor=esc(nice_date(f["anchor"])))
    return page("retail.html", title="Atlas — Retail & Business",
                description="What trades where, read from the counter register.",
                active="retail", body=body, state=state, anchor=f["anchor"], handler=self)


def geo_offline(self, key: str):
    """The land register did not answer: publish the door with an explicit gap."""
    s = SECTIONS[key]
    body = fill(read("section.html"), n=s["n"], h1=s["h1"], covers=esc(s["covers"]),
                needs=esc(s["needs"]),
                will="".join(f"<li>{esc(x)}</li>" for x in s["will"]),
                last=esc(nice_date(GEO_LAST_VERIFIED)))
    return page("section.html", title=f"Atlas — {s['label']}", description=s["covers"],
                active=key, body=body, state="offline", handler=self)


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
                active="parcels", body=body, state="live", anchor=GEO_LAST_VERIFIED, handler=self)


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
                active="market", body=body, state="live", anchor=GEO_LAST_VERIFIED, handler=self)


def stores_page(self, q: str = "", page_no: int = 1):
    try:
        f = facts()
    except Exception:
        return not_found_page()
    rows_all = f["stores"]
    if q:
        needle = q.lower()
        rows_all = [s for s in rows_all
                    if needle in (s.get("name") or "").lower()
                    or needle in (s.get("city") or "").lower()
                    or needle in (s.get("zip") or "")]

    def sort_key(s):
        return (0 if not s.get("closed") else 1, -float((s.get("v") or [0] * 9)[8] or 0))

    rows_all = sorted(rows_all, key=sort_key)
    per = 100
    page_no = max(1, min(page_no, max(1, (len(rows_all) + per - 1) // per)))
    chunk = rows_all[(page_no - 1) * per: page_no * per]
    body_rows = "".join(
        f'<tr><td><a href="{PREFIX}/store/{esc(key_path(s.get("key")))}/">{esc(s.get("name"))}</a></td>'
        f'<td>{esc(s.get("city"))}</td><td>{esc((s.get("biz") or "—").replace("  ", " "))}</td>'
        f'<td class="num">{esc(s.get("zip") or "—")}</td>'
        f'<td class="num">{money((s.get("v") or [0] * 9)[8])}</td>'
        f'<td>{"closed" if s.get("closed") else "open"}</td></tr>'
        for s in chunk)
    pages_total = max(1, (len(rows_all) + per - 1) // per)
    prev_link = (f'<a href="{PREFIX}/stores?page={page_no - 1}' + (f'&q={esc(q)}' if q else '') + '">← Previous</a>') if page_no > 1 else ""
    next_link = (f'<a href="{PREFIX}/stores?page={page_no + 1}' + (f'&q={esc(q)}' if q else '') + '">Next →</a>') if page_no < pages_total else ""
    matched = len(rows_all)
    counter_noun = "counter" if matched == 1 else "counters"
    # Bug 1: the lede read "{total}} counters match{q}." — no space before the query,
    # "1 counters" for a single hit, and the query echoed in whatever case it arrived.
    # Build the sentence here instead, preserving the reader's own casing in the value.
    if q:
        shown = html.escape(q, quote=False)
        if matched == 0:
            matchline = 'No counter matches &#8220;%s&#8221;.' % shown
        else:
            matchline = '%s %s matching &#8220;%s&#8221;.' % (num(matched), counter_noun, shown)
    else:
        matchline = '%s %s.' % (num(matched), counter_noun)
    body = fill(read("stores.html"), rows=body_rows, total=num(matched), q=esc(q),
                counter_noun=counter_noun, matchline=matchline,
                page=page_no, pages=pages_total, action=f"{PREFIX}/stores",
                prev=prev_link, next=next_link, anchor=esc(nice_date(f["anchor"])))
    return page("stores.html", title="Atlas — all counters",
                description="Every counter on the register, one row each.",
                active="/stores", body=body, state="live", anchor=f["anchor"], handler=self)


def sitemap_doc(self) -> str:
    base = "https://atlas.manisahome.com"
    paths = ["/", "/homes", "/retail", "/market", "/modisoft", "/parcels", "/stores", "/map", "/about", "/contact"]
    try:
        f = facts()
        paths += [f"/store/{key_path(s.get('key'))}/" for s in f["stores"] if s.get("key")]
    except Exception:
        pass
    urls = "".join(f"<url><loc>{base}{p}</loc></url>" for p in paths)
    return ('<?xml version="1.0" encoding="UTF-8"?>'
            '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">' + urls + "</urlset>")


def search_page(self, q: str):
    state = register_state()
    results = []
    if q:
        try:
            data = upstream_json("/api/search?q=" + urllib.parse.quote(q))
            results = data.get("results") or []
        except Exception:
            results = []
    # Street is shown because it is now searchable: a hit on "cummings" must show
    # the address it matched, otherwise the result looks arbitrary.
    rows = "".join(
        f'<tr><td><a href="{PREFIX}/store/{esc(r.get("key"))}/">{esc(r.get("name"))}</a></td>'
        f'<td>{esc(r.get("street") or "\u2014")}</td>'
        f'<td>{esc(r.get("city"))}</td><td class="num">{esc(r.get("key"))}</td></tr>'
        for r in results
    )
    if q and not rows:
        rows = '<tr><td colspan="4">No counter matches that. Try a city, a street or a store number.</td></tr>'
    # W2.6 (2026-10-31): with no query the page printed `<h1><em></em></h1>` - an empty
    # heading - above "0 results" and an empty table head. Give the no-query and no-match
    # cases their own copy and omit the table entirely when there is nothing to list.
    if not q:
        heading = "Search the counter register."
        result_block = (
            '<h2>No search yet</h2>'
            '<p class="k-sub">Enter a store, street, city or ZIP code above. '
            'Every counter in the register is searchable by name, address or key.</p>'
        )
    else:
        heading = f'Results for &#8220;{esc(q)}&#8221;'
        result_block = (
            f'<h2>{num(len(results))} result{"s" if len(results) != 1 else ""}</h2>'
            f'<div class="tw"><table><caption>Counters matching the search</caption>'
            f'<thead><tr><th scope="col">Counter</th>'
            f'<th scope="col">Street</th>'
            f'<th scope="col">City</th><th scope="col" class="num">Key</th></tr></thead>'
            f"<tbody>{rows}</tbody></table></div>"
        )
    body = fill(read("search.html"), q=esc(q), action=f"{PREFIX}/search",
                heading=heading, result_block=result_block)
    return page("search.html", title=f"Atlas — search “{q}”" if q else "Atlas — search",
                description="Search the counter register.", active="", body=body, state=state, handler=self)


# ---------------------------------------------------------------- daily ledger
# Compact rollup of the io-df daily extract (built from artifacts/atlas/atlas.db).
# lottery_re matches the operator-typed lottery/scratch families: the estate uses
# 298 distinct spellings, so a substring test on "LOTTERY" alone undercounts.
DAILY_DB = "/opt/atlas/frontend/data/daily_ledger.db"

LOTTERY_RE = re.compile(
    r"loter|lott|lott?ery|lotto|"
    r"scratch|scartch|scrach|sratch|scrath|scratchoff|"
    r"gaming|keno|powerball|mega ?mill|cashword|crossword|break the bank|bingo",
    re.I)
LOTTERY_DENY_RE = re.compile(
    r"flower|cloth|other|battery|ice scream|\bice cream\b|scratch paint|lotion|"
    r"\blote\b|elote|lotus", re.I)



def _daily_conn():
    con = sqlite3.connect("file:%s?mode=ro" % DAILY_DB, uri=True)
    con.row_factory = sqlite3.Row
    return con


_FUEL_DAILY = {"path": os.path.join("/opt/txstore/data", "fuel_daily.json"),
               "mtime": None, "data": {}}


def fuel_daily() -> dict:
    """Per-day fuel, reloaded when the collector rewrites it.

    Collected once a month (owner decision 2026-11-01): a day costs one API call, so a
    year is ~911k calls. Days outside the collected window are absent, which the page
    must present as 'not collected', never as zero.
    """
    st = _FUEL_DAILY
    try:
        m = os.stat(st["path"]).st_mtime
    except OSError:
        return {}
    if st["mtime"] != m:
        try:
            with open(st["path"], encoding="utf-8") as fh:
                st["data"] = json.load(fh)
            st["mtime"] = m
        except Exception:
            return st["data"] or {}
    return st["data"]


def fuel_coverage() -> str:
    """Describe the fuel feed from the artifact itself.

    The export page previously asserted that no fuel volume existed at all. That was true
    before per-day collection started and became false the moment it did, so the claim is
    now computed: how many days, how many counters, how many carried volume.
    """
    try:
        fd = fuel_daily()
    except Exception:
        return "no fuel readings are currently collected"
    if not fd:
        return "no fuel readings are currently collected"
    dates = sorted({d for v in fd.values() for d in v})
    if not dates:
        return "no fuel readings are currently collected"
    withfuel = sum(1 for v in fd.values()
                   if any((r or {}).get("gallons") or 0 for r in v.values()))
    return (f"{len(dates)} most recent days for {len(fd):,} counters, "
            f"{withfuel:,} of which carry fuel volume")


def calendar_asset_v() -> str:
    """Cache-bust for the calendar's own assets.

    /assets/ is long-lived, so the URL must change when the FILE changes. The store page
    reused the shell hash (sha1 over shell-v2.*), which a calendar edit never touches, so
    a calendar fix served stale bytes for a day (caught 2026-11-01).
    """
    h = hashlib.sha1()
    for n in ("store-calendar.css", "store-calendar.js"):
        try:
            with open(os.path.join(STATIC, n), "rb") as fh:
                h.update(fh.read())
        except OSError:
            h.update(n.encode())
    return h.hexdigest()[:10]


_CAL_CACHE = {}   # (cc, sid) -> {"days": [...], "taken": epoch}
_CAL_FAIL_SEQ = [0]


def _cal_fail_id():
    """Short correlation id so a page can be matched to its server log line
    without the page ever carrying a filesystem path."""
    _CAL_FAIL_SEQ[0] = (_CAL_FAIL_SEQ[0] + 1) % 100000
    return "cal-%s-%05d" % (time.strftime("%H%M%S"), _CAL_FAIL_SEQ[0])
_CAL_CACHE_MAX = 64


def _cal_cache_put(key, days):
    """Keep the last good day-list per store.

    Why: the calendar changes at most once a day. A blank grid during a storage
    hiccup is a worse lie than a 30-minute-old list, and 06:47 showed the read can
    fail for reasons the process cannot repair in-flight. Bounded so a long-lived
    process cannot grow without limit.
    """
    if len(_CAL_CACHE) >= _CAL_CACHE_MAX and key not in _CAL_CACHE:
        oldest = min(_CAL_CACHE, key=lambda k: _CAL_CACHE[k]["taken"])
        _CAL_CACHE.pop(oldest, None)
    _CAL_CACHE[key] = {"days": days, "taken": time.time()}


def _daily_calendar_fail(cc, sid, err):
    """Return a usable payload instead of an empty one, or an honest empty one."""
    name = getattr(err, "sqlite_errorname", "") or ""
    cached = _CAL_CACHE.get((cc, sid))
    if cached:
        age = int(time.time() - cached["taken"])
        rid = _cal_fail_id()
        # The path detail from _path_report() stays in the log; the page gets only an id.
        log("daily_calendar %s_%s FAILED [%s] (%s: %s); serving cached %d days, age %ds"
            % (cc, sid, rid, name or type(err).__name__, err, len(cached["days"]), age))
        return {"available": True, "days": cached["days"], "stale": True,
                "stale_age_s": age, "error": "ledger_unreadable", "ref": rid}
    rid = _cal_fail_id()
    log("daily_calendar %s_%s FAILED [%s] (%s: %s); no cached copy, returning empty"
        % (cc, sid, rid, name or type(err).__name__, err))
    return {"available": False, "days": [], "error": "ledger_unreadable", "ref": rid}


def daily_calendar(cc, sid):
    """Every day held for this store, for the calendar grid.

    A read failure is not an empty store. Failures are classified by SQLite error:
      * SQLITE_BUSY / SQLITE_LOCKED - a lock, retried with a short backoff;
      * SQLITE_CANTOPEN "unable to open database file" - the PATH could not be
        resolved. Measured: a 30s timeout and further attempts change nothing, so
        retrying is pointless; instead the path and every parent directory are
        stat'ed so the next episode names the component that vanished.
    Either way the last good day-list is served, marked stale, rather than an
    empty grid.
    """
    rows = None
    last_err = None
    for attempt in (1, 2):
        con = None
        try:
            con = _daily_conn()
            rows = con.execute(
                "select date, gross_ex_lottery, gp_ex_lottery, lottery_sales, gross_total,"
                "       gallons, fuel_revenue"
                "  from daily where cc=? and sid=? order by date", (cc, sid)).fetchall()
            break
        except sqlite3.Error as e:
            last_err = e
            name = getattr(e, "sqlite_errorname", "") or ""
            if "BUSY" in name or "LOCKED" in name:
                log("daily_calendar %s_%s attempt %d BUSY/LOCKED (%s); backing off"
                    % (cc, sid, attempt, name))
                time.sleep(0.05 * attempt)
            else:
                # CANTOPEN and anything else path-shaped: no retry can fix it.
                log("daily_calendar %s_%s attempt %d FAILED %s: %s | %s"
                    % (cc, sid, attempt, name or type(e).__name__, e, _path_report()))
                break
        finally:
            if con is not None:
                try:
                    con.close()
                except Exception:
                    pass
    if rows is None:
        return _daily_calendar_fail(cc, sid, last_err)

    fuel = fuel_daily().get(f"{cc}_{sid}") or {}
    today = time.strftime("%Y-%m-%d")
    days = []
    seen = set()
    for r in rows:
        g = r["gallons"]
        fr = r["fuel_revenue"]
        f = fuel.get(r["date"])
        if f is not None:
            # measured per-day fuel wins; a real 0.0 stays 0.0, never null
            g = f.get("gallons")
            fr = f.get("revenue")
        seen.add(r["date"])
        days.append({
            "date": r["date"],
            "gross": round(r["gross_ex_lottery"] or 0, 2),
            "gp": round(r["gp_ex_lottery"] or 0, 2),
            "lottery": round(r["lottery_sales"] or 0, 2),
            "total": round(r["gross_total"] or 0, 2),
            "gallons": (round(g, 1) if g is not None else None),
            "fuel_rev": (round(fr, 2) if fr is not None else None),
            # a part day is not a day's volume
            "partial": bool(r["date"] == today),
        })
    # Days the fuel feed holds but the ledger has no row for (today is always one of these
    # while the till upload for the day has not landed). Without this union the grid stopped
    # at the last ledger day and today's measured gallons were discarded.
    #
    # The dollar fields stay None, not 0: nothing was measured, and a zero would read as a
    # day that took no money. Only the fuel reading is known, so only it is published.
    for d in sorted(fuel):
        if d in seen:
            continue
        f = fuel.get(d) or {}
        days.append({
            "date": d,
            "gross": None,
            "gp": None,
            "lottery": None,
            "total": None,
            "gallons": (round(f["gallons"], 1) if f.get("gallons") is not None else None),
            "fuel_rev": (round(f["revenue"], 2) if f.get("revenue") is not None else None),
            "partial": bool(d == today),
        })
    days.sort(key=lambda x: x["date"])
    if days:
        _cal_cache_put((cc, sid), days)
    return {"available": bool(days), "days": days}


def _path_report():
    """Stat the ledger and every parent, so a CANTOPEN names the missing component."""
    parts = []
    for p in (DAILY_DB, os.path.dirname(DAILY_DB), "/opt/atlas/frontend", "/opt/atlas"):
        try:
            st = os.stat(p)
            parts.append("%s ino=%d mode=%s" % (p, st.st_ino, oct(st.st_mode)))
        except OSError as e:
            parts.append("%s MISSING(%s errno=%s)" % (p, type(e).__name__, e.errno))
    return " | ".join(parts)


def _fuel_for(cc, sid, date, ledger_value, field):
    """One measured fuel figure for one store-day.

    Order of truth: the per-day feed (measured), then the ledger column (legacy, sparse),
    then None. None means "not collected", which is NOT 0.0 and must not be rendered as a
    zero - the caller decides how to say so.
    """
    rec = (fuel_daily().get(f"{cc}_{sid}") or {}).get(date)
    if rec is not None:
        v = rec.get(field)
        if v is not None:
            return v
    return ledger_value


def daily_detail(cc, sid, date):
    """Everything the extract holds for one store-day."""
    try:
        con = _daily_conn()
    except Exception:
        return None
    day = con.execute("select * from daily where cc=? and sid=? and date=?",
                      (cc, sid, date)).fetchone()
    if not day:
        con.close()
        return None
    deps = con.execute(
        "select n.name as department, d.sales, d.gp, d.units, d.gp_pct, d.is_lottery"
        "  from daily_dept d join dept_name n on n.id = d.dept_id"
        " where d.cc=? and d.sid=? and d.date=? order by d.sales desc", (cc, sid, date)).fetchall()
    con.close()
    return {
        "date": date,
        "gross_ex_lottery": round(day["gross_ex_lottery"] or 0, 2),
        "gp_ex_lottery": round(day["gp_ex_lottery"] or 0, 2),
        "lottery_sales": round(day["lottery_sales"] or 0, 2),
        "lottery_gp": round(day["lottery_gp"] or 0, 2),
        "gross_total": round(day["gross_total"] or 0, 2),
        # Fuel is read from the measured daily feed FIRST, exactly as the calendar does.
        # `daily.gallons` is a legacy column populated on 0.4% of rows; reading only it
        # published a real 28,512-gallon day as "0 gal" on 58 stores (found 2026-11-02).
        #
        # When there is no reading the field is None, never 0. A zero is an answered "the
        # pumps took nothing"; a day outside the collected window is "we did not look", and
        # the client says so instead of printing a measured-looking zero.
        "gallons": _fuel_for(cc, sid, date, day["gallons"], "gallons"),
        "fuel_revenue": _fuel_for(cc, sid, date, day["fuel_revenue"], "revenue"),
        "peak_hour": ((fuel_daily().get(f"{cc}_{sid}") or {}).get(date) or {}).get(
            "peak_hour", day["peak_hour"]),
        "departments": [
            {"name": d["department"], "sales": round(d["sales"] or 0, 2),
             "gp": round(d["gp"] or 0, 2), "units": d["units"],
             "gp_pct": d["gp_pct"], "lottery": bool(d["is_lottery"])}
            for d in deps],
    }


def not_found_page() -> tuple[str, int]:
    body = ('<p class="eyebrow">404</p><h1>That page is <em>not on the sheet.</em></h1>'
            f'<p><a href="{PREFIX}/">Back to the register</a></p>')
    doc, _ = page("404.html", title="Atlas — not found", description="Not found",
                  active="", body=body, state="live", status=404)
    return doc, 404


def _period_lottery(period):
    """Lottery sales inside one period, from that period's own department rows.

    Returns (lottery_sales, reconciles). reconciles is False when the department rows do not add
    up to the period's reported sales - in that case the caller must NOT net, because the lottery
    figure would be taken from a payload that disagrees with its own total.
    """
    deps = period.get("departments") or []
    if not deps:
        return 0.0, False
    total = float(period.get("sales") or 0)
    dsum = sum(float(d.get("sales") or 0) for d in deps)
    lot = sum(float(d.get("sales") or 0) for d in deps
              if _is_lottery_dept(d.get("department")))
    return round(lot, 2), abs(dsum - total) <= 0.05


def _is_lottery_dept(name):
    n = (name or "").strip()
    if not n or LOTTERY_DENY_RE.search(n):
        return False
    if re.search(r"\blot\b", n, re.I):
        return True
    return bool(LOTTERY_RE.search(n))



# ---------------------------------------------------------------- entity block
# Renders the Comptroller identity block for one store from data/entity/<cc>_<sid>.json, built by
# sos-agent (Rust) from two anonymous Texas Comptroller datasets (9cir-efmm franchise register,
# 3kx8-uryv permitted sales-tax locations). When the file is absent the section is omitted: an
# absent reading and an empty reading are different statements, and only one of them is true.
ENTITY_DIR = "/opt/atlas/frontend/data/entity"


def entity_block(key) -> str:
    if not key:
        return ""
    path = os.path.join(ENTITY_DIR, str(key).replace(":", "_") + ".json")
    try:
        with open(path, encoding="utf-8") as fh:
            d = json.load(fh)
    except Exception:
        return ""
    rows = []

    def row(label, value, note=""):
        if value in (None, "", [], {}):
            return
        suffix = ' <span class="note">' + esc(note) + "</span>" if note else ""
        rows.append("<tr><th scope=\"row\">" + esc(label) + "</th><td>"
                    + esc(value) + suffix + "</td></tr>")

    row("Company", d.get("company"))
    row("Trading name (DBA)", d.get("dba"), "on the sales-tax permit for this address")
    outlet = d.get("outlet") or {}
    if outlet.get("address"):
        row("Permit address", outlet.get("address"))
    row("County code", d.get("county_code"), "Texas Comptroller county code")
    if d.get("sos_file_number"):
        status = {"A": "active", "R": "revoked", "Y": "forfeited"}.get(
            d.get("sos_status"), d.get("sos_status"))
        row("SOS file number", d.get("sos_file_number"),
            ("charter status " + str(status)) if status else "")
    row("Chartered", (d.get("sos_charter_date") or "")[:10])
    row("Organisational type", d.get("organizational_type"))
    row("Principal office", d.get("taxpayer_address"))
    chain = d.get("chain") or {}
    n = chain.get("live_locations")
    if n:
        row("Permitted locations",
            str(n) + (" (multi-location operator)" if n > 1 else ""))
    if d.get("entity_status") and d["entity_status"] != "current":
        row("Trading status", d["entity_status"])

    if not rows:
        return ""
    match = d.get("match") or "none"
    score = d.get("match_score")
    note = {
        "exact": "Matched to the Comptroller record on address and ZIP.",
        "fuzzy": "Probable match to the Comptroller record (score "
                 + str(score) + "). Treat as a candidate, not a confirmed link.",
        "none": "No Comptroller record found at this address. Company, DBA and ownership "
                "are not on file here.",
    }.get(match, "")
    if d.get("entity_status") and d["entity_status"] != "current":
        note += (" The permit at this address has closed, so the entity named may no longer "
                 "trade here.")
    return fill(read("store_entity_block.html"), entity_rows="".join(rows),
                entity_note=esc(note))


def store_page(self, key: str):
    try:
        return _store_page(self, key)
    except Exception as exc:
        # A page-building failure must end as a response, not as a dropped socket: the
        # client gets an error page and the log gets the key, instead of an empty reply
        # nobody can trace back to a store.
        sys.stderr.write("store_page: %s failed for %s: %r\n" % (type(exc).__name__, key, exc))
        try:
            return not_found_page()
        except Exception:
            return ("<h1>Store page unavailable</h1>", 500)


def _store_page(self, key: str):
    _dl = dept_lines()
    if not re.fullmatch(r"\d{3,8}[:_]\d{1,6}", key or ""):
        return not_found_page()
    try:
        # The URL key is <cc>_<sid>; metrics files are <cc>_<sid>.json and the upstream
        # lookup keys on cc:sid. Normalise before composing the path, or the request
        # becomes 110050_46.json.json and every counter 404s.
        _k = key.replace(":", "_")
        rec = upstream_json(f"/api/store/{_k}.json")
    except Exception:
        # store_page is used as `doc, code = store_page(...)`: sending the 404 here and
        # returning None crashed the unpack. Return a document instead.
        return not_found_page()
    # An upstream error document is not a store record. Captures that never got a
    # sales-by-week payload are stored as {"key": ..., "error": "no_anchor"}, and
    # formatting a page out of one raised before the response was written, killing the
    # connection with no status line (curl 000, browser ERR_EMPTY_RESPONSE). There is no
    # record to show, so say so instead of half-rendering it.
    # Key off the DATA, not the presence of an error string. Some captures carry a stale
    # "unparsed: ..." note from one host attempt while holding a complete period set from
    # another; those are working pages, and treating them as errors 404s real stores.
    # Only a payload with nothing to render is a genuine miss.
    if not rec.get("periods"):
        sys.stderr.write("store_page: no record for %s (%s)\n"
                         % (key, rec.get("error") or "no periods"))
        return not_found_page()
    periods = rec.get("periods") or {}
    def _prow(k, v):
        sales = float(v.get("sales") or 0)
        lot, rec = _period_lottery(v)
        net_cell = (f'<td class="num"><strong>{money(sales - lot)}</strong></td>'
                    if rec else '<td class="num" title="department rows do not reconcile">'
                               '<span class="na">—</span></td>')
        lot_cell = (f'<td class="num">{money(lot)}</td>' if rec
                    else '<td class="num"><span class="na">—</span></td>')
        return (f'<tr><td>{esc(PERIOD_LABEL.get(k, k))}</td>'
                f'<td class="num">{money(sales)}</td>{lot_cell}{net_cell}'
                f'<td class="num">{money(v.get("gp"))}</td>'
                f'<td class="num">{pct(v.get("gp_pct"))}</td>'
                f'<td class="num">{num(v.get("units"))}</td>'
                f'<td class="mono">{esc(v.get("period_start"))} → {esc(v.get("period_end"))}'
                f'</td></tr>')

    prows = "".join(_prow(k, v) for k, v in periods.items() if isinstance(v, dict))
    live = periods.get("ytd") or periods.get("last_month") or {}
    depts_all = sorted(live.get("departments") or [], key=lambda d: -float(d.get("sales") or 0))
    top = depts_all[:10]
    dsum = sum(float(d.get("sales") or 0) for d in top)
    total = float(live.get("sales") or 0)
    rest = total - dsum
    drows = "".join(
        f'<tr><td>{esc(d.get("department"))}</td><td class="num">{money(d.get("sales"))}</td>'
        f'<td class="num">{pct(d.get("share"))}</td></tr>'
        for d in top
    )
    rest_row = ""
    if top and rest > 0.5:
        rest_row = (f'<tr class="rest"><td>Other lines ({max(0, len(depts_all) - len(top))})</td>'
                    f'<td class="num">{money(rest)}</td><td class="num">—</td></tr>'
                    f'<tr class="rest"><td>Period total</td><td class="num">{money(total)}</td><td></td></tr>')
    _st = rec.get("_store") or {}
    _street = (_st.get("street") or "").strip()
    _city = (_st.get("city") or rec.get("city") or "").strip()
    _zip = (_st.get("zip") or "").strip()
    _phone = (_st.get("phone") or "").strip()
    # Build "street, city, ZIP" but never emit a stray comma when a part is missing.
    _tail = ", ".join(x for x in (_city, _zip) if x)
    address_line = ", ".join(x for x in (_street, _tail) if x)
    contact_line = _phone
    _parts = _k.split("_")
    _cal = daily_calendar(_parts[0], _parts[-1])
    # Store identity (key + coordinates) is admin-only. The anchor date is a
    # freshness statement, not identity, and stays visible to every user.
    # Rendered server-side: a non-admin's HTML never contains the values at all,
    # so there is nothing to reveal by reading the page source or a cached copy.
    if is_admin(self):
        identity = (' · key <span class="mono">%s</span> · '
                    'coordinates <span class="mono">%s, %s</span>'
                    % (esc(rec.get("key")), esc(rec.get("lat")), esc(rec.get("lon"))))
    else:
        identity = ""
    # Street View: the panorama is only offered when (a) the server holds a Maps API key and
    # (b) this store has coordinates. Otherwise the tile keeps its placeholder and its
    # "Open in Maps" link-out, which needs no key and bills nothing.
    # Fuel section data. Only days the pump feed actually answered for are included; the
    # collector writes nothing for a day it never read, so the distinction is structural
    # rather than a flag that has to be kept in sync.
    _fuel_rec = fuel_daily().get(_k)
    fuel_rows = []
    for _d in sorted((_fuel_rec or {}), reverse=True):
        _f = _fuel_rec.get(_d) or {}
        _g = _f.get("gallons")
        _r = _f.get("revenue")
        fuel_rows.append({
            "date": _d,
            "gallons": (round(_g, 1) if _g is not None else None),
            "revenue": (round(_r, 2) if _r is not None else None),
            "ppg": (round(_r / _g, 3) if (_g and _r is not None) else None),
            "peak_hour": _f.get("peak_hour"),
            "partial": bool(_d == time.strftime("%Y-%m-%d")),
        })
    _meas = [r for r in fuel_rows if r["gallons"] is not None]
    fuel_payload = {
        "rows": fuel_rows,
        "total_gallons": round(sum(r["gallons"] for r in _meas if r["gallons"] is not None), 1),
        "total_revenue": round(sum(r["revenue"] for r in _meas if r["revenue"] is not None), 2),
        "measured_days": len(_meas),
        "first": _meas[-1]["date"] if _meas else None,
        "last": _meas[0]["date"] if _meas else None,
    }
    _gkey = (os.environ.get("GMAPS_KEY") or "").strip()
    _has_coords = rec.get("lat") is not None and rec.get("lon") is not None
    sv_ready = bool(_gkey) and _has_coords
    if sv_ready:
        sv_map_attrs = (' data-sv-lat="%s" data-sv-lon="%s"' % (esc(rec.get("lat")), esc(rec.get("lon"))))
        # Neutral until the Maps API answers. "Live panorama" was a claim made at
        # render time, before anything had been asked, and it stayed on screen for
        # stores Google has no imagery for. store-calendar.js sets the true state
        # from the API's own status.
        sv_note_text = "Street view"
    elif not _has_coords:
        sv_note_text = "No address on record"
    else:
        sv_note_text = "Imagery pending \u2014 opening in Google Maps"
    body = fill(read("store.html"), name=esc(rec.get("name")), city=esc(rec.get("city")),
                biz=esc(rec.get("biz")), identity=identity,
                lat=esc(rec.get("lat")), lon=esc(rec.get("lon")),
                anchor=esc(nice_date(rec.get("anchor_date"))), period_rows=prows,
                fuel_json=json.dumps(fuel_payload).replace("</", "<\\/"),
                maps_href=esc(_maps.maps_href(_street, _city, _zip)),
                dir_href=esc(_maps.directions_href(_street, _city, _zip)),
                sv_note=esc(sv_note_text),
                SV_MAP_ATTRS=sv_map_attrs,
                dept_rows=drows + rest_row, search_action=f"{PREFIX}/search",
                calendar_json=json.dumps(_cal).replace("</", "<\\/"),
                store_key=json.dumps({"cc": _parts[0], "sid": _parts[-1]}),
                cal_v=calendar_asset_v(),
                asset_v=shellpage_v2._v(HERE),
                address_line=esc(address_line),
                contact_line=esc(contact_line),
                ENTITY_BLOCK=entity_block(rec.get("key")),
                **{"DEPT_LINES_ANCHORED": num(_dl.get("anchored_lines") or 0),
                   "DEPT_LINES_STORES": num(_dl.get("anchored_stores") or 0),
                   "DEPT_LINES_ANCHOR": esc(_dl.get("anchor") or "")})
    return page("store.html", title=f"Atlas — {rec.get('name')}", description="One counter record.",
                active="", body=body, state="live", anchor=rec.get("anchor_date") or "", handler=self)


def store_day(self, rest):
    """JSON for one store-day. /api/store-day/<cc>/<sid>/<YYYY-MM-DD>"""
    parts = [p for p in rest.split("/") if p]
    if len(parts) != 3:
        return self._json({"error": "expected cc/sid/date"})
    cc, sid, date = parts
    if not re.fullmatch(r"\d{3,8}", cc) or not re.fullmatch(r"\d{1,6}", sid):
        return self._json({"error": "bad store key"})
    if not re.fullmatch(r"\d{4}-\d{2}-\d{2}", date):
        return self._json({"error": "bad date"})
    d = daily_detail(cc, sid, date)
    if d is None:
        return self._json({"error": "no data for that day"})
    return self._json(d)


# county_fips is selected so /map can report an exact distinct county count from
# the same filtered set as the pins, instead of the old int(list) that always gave 0.
# Detail index for the /map click card (name, address, phone), keyed cc:sid.
# Written by ops/build_store_index.py; the page degrades to "Not on record" if
# it is absent rather than failing to render.
MAP_STORE_INDEX = "/opt/atlas/frontend/data/map_stores.json"

# Ranges present in assets/map/glyphs-subset/ (see tools/subset_glyphs.py).
# Anything outside this set is served from the full tree.
# Types worth compressing: text-ish assets only. NEVER pbf/pmtiles/woff2/png -
# those are already compressed, and re-compressing them costs CPU for no gain.
_COMPRESSIBLE_TYPES = __import__("re").compile(
    r"^(text/|application/(javascript|json|geo\+json|manifest\+json|x-icon))")

_GLYPH_SUBSET_RANGES = frozenset({"0-255.pbf", "256-511.pbf"})

MAP_SQL = (
    "select json_build_object('pts', coalesce(json_agg(json_build_object("
    "'key', store_key, 'name', name, 'city', city, 'lat', lat, 'lon', lon, "
    "'closed', closed, "
    "'county_fips', county_fips)), '[]'::json), "
    "'counties', count(distinct county_fips))::text "
    "from store_address where lat is not null and lon is not null "
    "and lon between -106.65 and -93.51 and lat between 25.84 and 36.50"
)

_map_cache = {"at": 0.0, "data": None}
MAP_TTL = 600


def map_store_points() -> list:
    """Store points for /map, read from the geo register (store_address).

    The geo register is the authority for position; a counter with no verified
    coordinate is absent from the map rather than placed by a guess.
    """
    now = time.time()
    if _map_cache["data"] is not None and now - _map_cache["at"] < MAP_TTL:
        return _map_cache["data"]
    try:
        env = dict(os.environ, PGOPTIONS="-c statement_timeout=60000")
        out = subprocess.run(GEO_PSQL + [MAP_SQL], capture_output=True, text=True,
                             timeout=90, check=True, env=env).stdout.strip()
        data = json.loads(out)
    except Exception as exc:
        log(f"map miss: {exc!r}")
        if _map_cache["data"] is not None:
            return _map_cache["data"]
        return [], 0
    if isinstance(data, list):
        # Backwards tolerant: an older payload shape was a bare point list.
        data = {"pts": data, "counties": 0}
    pts = data.get("pts") or []
    counties = int(data.get("counties") or 0)
    result = (pts, counties)
    _map_cache.update(at=now, data=result)
    return result


def _round_coord(v, nd=3):
    """Round a coordinate for a non-admin pin, or None if it is absent/invalid."""
    try:
        return round(float(v), nd)
    except (TypeError, ValueError):
        return None


def map_page(self):
    # Both figures come from the same filtered query, so the strip can never
    # disagree with the pins drawn below it. (The old code did
    # int(geo_stats()["counties"]) on a json_agg array, which always raised and
    # silently produced "0 counties".)
    pts, counties = map_store_points()
    # Detail index for the click card: name / street / city / zip / phone, keyed
    # by cc:sid. Built offline by ops (ops/build_store_index.py) because it needs
    # ~2,500 upstream store reads; serving it here keeps the page render cheap.
    # A missing file renders the card with "Not on record" rather than failing
    # the page, and the reason is logged rather than swallowed.
    try:
        with open(MAP_STORE_INDEX, encoding="utf-8") as fh:
            store_index = json.load(fh)
    except Exception as exc:
        log(f"map store index unavailable: {exc!r}")
        store_index = {}
    # Admin-only detail. `pts` itself stays exact - map_store_points() is the shared
    # reader and must keep returning what the land register says - so the filter
    # happens here, on the render path only. A non-admin's HTML carries no cc:sid,
    # no store name/phone index, and coordinates rounded to ~110 m so the page still
    # draws the estate without publishing a citable position per counter.
    if is_admin(self):
        pts_out, index_out = pts, store_index
    else:
        pts_out = [{"name": "", "city": p.get("city") or "", "closed": p.get("closed"),
                    "lat": _round_coord(p.get("lat")), "lon": _round_coord(p.get("lon"))}
                   for p in pts]
        index_out = {}
    body = fill(read("map.html"),
                STORE_COUNT=num(len(pts)),
                COUNTY_COUNT=num(counties),
                STORES_JSON=json.dumps(pts_out, separators=(",", ":")),
                STORE_INDEX_JSON=json.dumps(index_out, separators=(",", ":")),
                MAP_ASSET_V=_asset_v("map/map-init.js"))
    return page("map.html", title="Atlas — map",
                description="Where the estate actually sits.",
                active="/map", body=body, state=register_state(),
                anchor=GEO_LAST_VERIFIED, handler=self)


def about_page(self):
    _dl = dept_lines()
    body = fill(read("about.html"),
                **{"DEPT_LINES_ALL": num(_dl.get("all_lines") or 0),
                   "DEPT_LINES_ALL_STORES": num(_dl.get("all_stores") or 0),
                   "GEO_DATE": nice_date(GEO_LAST_VERIFIED)})
    # active="about": About is a header destination, so it must be able to show
    # itself as current. It carried "" and rendered with data-sec="" and no
    # aria-current, so a link the header advertises never lit up.
    return page("about.html", title="Atlas — about", description="What Atlas reads, and what it does not claim.",
                active="about", body=body, state=register_state(), anchor=GEO_LAST_VERIFIED, handler=self)


def contact_page(self, sent: bool = False, error: str = ""):
    # {{sent}} used to be filled with the literal "1", so a successful submission
    # rendered a stray digit where the confirmation belongs. It is now a sentence
    # in a live region, so the redirect result is both visible and announced.
    sent_block = ('<p class="msg ok" role="status">Request received \u2014 we will reply to '
                  'the address you gave.</p>' if sent else "")
    body = fill(read("contact.html"), action=f"{PREFIX}/contact", sent=sent_block,
                error=esc(ERRORS.get(error, error) if error else ""))
    return page("contact.html", title="Atlas — request access", description="Ask for access to the register.",
                active="", body=body, handler=self)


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



def export_index_page(self):
    import importlib.util as _ilu
    try:
        mod = _export_module()
        items = mod.export_page(esc)
    except Exception as e:
        log(f"export index failed: {e!r}")
        return not_found_page()
    body = fill(read("export.html"), export_items="".join(items),
                FUEL_COVERAGE=fuel_coverage())
    return page("export.html", title="Atlas — exports",
                description="Download the published datasets as CSV or JSON, with their limits embedded in each file.",
                active="/export", body=body, state=register_state(), anchor="", handler=self)


def _export_module():
    """The export module lives beside this file; load it once per process."""
    global _EXPORT_MOD
    try:
        return _EXPORT_MOD
    except NameError:
        pass
    import importlib.util as _ilu
    spec = _ilu.spec_from_file_location("atlas_export", os.path.join(HERE, "export_mod.py"))
    mod = _ilu.module_from_spec(spec)
    spec.loader.exec_module(mod)
    globals()["_EXPORT_MOD"] = mod
    return mod



class Handler(BaseHTTPRequestHandler):
    server_version = "atlas-frontend"
    sys_version = ""

    def _headers(self, code: int, ctype: str, length: int, cache: str = "no-store",
                 extra=None) -> None:
        # This method calls end_headers() itself. Never send_header() after calling it:
        # the header line is then written into the body and silently corrupts the response
        # (measured: every CSV download began with "Content-Disposition: attachment...").
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(length))
        self.send_header("Cache-Control", cache)
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "strict-origin-when-cross-origin")
        self.send_header("X-Frame-Options", "DENY")
        for k, v in (extra or ()):
            self.send_header(k, v)
        self.send_header("Content-Security-Policy",
                         # connect-src (2026-10-31): without it default-src 'none' blocked every
                         # fetch() from an Atlas page, so the shell could not read /auth/me and the
                         # account slot never resolved. Scoped to 'self': same-origin only.
                         # worker-src (2026-11-03): MapLibre GL JS parses vector tiles in a
                         # Web Worker created from a blob: URL. Without worker-src, workers
                         # inherit script-src 'self', which blocks it, so the map renders an
                         # empty canvas and logs only "Worker failed to load". Workers only -
                         # script-src, connect-src and every other directive are unchanged.
                         # Google Maps JS API (2026-11-04): the store tile now renders a real
                         # Street View panorama. Permitted hosts are the narrowest set the API
                         # needs: its loader + script bundles, its raster tiles/sprites, and its
                         # XHR endpoints. No wildcard, no unsafe-inline, no unsafe-eval.
                         "default-src 'none'; "
                         "script-src 'self' https://maps.googleapis.com https://maps.gstatic.com; "
                         "style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; font-src 'self' https://fonts.gstatic.com; "
                         "img-src 'self' data: https://maps.googleapis.com https://maps.gstatic.com "
                         "https://*.googleapis.com https://*.ggpht.com; "
                         "connect-src 'self' https://maps.googleapis.com https://*.googleapis.com; "
                         "worker-src 'self' blob:; "
                         # manifest-src: WebKit refuses the manifest under default-src
                         # 'none' and logs a CSP error on every page; Chromium and
                         # Firefox fetch it either way. Measured on WebKit 26.0.
                         "manifest-src 'self'; "
                         "form-action 'self'; frame-ancestors 'none'; base-uri 'none'")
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

    def export_download(self, rest: str, head: bool = False):
        """Serve /export/<kind>.<csv|json>. Unknown kinds 404 rather than erroring.

        Every header must be sent BEFORE end_headers(); anything added afterwards is
        written into the file body and silently corrupts the download.
        """
        if "." not in rest:
            return self.not_found()
        kind, fmt = rest.rsplit(".", 1)
        if fmt not in ("csv", "json"):
            return self.not_found()
        try:
            got = _export_module().export_file(kind, fmt)
        except Exception as e:
            log(f"export {rest} failed: {e!r}")
            return self.not_found()
        if not got:
            return self.not_found()
        name, ctype, body = got
        raw = body.encode("utf-8")
        self._headers(200, ctype, len(raw), cache="no-store", extra=[
            ("Content-Disposition", 'attachment; filename="%s"' % name),
            ("X-Atlas-Export", kind),
        ])
        if head:
            return
        self.wfile.write(raw)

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

        if path.startswith("/assets/map/tiles/"):
            return self.tile(path[len("/assets/map/tiles/"):], head=head)
        if path.startswith("/assets/map/glyphs/"):
            # GLYPH SUBSET (2026-11-04). Only ranges 0-255 and 256-511 are part of
            # the Texas label set; the client used to fetch 0-255 from a tree that
            # held 64 ranges per font. Serve the pre-built subset when the range is
            # in it, and fall back to the full tree otherwise, so an unexpected
            # range degrades to the old behaviour instead of 404-ing into tofu.
            rel = urllib.parse.unquote(path[len("/assets/"):])
            bare = rel[len("map/glyphs/"):] if rel.startswith("map/glyphs/") else rel
            stem = bare.rsplit("/", 1)[-1]
            if stem in _GLYPH_SUBSET_RANGES:
                return self.static("map/glyphs-subset/" + bare)
            return self.static(rel)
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
            return self._redirect(PREFIX + (f"/store/{key_path(target)}/" if target else "/stores"), 301)
        if path == "/sitemap.xml":
            return self.sitemap()
        if path == "/stores":
            # stores_page() re-clamps to the real page count (100 rows/page), so hi
            # here only has to stop absurd values reaching it; 1_000_000 is above any
            # size the register can plausibly reach.
            doc, code = stores_page(self, (q.get("q") or [""])[0].strip(),
                                    qint(q, "page", default=1, lo=1, hi=1000000))
        elif path == "/":
            doc, code = home_page(self)
        elif path in ("/homes", "/retail", "/market", "/modisoft", "/parcels"):
            doc, code = section_page(self, path[1:])
        elif path == "/search":
            doc, code = search_page(self, (q.get("q") or [""])[0].strip())
        elif path.startswith("/store/"):
            doc, code = store_page(self, path[len("/store/"):])
        elif path.startswith("/store-day/"):
            # NOT /api/*: Caddy routes /api/* to the auth service on 8092, so an
            # /api/ endpoint never reaches this handler in production (measured:
            # /api/store-day/... returned 302 -> /login from Cloudflare).
            return store_day(self, path[len("/store-day/"):])
        elif path == "/method":
            doc, code = method_page(self)
        elif path == "/coverage":
            doc, code = coverage_page(self)
        elif path == "/rankings":
            # /rankings had no view of its own: it aliased the cities page, so the nav
            # item and the footer label promised content that did not exist. Send it to
            # the register browser, which is what the word means on this site; a 308
            # keeps crawlers from indexing two URLs for one page.
            self.send_response(308)
            self.send_header("Location", PREFIX + "/stores")
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        elif path == "/cities":
            doc, code = cities_page(self)
        elif path == "/departments":
            doc, code = departments_page(self)
        elif path in ("/items", "/sku"):
            doc, code = items_page(self)
        elif path == "/export":
            doc, code = export_index_page(self)
        elif path == "/theme":
            qs = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query)
            want = (qs.get("set") or ["light"])[0].lower()
            want = "dark" if want == "dark" else "light"
            back = (qs.get("to") or f"{PREFIX}/")[0]
            # only same-site paths, so this cannot be used as an open redirect
            if not back.startswith("/") or back.startswith("//"):
                back = f"{PREFIX}/"
            self.send_response(303)
            self.send_header("Location", back)
            self.send_header(
                "Set-Cookie",
                f"atlas_theme={want}; Path=/; Max-Age=31536000; SameSite=Lax")
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        elif path in ("/segments", "/trades"):
            doc, code = segments_page(self)
        elif path.startswith("/export/"):
            return self.export_download(path[len("/export/"):], head=head)
        elif path == "/map":
            doc, code = map_page(self)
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

    # Stable across releases: the archive is not copied into every release, and a
    # per-release symlink silently 404s after a rollback or a fresh deploy.
    TILE_DIR = next((p for p in (
        "/opt/atlas/shared/tiles",
        os.path.join(HERE, "data", "tiles"),
        "/opt/atlas/frontend/data/tiles",
    ) if os.path.isdir(p)), os.path.join(HERE, "data", "tiles"))

    def tile(self, rel: str, head: bool = False):
        """Serve a PMTiles archive with HTTP Range support.

        static() reads the whole file into memory, which is impossible for a 1.4 GB
        archive and pointless for PMTiles anyway: the browser fetches only the byte
        ranges it needs (header, directory, then individual tiles). Range support is
        what makes a single-archive tile source viable, so it is implemented here
        rather than reusing static().
        """
        safe = os.path.normpath(rel).lstrip("/")
        if safe.startswith("..") or "/../" in safe or not safe:
            return self.not_found()
        full = os.path.join(self.TILE_DIR, safe)
        if not os.path.isfile(full):
            return self.not_found()
        size = os.path.getsize(full)
        rng = self.headers.get("Range")

        start, end = 0, size - 1
        partial = False
        if rng and rng.startswith("bytes="):
            spec = rng[len("bytes="):].split(",")[0].strip()
            a, _, b = spec.partition("-")
            try:
                if a == "":
                    start = max(0, size - int(b))
                else:
                    start = int(a)
                    if b:
                        end = min(int(b), size - 1)
            except (ValueError, TypeError):
                start, end = 0, size - 1
            if start > end or start >= size:
                self.send_response(416)
                self.send_header("Content-Range", "bytes */%d" % size)
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            partial = True

        length = end - start + 1
        self.send_response(206 if partial else 200)
        self.send_header("Content-Type", "application/octet-stream")
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Content-Length", str(length))
        if partial:
            self.send_header("Content-Range", "bytes %d-%d/%d" % (start, end, size))
        # The archive is immutable; the browser may keep ranges it has already fetched.
        self.send_header("Cache-Control", "public, max-age=86400")
        self.end_headers()
        if head:
            return
        with open(full, "rb") as fh:
            fh.seek(start)
            left = length
            while left > 0:
                chunk = fh.read(min(262144, left))
                if not chunk:
                    break
                try:
                    self.wfile.write(chunk)
                except (BrokenPipeError, ConnectionResetError):
                    return
                left -= len(chunk)

    def static(self, rel: str):
        safe = os.path.normpath(rel).lstrip("/")
        if safe.startswith("..") or "/../" in safe:
            return self.not_found()
        full = os.path.join(STATIC, safe)
        if not os.path.isfile(full):
            return self.not_found()
        # mjs (2026-11-03): MapLibre's Web Worker is an ES module. Module scripts are
        # MIME-checked strictly, so serving .mjs as octet-stream makes the browser
        # refuse to execute it ("non-JavaScript MIME type") and the map renders blank.
        ctype = {"css": "text/css; charset=utf-8", "js": "text/javascript; charset=utf-8",
                 "mjs": "text/javascript; charset=utf-8",
                 "geojson": "application/geo+json", "json": "application/json",
                 "svg": "image/svg+xml", "woff2": "font/woff2",
                 # Favicon set + PWA manifest. Without an explicit type the
                 # manifest is served as octet-stream, which browsers reject
                 # outright, so the icon set silently never installs.
                 "ico": "image/x-icon", "png": "image/png",
                 "webmanifest": "application/manifest+json"}.get(safe.rsplit(".", 1)[-1], "application/octet-stream")
        with open(full, "rb") as fh:
            raw = fh.read()

        # PERF (2026-11-04): this server had no compression at all. MEASURED:
        # atlas-map.js went out at 1,166,026 bytes on every request with no
        # Content-Encoding, while the same file gzips to 314,300 - 850 KB of dead
        # weight on the single largest asset (50% of the page). Caddy's encode
        # directive does not cover this route, so it is done here.
        #
        # Safety: only text-ish types, only bodies over 1 KB, only when the client
        # sent Accept-Encoding: gzip. Any failure falls through to the identity
        # path, so a gzip bug can slow nothing down and break nothing.
        if (_COMPRESSIBLE_TYPES.match(ctype) and len(raw) >= 1024
                and "gzip" in (self.headers.get("Accept-Encoding") or "").lower()):
            try:
                packed = gzip.compress(raw, compresslevel=6)
                if len(packed) < len(raw):
                    # _headers() calls end_headers() itself - passing these as
                    # `extra` is the only correct way to add them. A send_header()
                    # after it writes into the body (see the note on _headers).
                    self._headers(200, ctype, len(packed), cache="public, max-age=86400",
                                  extra=(("Content-Encoding", "gzip"),
                                         # Required: the body now varies by request
                                         # header; without Vary a shared cache may
                                         # serve gzip to a client that cannot decode it.
                                         ("Vary", "Accept-Encoding")))
                    self.wfile.write(packed)
                    return
            except Exception:
                pass  # fall through to identity; never break a working response

        self._headers(200, ctype, len(raw), cache="public, max-age=86400",
                      extra=(("Vary", "Accept-Encoding"),))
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
        # A11Y 2026-11-01 (F7): was a bare <h1> with a stray </p> and no eyebrow, so this
        # 404 looked different from not_found_page()'s. Both now emit the same closed markup.
        body = ('<p class="eyebrow">404</p><h1>That page is <em>not on the sheet.</em></h1>'
                    f'<p><a href="{PREFIX}/">Back to the register</a></p>')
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
