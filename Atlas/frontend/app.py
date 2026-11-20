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


def geo_stats(deadline: float | None = None) -> dict:
    now = time.time()
    if _geo["data"] and now - _geo["at"] < GEO_TTL:
        return _geo["data"]
    try:
        env = dict(os.environ, PGOPTIONS="-c statement_timeout=180000")
        out = subprocess.run(GEO_PSQL + [GEO_SQL], capture_output=True, text=True,
                             timeout=deadline if deadline else 120, check=True,
                             env=env).stdout.strip()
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
    # `open` is how many counters carry a figure at all. The discovery-census `closed`
    # flag is no longer consulted (owner, 2026-11-08): it never described trading —
    # 1,946 of the counters it flagged closed reported real sales — and a counter that
    # reports is the only distinction this site needs to draw.
    open_now = sum(1 for s in stores if any(x is not None for x in (s.get("v") or [])))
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
        "ytd": _ex_lottery_sales(totals.get("ytd") or {}),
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
        a[0] += _store_ex_lottery({"v": v})
        a[1] += 1
    rows = sorted(((c, v[0], v[1]) for c, v in agg.items()), key=lambda r: -r[1])
    return rows[:limit]


def biz_rows(f: dict) -> list[tuple[str, int, int]]:
    agg: dict[str, list] = {}
    for s in f["stores"]:
        b = (s.get("biz") or "Unclassified").replace("  ", " ").strip() or "Unclassified"
        a = agg.setdefault(b, [0, 0])
        a[0] += 1
        if any(x is not None for x in (s.get("v") or [])):
            a[1] += 1
    return sorted(((b, v[0], v[1]) for b, v in agg.items()), key=lambda r: -r[1])


PERIOD_LABEL = {"live": "today", "yesterday": "yesterday", "last_week": "last week",
                "last_month": "last month", "ytd": "year to date"}

SECTIONS = {
    "homes": {
        "n": "01", "label": "Homes & Communities", "short": "Homes", "behind": "Land register · buildings and the parcels they sit on", "route": "/homes",
        # Owner decision 2026-11-01: /homes is deferred to a later build.
        # Item 13 (2026-11-06): the headline no longer states a figure the page does not
        # publish. It used to read "Nine million buildings, on the record" while the body
        # said the building-footprint table "this register does not yet carry" - an
        # over-promise directly above its own retraction. Copy only; no figure changed.
        "h1": "Homes and communities, <em>as the county files them.</em>",
        "covers": "Residential stock, county by county: buildings, their footprint, the parcel they sit on and the year the county reappraised. This door is not built yet, so it publishes no figures today.",
        "will": ["Buildings per county, with the share of parcels that carry one",
                 "Housing stock by decade, where the appraisal district publishes it",
                 "Communities as plats, not as marketing names"],
        "needs": "the county building-footprint table, which this register does not carry yet",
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
        ytd_total = _ex_lottery_sales(ytd)
        cities = {}
        for st in stores:
            v = st.get("v") or []
            city = city_name(st)
            if not city or len(v) < 9:
                continue
            a = cities.setdefault(city, [0.0, 0])
            a[0] += _store_ex_lottery({"v": v})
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


def _items_empty() -> bool:
    """True when sku.json currently carries no rows.

    Used only to label the Items nav entry. An unreadable artifact returns False - the
    nav is not the place to report a build problem, and the page itself explains.
    """
    try:
        with open(os.path.join(HERE, "sku.json"), encoding="utf-8") as fh:
            return not ((json.load(fh) or {}).get("rows") or [])
    except Exception:
        return False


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
            asset_v=shellpage_v2._v(HERE),
            items_empty=_items_empty()), status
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
        # Item 15 (2026-11-06): no og:url on a status >= 400 page, for the same reason
        # shellpage_v2 drops the canonical there - canonical_url() falls back to the site
        # root without a request, so an error page would advertise the homepage's URL.
        og_url=('<meta property="og:url" content="%s">' % html.escape(canonical_url(handler), quote=True))
               if handler is not None and int(status) < 400 else "",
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
        # Owner decision 2026-11-08: the open/closed census flag is no longer published.
        # A counter is covered or it is not; whether a census pass found its doors open
        # never described its trading and is not shown.
        mapped_total=num(total),
        cluster_n=num(cluster_n),
        cluster_days=num(cluster_days),
    )
    return page("coverage.html", title="Atlas — coverage",
                description="How many counters are current, how far behind the rest are, and what the register's stale flag means.",
                active="/coverage", body=body, state=register_state(), anchor=latest, handler=self)




# ── city league ─────────────────────────────────────────────────────────────
# City names arrive in mixed case (836 raw spellings for 585 cities), so they are
# grouped upper-case or a city is invented every time a feed changes capitalisation.
# The open/closed census flag is no longer used or shown anywhere (owner, 2026-11-08):
# a counter belongs on this page because it reports figures, and the flag never
# described trading — most counters it called closed were reporting.
def _ytd(r):
    try:
        return _store_ex_lottery(r)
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
        if any(x is not None for x in (s.get("v") or [])):
            a["open"] += 1

    grand = sum(a["s"] for a in agg.values())
    ranked = sorted(agg.items(), key=lambda kv: -kv[1]["s"])
    rows = []
    for i, (city, a) in enumerate(ranked[:40], 1):
        share = f"{a['s'] / grand * 100:.1f}%" if grand else "—"
        # Linked so the league table is a way IN to the register, not a dead end. The
        # destination is the same filter /stores already understands.
        href = PREFIX + "/stores?city=" + urllib.parse.quote(city.title()) + "&sort=sales"
        rows.append(f"<tr><td class=\"num\">{i}</td>"
                    f"<td><a href=\"{esc(href)}\">{esc(city.title())}</a></td>"
                    f"<td class=\"num\">{num(a['n'])}</td>"
                    f"<td class=\"num\">{_money(a['s'])}</td>"
                    f"<td class=\"num\">{share}</td></tr>")

    vals = sorted(a["s"] for a in agg.values())
    median = vals[len(vals) // 2] if vals else 0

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
        no_metrics=num(sum(1 for s in stores if not any(s.get("v") or []))),
    )
    return page("cities.html", title="Atlas — cities",
                description="Counters grouped by city and ranked by year-to-date sales.",
                active="/cities", body=body, state=register_state(), anchor=latest, handler=self)




# ── departments ─────────────────────────────────────────────────────────────
# Reads the artifact produced by /opt/txstore/dept_fleet.py rather than re-aggregating
# in the request path. Two families are filtered out of the ranking: tax/tender
# buckets are accounting lines (sales tax, tender types) not merchandise, and Other is
# the frozen long tail. Both are stated on the page with their sizes.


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
    # Lottery excluded (owner decision 2026-11-06): it is reported per store, not across
    # the fleet, and leaving it in this base while excluding it elsewhere made the shares
    # divide by a different total than the one the site quotes.
    lot = [r for r in rows if r.get("family") == "Lottery"]
    kept = [r for r in rows if r not in tax and r not in other and r not in lot]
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
    # Item 20 (2026-11-06): dept_fleet.json's per-row `raw_names` is a per-family member
    # list (one till string counted once per family it maps into), so its rows sum to
    # 8,773 and it must not be read as "distinct raw till names". dept_coverage.json's
    # total_names (7,856) is the distinct count and is what this page publishes; the sum
    # below is only a last-resort fallback and is labelled as such.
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
        # and Other. The mapping really does resolve to 29 families (dept_fleet.json
        # families=29, 29 rows; measured 2026-11-06) and the two excluded buckets are
        # described in full on the same page, so the headline states 29.
        families=num(d.get("families") or len(rows)),
        raw_names=num(raw_total),
        total=_fam_money(kept_total),
        lead=esc(kept[0]["family"]) if kept else "—",
        lead_share=f"{kept[0]['sales'] / kept_total * 100:.1f}%" if kept and kept_total else "—",
        fam_rows="".join(body_rows),
        tax_total=_fam_money(sum(r["sales"] for r in tax)),
        tax_slots=num(sum(r["stores"] for r in tax)),
        other_total=_fam_money(sum(r["sales"] for r in other)),
        # Item 20 (2026-11-06): FYI the field is a per-family member list, not a distinct
        # tally - the same till string appears under every family it was mapped into, so
        # summing dept_fleet.json raw_names gives 8,773 while dept_coverage.json's
        # total_names (7,856 distinct names) is the figure the page publishes above. The
        # artifact keeps its field name; this is where the two are read, so say so here.
        other_names=num(sum(r.get("raw_names", 0) for r in other)),
    )
    return page("depts.html", title="Atlas — departments",
                description="Department sales across the fleet, mapped from raw till names to canonical families.",
                active="/departments", body=body, state=register_state(), anchor=d.get("anchor"), handler=self)




# ── items ───────────────────────────────────────────────────────────────────
# Artifact built by `builders sku` from the collect-items fleet output. That source
# ranks by STORE PRESENCE — how many counters list an item in their own top 100 by
# units sold — and publishes no revenue, no units and no share. The previous version
# of this page ranked by revenue from a retired top-movers feed; those columns and the
# recomputed-change narrative are gone rather than filled with numbers this source
# cannot support.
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
    # Denominator: the corpus count the builder measured, not the length of the input
    # store list. Measured 2026-11-12: the list carries 2,850 lines of which 342 have no
    # sales data at all, so using it published 72% coverage when the truth against the
    # 2,533 counters every other Atlas page states is 81%. Never fall back to a number
    # that makes this page disagree with the rest of the site.
    fleet = d.get("fleet_stores") or 0
    gap = d.get("gap_stores")
    if gap is None and fleet and stores:
        gap = max(fleet - stores, 0)
    gap = gap or 0
    PAGE_ROWS = 30
    shown = min(len(rows), PAGE_ROWS)
    upc_rows = d.get("upc_matched_rows")
    if upc_rows is None:
        upc_rows = sum(1 for r in rows if (r.get("matched_by") or "") == "upc")
    upc_share = f"{upc_rows / len(rows) * 100:.1f}" if rows else "0"
    body_rows = []
    for i, r in enumerate(rows[:PAGE_ROWS], 1):
        body_rows.append(
            f"<tr><td class=\"num\">{i}</td><td>{esc(r.get('name') or '')}</td>"
            f"<td class=\"num mono\">{esc(r.get('upc') or '—')}</td>"
            f"<td class=\"num\">{num(r.get('stores') or 0)}</td></tr>")
    _lead = (rows[0].get("name") if rows else "—") or "—"
    _lead_stores = num(rows[0].get("stores") or 0) if rows else "0"
    _w = d.get("window_from") or ""
    _wt = d.get("window_to") or ""
    months = d.get("months") or []
    if _w and _wt:
        month_txt = nice_date(_w) + " to " + nice_date(_wt)
    elif months:
        month_txt = f"{months[0]} to {months[-1]}"
    else:
        month_txt = "the reported window"
    if rows:
        _lede = (f"{num(shown)} items ranked by how many counters carry them in their "
                 f"top 100, from {num(stores)} of {num(fleet)} counters. The full ranking "
                 f"covers {num(ranked)} items; the tail below the cut is mostly items a "
                 f"single counter stocks.")
    else:
        _lede = ("No per-item rows are available right now, so this page has nothing to "
                 "rank. The source returned no product detail at the last build — this is "
                 "an empty extract, not a failed load. Store and department figures are "
                 "unaffected and remain complete.")
    _show_narrative = bool(rows and stores)
    _tpl = read("sku.html")
    _narr = ""
    _OPEN = "{{ITEMS_NARRATIVE}}"
    _CLOSE = "{{/ITEMS_NARRATIVE}}"
    if _OPEN in _tpl and _CLOSE in _tpl:
        _a = _tpl.index(_OPEN)
        _b = _tpl.index(_CLOSE)
        if _show_narrative:
            _narr = _tpl[_a + len(_OPEN):_b]
        _tpl = _tpl[:_a] + _OPEN + _tpl[_b + len(_CLOSE):]
    body = fill(
        _tpl,
        ITEMS_NARRATIVE=_narr,
        LEDE=_lede,
        ranked=num(ranked),
        shown=num(shown),
        stores=num(stores),
        fleet=num(fleet),
        gap=num(gap),
        cov=f"{(stores / fleet * 100):.0f}" if fleet else "0",
        lead=esc(_lead),
        lead_stores=_lead_stores,
        upc_share=upc_share,
        lottery_dropped=num(d.get("lottery_dropped") or 0),
        nonproduct_dropped=num(d.get("nonproduct_dropped") or 0),
        month=esc(month_txt),
        months=esc(month_txt),
        anchor=esc(nice_date(d.get("anchor") or "")),
        item_rows=("".join(body_rows) if body_rows else
                   '<tr><td colspan="4">No item rows in this extract. The source the '
                   'items page is built from carried no product detail, so there is '
                   'nothing to rank yet — this is an empty extract, not a failed load.'
                   '</td></tr>'),
    )
    return page("sku.html", title="Atlas — items",
                description="Items ranked by how many counters carry them in their top 100, with coverage stated.",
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
def _gp_note(f: dict) -> str:
    """Caveat under the homepage gross-profit figure.

    A counter whose margin cannot exist is excluded from the blended margin
    entirely (owner decision, 2026-11-08): neither its gross profit nor its sales
    enter the ratio, because revenue whose cost side is unusable cannot carry a
    margin. Its sales still count in the sales figure and on its own record.
    """
    ytd = (f.get("totals") or {}).get("ytd") or {}
    try:
        out = int(ytd.get("gp_outliers") or 0)
        n = int(ytd.get("n") or 0)
    except (TypeError, ValueError):
        return ""
    if not out or not n:
        return ""
    return ('<p class="fig-d">%d of %d counters report a margin that cannot exist; '
            'they are left out of the margin but their sales still count</p>'
            % (out, n))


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
    return dashboard_v2.body(ctx, shellpage_v2, shellpage_v2._v(HERE), gp_note=_gp_note(f),
                             items_empty=_items_empty()), 200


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
    # Blended margin divides by gp_sales — takings from counters whose margin
    # reconciles — not by total sales. The builder drops a bad GP figure but those
    # counters still sell, so dividing by all sales understated the margin over
    # revenue whose cost side is unusable. gp_sales absent (older payload) falls
    # back to sales rather than inventing a denominator.
    def _margin(v):
        gp = v.get("gp")
        den = v.get("gp_sales") or v.get("sales")
        if gp is None or not den:
            return "—"
        return pct(gp / den * 100)

    totals = "".join(
        f'<tr><td>{esc(PERIOD_LABEL.get(k, k))}</td><td class="num">{money(v.get("sales"))}</td>'
        f'<td class="num">{money(v.get("gp"))}</td><td class="num">{_margin(v)}</td>'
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


def _store_ex_lottery(s):
    """A store's year-to-date takings with lottery netted out.

    v[10] is the builder's net and is None when that store's department rows did not
    reconcile; fall back to the inclusive v[8] rather than show a wrong net. Lottery is
    ~22% of the estate and is reported per store, not across the fleet.
    """
    v = s.get("v") or []
    if len(v) > 10 and v[10] is not None:
        return float(v[10])
    return float(v[8] or 0) if len(v) >= 9 else 0.0


def _map_label(key: str) -> str:
    """BIZ_KEY's display label for a normalised group ('Fuel' for 'Fuel Service')."""
    for name, label, _colour in BIZ_KEY:
        if name == key:
            return label
    return BIZ_OTHER[0]

def _biz_options_html(selected: str) -> str:
    """<option> list for the /stores type filter, built from BIZ_KEY.

    Same seven groups, same order, same labels as the map key - generated rather than
    typed into the template, because the two lists drifted the moment one was edited.
    """
    out = []
    for name, label, _colour in BIZ_KEY:
        lab = _map_label(name)
        sel = ' selected' if lab == selected else ''
        out.append('<option value="%s"%s>%s</option>' % (esc(lab), sel, esc(lab)))
    lab = BIZ_OTHER[0]
    sel = ' selected' if lab == selected else ''
    out.append('<option value="%s"%s>%s</option>' % (esc(lab), sel, esc(lab)))
    return "".join(out)


def _store_ytd_cell(s):
    """The Year-to-date cell for /stores: None when the counter has no reading at all.

    _store_ex_lottery() answers 0.0 both for a counter that genuinely took nothing and
    for one carrying no reading, which is right for sorting and filtering and wrong for
    display: "$0" asserts a measurement that was never taken. A counter with no number
    on its record renders an em dash instead.
    """
    v = s.get("v") or []
    if len(v) > 10 and v[10] is not None:
        return float(v[10])
    if len(v) >= 9 and v[8] is not None:
        return float(v[8])
    return None


def stores_page(self, q: str = "", page_no: int = 1, sort: str = "", state: str = "", biz: str = "", minv: str = "", per: str = "", city: str = ""):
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
                    or needle in (s.get("zip") or "")
                    or needle in (s.get("biz") or "").lower()]

    # STATE FILTER. Owner decision 2026-11-08: the open/closed census flag is no longer a
    # concept on this site. If a counter reports data, that is the whole story. The filter
    # now distinguishes only whether a counter has a figure at all (which is a fact about
    # the payload) — never what a census guessed about its doors.
    if state == "reporting":
        rows_all = [r for r in rows_all if _store_ex_lottery(r) > 0]
    elif state == "silent":
        rows_all = [r for r in rows_all if _store_ex_lottery(r) <= 0]

    # BUSINESS-TYPE FILTER. Declared types arrive with a "Retailer - " prefix and doubled
    # spaces, so compare on the same normalised form the table displays, otherwise the
    # option list and the rows disagree.
    def _biz_of(r):
        t = " ".join((r.get("biz") or "").split())
        if t.startswith("Retailer - "):
            t = t[len("Retailer - "):]
        return t.strip()

    if biz:
        # Compare on the shared display group ("Fuel", "Restaurant", "Other / unknown"),
        # not the raw declared string, so /stores and /map cannot drift apart.
        rows_all = [r for r in rows_all if _map_label(biz_key_of(r.get("biz"))) == biz]

    if city:
        rows_all = [r for r in rows_all if city_name(r) == city]

    # SALES FLOOR. A reader filtering to "counters doing more than $1M" should not page
    # through round thousands of small stores. Parsed leniently: "1m", "500k", "250000".
    floor = 0.0
    mv = (minv or "").strip().lower().replace(",", "").replace("$", "")
    if mv:
        mult = 1.0
        if mv.endswith("m"):
            mult, mv = 1e6, mv[:-1]
        elif mv.endswith("k"):
            mult, mv = 1e3, mv[:-1]
        try:
            floor = float(mv) * mult
        except ValueError:
            floor = 0.0
    if floor > 0:
        rows_all = [r for r in rows_all if _store_ex_lottery(r) >= floor]

    # ── SORT ──────────────────────────────────────────────────────────────────
    # Every sort is deterministic: ties break on the counter key so paging never shows
    # the same row twice or drops one between pages.
    SORTS = {
        "sales": (lambda r: (-_store_ex_lottery(r), key_path(r.get("key")))),
        "sales_asc": (lambda r: (_store_ex_lottery(r), key_path(r.get("key")))),
        "name": (lambda r: ((r.get("name") or "").lower(), key_path(r.get("key")))),
        "city": (lambda r: ((r.get("city") or "").lower(), -_store_ex_lottery(r))),
        "zip": (lambda r: ((r.get("zip") or "99999"), -_store_ex_lottery(r))),
        "type": (lambda r: (_map_label(biz_key_of(r.get("biz"))).lower(),
                                  -_store_ex_lottery(r))),
    }
    sort = sort if sort in SORTS else "sales"

    # Rank on sales alone. The open/closed census flag no longer appears on this site at
    # all (owner, 2026-11-08): a counter is here because it reports figures, and the
    # flag never reflected trading anyway — every one of the six largest counters was
    # flagged closed, including T&J Greenwood at $6.6M.
    rows_all = sorted(rows_all, key=SORTS[sort])
    # PAGE SIZE. 100 rows is a long scroll on a phone; the reader picks 25/50/100.
    try:
        per_n = int(per or 100)
    except ValueError:
        per_n = 100
    if per_n not in (25, 50, 100):
        per_n = 100
    per = per_n
    # An out-of-range page is clamped to the last real page rather than 404ing, because
    # the reader arrived by editing the URL and the register they asked for does exist.
    # The clamp used to be silent: /stores?page=9999 returned 200, served the last page,
    # and the URL kept claiming page 9999. The page number is a promise about which rows
    # are on screen, so redirect to the page actually being shown (query state preserved)
    # instead of serving a different page under a stale address.
    pages_total_pre = max(1, (len(rows_all) + per - 1) // per)
    clamped = max(1, min(page_no, pages_total_pre))
    if clamped != page_no:
        params = {k: v for k, v in (
            ("q", q), ("sort", sort), ("state", state), ("biz", biz),
            ("minv", minv), ("city", city),
            ("per", "" if per == 100 else str(per)),
        ) if v}
        params["page"] = str(clamped)
        qs = urllib.parse.urlencode(params)
        return self._redirect(PREFIX + "/stores?" + qs, 303)
    chunk = rows_all[(page_no - 1) * per: page_no * per]
    body_rows = "".join(
        f'<tr><td><a href="{PREFIX}/store/{esc(key_path(s.get("key")))}/">{esc(s.get("name"))}</a></td>'
        f'<td>{esc(s.get("city"))}</td><td>{esc(_map_label(biz_key_of(s.get("biz"))))}</td>'
        f'<td class="num">{esc(s.get("zip") or "—")}</td>'
        f'<td class="num">{money(_store_ytd_cell(s))}</td></tr>'
        for s in chunk)
    pages_total = max(1, (len(rows_all) + per - 1) // per)

    # Every link must carry the whole query state, or changing page or sort silently
    # drops the reader's filters and they land on an unfiltered page 2.
    def _qs(**over):
        p = {"q": q, "sort": sort, "state": state, "biz": biz, "minv": minv,
             "city": city, "per": ("" if per == 100 else str(per))}
        p.update(over)
        bits = [f"{k}={urllib.parse.quote(str(v))}" for k, v in p.items() if v]
        return (PREFIX + "/stores?" + "&".join(bits)) if bits else (PREFIX + "/stores")

    prev_link = f'<a href="{esc(_qs(page=page_no - 1))}">← Previous</a>' if page_no > 1 else ""
    next_link = f'<a href="{esc(_qs(page=page_no + 1))}">Next →</a>' if page_no < pages_total else ""

    # Sortable headers: each column that can be ordered is a link that toggles direction
    # on a second click. aria-sort tells a screen reader which column is ordered and how,
    # which a bare arrow glyph does not. `sales` and `sales_asc` are ONE column in two
    # directions: matching on `sort == key` alone left the ascending variant announcing
    # no aria-sort at all (measured 2026-11-07: sort=sales_asc emitted zero aria-sort).
    def _th(label, key, numeric=False):
        cls = "num" if numeric else ""
        if key == "sales":
            # The column lights up for either direction of its own sort.
            cur = sort in ("sales", "sales_asc")
            nxt = "sales_asc" if sort == "sales" else "sales"
        else:
            cur = (sort == key)
            nxt = "sales" if sort == "sales_asc" else key
        if cur:
            asc = (key == "sales" and sort == "sales_asc") or (key != "sales")
            arrow = " ↑" if asc else " ↓"
            attr = ' aria-sort="ascending"' if asc else ' aria-sort="descending"'
        else:
            arrow = ""
            attr = ""
        return (f'<th scope="col" class="{cls}"{attr}>'
                f'<a href="{esc(_qs(sort=nxt, page=1))}">{label}{arrow}</a></th>')

    head = ("<tr>" + _th("Counter", "name") + _th("City", "city")
            + _th("Declared type", "type") + _th("ZIP", "zip", True)
            + _th("Year to date", "sales", True) + "</tr>")

    # Active-filter chips: one row that shows what is narrowing the list and lets the
    # reader drop any single facet without retyping the search box.
    chips = []
    if q:
        chips.append((_qs(q="", page=1), f'search: {q}', "Clear the search"))
    if state:
        chips.append((_qs(state="", page=1), f'state: {state}', "Clear the state filter"))
    if biz:
        chips.append((_qs(biz="", page=1), f'type: {biz}', "Clear the type filter"))
    if minv:
        chips.append((_qs(minv="", page=1), f'over ${minv}', "Clear the sales floor"))
    if sort != "sales":
        chips.append((_qs(sort="", page=1), f'sort: {sort}', "Restore the default order"))
    if city:
        chips.append((_qs(city="", page=1), f'city: {city}', "Clear the city filter"))
    if per != 100:
        chips.append((_qs(per="", page=1), f'{per} rows', "Back to 100 rows per page"))
    chip_html = ""
    if chips:
        chip_html = ('<p class="chips">' + "".join(
            f'<a class="chip chip-x" href="{esc(href)}" title="{esc(t)}">{esc(lbl)} ×</a>'
            for href, lbl, t in chips)
            + f'<a class="chip chip-clear" href="{esc(_qs(q="", state="", biz="", minv="", sort="", city="", page=1))}">Clear all</a></p>')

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
                prev=prev_link, next=next_link, anchor=esc(nice_date(f["anchor"])),
                head=head, chips=chip_html, sort=sort,
                BIZ_OPTIONS=_biz_options_html(biz),
                v_q=esc(q), v_state=esc(state), v_biz=esc(biz), v_minv=esc(minv),
                v_sort=esc(sort), v_city=esc(city),
                # The state select is a fixed list, so every option needs its own flag;
                # without them the dropdown kept saying "Any state" after a filter was
                # applied, contradicting the chips and the URL.
                st_any="selected" if state not in ("reporting", "silent") else "",
                st_reporting="selected" if state == "reporting" else "",
                st_silent="selected" if state == "silent" else "",
                sort_sales_asc="selected" if sort == "sales_asc" else "",
                sort_name="selected" if sort == "name" else "",
                sort_city="selected" if sort == "city" else "",
                sort_zip="selected" if sort == "zip" else "",
                sort_type="selected" if sort == "type" else "",
                opt25="selected" if per == 25 else "",
                opt50="selected" if per == 50 else "",
                opt100="selected" if per == 100 else "")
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


def search_notes(q: str, limit: int = 10):
    """Search the Atlas vault notes index.

    Notes live in a separate SQLite file built by Atlas/tools/index_notes.py. Kept apart
    from atlas.db so a rebuild of the product index cannot drop them, and so a missing or
    not-yet-built notes file degrades to no results rather than page failure.
    """
    if not q:
        return []
    path = "/opt/atlas/state/atlas_search.db"
    try:
        import os
        if not os.path.exists(path):
            return []
        con = sqlite3.connect("file:" + path + "?mode=ro", uri=True)
        # User text goes into MATCH, which has its own syntax: quote the term and add a
        # prefix wildcard so "lotter" still finds "lottery".
        term = '"' + q.replace('"', " ").strip() + '"*'
        rows = con.execute(
            "select path, title, snippet(notes_fts, 2, '', '', '\u2026', 18) "
            "from notes_fts where notes_fts match ? order by rank limit ?",
            (term, limit)).fetchall()
        con.close()
        return [{"path": r[0], "title": r[1], "snippet": re.sub(r"\s+", " ", r[2] or "").strip()}
                for r in rows]
    except Exception:
        return []


def search_page(self, q: str):
    state = register_state()
    results = []
    products = []
    notes = []
    if q:
        try:
            data = upstream_json("/api/search?q=" + urllib.parse.quote(q))
            results = data.get("results") or []
            products = data.get("products") or []
        except Exception:
            results, products = [], []
        notes = search_notes(q)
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
    # Products render above counters: someone typing "coke" more often wants the item
    # than a counter whose street happens to contain the word. Store count is shown
    # because one counter stocking an item is a shelf, not a product - without the
    # count a single-store row reads as a bestseller.
    prod_block = ""
    if q and products:
        def prod_row(p):
            stores = int(p.get("stores") or 0)
            fresh = p.get("fresh")
            fresh = stores if fresh is None else int(fresh)
            last = p.get("last_seen") or ""
            # A store that stopped reporting is still indexed at its real snapshot date, so
            # the counters column alone would read as "stocked now". Show the current subset
            # beside it, and date the row when nothing is current - otherwise 2016 data looks
            # identical to this month's.
            if fresh == stores:
                cur = f'<td class="num">{num(stores)}</td>'
                note = ""
            else:
                cur = (f'<td class="num">{num(fresh)}'
                       f'<span class="muted"> of {num(stores)}</span></td>')
                note = f'<span class="muted"> last seen {esc(last[:7])}</span>' if last else ""
            return (
                f'<tr><td><a href="{PREFIX}/items">{esc(p.get("name"))}</a>{note}</td>'
                f'<td class="mono">{esc(p.get("upc") or "—")}</td>'
                f'<td class="num">{num(stores)}</td>{cur}</tr>'
            )

        prow = "".join(prod_row(p) for p in products)
        prod_block = (
            f'<h2>{num(len(products))} product{"s" if len(products) != 1 else ""}</h2>'
            f'<div class="tw"><table><caption>Products matching the search, by number of counters stocking them</caption>'
            f'<thead><tr><th scope="col">Product</th><th scope="col">UPC</th>'
            f'<th scope="col" class="num">Counters</th>'
            f'<th scope="col" class="num">Current</th></tr></thead>'
            f'<tbody>{prow}</tbody></table></div>'
            f'<p class="note">Counters is how many stores listed the product among their own products that month. '
            f'Current is how many of those reported this month; the rest stopped sending item detail and '
            f'their last report is dated. Neither is a sales figure.</p>'
        )
    # Notes sit below products and counters: a note is commentary, not a record, so it
    # must not outrank a store or a product in the result order. Defined unconditionally
    # (not inside the products block) or a search with no products leaves it undefined.
    notes_block = ""
    if notes:
        def note_row(n):
            return (
                f'<tr><td>{esc(n["title"])}</td>'
                f'<td><span class="muted">{esc(n["snippet"][:180])}</span></td></tr>'
            )
        nrows = "".join(note_row(n) for n in notes)
        notes_block = (
            f'<h2>{num(len(notes))} note{"s" if len(notes) != 1 else ""}</h2>'
            f'<div class="tw"><table><caption>Vault notes matching the search</caption>'
            f'<thead><tr><th scope="col">Note</th><th scope="col">Match</th></tr></thead>'
            f'<tbody>{nrows}</tbody></table></div>'
            f'<p class="note">Notes are commentary written beside the ledger, not figures '
            f'taken from it. Searching a store key returns that store\'s note.</p>'
        )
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
            f'{prod_block}'
            f'<h2>{num(len(results))} counter{"s" if len(results) != 1 else ""}</h2>'
            f'<div class="tw"><table><caption>Counters matching the search</caption>'
            f'<thead><tr><th scope="col">Counter</th>'
            f'<th scope="col">Street</th>'
            f'<th scope="col">City</th><th scope="col" class="num">Key</th></tr></thead>'
            f"<tbody>{rows}</tbody></table></div>"
            f'{notes_block}'
        )
    body = fill(read("search.html"), q=esc(q), action=f"{PREFIX}/search",
                heading=heading, result_block=result_block)
    return page("search.html", title=f"Atlas — search “{q}”" if q else "Atlas — search",
                description="Search the counter register.", active="", body=body, state=state, handler=self)


# ---------------------------------------------------------------- daily ledger
# Compact rollup of the io-df daily extract (built from artifacts/atlas/atlas.db).
# lottery_re matches the operator-typed lottery/scratch families: the estate uses
# 298 distinct spellings, so a substring test on "LOTTERY" alone undercounts.
# /opt/atlas/state is the one live ledger: build-dashboard and reconcile.py already read
# it, and backfill-ledger writes it. The old /opt/atlas/frontend/data copy went missing on
# 2026-11-20 and backfill-ledger recreated it as an empty schema-less file, so every store
# calendar died on "no such table: daily" while the 4 GB ledger sat intact under state/.
DAILY_DB = "/opt/atlas/state/daily_ledger.db"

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
    # A part day is not a day's volume. Two ways a day is part-measured:
    #   1. it is today, the day is still running; and
    #   2. it is the newest day in the feed but the collector read it mid-day and has not
    #      re-read it since. The mechanical tell is that its volume is far below the store's
    #      own recent median - on 2026-11-04 every one of 2,498 stores reported about 44% of
    #      the previous day, because the feed was pulled at 18:19 the same afternoon. The old
    #      test was `date == today`, so that stale part-day rendered as a full day.
    _gas = [d["gallons"] for d in days if d.get("gallons")]
    _med = sorted(_gas)[len(_gas) // 2] if _gas else 0
    if _gas and _med:
        _newest = max((d for d in days if d.get("gallons")), key=lambda d: d["date"])
        if _newest["gallons"] < 0.6 * _med:
            _newest["partial"] = True
    for d in days:
        if d["date"] == today:
            d["partial"] = True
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


def _ex_lottery_sales(period_totals):
    """Fleet takings with lottery netted out for one period.

    Lottery is ~22% of the estate and sits as one department row inside each period's
    total, so every fleet-wide figure is quoted net of it. Store-by-store netting means
    a handful of stores may not reconcile; that must not revert the headline to the
    inclusive total, so the net figure is used when a strong majority of stores netted
    and the result is a sane fraction of the inclusive figure. Otherwise fall back.
    """
    t = period_totals or {}
    try:
        ex = float(t.get("sales_ex_lottery") or 0.0)
        n_ex = int(t.get("n_ex_lottery") or 0)
        n = int(t.get("n") or 0)
        incl = float(t.get("sales") or 0)
    except (TypeError, ValueError):
        return 0.0
    if not ex or not incl:
        return incl
    if n and n_ex / n < 0.90:
        return incl          # the fleet did not mostly reconcile - do not publish a net
    if not (0.0 < ex <= incl * 1.0001):
        return incl          # net outside the only range it can occupy
    return ex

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

    # 2026-11-08: a counter whose period entries carry no sales key but whose weekly
    # series holds real takings (109300:44: 43 weeks, 427,734.21, every period blank)
    # must not read as "$0 recorded". Attach the weekly total to the newest period entry
    # so the row can name it. Only when that period reports no sales of its own.
    _weekly = rec.get("weekly") or {}
    _weeks = _weekly.get("weeks") or []
    if _weeks:
        _wsum = sum(float(w.get("net_sales") or 0) for w in _weeks
                    if isinstance(w, dict))
        _newest = None
        # NOTE: do not name these _k — `_k` holds the normalised store key, and this
        # loop runs before _parts = _k.split("_"). Using _k here rebound it to the last
        # period name ("ytd"), so every store page asked the ledger for cc='ytd'
        # sid='ytd' and rendered an empty calendar (found 2026-11-08 by instrumenting
        # the served path; the in-process call was correct because it never ran this
        # loop first).
        for _pk, _pv in periods.items():
            if isinstance(_pv, dict) and _pv.get("sales") is None:
                if _newest is None or str(_pv.get("period_end") or "") > str(
                        periods[_newest].get("period_end") or ""):
                    _newest = _pk
        if _newest is not None and _wsum:
            periods[_newest] = dict(periods[_newest], weekly_total=_wsum,
                                    weekly_weeks=len(_weeks))
    # GP degradation (2026-11-06). Some captures carry a gross profit that cannot be
    # real: the worst counter (578930:60) reports $562,682 of YTD sales against
    # -$18,051,035 of GP, -3,208%. The defect is upstream — the collector copies the
    # payload faithfully — so the rule is a PRESENTATION one, the same shape the page
    # already uses for non-reconciling department rows: never print an impossible
    # figure as if it were a reading. Anything below -100% is flagged; -3x sales is the
    # threshold the register itself uses (totals[period].gp_outliers).
    def _gp_impossible(sales, gp, gp_pct):
        try:
            g = float(gp)
        except (TypeError, ValueError):
            return False
        try:
            p = float(gp_pct) if gp_pct is not None else (100.0 * g / float(sales) if float(sales) else 0.0)
        except (TypeError, ValueError, ZeroDivisionError):
            return False
        return p < -100.0 or (float(sales) > 0 and g < -3.0 * float(sales))

    # 2026-11-06: note that rec["anchor"] is None on captured records, so freshness
    # must be judged from the period window itself, not from the record anchor.
    _gp_flagged = [k for k, v in periods.items()
                   if isinstance(v, dict) and _gp_impossible(v.get("sales"), v.get("gp"), v.get("gp_pct"))]

    def _prow(k, v):
        # A period entry can exist purely to say what happened ("trading_stopped",
        # "no_department_detail") and carry NO sales key at all. Coercing that to 0.0
        # printed "$0" for a counter that never reported zero — /store/109300_44/ showed
        # "$0" while the same store's weekly record held 427,734.21, and the list page
        # displayed that figure correctly. Missing is not zero: print the page's dash.
        _raw_sales = v.get("sales")
        sales_reported = _raw_sales is not None
        try:
            sales = float(_raw_sales) if sales_reported else 0.0
        except (TypeError, ValueError):
            sales_reported = False
            sales = 0.0
        lot, rec = _period_lottery(v)
        net_cell = (f'<td class="num"><strong>{money(sales - lot)}</strong></td>'
                    if rec else '<td class="num" title="department rows do not reconcile">'
                               '<span class="na">—</span></td>')
        lot_cell = (f'<td class="num">{money(lot)}</td>' if rec
                    else '<td class="num"><span class="na">—</span></td>')
        _gp_bad = _gp_impossible(sales, v.get("gp"), v.get("gp_pct"))
        gp_cell = (f'<td class="num">{money(v.get("gp"))}</td>' if not _gp_bad else
                   '<td class="num" title="gross profit does not reconcile with sales '
                   '(below -100%); not shown as a reading"><span class="na">—</span></td>')
        gp_pct_cell = (f'<td class="num">{pct(v.get("gp_pct"))}</td>' if not _gp_bad else
                       '<td class="num"><span class="na">—</span></td>')
        # `v` is dashboard.json's flat eleven-slot array ([0..4] this year's periods,
        # [5..9] the prior year's, [10] YTD) — it carries no units slot, so v.get("units")
        # was always None and the column printed 0 for every counter, which reads as
        # "sold nothing". Units are only published on the per-day breakdown; where the
        # period row has none, say so with the page's own dash, not a zero.
        # 2026-11-06 FIX: upstream emits units as the literal float 0.0 for every
        # store and every period (verified across 848120:159, 578930:60, 802120:104 —
        # all five periods each). It never populates the field, so a falsy value here
        # means "not reported", NOT "sold zero units". The first fix only checked
        # `is not None`, which 0.0 passes, so every row still printed 0. Treat any
        # non-positive unit count as absent and print the same em dash the page uses
        # for other figures it cannot stand behind.
        units = v.get("units")
        try:
            _u = float(units)
        except (TypeError, ValueError):
            _u = None
        units_cell = (f'<td class="num">{num(units)}</td>'
                      if (_u is not None and _u > 0) else
                      '<td class="num" title="units are not published for this period; '
                      'see the day breakdown">—</td>')
        # 2026-11-06 FIX (#10): the row label came from PERIOD_LABEL alone, so a
        # store whose feed stopped weeks ago still printed the word "today" beside
        # an old window -- /store/592882_74/ showed "today" over 2026-09-08, 58 days
        # stale. Freshness was disclosed only as a footnote far from the row. Name
        # the row by what it actually holds whenever its window does not reach this
        # record's own anchor date, so the label can never overstate currency.
        _lbl = PERIOD_LABEL.get(k, k)
        _pend = (v.get("period_end") or "")[:10]
        _basis = ""
        try:
            _basis = str((facts().get("anchor") or ""))[:10]
        except Exception:
            _basis = ""
        if not _basis:
            for _kk in ("ytd", "last_week", "yesterday", "live"):
                _vv = periods.get(_kk) or {}
                if isinstance(_vv, dict) and _vv.get("period_end"):
                    _basis = str(_vv["period_end"])[:10]
                    break
        if k == "live" and _pend and _basis and _pend != _basis:
            _lbl = "latest reading (%s)" % _pend
        # A period with no sales key but a live weekly series still has a real figure.
        # Name it in the row label (the page already discloses basis here) so the counter
        # is not presented as having recorded nothing.
        _wk = v.get("weekly_total")
        _sales_cell = money(sales) if sales_reported else '<span class="na">—</span>'
        if not sales_reported and _wk:
            try:
                _wv = float(_wk)
            except (TypeError, ValueError):
                _wv = 0.0
            if _wv:
                _lbl = "final %d trading weeks (up to %s)" % (
                    int(v.get("weekly_weeks") or 0), _pend or "last record")
                _sales_cell = money(_wv)
        return (f'<tr><td>{esc(_lbl)}</td>'
                f'<td class="num">{_sales_cell}</td>{lot_cell}{net_cell}'
                f'{gp_cell}'
                f'{gp_pct_cell}'
                f'{units_cell}'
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
                GP_CAVEAT=(
                    ('<p class="note">%d of the %d reported periods above carry a gross '
                     'profit that cannot be real — below -100%% of sales. Those cells show '
                     'a dash instead of the figure. The counter\'s register is reporting the '
                     'impossible margin; this page reproduces the register and does not '
                     'repair it.</p>'
                     % (len(_gp_flagged), len([v for v in periods.values() if isinstance(v, dict)])))
                    if _gp_flagged else ""),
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
    "'biz', biz, "
    "'county_fips', county_fips)), '[]'::json), "
    "'counties', count(distinct county_fips))::text "
    "from store_address where lat is not null and lon is not null "
    "and lon between -106.65 and -93.51 and lat between 25.84 and 36.50 "
    # The bbox alone is not a Texas test: it straddles OK and LA, so two rows with
    # non-Texas ZIPs were drawn as Texas pins (build.py already excludes them from the
    # dashboard via out_of_state). Texas ZIPs are 75000-79999 plus 88500-88599 (El Paso);
    # reject anything else rather than trusting the geometry.
    "and zip5 ~ '^(7[5-9][0-9]{3}|885[0-9]{2})$'"
)

_map_cache = {"at": 0.0, "data": None, "src": "live"}

# Last good point set, on disk. A warm in-process cache covers a tunnel stall; a cold
# process (restart, deploy, TTL expiry mid-stall) had nothing and blocked the full query
# timeout - which is how /map returned 502 rather than a page. The snapshot is written only
# after a read that actually succeeded, so it is never a guess and never a partial result.
MAP_POINTS_SNAPSHOT = "/opt/atlas/frontend/data/map_points.json"

# Cloudflare gives up before ~100s, so a query may never outwait that: a stall longer than
# this is a failure to serve a page, not a slow page. 8s is ~4x the measured query time
# (1.5s) and still inside the proxy's window with room to render.
MAP_QUERY_TIMEOUT = 8
MAP_TTL = 600


BIZ_KEY = [
    # (normalised type, label, colour). Order is the key's reading order: largest
    # category first. Colours are BRIGHT and clearly distinct because the map is dense
    # and the base is light paper; each was checked for separation from its neighbours
    # rather than against a brand token, since the wall of identical dots was the defect.
    ("Convenience Store", "Convenience store", "#2563EB"),   # blue
    ("Smoke Shop",        "Smoke shop",        "#DB2777"),   # magenta
    ("Liquor Store",      "Liquor store",      "#B54708"),   # amber
    ("Grocery Store",     "Grocery store",     "#1A7F37"),   # green
    ("Fuel Service",      "Fuel",              "#7C3AED"),   # violet
    ("Restaurant",        "Restaurant",        "#0F6B84"),   # cyan
]
BIZ_OTHER = ("Other / unknown", "#6B7280")                     # slate


def biz_key_of(raw) -> str:
    """Collapse a declared business type to one of BIZ_KEY's labels, or 'Other'.

    Mirrors /stores `_biz_of()`: whitespace is collapsed and the "Retailer - " prefix
    stripped, so "Retailer  - Smoke Shop" and "Smoke Shop" land on the same key.
    Anything unmatched - including the two restaurant spellings - is 'Other'.
    """
    t = " ".join((raw or "").split())
    if t.startswith("Retailer - "):
        t = t[len("Retailer - "):].strip()
    low = t.lower()
    if low.startswith("restaurant"):
        return "Restaurant"
    for name, _label, _col in BIZ_KEY:
        if low == name.lower():
            return name
    return "Other"


def biz_key_rows(pts):
    """Key entries with live counts, largest first, so the key explains what is drawn."""
    counts = {}
    for p in pts:
        k = p.get("typ") or _map_label(biz_key_of(p.get("biz")))
        counts[k] = counts.get(k, 0) + 1
    rows = [(_map_label(name), colour, counts.get(_map_label(name), 0))
            for name, _label, colour in BIZ_KEY]
    rows.append((BIZ_OTHER[0], BIZ_OTHER[1], counts.get(BIZ_OTHER[0], 0)))
    # Zero-count entries are dropped: a key must describe dots that exist.
    return [r for r in rows if r[2] > 0]



def biz_slug(label: str) -> str:
    """CSS-safe slug for a key label: "Convenience store" -> "convenience-store"."""
    out = []
    for ch in label.lower():
        if ch.isalnum():
            out.append(ch)
        elif out and out[-1] != "-":
            out.append("-")
    return "".join(out).strip("-")


def _biz_key_html(pts) -> str:
    """The map's colour key, one row per business type actually drawn.

    Server-rendered: the CSP forbids inline script, and building it from the same
    points the map receives means the key can never describe a category with no dots.
    Swatch colour is inline style on a generated element - allowed because this is
    emitted HTML, not a style attribute the CSP strips from a template.
    """
    out = []
    for label, colour, n in biz_key_rows(pts):
        out.append(
            '<li class="mk-row">'
            '<span class="mk-dot mk-%s"></span>'
            '<span class="mk-name">%s</span>'
            '<span class="mk-n mono">%s</span>'
            '</li>' % (biz_slug(label), esc(label), num(n))
        )
    return "".join(out)


def _map_snapshot_write(pts: list, counties: int) -> None:
    """Persist a good read so a later cold start can still draw the estate.

    Written atomically: a half-written snapshot would be worse than none, because it
    would be served as if it were the register.
    """
    try:
        os.makedirs(os.path.dirname(MAP_POINTS_SNAPSHOT), exist_ok=True)
        tmp = MAP_POINTS_SNAPSHOT + ".tmp"
        with open(tmp, "w", encoding="utf-8") as fh:
            json.dump({"at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                       "pts": pts, "counties": counties}, fh)
        os.replace(tmp, MAP_POINTS_SNAPSHOT)
    except Exception as exc:
        log(f"map snapshot write failed: {exc!r}")


def _map_snapshot_read():
    """(pts, counties, stamp) from the last good read, or None if there is none."""
    try:
        with open(MAP_POINTS_SNAPSHOT, encoding="utf-8") as fh:
            d = json.load(fh)
        pts = d.get("pts") or []
        if not pts:
            return None
        return pts, int(d.get("counties") or 0), d.get("at") or ""
    except FileNotFoundError:
        return None
    except Exception as exc:
        log(f"map snapshot unreadable: {exc!r}")
        return None


def map_store_points():
    """Store points for /map, read from the geo register (store_address).

    The geo register is the authority for position; a counter with no verified
    coordinate is absent from the map rather than placed by a guess.

    Returns (pts, counties, src, stamp) where src is one of:
      "live"     - read from the register just now
      "cache"    - in-process cache, younger than MAP_TTL
      "snapshot" - last good read on disk (the register did not answer in time)
      "empty"    - no register, no snapshot: the caller must say so, not draw a blank map
    """
    now = time.time()
    if _map_cache["data"] is not None and now - _map_cache["at"] < MAP_TTL:
        pts, counties = _map_cache["data"]
        return pts, counties, "cache", _map_cache.get("stamp", "")

    try:
        env = dict(os.environ, PGOPTIONS="-c statement_timeout=%d000" % MAP_QUERY_TIMEOUT)
        out = subprocess.run(GEO_PSQL + [MAP_SQL], capture_output=True, text=True,
                             timeout=MAP_QUERY_TIMEOUT, check=True, env=env,
                             stdin=subprocess.DEVNULL).stdout.strip()
        data = json.loads(out)
        if isinstance(data, list):
            # Backwards tolerant: an older payload shape was a bare point list.
            data = {"pts": data, "counties": 0}
        pts = data.get("pts") or []
        counties = int(data.get("counties") or 0)
        if pts:
            stamp = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
            _map_cache.update(at=now, data=(pts, counties), src="live", stamp=stamp)
            _map_snapshot_write(pts, counties)
            return pts, counties, "live", stamp
        log("map: register returned no points")
    except Exception as exc:
        # One line, not a traceback: this fires on every stall and the page recovers.
        log(f"map register unavailable, trying snapshot: {type(exc).__name__}")

    snap = _map_snapshot_read()
    if snap:
        pts, counties, stamp = snap
        _map_cache.update(at=now, data=(pts, counties), src="snapshot", stamp=stamp)
        return pts, counties, "snapshot", stamp

    _map_cache.update(at=now, data=None, src="empty", stamp="")
    return [], 0, "empty", ""


def _round_coord(v, nd=3):
    """Round a coordinate for a non-admin pin, or None if it is absent/invalid."""
    try:
        return round(float(v), nd)
    except (TypeError, ValueError):
        return None


# ── /map filter facets ────────────────────────────────────────────────────────────
# Revenue bands. Chosen because money is the one dimension besides business type with a
# real distribution across the estate (measured: 16 / 233 / 491 / 1,011 / 631 / 91). The
# edges are used verbatim by the client, so the label and the test cannot drift.
REV_BANDS = [
    ("none",      "No reading on the register", 0.0,      0.0),
    ("lt250k",    "Under $250k",                0.01,     250000.0),
    ("250k-500k", "$250k – $500k",              250000.0, 500000.0),
    ("500k-1m",   "$500k – $1m",                500000.0, 1000000.0),
    ("1m-2m",     "$1m – $2m",                  1000000.0, 2000000.0),
    ("2m-plus",   "$2m and over",               2000000.0, 999999999999.0),
]


def rev_band_of(v):
    """Band slug for a netted YTD figure. 0 or missing is 'none', never 'under $250k'."""
    try:
        v = float(v or 0.0)
    except (TypeError, ValueError):
        return "none"
    if v <= 0:
        return "none"
    for slug, _label, lo, hi in REV_BANDS:
        if lo <= v < hi:
            return slug
    return "2m-plus"


# assets/, not data/: data/ is excluded from every release (it holds mutable,
# derived state), so a reference table placed there is invisible to the running app.
COUNTY_NAMES_PATH = os.path.join(HERE, "assets", "county_names.json")
_county_names_cache = {"at": 0.0, "names": {}}


def county_name(fips):
    """Texas county display name for a FIPS code ("Harris County").

    store_address carries county_fips but no name. The map is the only place a reader
    meets a county, and "County 48201" is not a name a person recognises - so the
    fips->name table shipped alongside the data is read once and reused. A code with
    no name falls back to the code rather than to a guess.
    """
    key = str(fips or "")
    if not key:
        return ""
    if time.time() - _county_names_cache["at"] > 3600:
        try:
            with open(COUNTY_NAMES_PATH, encoding="utf-8") as fh:
                _county_names_cache["names"] = json.load(fh)
            _county_names_cache["at"] = time.time()
        except Exception as exc:
            log(f"county name table unavailable: {exc!r}")
    return _county_names_cache["names"].get(key) or ("County " + key)


def map_facets(pts):
    """Static facet counts for the first paint, computed from the drawn points only."""
    biz = {}
    rev = {}
    county = {}
    tx = other = 0
    for label, _colour, n in [(lbl, col, n) for lbl, col, n in biz_key_rows(pts)]:
        biz[label] = n
    for p in pts:
        b = rev_band_of(p.get("rev"))
        rev[b] = rev.get(b, 0) + 1
        f = p.get("county") or p.get("county_fips")
        if f:
            county[str(f)] = county.get(str(f), 0) + 1
        # Texas FIPS are 48xxx. Everything else is the handful of border counters.
        if str(f or "").startswith("48"):
            tx += 1
        else:
            other += 1
    return {
        "total": len(pts),
        "biz": [{"value": label, "label": label, "n": n} for label, n in biz.items()],
        "rev": [{"value": slug, "label": label, "n": rev.get(slug, 0)}
                for slug, label, _lo, _hi in REV_BANDS],
        "county": [{"value": k, "label": county_name(k), "n": v}
                   for k, v in sorted(county.items(),
                                      key=lambda kv: county_name(kv[0]))],
        "state": [{"value": "all", "label": "Anywhere", "n": len(pts)},
                  {"value": "tx", "label": "Texas only", "n": tx},
                  {"value": "other", "label": "Outside Texas", "n": other}],
    }


def _legend_rows_html(pts):
    """The map key, one 44px button per type, so the legend IS the type filter.

    Business type is 92.8% Convenience store, so colour alone cannot lead a reader to
    the other six groups. Making each row a button is what makes the 179 non-dominant
    counters findable at all.
    """
    out = []
    for label, colour, n in biz_key_rows(pts):
        out.append(
            '<li><button type="button" class="mk-row atlas-mf-legend-btn" '
            'data-biz="%s" aria-pressed="false">'
            '<span class="mk-dot mk-%s" aria-hidden="true"></span>'
            '<span class="mk-name">%s</span>'
            '<span class="mk-n mono">%s</span>'
            '</button></li>' % (esc(label), biz_slug(label), esc(label), num(n))
        )
    return "".join(out)


def map_page(self):
    # Both figures come from the same filtered query, so the strip can never
    # disagree with the pins drawn below it. (The old code did
    # int(geo_stats()["counties"]) on a json_agg array, which always raised and
    # silently produced "0 counties".)
    pts, counties, src, stamp = map_store_points()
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
    # Resolve the display group once, server-side: the paint expression and the key
    # both read it, so they cannot describe different categories.
    # Revenue per counter, for the band filter and the band facet counts. The value is
    # the same netted YTD /stores ranks on (_store_ex_lottery: v[10], falling back to
    # the inclusive v[8]) so the map and the table can never quote different money for
    # the same counter. A store absent from the register join keeps rev 0, which reads
    # as "no reading" rather than as zero revenue.
    try:
        _rev_by_key = {r.get("key"): _store_ex_lottery(r) for r in facts().get("stores", [])}
    except Exception as exc:
        log(f"map revenue join unavailable: {exc!r}")
        _rev_by_key = {}

    def _with_typ(p):
        q = dict(p)
        q["typ"] = _map_label(biz_key_of(p.get("biz")))
        q["rev"] = round(_rev_by_key.get(p.get("key"), 0.0) or 0.0, 2)
        q["county"] = str(p.get("county_fips") or "")
        return q

    if is_admin(self):
        pts_out, index_out = [_with_typ(p) for p in pts], store_index
    else:
        pts_out = [{"name": "", "city": p.get("city") or "",
                    "biz": p.get("biz"), "typ": _map_label(biz_key_of(p.get("biz"))),
                    "rev": round(_rev_by_key.get(p.get("key"), 0.0) or 0.0, 2),
                    "county": str(p.get("county_fips") or ""),
                    "lat": _round_coord(p.get("lat")), "lon": _round_coord(p.get("lon"))}
                   for p in pts]
        index_out = {}
    # Say which register the numbers came from. A snapshot is still the register - just
    # the last time it answered - so it is dated rather than hidden. "empty" is the only
    # state where nothing was read, and it says so instead of drawing a blank map.
    MAP_SRC = src
    if src == "empty":
        MAP_NOTE = ("The location register did not answer and no previous reading is "
                    "on file, so no counters are drawn. This is a read failure, not an "
                    "empty estate.")
        MAP_ASOF = ""
    elif src == "snapshot":
        MAP_NOTE = ("The location register did not answer in time. These are the last "
                    "positions it gave, not a fresh read.")
        MAP_ASOF = stamp.replace("T", " ").replace("Z", " UTC")
    else:
        MAP_NOTE = ""
        MAP_ASOF = ""

    body = fill(read("map.html"),
                MAP_NOTE=MAP_NOTE,
                MAP_ASOF=MAP_ASOF,
                MAP_EMPTY="1" if src == "empty" else "",
                STORE_COUNT=num(len(pts)),
                COUNTY_COUNT=num(counties),
                STORES_JSON=json.dumps(pts_out, separators=(",", ":")).replace("</", "<\\/"),
                STORE_INDEX_JSON=json.dumps(index_out, separators=(",", ":")).replace("</", "<\\/"),
                BIZ_KEY_HTML=_legend_rows_html(pts_out),
                MAP_FACETS_JSON=json.dumps(map_facets(pts_out), separators=(",", ":")).replace("</", "<\\/"),
                REV_BANDS_JSON=json.dumps([{"value": sl, "label": lb, "lo": lo, "hi": hi}
                                           for sl, lb, lo, hi in REV_BANDS],
                                          separators=(",", ":")),
                MAP_ASSET_V=_asset_v("map/map-init.js")[:8] + _asset_v("map/atlas-map-filters.js")[:8])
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
        # PERMISSIONS 2026-11-06: was the one security header the site did not send at all.
        # Nothing on the site calls getCurrentPosition/watchPosition (grepped: no geolocation
        # use in templates/, assets/ or the inline JS), camera or microphone, so all three are
        # denied outright; geolocation is left at (self) in the measured-entitlement spirit of
        # the rest - same-origin code is not silently broken if a future map opt-in lands.
        # interest-cohort=() is the Topics API opt-out, which is what the old
        # interest-cohort attribute meant. Payment/USB/xr/serial stay on the browser defaults.
        self.send_header("Permissions-Policy",
                         "camera=(), microphone=(), geolocation=(self), "
                         "payment=(), usb=(), serial=(), interest-cohort=()")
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
                                    qint(q, "page", default=1, lo=1, hi=1000000),
                                    (q.get("sort") or [""])[0].strip(),
                                    (q.get("state") or [""])[0].strip(),
                                    (q.get("biz") or [""])[0].strip(),
                                    (q.get("minv") or [""])[0].strip(),
                                    (q.get("per") or [""])[0].strip(),
                                    (q.get("city") or [""])[0].strip())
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
        elif path == "/sku":
            # Item 6 (2026-11-06): /sku was a second URL for exactly the same view (it
            # reads sku.json and renders sku.html; /items is that page), so the two were
            # byte-identical and only an empty canonical told a crawler which to keep. A
            # permanent 301 does it at the URL level. Nothing on the site links here
            # (checked: NAV, MENU_LINKS, footer and every body template).
            return self._redirect(PREFIX + "/items", code=301)
        elif path == "/items":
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
        elif path == "/trades":
            # Item 6, as /sku: same view, same artifact (segments.json), same markup.
            return self._redirect(PREFIX + "/segments", code=301)
        elif path == "/segments":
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
        # The geo register lives on the laptop and reaches the hub through a reverse SSH
        # tunnel. When that tunnel drops, psql does not fail fast: it hangs until its own
        # timeout. Measured 2026-11-09: a dead tunnel blocked /healthz for 43 s, and with
        # no cache the handler waited the full 120 s. atlasctl runs /healthz as its deploy
        # gate, so ONE dead subsystem made every deploy fail while the site itself was
        # serving every page in 30-70 ms.
        #
        # A health endpoint reports subsystem state; it must not inherit a subsystem's
        # latency. geo is bounded here and reports "offline" when it cannot answer in time
        # -- the same word the page already uses when psql fails. Overall status stays ok:
        # the register, the ledger and every page are unaffected by geo.
        #
        # The bound is 1.5 s, not a comfortable 3 s, because atlasctl polls this endpoint
        # with a 3.0 s client timeout. MEASURED 2026-11-10: at deadline=3.0 the canary was
        # rejected twice in a row -- /healthz answered 200 in 3.08 s and the gate timed out
        # at 3.0 s. The handler's own budget must sit strictly below its caller's.
        try:
            geo = "live" if geo_stats(deadline=1.5) else "offline"
        except Exception:
            geo = "offline"
        try:
            f = facts()
            payload = {"ok": True, "service": "atlas-frontend", "data_source": state,
                       "upstream": UPSTREAM, "mapped": f["mapped"], "cities": f["cities"],
                       "anchor_max": f["anchor"], "geo": geo,
                       "geo_last_verified": GEO_LAST_VERIFIED}
        except Exception as exc:
            payload = {"ok": False, "service": "atlas-frontend", "data_source": "offline",
                       "upstream": UPSTREAM, "error": str(exc)[:160], "geo": geo}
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
