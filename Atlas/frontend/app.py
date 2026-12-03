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
import traceback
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
# The date the geo corpus was last actually read, not a literal. Derived from the
# database on each geo_stats() refresh so it cannot drift from the data it labels.
# The constant here previously said 2026-10-28 while every ingest timestamp in
# atlas_geo reads 2026-10-24 -- wrong in magnitude and direction, and nothing in
# the build or the page could ever detect it. Empty means "not read yet".
GEO_LAST_VERIFIED = ""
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
# Newest timestamp any geo source can prove it was read. Covers the ingest columns
# (cad_*, loaders) and the observation stream, so a corpus rebuilt by any path still
# moves this date. greatest() over coalesced values keeps it total: one empty table
# cannot blank the answer.
GEO_PROVENANCE_SQL = """select greatest(
    coalesce((select max(ingested_at) from cad_parcel), 'epoch'),
    coalesce((select max(ingested_at) from cad_property_owner), 'epoch'),
    coalesce((select max(loaded_at) from atlas_parcel_county), 'epoch'),
    coalesce((select max(fetched_at) from observation), 'epoch')
)::date::text"""

GEO_SNAPSHOT = "/opt/atlas/frontend/data/geo_stats.json"

# Texas has 254 counties; the register's own county table is the authority for that
# denominator, so it is counted rather than typed. A literal here is exactly how
# /parcels came to claim "253 of 254 counties" beside a heading that computed 21.
TX_COUNTY_TOTAL_SQL = "select count(*) from tx_county"
_tx_total: dict = {"at": 0.0, "n": 0}

_geo: dict = {"at": 0.0, "data": None}
# Provenance is cached separately and refreshed at most once an hour. /healthz calls
# geo_stats(deadline=1.5) inside a caller that gives up at 3.0 s; a second psql
# round-trip on that path pushed the handler past its own budget and the canary was
# rejected with a BrokenPipeError. The date changes at most once a day, so re-probing
# it per health check buys nothing and costs the whole budget.
_geo_prov: dict = {"at": 0.0, "date": ""}
GEO_PROV_TTL = 3600
GEO_TTL = 900


def _geo_provenance(env: dict, deadline: float = 30) -> None:
    """Set GEO_LAST_VERIFIED from the corpus itself. Never raises: a label failing
    to load must not take down a page that has the data it labels."""
    global GEO_LAST_VERIFIED
    now = time.time()
    if _geo_prov["date"] and now - _geo_prov["at"] < GEO_PROV_TTL:
        GEO_LAST_VERIFIED = _geo_prov["date"]
        return
    try:
        out = subprocess.run(GEO_PSQL + [GEO_PROVENANCE_SQL], capture_output=True,
                             text=True, timeout=deadline, check=True, env=env).stdout.strip()
    except Exception as exc:
        log(f"geo provenance miss: {exc!r}")
        # Keep whatever was last known rather than blanking a date we already proved.
        if _geo_prov["date"]:
            GEO_LAST_VERIFIED = _geo_prov["date"]
        return
    # '1970-01-01' means every source was empty; that is not a date to publish.
    if out and out != "1970-01-01":
        _geo_prov.update(at=now, date=out)
        GEO_LAST_VERIFIED = out


def _tx_county_total(env: dict) -> int:
    """How many Texas counties the register knows about (254), or 0 if unread.

    Never raises: a failed denominator read must degrade to 'of the counties the
    register carries' rather than publish a guessed number.
    """
    now = time.time()
    if _tx_total["n"] and now - _tx_total["at"] < GEO_TTL:
        return _tx_total["n"]
    try:
        out = subprocess.run(GEO_PSQL + [TX_COUNTY_TOTAL_SQL], capture_output=True,
                             text=True, timeout=10, check=True, env=env).stdout.strip()
        n = int(out)
    except Exception as exc:
        log(f"tx county total miss: {exc!r}")
        return _tx_total["n"]
    if n > 0:
        _tx_total.update(at=now, n=n)
    return _tx_total["n"]


def _geo_snapshot_write(data: dict) -> None:
    """Persist a good geo read so a cold start never depends on Postgres being fast.

    Measured 2026-11-15: GEO_SQL takes ~2.0 s and every subquery is 0.85-1.5 s on its
    own, so no deadline short enough for a health check can ever satisfy it. The corpus
    is static between refreshes, so the counts computed once are the counts that hold.
    """
    try:
        os.makedirs(os.path.dirname(GEO_SNAPSHOT), exist_ok=True)
        tmp = GEO_SNAPSHOT + ".tmp"
        with open(tmp, "w", encoding="utf-8") as fh:
            json.dump({"at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                       "data": data}, fh)
        os.replace(tmp, GEO_SNAPSHOT)
    except Exception as exc:
        log(f"geo snapshot write failed: {exc!r}")


def _geo_snapshot_read():
    """(data, stamp) from the last good geo read, or None if there is none."""
    try:
        with open(GEO_SNAPSHOT, encoding="utf-8") as fh:
            d = json.load(fh)
        data = d.get("data")
        return (data, d.get("at")) if data else None
    except Exception:
        return None


def geo_stats(deadline: float | None = None) -> dict:
    now = time.time()
    if _geo["data"] and now - _geo["at"] < GEO_TTL:
        return _geo["data"]
    # Measured 2026-11-15: no single subquery is cheap. parcels 898 ms, owners 1,404 ms,
    # matches 851 ms, types 1,467 ms, counties 1,012 ms -- GEO_SQL as a whole is ~2.0 s,
    # so splitting it (the obvious "put the fast part on the health path" fix) buys
    # nothing: every part alone exceeds a 1.5 s budget. The corpus is static between
    # refreshes, so the answer is to compute it once and reuse it, not to cut it down.
    #
    # The old code only ever filled _geo["data"] from a SUCCESSFUL call, and the health
    # path is exactly the caller that always times out -- so the cache never populated
    # and every /parcels and /market request paid the full timeout. _geo_warmer below is
    # what actually fills it.
    env = dict(os.environ, PGOPTIONS="-c statement_timeout=180000")
    probe_after = deadline is not None
    if not probe_after:
        _geo_provenance(env)
    try:
        out = subprocess.run(GEO_PSQL + [GEO_SQL], capture_output=True, text=True,
                             timeout=deadline if deadline else 120, check=True,
                             env=env).stdout.strip()
        data = json.loads(out)
    except Exception as exc:
        log(f"geo miss: {exc!r}")
        if _geo["data"]:
            return _geo["data"]
        # Disk snapshot beats a hard failure: it is the same corpus, read successfully
        # earlier, and every number on /parcels and /market comes from it.
        snap = _geo_snapshot_read()
        if snap:
            data, stamp = snap
            _geo.update(at=now, data=data)
            log(f"geo served from snapshot ({stamp})")
            return data
        raise
    finally:
        # Fire regardless of whether the heavy query succeeded: the date is derived from
        # the corpus's own timestamps and does not depend on this aggregation at all.
        if probe_after:
            threading.Thread(target=_geo_provenance, args=(env,), daemon=True).start()
    _geo.update(at=now, data=data)
    _geo_snapshot_write(data)
    return data


def _geo_warmer() -> None:
    """Fill the geo cache immediately at boot, before the first visitor asks.

    warm_forever() below already re-calls geo_stats() with the full budget on a loop;
    this exists only so the cache is populated in the first second of a restart rather
    than after CACHE_TTL. Without it a cold process serves empty parcel counts for a
    minute, because the health path (1.5 s) can never fill the cache itself.
    """
    try:
        data = geo_stats()  # no deadline -> full budget -> success -> cache filled
        log(f"geo warm ok: {data.get('parcels')} parcels")
    except Exception as exc:
        log(f"geo warm failed: {exc!r}")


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


_CITY_TRAILING_STATE = re.compile(
    r"[\s,.\-]+(?:TX|TEXAS)\b[\s,.\-]*\d{0,5}[\s,.\-]*$", re.IGNORECASE)
_CITY_TRAILING_ZIP = re.compile(r"[\s,.\-]+\d{5}(?:-\d{4})?$")


def city_name(s) -> str:
    """One city, one spelling. The register stores whatever the operator typed —
    "HOUSTON", "Houston", "Missouri city" — and stray whitespace, so a raw set()
    counts 836 spellings for 585 actual places. Collapse whitespace, then title-case.
    Defined once so every page groups identically.

    2026-11-16 (owner decision): title-casing alone merges capitalisation but NOT the
    trailing state/ZIP clutter the feed also carries, so "Houston", "HOUSTON TX" and
    "HOUSTON TX.77045" were three cities and /cities published 586 for 578 real places.
    Strip a trailing state token (with optional ZIP) and stray trailing separators here,
    so every caller — /cities, /healthz, the stores filter — groups on one rule. The
    match is anchored to the end, so "Texas City" (a real place) is left intact.
    """
    raw = (s.get("city") or "").strip().rstrip(",.;- ")
    prev = None
    while raw and raw != prev:
        prev = raw
        raw = _CITY_TRAILING_STATE.sub("", raw)
        raw = _CITY_TRAILING_ZIP.sub("", raw)
        raw = raw.strip().rstrip(",.;- ")
    return " ".join(raw.split()).title()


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


def _county_options_html(selected: str, stores) -> str:
    """<option> list for the /stores county filter, built from the payload.

    Alphabetical, with the counter count in each label so a reader can see the size of a
    county before filtering to it. Stores with no county get no option (there are none
    today: all 2,528 resolve by point-in-polygon), but they must never be silently dropped
    from an UNFILTERED list, which is why the filter is opt-in and the empty option means
    "every county".
    """
    counts = {}
    for s in stores:
        c = (s.get("county") or "").strip()
        if c:
            counts[c] = counts.get(c, 0) + 1
    out = []
    for c in sorted(counts):
        sel = "selected" if c == selected else ""
        out.append(f'<option value="{esc(c)}" {sel}>{esc(c)} ({num(counts[c])})</option>')
    return "".join(out)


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
        # A city count can legitimately FALL without any data loss: normalising
        # "Houston Tx.77045" onto "Houston" merges two rows into one (audit M3, 586 -> 578
        # with stores and total sales unchanged to the cent). A deploy gate that only
        # compares cities >= baseline reads that as regression and blocks a correct fix,
        # so the raw alias count is published beside it. The gate can then require that a
        # drop in `cities` is fully explained by a drop in `city_aliases`.
        "city_aliases": len({(s.get("city") or "").strip().upper() for s in stores
                             if (s.get("city") or "").strip()}),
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
        a[0] += _ex_lottery_or_zero({"v": v})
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
# Canonical period order, chronological. Must match PERIODS in ops/build.py (the producer);
# this copy exists because frontend/app.py does not import from ops/ — it runs from its own
# directory. Any period the data carries that is absent here is still rendered, appended
# after these, so a new period is never dropped (see the roll-up table).
PERIODS = ["live", "yesterday", "last_week", "last_month", "ytd"]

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
    # County counts are deliberately absent from this copy: they are computed from the
    # register in parcels_page() and published there. A typed count here said "253
    # counties" while the live page said 21, on the same site.
    "parcels": {
        "n": "05", "label": "Parcels", "short": "Parcels", "behind": "Land register · every parcel, county by county", "route": "/parcels",
        "h1": "Every parcel, <em>county by county.</em>",
        "covers": "The cadastral base: every parcel the appraisal districts publish, with its county, its account number and its appraised value.",
        "will": ["Parcels per county, with the appraisal district named",
                 "Counters matched to the parcel they trade on",
                 "Parcel-to-counter matches, so a store can be walked back to its land"],
        "needs": "atlas_geo — the parcel table and its geometry",
    },
}


def fill(template: str, **ctx) -> str:
    out = template
    # Longest key first: a plain loop would let {{minv}} match inside {{minv_msg}} and
    # emit "abc_msg", so any pair of names where one prefixes another silently corrupts
    # the page. Substituting the longest names first makes the order unambiguous.
    for k in sorted(ctx, key=len, reverse=True):
        out = out.replace("{{%s}}" % k, str(ctx[k]))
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


MAP_SCRIPTS = ("map/map-init.js", "map/atlas-map-filters.js",
               "map/atlas-map.js", "map/map-viewctl.js",
               "map/atlas-layers.js", "map/atlas-heat.js")


def _map_asset_v() -> str:
    """One ?v= for every script map.html loads -- hashed over ALL of them.

    The previous token concatenated the first 8 chars of two files' hashes, so the other
    two (atlas-map.js and map-viewctl.js) shared a URL that never changed when they did.
    /assets/ is served max-age=86400 immutable, so that is a silent stale-script bug, not
    a cosmetic one. Missing files hash as "0" (see _asset_v) rather than raising, so a
    rename shows up as a changed token instead of a 500.
    """
    return "".join(_asset_v(n)[:8] for n in MAP_SCRIPTS)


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
            a[0] += _ex_lottery_or_zero({"v": v})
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
            asset_v=shellpage_v2._v(HERE),
            base_dir=HERE), status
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
    "/segments": "modisoft", "/export": "modisoft",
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
        # Must be _nonzero_reporting(), not meta["with_metrics"]: that raw register field
        # counts any non-None slot (2,527, which is also the "open now" count) and would
        # contradict /coverage, which measures the label this row actually promises —
        # "at least one non-zero reading" (2,526). app.py:415 says the two are not
        # interchangeable; this row was still using the interchangeable one.
        with_metrics=num(_nonzero_reporting(f["stores"])),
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

    # MEASURED 2026-11-15: `latest` is meta.anchor_max, the newest anchor in the BUILDER's
    # source, which today is 2026-11-13 while the newest anchor any counter actually carries
    # is 2026-11-08 (2,431 of 2,528 counters). The page rendered "Read as of 13 November 2026
    # - 0", i.e. a fleet-wide date at which zero counters sit. Publish both, and keep the
    # lag bands computed against `latest` so no band boundary moves.
    newest_anchor = max((s.get("anchor") or "" for s in stores), default="")

    body = fill(
        read("coverage.html"),
        anchor=esc(nice_date(latest)),
        newest_anchor=esc(nice_date(newest_anchor) if newest_anchor else "unknown"),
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
    # Grouping is city_name()'s job — it now strips trailing state/ZIP clutter as well as
    # capitalisation, so this page and /healthz cannot disagree about how many cities exist.
    for s in stores:
        raw = (s.get("city") or "").strip()
        if raw:
            raw_names.add(raw)
        key = city_name(s).upper()
        if not key:
            continue
        a = agg.setdefault(key, {"n": 0, "s": 0.0, "open": 0})
        a["n"] += 1
        a["s"] += _ex_lottery_or_zero(s)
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
        # Counted here rather than via a helper so the figure describes exactly the
        # stores this page summed, not the whole register.
        unnettable=num(sum(1 for s in stores
                           if _store_ex_lottery(s) is None
                           and len(s.get("v") or []) >= 9 and s["v"][8] is not None)),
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
    return dashboard_v2.body(ctx, shellpage_v2, shellpage_v2._v(HERE), gp_note=_gp_note(f)), 200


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

    # Row order was whatever key order the totals dict happened to carry, so the table
    # rendered "last month, last week, today, yesterday, year to date" — a period series
    # with no chronology, which makes the "Roll-up by period" heading a lie. Iterate the
    # canonical PERIODS order instead (same list ops/build.py writes with, so this cannot
    # drift), then append any key the series carries that PERIODS does not know, so a new
    # period is never silently dropped from the page.
    _known = [p for p in PERIODS if p in f["totals"]]
    _extra = [k for k in f["totals"] if k not in PERIODS]
    totals = "".join(
        f'<tr><td>{esc(PERIOD_LABEL.get(k, k))}</td><td class="num">{money(f["totals"][k].get("sales"))}</td>'
        f'<td class="num">{money(f["totals"][k].get("gp"))}</td><td class="num">{_margin(f["totals"][k])}</td>'
        f'<td class="num">{num(f["totals"][k].get("n"))}</td></tr>'
        for k in (_known + _extra)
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
    total = _tx_county_total(dict(os.environ))
    # The gap sentence is built from the same two numbers the heading uses, so the page
    # cannot state two county counts at once. Previously it said "253 of 254" as a
    # literal while the heading computed 21 from this very read.
    if total:
        gap = f"{num(live)} of {total} Texas counties carry at least one parcel"
    else:
        gap = f"{num(live)} counties in the register carry at least one parcel"
    rows = "".join(
        f'<tr><td>{esc(c.get("nm"))}</td><td class="num">{num(c.get("n"))}</td>'
        f'<td class="num">{esc(c.get("county_fips"))}</td></tr>'
        for c in _county_rows(counties, "n"))
    body = fill(read("parcels.html"),
                gap=gap, parcels=num(g.get("parcels")), counties=num(live),
                owners=num(g.get("owners")),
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
    # A county that filed NO land value is not the same as one that filed $0. The previous
    # expression `float(c.get("land") or 0)` collapsed both to 0 before money() could see the
    # difference, so a county with a missing land figure rendered "$0" — a real-looking number
    # that is simply absent (Denton: land 0, buildings $162.0B). money() already returns an em
    # dash for a non-numeric value, so pass None through instead of coercing it.
    # The SUMS above keep `or 0` deliberately: an absent value must not subtract from the
    # county's appraised total, and the note on the page already says a county total is a floor.
    # The source carries a MISSING land value as a literal 0, so a None/"" test cannot see it
    # (Denton: land=0, impr=16,200,785,570,200, av=22,111,860,556,800 — an int, not null).
    # Every other county satisfies land + impr == av EXACTLY, so a row where that identity
    # fails has had a component dropped upstream. Rendering "$0" there states a number the
    # register never filed. Fall back to the arithmetic residual (av - impr) when the reported
    # land value cannot be true, and show an em dash only when even that is unavailable.
    def _cell(c, key):
        v = c.get(key)
        if v is not None and v != "":
            try:
                fv = float(v)
            except (TypeError, ValueError):
                fv = None
            if fv is not None:
                # A zero land value is only trustworthy if it reconciles with the total.
                if not (key == "land" and fv == 0):
                    return money(fv / 100)
                try:
                    av, im = float(c.get("av") or 0), float(c.get("impr") or 0)
                except (TypeError, ValueError):
                    av = im = 0.0
                if av and im and abs((fv + im) - av) > 1.0:
                    return money((av - im) / 100)
                return money(fv / 100)
        return money(None)

    rows = "".join(
        f'<tr><td>{esc(c.get("nm"))}</td>'
        f'<td class="num">{_cell(c, "land")}</td>'
        f'<td class="num">{_cell(c, "impr")}</td>'
        f'<td class="num">{_cell(c, "av")}</td></tr>'
        for c in _county_rows(counties, "av", 10))
    body = fill(read("market.html"), land=money(land), impr=money(impr), total=money(total),
                land_pct=pct(land / total * 100 if total else 0), rows=rows,
                parcels=num(g.get("parcels")), last=esc(nice_date(GEO_LAST_VERIFIED)))
    return page("market.html", title="Atlas — Market",
                description="Land and building value, parcel by parcel.",
                active="market", body=body, state="live", anchor=GEO_LAST_VERIFIED, handler=self)


def _store_ex_lottery(s):
    """A store's year-to-date takings with lottery netted out.

    v[10] is the builder's net. It is None when the store's department rows did not
    reconcile against its own reported sales — the builder will not net a payload that
    contradicts itself, because doing so would fabricate a figure.

    The old fallback returned the inclusive v[8] here, which is not a fallback but a
    substitution: it put the store's *gross* into an ex-lottery total, lottery included.
    That silently overstated /cities by $427,734.21 on every load (store 109300_44,
    whose $427,734.21 is purely a 52-week weekly-fallback sum with no department rows
    to net). A figure we cannot compute is not a figure we may invent: this returns None,
    and callers decide — sums skip it, display renders an em dash.

    Why no builder fix is possible: 109300_44 has no `periods` data at all (one
    last_month slot, sales=None, zero departments), so v[8] comes from the weekly
    fallback and there are no departments to net. Asking the builder to emit v[10]
    would mean inventing a lottery share.
    """
    v = s.get("v") or []
    if len(v) > 10 and v[10] is not None:
        return float(v[10])
    return None


def _ex_lottery_or_zero(s) -> float:
    """Numeric form for sums, sorting and filters: an unnettable store counts 0.

    Sums use this so a store we cannot net is *excluded* from the total rather than
    counted gross — undercounting by a known amount beats overcounting by an unknown
    one, and the exclusion is stated on the pages that publish the total.
    """
    n = _store_ex_lottery(s)
    return float(n) if n is not None else 0.0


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

    _store_ex_lottery() returns None both for a counter that genuinely took nothing and
    for one carrying no reading, which is right for sorting and filtering and wrong for
    display: "$0" asserts a measurement that was never taken. A counter with no number
    on its record renders an em dash instead.
    """
    v = s.get("v") or []
    if len(v) > 10 and v[10] is not None:
        return float(v[10])
    # v[8] is YTD GROSS, so it cannot stand in for an ex-lottery figure: printing it
    # published $427,734 in a column that ranked the row as 0, putting it at the top of
    # an ascending list above a genuine $0 (2026-11-15, 109300:44 Stop N Save — the only
    # such row in 2,528).
    # But a ZERO is not a substituted figure: 721060:346 carries v[8]=0.0 with every
    # other slot 0.0, so it measurably took nothing and "$0" is true. Dropping the
    # fallback outright turned that honest zero into an em dash, which claims no reading
    # where there was one. Only a non-zero v[8] is the gross stand-in that must not print.
    if len(v) >= 9 and v[8] == 0:
        return 0.0
    return None


def stores_page(self, q: str = "", page_no: int = 1, sort: str = "", state: str = "", biz: str = "", minv: str = "", per: str = "", city: str = "", county: str = ""):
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
                    or needle in (s.get("biz") or "").lower()
                    or needle in (s.get("county") or "").lower()]

    # STATE FILTER. Owner decision 2026-11-08: the open/closed census flag is no longer a
    # concept on this site. If a counter reports data, that is the whole story. The filter
    # now distinguishes only whether a counter has a figure at all (which is a fact about
    # the payload) — never what a census guessed about its doors.
    if state == "reporting":
        rows_all = [r for r in rows_all if _ex_lottery_or_zero(r) > 0]
    elif state == "silent":
        rows_all = [r for r in rows_all if _ex_lottery_or_zero(r) <= 0]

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

    # COUNTY FILTER. The value is the county's full display name ("Harris County"), which is
    # exactly what the store record carries and what the <select> renders, so no normalising
    # step can make the option list and the rows disagree.
    if county:
        rows_all = [r for r in rows_all if (r.get("county") or "") == county]

    # SALES FLOOR. A reader filtering to "counters doing more than $1M" should not page
    # through round thousands of small stores. Parsed leniently: "1m", "500k", "250000".
    #
    # Junk is REFUSED, not ignored. This used to fall back to floor = 0.0 on any parse
    # failure, so "abc" or "1e9" silently returned the whole register under a chip that
    # read "over $abc" — the reader's filter was dropped and nothing said so. The
    # result is now a marked field, a field message and a page-level alert.
    floor = 0.0
    floor_error = ""
    mv = (minv or "").strip().lower().replace(",", "").replace("$", "")
    if mv:
        mult = 1.0
        if mv.endswith("m"):
            mult, mv = 1e6, mv[:-1]
        elif mv.endswith("k"):
            mult, mv = 1e3, mv[:-1]
        # Strict shape: digits with at most one decimal point. "+", "e"/"E" exponents,
        # hex and "nan" all pass float() but none is a dollar figure a reader can mean.
        if mv and re.fullmatch(r"\d+(\.\d+)?|\.\d+", mv):
            floor = float(mv) * mult
            if floor <= 0:
                floor_error = "Enter an amount above zero."
        else:
            floor_error = "Enter a number like 500000, 500k or 1m."
        if floor_error:
            floor = 0.0
            rows_all = []  # never pass junk through as "no filter"
    if floor > 0:
        rows_all = [r for r in rows_all if _ex_lottery_or_zero(r) >= floor]

    # ── SORT ──────────────────────────────────────────────────────────────────
    # Every sort is deterministic: ties break on the counter key so paging never shows
    # the same row twice or drops one between pages.
    def _desc_str(s):
        """Invert a string sort key so ascending-sorted output reads Z-A.

        chr takes a code point and returns one character, so mapping every character to
        chr(0x10FFFF - ord(c)) gives a string whose normal ordering is the REVERSE of the
        original, without negating anything or reversing a list (which would also flip the
        tie-break).

        A bare codepoint inversion is NOT a prefix-correct descent: when one string is a
        prefix of another, the shorter key is also a prefix of the longer, so the shorter
        sorts FIRST in ascending key order -- putting "Zoom Stop" ahead of "zoom stop 2",
        the opposite of descending. End-of-string has to sort as the LARGEST character, so
        append chr(0x10FFFF) as a terminator: it is greater than every inverted real
        character (max is 0x10FFFF - 0x01), which makes a prefix sort last, and an empty
        string (key = the terminator alone) sort first. Verified over 418 generated names:
        output now equals plain reverse sort exactly, 0 prefix violations (measured on the
        live page 2026-11-19: 3 such pairs in the first 25 rows of name_desc).
        """
        return "".join(chr(0x10FFFF - ord(c)) for c in str(s)) + chr(0x10FFFF)

    SORTS = {
        "sales": (lambda r: (-_ex_lottery_or_zero(r), key_path(r.get("key")))),
        "sales_asc": (lambda r: (_ex_lottery_or_zero(r), key_path(r.get("key")))),
        "name": (lambda r: ((r.get("name") or "").lower(), key_path(r.get("key")))),
        "name_desc": (lambda r: (_desc_str((r.get("name") or "").lower()), key_path(r.get("key")))),
        "city": (lambda r: ((r.get("city") or "").lower(), -_ex_lottery_or_zero(r))),
        "city_desc": (lambda r: (_desc_str((r.get("city") or "").lower()), -_ex_lottery_or_zero(r))),
        "zip": (lambda r: ((r.get("zip") or "99999"), -_ex_lottery_or_zero(r))),
        "zip_desc": (lambda r: (_desc_str(r.get("zip") or "99999"), -_ex_lottery_or_zero(r))),
        "type": (lambda r: (_map_label(biz_key_of(r.get("biz"))).lower(),
                                  -_ex_lottery_or_zero(r))),
        "type_desc": (lambda r: (_desc_str(_map_label(biz_key_of(r.get("biz"))).lower()),
                                  -_ex_lottery_or_zero(r))),
    }
    # Descending variants exist so a header can toggle direction (see _th below). They are
    # NOT a reversed list: the primary key is inverted in place and the sales tie-break
    # stays negative, so a descending ZIP still reads largest-sales-first inside each ZIP
    # and only the primary ordering flips. Sorting the ascending list backwards would
    # invert the tie-break as well, which silently changes the meaning of a secondary key.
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
            ("minv", minv), ("city", city), ("county", county),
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
             "city": city, "county": county, "per": ("" if per == 100 else str(per))}
        p.update(over)
        bits = [f"{k}={urllib.parse.quote(str(v))}" for k, v in p.items() if v]
        return (PREFIX + "/stores?" + "&".join(bits)) if bits else (PREFIX + "/stores")

    prev_link = f'<a href="{esc(_qs(page=page_no - 1))}">← Previous</a>' if page_no > 1 else ""
    next_link = f'<a href="{esc(_qs(page=page_no + 1))}">Next →</a>' if page_no < pages_total else ""

    # Sortable headers: each column that can be ordered is a link that toggles direction
    # on a second click. aria-sort tells a screen reader which column is ordered and how,
    # which a bare arrow glyph does not.
    #
    # A toggle needs TWO sort ids per bidirectional column, and only `sales`/`sales_asc`
    # ever had one. Every other column emitted `nxt = key` on both click 1 and click 2, so
    # a second click re-requested the order already on screen and the `↑` could never
    # become `↓` (measured 2026-11-18: COUNTER click 1 and click 2 both landed on
    # /stores?sort=name&page=1 with the same first row and aria-sort=ascending). Descending
    # is spelled `<key>_desc`; `city`, `zip` and `type` break ties on sales descending, so
    # their `_desc` variant breaks ties on sales ASCENDING — the tie-break flips with the
    # primary key, otherwise a descending sort still reads largest-to-smallest inside each
    # tie group.
    def _th(label, key, numeric=False):
        cls = "num" if numeric else ""
        base = key[:-len("_desc")] if key.endswith("_desc") else key
        # `key` is always the BASE spelling (callers pass name/city/zip/sales), so the
        # descending request has to be derived from `sort`, not matched against `key`.
        # Matching `sort == key and key != base` could never be true: the four _desc
        # spellings therefore rendered with no aria-sort at all, while the order was
        # already correct (2026-11-19 cron). `cur` has to accept both spellings for the
        # same reason, or a descending page announces nothing.
        descending = sort == base + "_desc"
        if base == "sales":
            # The column lights up for either direction of its own sort.
            cur = sort in ("sales", "sales_asc")
            nxt = "sales_asc" if sort == "sales" else "sales"
        else:
            cur = sort in (base, base + "_desc")
            nxt = base + "_desc" if sort == base else base
        if cur:
            asc = not descending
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
    if minv and not floor_error:
        chips.append((_qs(minv="", page=1), f'over ${minv}', "Clear the sales floor"))
    elif minv:
        chips.append((_qs(minv="", page=1), f'floor: {minv} (not applied)',
                      "Clear the unrecognised sales floor"))
    if sort != "sales":
        chips.append((_qs(sort="", page=1), f'sort: {sort}', "Restore the default order"))
    if city:
        chips.append((_qs(city="", page=1), f'city: {city}', "Clear the city filter"))
    if county:
        chips.append((_qs(county="", page=1), f'county: {county}', "Clear the county filter"))
    if per != 100:
        chips.append((_qs(per="", page=1), f'{per} rows', "Back to 100 rows per page"))
    chip_html = ""
    if chips:
        chip_html = ('<p class="chips">' + "".join(
            f'<a class="chip chip-x" href="{esc(href)}" title="{esc(t)}">{esc(lbl)} ×</a>'
            for href, lbl, t in chips)
            + f'<a class="chip chip-clear" href="{esc(_qs(q="", state="", biz="", minv="", sort="", city="", county="", page=1))}">Clear all</a></p>')

    matched = len(rows_all)
    # Singular/plural from the number itself, not a separately passed word: "1 counter",
    # "1,946 counters". 0 takes the plural ("0 counters"), as the register's own copy
    # already did.
    counter_noun = "counter" if matched == 1 else "counters"
    # Bug 1: the lede read "{total}} counters match{q}." — no space before the query,
    # "1 counters" for a single hit, and the query echoed in whatever case it arrived.
    # Build the sentence here instead, preserving the reader's own casing in the value.
    # UX-6 (2026-11-19): with no rows the page still emitted <thead> plus an empty tbody,
    # which renders as a bare header row over one blank shaded band under a message that
    # already says "No counter matches". Measured: tbody.children === 0 while the shell
    # was fully painted -- it reads as a loading state, and the two contradict each other.
    # The table block is now chosen here, so the header can only appear with rows.
    _tw_open = ('<div class="tw tw-sticky" tabindex="0" role="region" aria-label="Counters">'
                '<table><caption>Every counter on the register</caption>')
    if matched:
        table_html = ('<p class="hint-mobile">Table scrolls sideways →</p>' + _tw_open +
                      '<thead>%s</thead><tbody>%s</tbody></table></div>' % (head, body_rows))
    else:
        # The design already ships an empty-state card (.empty, shell-v2.css). Reusing it
        # rather than inventing a style: same tokens, same rhythm, no visual decision made.
        table_html = ('<div class="empty" role="status"><h3>No counters match</h3>'
                      '<p>Clear a filter above, or use <b>Clear all</b> to see the whole '
                      'register.</p></div>')
    if floor_error:
        # The filter could not be read, so no rows are offered and the sentence says
        # exactly why instead of "0 counters" (which would blame the register).
        matchline = ('Cannot filter by that sales floor — %s '
                     'Nothing is hidden; fix the value or clear it.' % esc(floor_error))
    elif q:
        shown = html.escape(q, quote=False)
        if matched == 0:
            matchline = 'No counter matches &#8220;%s&#8221;.' % shown
        else:
            matchline = '%s %s matching &#8220;%s&#8221;.' % (num(matched), counter_noun, shown)
    else:
        matchline = '%s %s.' % (num(matched), counter_noun)
    # "· page 1 of 1" is noise on a single-page list, and the note was emitted as a bare
    # whitespace-only <p> when neither arrow existed. Both are built together: the page
    # suffix only when there is more than one page, the paragraph only when it has text.
    paging = ''
    if pages_total > 1:
        paging = ' · page %s of %s' % (page_no, pages_total)
    counter_head = '%s %s%s' % (num(matched), counter_noun, paging)
    _nav = " ".join(x for x in (prev_link, next_link) if x)
    nav_note = '<p class="note">%s</p>' % _nav if _nav else ''
    body = fill(read("stores.html"), table=table_html, rows=body_rows, total=num(matched), q=esc(q),
                counter_noun=counter_noun, matchline=matchline,
                counter_head=counter_head, nav_note=nav_note,
                page=page_no, pages=pages_total, action=f"{PREFIX}/stores",
                prev=prev_link, next=next_link, anchor=esc(nice_date(f["anchor"])),
                head=head, chips=chip_html, sort=sort,
                stores_nav_v=_asset_v("stores-nav-feedback.js"),
                BIZ_OPTIONS=_biz_options_html(biz),
                COUNTY_OPTIONS=_county_options_html(county, f["stores"]),
                v_q=esc(q), v_state=esc(state), v_biz=esc(biz), v_minv=esc(minv),
                v_county=esc(county),
                minv_invalid=' aria-invalid="true"' if floor_error else "",
                minv_msg=esc(floor_error),
                v_sort=esc(sort), v_city=esc(city),
                # The state select is a fixed list, so every option needs its own flag;
                # without them the dropdown kept saying "Any state" after a filter was
                # applied, contradicting the chips and the URL.
                st_any="selected" if state not in ("reporting", "silent") else "",
                st_reporting="selected" if state == "reporting" else "",
                st_silent="selected" if state == "silent" else "",
                sort_sales_asc="selected" if sort == "sales_asc" else "",
                # The dropdown must agree with the header after a descending sort. Without
                # the base fallback, /stores?sort=zip_desc left the <select> on its default
                # ("Year to date, high to low") while the table was ordered by ZIP.
                sort_name="selected" if sort in ("name", "name_desc") else "",
                sort_city="selected" if sort in ("city", "city_desc") else "",
                sort_zip="selected" if sort in ("zip", "zip_desc") else "",
                sort_type="selected" if sort in ("type", "type_desc") else "",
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
    # How many results came back is NOT how many match: the upstream endpoint calls
    # search_stores(limit=50) and returns no total, so a full page of 50 is a cap, not
    # a count (/search?q=Houston said "50 counters" where /stores?q=Houston said 398).
    # Say "first 50" and point at the register, which does hold the whole set.
    capped = len(results) >= 50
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
            # The name used to link to ?q=<full name>, but the search is tokenised and
            # OR-ed, so "HUNT'S TOMATO PASTE 6/105OZ" returned every HUNT'S row (33
            # products against 11) rather than the one product. The UPC is matched
            # exactly: ?q=817522027558 returns that row and nothing else (measured on
            # live, 2026-11-21). Link the UPC when the row has one, and leave the name
            # as plain text when it does not, rather than linking to a near-miss.
            pname = p.get("name") or ""
            pupc = (p.get("upc") or "").strip()
            if pname and pupc:
                name_cell = (f'<a href="{PREFIX}/search?q={urllib.parse.quote(pupc)}">'
                             f'{esc(pname)}</a>')
            else:
                name_cell = esc(pname)
            return (
                f'<tr><td>{name_cell}{note}</td>'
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
        # A zero-counter search is not necessarily a zero-result search: the product
        # catalog carries brands the store register does not (measured: "kroger"
        # returns 0-1 counters but 20 real Kroger products). Say which half matched
        # rather than showing an empty table under a bare "0 counters" heading.
        if not results and products:
            try:
                n_stores = len(slug_index())
            except Exception:
                n_stores = 0
            scope = (f'The register covers {num(n_stores)} counters; ' if n_stores else "")
            counter_note = (
                f'<p class="k-sub">No counter in the register matches this search, '
                f'but {num(len(products))} grocery '
                f'{"items" if len(products) != 1 else "item"} '
                f'{"do" if len(products) != 1 else "does"}. '
                f'{scope}a product can be stocked under a counter whose name does '
                f'not contain the term.</p>'
            )
        else:
            counter_note = ""
        # Upstream returns at most 50 stores and no total, so 50 is a ceiling. Claiming
        # "50 counters" made /search contradict /stores (398 for Houston). When the cap
        # is hit, the heading counts what is listed and the line below sends the reader
        # to the register for the real set; under the cap the count is the count.
        if capped:
            counter_head = f'First {num(len(results))} counters'
            counter_note = (
                f'<p class="k-sub">This list is capped at {num(50)} of the counters that '
                f'may match, in no particular order. <a href="{PREFIX}/stores?q='
                f'{urllib.parse.quote(q)}">See every matching counter in the register</a> '
                f'for the full set and its true count.</p>' + counter_note
            )
        else:
            counter_head = f'{num(len(results))} counter{"" if len(results) == 1 else "s"}'
        result_block = (
            f'{prod_block}'
            f'<h2>{counter_head}</h2>'
            f'{counter_note}'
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


def dept_filter_asset_v() -> str:
    """Cache-bust for the vendored MiniSearch bundle.

    Its own token, for the same reason calendar_asset_v() has one: /assets/ is served
    max-age=86400 immutable, so a library upgrade must change the URL or every client
    keeps the old script for a day.
    """
    return _asset_v("minisearch.js")


_CAL_CACHE = {}   # (cc, sid) -> {"days": [...], "taken": epoch}
# HIGH 1 (audit 2026-11-16): ThreadingHTTPServer runs handlers concurrently, and the
# eviction below did min() over the dict then pop then insert with no lock. Two threads
# doing that at once raise RuntimeError: dictionary changed size during iteration
# mid-render (which, before HIGH 4, dropped the connection with no response), and the
# 64-entry bound could be exceeded by interleaved inserts. Every read AND write of
# _CAL_CACHE now holds this lock. Reads are single dict operations (get/setitem), so the
# hold time is microseconds; the lock never wraps the slow ledger query.
_CAL_CACHE_LOCK = threading.Lock()
_CAL_FAIL_SEQ = [0]


def _cal_fail_id():
    """Short correlation id so a page can be matched to its server log line
    without the page ever carrying a filesystem path."""
    with _CAL_CACHE_LOCK:
        _CAL_FAIL_SEQ[0] = (_CAL_FAIL_SEQ[0] + 1) % 100000
        n = _CAL_FAIL_SEQ[0]
    return "cal-%s-%05d" % (time.strftime("%H%M%S"), n)
_CAL_CACHE_MAX = 64


def _cal_cache_put(key, days):
    """Keep the last good day-list per store.

    Why: the calendar changes at most once a day. A blank grid during a storage
    hiccup is a worse lie than a 30-minute-old list, and 06:47 showed the read can
    fail for reasons the process cannot repair in-flight. Bounded so a long-lived
    process cannot grow without limit.
    """
    with _CAL_CACHE_LOCK:
        if len(_CAL_CACHE) >= _CAL_CACHE_MAX and key not in _CAL_CACHE:
            oldest = min(_CAL_CACHE, key=lambda k: _CAL_CACHE[k]["taken"])
            _CAL_CACHE.pop(oldest, None)
        _CAL_CACHE[key] = {"days": days, "taken": time.time()}


def _cal_cache_get(key):
    """Locked read. Returns a copy of the entry so a caller iterating 'days' cannot
    race an eviction or a concurrent overwrite of the same slot."""
    with _CAL_CACHE_LOCK:
        cached = _CAL_CACHE.get(key)
        if cached is None:
            return None
        return {"days": list(cached["days"]), "taken": cached["taken"]}


def _daily_calendar_fail(cc, sid, err):
    """Return a usable payload instead of an empty one, or an honest empty one."""
    name = getattr(err, "sqlite_errorname", "") or ""
    cached = _cal_cache_get((cc, sid))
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
                "       gallons, fuel_revenue, n_departments"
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
        # Same rule as daily_detail: a placeholder row with no departments is a gap, and its
        # money is None rather than a measured-looking zero. Those dates are left to the fuel
        # union below, which already publishes a known day with unknown dollars correctly.
        if _no_till_reading(r):
            continue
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


MONTH_SUMMARY_BIN = os.environ.get(
    "ATLAS_MONTH_SUMMARY", "/opt/atlas/bin/month-summary")
_MONTH_CACHE = {}          # (cc, sid) -> {"data": {...}, "taken": epoch}
_MONTH_CACHE_TTL = 300
_MONTH_CACHE_LOCK = threading.Lock()
_MONTH_CACHE_MAX = 512


def month_summary(cc, sid, month):
    """Sales net of lottery, and fuel $ + gallons, for one calendar month.

    Computed by the Rust `month-summary` binary, not here, so the headline and the day
    cells the calendar draws beneath it come from the same rows and the same rounding:
    the browser never re-adds a month, which is how a total and its parts drift apart.

    Returns the binary's object, or a dict with "unavailable": True and the reason. An
    unavailable month is never rendered as $0.00 - that would claim the store took
    nothing, when all that happened is that nothing could be read.

    Cached ~5 min per store: a month's total only changes when the ledger is rewritten,
    and the binary opens a 4 GB SQLite file. Keyed on (cc, sid) with every month kept in
    the one entry, so paging back through a year costs one process launch per month the
    first time and none after.
    """
    key = (cc, sid)
    now = time.time()
    with _MONTH_CACHE_LOCK:
        ent = _MONTH_CACHE.get(key)
        if ent is not None:
            got = ent["data"].get(month)
            if got is not None and now - got[1] < _MONTH_CACHE_TTL:
                return got[0]
    cmd = [MONTH_SUMMARY_BIN, "--db", DAILY_DB, "--cc", str(cc), "--sid", str(sid),
           "--month", str(month)]
    try:
        # A hung read must not hang the request: the calendar still renders without it.
        out = subprocess.run(cmd, capture_output=True, timeout=10, check=False)
    except FileNotFoundError:
        return {"unavailable": True, "reason": "month_summary_missing", "month": month}
    except subprocess.TimeoutExpired:
        log("month_summary %s_%s %s TIMEOUT" % (cc, sid, month))
        return {"unavailable": True, "reason": "timeout", "month": month}
    if out.returncode != 0:
        log("month_summary %s_%s %s FAILED exit=%d %s"
            % (cc, sid, month, out.returncode,
               (out.stderr or b"").decode("utf-8", "replace").strip()[:300]))
        return {"unavailable": True, "reason": "ledger_unreadable", "month": month}
    try:
        data = json.loads(out.stdout.decode("utf-8"))
    except Exception:
        log("month_summary %s_%s %s BAD JSON" % (cc, sid, month))
        return {"unavailable": True, "reason": "bad_output", "month": month}
    with _MONTH_CACHE_LOCK:
        ent = _MONTH_CACHE.get(key)
        if ent is None:
            if len(_MONTH_CACHE) >= _MONTH_CACHE_MAX:
                oldest = min(_MONTH_CACHE, key=lambda k: _MONTH_CACHE[k]["taken"])
                _MONTH_CACHE.pop(oldest, None)
            ent = {"data": {}, "taken": now}
            _MONTH_CACHE[key] = ent
        ent["data"][month] = (data, now)
        ent["taken"] = now
    return data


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


def _no_till_reading(day, deps=None):
    """True when a ledger row holds no till reading for its day.

    The extract writes a placeholder row for days it has no reading for: every money
    column 0.00, n_departments 0, no department rows. Measured 2026-11-16 over the live
    1.2M-row ledger, that signature held for all 485,269 zero-day rows and for none of
    the populated ones, so "zero departments" is the operator-side tell that nothing was
    measured. A row like this must never be published as a measured $0.00 day - it is a
    gap, which is a different statement, and fuel below already follows the same rule.
    """
    return not day["n_departments"] and not deps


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


def _dept_taxonomy():
    """The canonical 29-family classifier, or None if unavailable.

    Lives in /opt/txstore (it generates the Rust rules that serve /departments).
    Imported lazily and fail-open: a store page must render even if the module is
    missing, exactly as the other optional passes do.
    """
    try:
        if "/opt/txstore" not in sys.path:
            sys.path.insert(0, "/opt/txstore")
        import dept_taxonomy
        return dept_taxonomy
    except Exception as exc:
        sys.stderr.write("dept_taxonomy unavailable: %r\n" % (exc,))
        return None


def _dept_families(deps):
    """Sum a store-day's raw department rows into the canonical families.

    Rows whose label could not be resolved (an older build's dept_id) are named
    explicitly rather than silently dropped or guessed into a family, so the
    family totals still add up to the day's takings and the unplaceable money is
    visible as such.
    """
    tax = _dept_taxonomy()
    if not tax:
        return []
    agg = {}
    for d in deps:
        name = d["department"]
        if name.startswith("Unresolved"):
            fam = "Unlabelled (label lost in an older build)"
        else:
            fam = tax.classify(name)
        row = agg.setdefault(fam, {"family": fam, "sales": 0.0, "gp": 0.0,
                                   "units": 0.0, "raw": 0})
        row["sales"] += float(d["sales"] or 0)
        row["gp"] += float(d["gp"] or 0)
        row["units"] += float(d["units"] or 0)
        row["raw"] += 1
    out = []
    for fam, row in agg.items():
        gp_pct = (row["gp"] / row["sales"] * 100) if row["sales"] else None
        out.append({"family": fam,
                    "sales": round(row["sales"], 2),
                    "gp": round(row["gp"], 2),
                    "gp_pct": (round(gp_pct, 1) if gp_pct is not None else None),
                    "units": round(row["units"], 2),
                    "raw_names": row["raw"]})
    out.sort(key=lambda r: -r["sales"])
    return out


def _dept_classify(name):
    """Canonical family for one operator department line, or "" if unknowable.

    Used only as a SEARCH KEYWORD for the store page's client-side filter
    (store-dept-filter.js), so a reader can type "tobacco" and reach a line the
    operator itself named "GROTX". It never feeds a figure: the money on that page
    still comes from the raw rows. Returns "" - never a guess - when the taxonomy is
    unavailable or the label was lost in an older build.
    """
    name = str(name or "")
    if not name or name.startswith("Unresolved"):
        return ""
    tax = _dept_taxonomy()
    if not tax:
        return ""
    try:
        return str(tax.classify(name) or "")
    except Exception:
        return ""


def _dept_filter_rows(top):
    """Payload for the store page's client-side department filter.

    One entry per rendered row, in RENDER order, so the row's data-r attribute is the
    row's index here. `keywords` is the canonical family (a search key only). An empty
    list is returned if anything goes wrong - the filter then simply does not appear,
    and the table stays whole.
    """
    out = []
    try:
        for i, d in enumerate(top):
            if not isinstance(d, dict):
                return []
            out.append({"r": i, "name": str(d.get("department") or ""),
                        "keywords": _dept_classify(d.get("department"))})
    except Exception:
        return []
    return out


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
    # dept_id is a per-build ordinal, not a foreign key: txstore/build.py assigns
    # dept_ids[name] = len(dept_names) from a dict rebuilt each run, so ids minted by an
    # older build do not exist in the current dept_name list. An INNER JOIN therefore
    # dropped those rows SILENTLY - measured on 783960_40 / 2026-02-05, the page showed
    # 14 of 48 departments and $3,516.56 of $3,866 (90.9%) of that day's department
    # sales were invisible. The rows are real takings, so they must be shown even when
    # the name cannot be resolved. LEFT JOIN + a labelled fallback keeps the money on
    # the page and states that the label is historical rather than inventing one.
    deps = con.execute(
        "select coalesce(n.name, 'Unresolved (older build)') as department,"
        "       d.sales, d.gp, d.units, d.gp_pct, d.is_lottery"
        "  from daily_dept d left join dept_name n on n.id = d.dept_id"
        " where d.cc=? and d.sid=? and d.date=? order by d.sales desc", (cc, sid, date)).fetchall()
    con.close()
    # A row that exists is not the same as a till reading (see _no_till_reading). The page
    # published such a placeholder as a measured "$0.00" day (783960_40 / 2026-11-05).
    # Money fields on a day with no reading are therefore None, never 0: same rule as fuel
    # below, and the client prints a labelled gap instead of a zero.
    _money_null = _no_till_reading(day, deps)

    def _money(v):
        if v is None or (_money_null and v == 0):
            return None
        return round(v or 0, 2)

    return {
        "date": date,
        # "no_till_reading" means the calendar holds the date but nothing was measured;
        # "measured" is everything else, including a real day that closed at $0.00.
        "sales_status": "no_till_reading" if _money_null else "measured",
        "gross_ex_lottery": _money(day["gross_ex_lottery"]),
        "gp_ex_lottery": _money(day["gp_ex_lottery"]),
        "lottery_sales": _money(day["lottery_sales"]),
        "lottery_gp": _money(day["lottery_gp"]),
        "gross_total": _money(day["gross_total"]),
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
        # The 29 canonical families, aggregated from the same rows above. Store pages
        # previously showed only the operator's own till strings ("GROTX", "TOBAC",
        # "NON TAX"), while /departments shows families - two vocabularies for the same
        # money. _dept_families() sums the raw rows into the canonical set so both
        # surfaces speak the same language. Raw names are KEPT in `departments` because
        # they are the operator's record; the fallback label never invents a name.
        "families": _dept_families(deps),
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
        # data-label lets the narrow-screen layout present each cell as its own
        # labelled row (see .tw table[data-adaptive] in store-calendar.css). It is
        # inert on wide screens, where the table keeps its eight columns.
        net_cell = (f'<td class="num" data-label="Net of lottery"><strong>{money(sales - lot)}</strong></td>'
                    if rec else '<td class="num" data-label="Net of lottery" '
                               'title="department rows do not reconcile">'
                               '<span class="na">—</span></td>')
        lot_cell = (f'<td class="num" data-label="Lottery">{money(lot)}</td>' if rec
                    else '<td class="num" data-label="Lottery"><span class="na">—</span></td>')
        _gp_bad = _gp_impossible(sales, v.get("gp"), v.get("gp_pct"))
        gp_cell = (f'<td class="num" data-label="Gross profit">{money(v.get("gp"))}</td>' if not _gp_bad else
                   '<td class="num" data-label="Gross profit" title="gross profit does not reconcile with sales '
                   '(below -100%); not shown as a reading"><span class="na">—</span></td>')
        gp_pct_cell = (f'<td class="num" data-label="GP %">{pct(v.get("gp_pct"))}</td>' if not _gp_bad else
                       '<td class="num" data-label="GP %"><span class="na">—</span></td>')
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
        units_cell = (f'<td class="num" data-label="Units">{num(units)}</td>'
                      if (_u is not None and _u > 0) else
                      '<td class="num" data-label="Units" title="units are not published for this period; '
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
        return (f'<tr data-period><td class="p-lbl">{esc(_lbl)}</td>'
                f'<td class="num" data-label="Sales">{_sales_cell}</td>{lot_cell}{net_cell}'
                f'{gp_cell}'
                f'{gp_pct_cell}'
                f'{units_cell}'
                f'<td class="mono" data-label="Window">{esc(v.get("period_start"))} → {esc(v.get("period_end"))}'
                f'</td></tr>')

    prows = "".join(_prow(k, v) for k, v in periods.items() if isinstance(v, dict))
    live = periods.get("ytd") or periods.get("last_month") or {}
    depts_all = sorted(live.get("departments") or [], key=lambda d: -float(d.get("sales") or 0))
    # Top 20 of the store's own departments, remainder summed into one "Other lines"
    # row - the same shape the day view uses, so the two surfaces agree. It was 10 here
    # while the day modal showed 20, which made the same store read two different ways.
    # The remainder is computed from the PERIOD TOTAL rather than by summing the tail, so
    # the row still reconciles even when the payload lists fewer departments than exist.
    top = depts_all[:20]
    # The copy under the table states how many lines are listed, so it is derived from
    # the same slice that builds the rows. It used to say "the ten largest" while the
    # table rendered 20 (the slice was raised to match the day modal and the sentence
    # was left behind).
    dept_shown = len(top)
    dsum = sum(float(d.get("sales") or 0) for d in top)
    total = float(live.get("sales") or 0)
    rest = total - dsum
    # data-r indexes the row in the SAME order the filter payload below is built, so
    # store-dept-filter.js can hide exactly the rows MiniSearch did not return. The
    # summary rows that follow carry no data-r and are never filtered.
    drows = "".join(
        f'<tr data-period data-r="{_i}"><td class="p-lbl">{esc(d.get("department"))}</td>'
        f'<td class="num" data-label="Sales">{money(d.get("sales"))}</td>'
        f'<td class="num" data-label="Share">{pct(d.get("share"))}</td></tr>'
        for _i, d in enumerate(top)
    )
    rest_row = ""
    if top and rest > 0.5:
        rest_row = (f'<tr class="rest" data-period><td class="p-lbl">'
                    f'Other lines ({max(0, len(depts_all) - len(top))})</td>'
                    f'<td class="num" data-label="Sales">{money(rest)}</td>'
                    f'<td class="num" data-label="Share">—</td></tr>'
                    f'<tr class="rest" data-period><td class="p-lbl">Period total</td>'
                    f'<td class="num" data-label="Sales">{money(total)}</td>'
                    f'<td class="num" data-label="Share"></td></tr>')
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
    # The month the grid will open on, computed with the same rule the client uses
    # (newest day carrying money, else newest day). Kept in step with
    # store-calendar.js `cursor`; a mismatch only costs one extra fetch, never a wrong
    # figure, because the client re-fetches whenever the month it displays has no entry.
    _cal_days = _cal.get("days") or []
    _money_days = [d for d in _cal_days if d.get("gross") is not None]
    _open_from = _money_days if _money_days else _cal_days
    _open_month = (max(d["date"] for d in _open_from)[:7] if _open_from
                   else time.strftime("%Y-%m"))
    _month_head = {"month": _open_month,
                   "summary": month_summary(_parts[0], _parts[-1], _open_month)}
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
    # 2026-11-21: the template put "{{biz}} · {{city}}" together with the separators
    # hardcoded between them, and `rec["biz"]` is absent at top level, so every store
    # lede opened with a dangling " · Houston". Join only the parts that exist, with
    # their own separator, so a missing city or type can never leave a floating dot.
    _lede_bits = [esc(" ".join((rec.get("biz") or "").split())), esc(_city)]
    _lede_bits = [x for x in _lede_bits if x]
    lede_text = (" · ".join(_lede_bits) + identity + ". Anchor: "
                 + esc(nice_date(rec.get("anchor_date"))) + ".")
    # Street View was removed site-wide (owner 2026-12-01). The store tile now shows only the
    # outbound Maps deep links, which need no key and bill nothing, so the server no longer
    # asks for one and the panorama is never offered.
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
    # ── monthly digest ─────────────────────────────────────────────────────
    # The daily list grows by one row every day forever; a monthly digest grows by one row
    # every THIRTY days and is what the section leads with. Derived from fuel_rows itself
    # (not re-read from the JSON) so a month's figures can never disagree with the days
    # beneath it. `days` counts MEASURED days only — days the feed never answered for are
    # absent, and calling that "31 days" would claim a month of readings nobody took.
    _months = []
    _by_month = {}
    for _r in _meas:
        _mk = _r["date"][:7]
        _m = _by_month.get(_mk)
        if _m is None:
            _m = _by_month[_mk] = {"month": _mk, "gallons": 0.0, "revenue": 0.0,
                                   "days": 0, "first": _r["date"], "last": _r["date"]}
            _months.append(_m)
        _m["gallons"] += _r["gallons"] or 0.0
        if _r["revenue"] is not None:
            _m["revenue"] += _r["revenue"]
        _m["days"] += 1
        # rows are newest-first, so the first row seen is the newest day of the month
        if _r["date"] < _m["first"]:
            _m["first"] = _r["date"]
        if _r["date"] > _m["last"]:
            _m["last"] = _r["date"]
    for _m in _months:
        _g, _rv = _m["gallons"], _m["revenue"]
        _m["gallons"] = round(_g, 1)
        _m["revenue"] = round(_rv, 2)
        _m["ppg"] = round(_rv / _g, 3) if (_g and _rv) else None
        # A month is PARTIAL when its readings stop before the month does — i.e. the
        # feed has not answered for the rest of it. Previously this compared the month
        # with the current calendar month, which labelled a closed month "part" if it
        # happened to be this month, and left a month with one measured day unlabelled.
        # Compare the last day actually read against the month's final day instead.
        _y, _mo = int(_m["month"][:4]), int(_m["month"][5:7])
        _m_end = dt.date(_y + (_mo == 12), (_mo % 12) + 1, 1) - dt.timedelta(days=1)
        _m["partial"] = _m["last"][:10] < _m_end.isoformat()
        _m["month_end"] = _m_end.isoformat()
    _months.sort(key=lambda m: m["month"], reverse=True)
    fuel_payload = {
        "rows": fuel_rows,
        "months": _months,
        "total_gallons": round(sum(r["gallons"] for r in _meas if r["gallons"] is not None), 1),
        "total_revenue": round(sum(r["revenue"] for r in _meas if r["revenue"] is not None), 2),
        "measured_days": len(_meas),
        "first": _meas[-1]["date"] if _meas else None,
        "last": _meas[0]["date"] if _meas else None,
    }
    # ── calendar-year history ──────────────────────────────────────────────
    # Complete years (2024, 2025) and the current part-year, straight from
    # daily_ledger.db via build-dashboard. The current year is labelled with the date it
    # runs to and is never scaled to a run-rate: an annualised part-year is a number
    # nobody measured. The section is omitted entirely when the builder has no years,
    # rather than rendering a table of zeros.
    _years = rec.get("years") or []
    _SRC_MIXED = False
    if _years:
        _yr_rows = []
        for _y in _years:
            _g = _y.get("gross_total")
            try:
                _not_trading = (not float(_g or 0) and not int(_y.get("days") or 0))
            except (TypeError, ValueError):
                _not_trading = True
            if _not_trading:
                continue
            _ex = _y.get("gross_ex_lottery")
            _lot = _y.get("lottery_sales")
            _gp = _y.get("gp_ex_lottery")
            # The current part-year is quoted from the reporting API's own period
            # figures, not recomputed from the ledger, so this page agrees with the
            # Periods table directly above it. The API carries sales and GP but no
            # lottery split, so Lottery / Net-of-lottery stay ledger figures and the
            # caption names both provenances. Complete years are ledger throughout.
            if not _y.get("full"):
                _api = (periods.get("ytd") or {})
                _as, _agp = _api.get("sales"), _api.get("gp")
                try:
                    _as = float(_as) if _as is not None else None
                    _agp = float(_agp) if _agp is not None else None
                except (TypeError, ValueError):
                    _as = _agp = None
                if _as:
                    _g, _gp = _as, (_agp if _agp is not None else _gp)
                    _SRC_MIXED = True
                    # _ex was read from the LEDGER above, but _g has just been replaced by
                    # the API's sales figure. Left as-is, the row printed a net that did not
                    # equal sales minus lottery in the same row — the $6,852 gap on
                    # /store/144860_187 (audit M5). Owner decision 2026-11-16: the method
                    # shown on the page wins, so net is DERIVED from the figures actually
                    # displayed rather than carried from a different source. With zero
                    # lottery that makes net equal sales exactly, which is what a reader
                    # is entitled to check by subtracting the two cells beside it.
                    try:
                        _lot_f = float(_lot) if _lot is not None else None
                    except (TypeError, ValueError):
                        _lot_f = None
                    if _lot_f is not None:
                        _ex = _g - _lot_f
                    if _api.get("period_end"):
                        _y = dict(_y, through=_api.get("period_end"))
            _label = "%d" % _y.get("year")
            if not _y.get("full"):
                # nice_date renders "12 November 2026"; the year is already the row's own
                # label, so showing it twice reads "2026 YTD to 12 November 2026".
                _thru = esc(nice_date(_y.get("through"))).replace(
                    esc(str(_y.get("year"))), "").strip()
                # No invented class: `note-inline` had no CSS rule, so the suffix rendered
                # as plain body text. Use the page's own muted-text token inline.
                # A literal hex, not a CSS variable: var(--text-muted) resolved to the
                # inherited ink colour here (measured rgb(76,65,57) on both the <small>
                # and its cell), so the suffix was not muted at all. #5E6B64 is --mute.
                _label = "%d <small style=\"color:#5E6B64\">YTD to %s</small>" % (
                    _y.get("year"), _thru)
            _pct = ("%.1f%%" % (100.0 * _gp / _g)) if (_g and _gp is not None) else "\u2014"
            # data-label on every figure cell: below 959px the tables collapse to
            # labelled blocks (see store-calendar.css). Without the label a bare
            # "$187,429" in a phone-width block names no column.
            _yr_rows.append(
                "<tr data-period><td class=\"p-lbl\">%s</td>"
                "<td class=\"num\" data-label=\"Sales\">%s</td>"
                "<td class=\"num\" data-label=\"Lottery\">%s</td>"
                "<td class=\"num\" data-label=\"Net of lottery\">%s</td>"
                "<td class=\"num\" data-label=\"Gross profit\">%s</td>"
                "<td class=\"num\" data-label=\"GP %%\">%s</td>"
                "<td class=\"num\" data-label=\"Trading days\">%s</td></tr>" % (
                    _label,
                    money(_g), money(_lot), money(_ex), money(_gp), _pct,
                    num(_y.get("days") or 0)))
        _src_note = ("Takings by calendar year. The current part-year uses the reporting "
                     "API's own sales and GP figures (as in Periods above), with net of "
                     "lottery derived as sales minus the lottery column so the row's own "
                     "cells subtract correctly; complete years are from the sales ledger, "
                     "which also supplies the lottery split." if _SRC_MIXED else
                     "Takings by calendar year, from the sales ledger")
        # Assembled with .replace, not %: the header text contains a literal "GP %",
        # and % formatting parsed the following "<" as a format spec and raised
        # ValueError, which the page-level handler turned into a 404 for every store.
        YEARS_SECTION = "" if not _yr_rows else ("<h2>Full year</h2>"
                         "<div class=\"tw\"><table data-adaptive>"
                         "<caption>__NOTE__</caption>"
                         "<thead><tr><th scope=\"col\">Year</th>"
                         "<th scope=\"col\" class=\"num\">Sales</th>"
                         "<th scope=\"col\" class=\"num\">Lottery</th>"
                         "<th scope=\"col\" class=\"num\">Net of lottery</th>"
                         "<th scope=\"col\" class=\"num\">Gross profit</th>"
                         "<th scope=\"col\" class=\"num\">GP %</th>"
                         "<th scope=\"col\" class=\"num\">Trading days</th></tr></thead>"
                         "<tbody>__ROWS__</tbody></table></div>").replace(
                             "__ROWS__", "".join(_yr_rows)).replace(
                             "__NOTE__", _src_note)
    else:
        YEARS_SECTION = ""

    body = fill(read("store.html"), name=esc(rec.get("name")), city=esc(rec.get("city")),
                biz=esc(rec.get("biz")), identity=identity,
                LEDE_TEXT=lede_text,
                DEPT_LINES_SHOWN=(num(dept_shown) if dept_shown else "largest"),
                lat=esc(rec.get("lat")), lon=esc(rec.get("lon")),
                anchor=esc(nice_date(rec.get("anchor_date"))), period_rows=prows,
                STORE_COUNT=num(facts().get("mapped") or 0),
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
                dept_rows=drows + rest_row, search_action=f"{PREFIX}/search",
                # The filter payload is exactly the rows above, in the same order. `keywords`
                # carries the canonical family so a reader can type "tobacco" and reach a
                # line the operator itself named "GROTX". Presentation only: no figure on
                # this page is derived from it.
                dept_json=json.dumps(_dept_filter_rows(top)).replace("</", "<\\/"),
                ms_v=dept_filter_asset_v(),
                calendar_json=json.dumps(_cal).replace("</", "<\\/"),
                # The calendar head's month figures for the month the grid opens on. The
                # browser fetches /store-month for any month it pages to, so this only
                # saves the first round trip; it is inserted here, after _cal is known,
                # because the opening month is chosen from the days that carry money.
                month_json=json.dumps(_month_head).replace("</", "<\\/"),
                # The daily list is now reached by selecting a month in the digest, so the
                # old standalone "More" toggle for it is gone. Empty keeps the template slot
                # valid without shipping a control that expands nothing.
                CAL_MORE="",
                YEARS_SECTION=YEARS_SECTION,
                store_key=json.dumps({"cc": _parts[0], "sid": _parts[-1]}),
                cal_v=calendar_asset_v(),
                asset_v=shellpage_v2._v(HERE),
                address_line=esc(address_line),
                contact_line=esc(contact_line),
                ENTITY_BLOCK=entity_block(rec.get("key")),
                **{"DEPT_LINES_ANCHORED": num(_dl.get("anchored_lines") or 0),
                   "DEPT_LINES_STORES": num(_dl.get("anchored_stores") or 0),
                   "DEPT_LINES_ANCHOR": esc(_dl.get("anchor") or "")})
    # Title is passed RAW: page() runs esc() over it exactly once, both into <title> and
    # into the og:/twitter tags. Pre-escaping here ("T&J" -> "T&amp;J") was escaped a
    # second time, so the head shipped "T&amp;amp;J".
    return page("store.html", title=f"Atlas — {rec.get('name') or _k}",
                description="One counter record.",
                active="", body=body, state="live", anchor=rec.get("anchor_date") or "", handler=self)


def store_day(self, rest):
    """JSON for one store-day. /store-day/<cc>/<sid>/<YYYY-MM-DD>

    Status is the outcome, not decoration: a malformed key or period is 400, an unknown
    store or a date the ledger does not hold is 404, and only a served day is 200. Every
    error used to return 200 (_json's default), so a client or monitor could not tell a
    missing counter from a healthy one.
    """
    parts = [p for p in rest.split("/") if p]
    if len(parts) != 3:
        return self._json({"error": "expected cc/sid/date"}, 400)
    cc, sid, date = parts
    if not re.fullmatch(r"\d{3,8}", cc) or not re.fullmatch(r"\d{1,6}", sid):
        return self._json({"error": "bad store key"}, 400)
    if not re.fullmatch(r"\d{4}-\d{2}-\d{2}", date):
        return self._json({"error": "bad date"}, 400)
    # Shape-valid but not a real date (2026-02-31) is still a malformed period, not a
    # missing store: date.fromisoformat rejects it, and letting it reach the query would
    # report 404 "no data" for a request that never named a convertible day.
    try:
        dt.date.fromisoformat(date)
    except ValueError:
        return self._json({"error": "bad date"}, 400)
    d = daily_detail(cc, sid, date)
    if d is None:
        return self._json({"error": "no data for that day"}, 404)
    return self._json(d)


def store_month(self, rest):
    """JSON for one store-month. /store-month/<cc>/<sid>/<YYYY-MM>

    The calendar head's month figures, fetched when the reader pages to a month other
    than the one the page was rendered with. Same status discipline as store_day: a
    malformed key or month is 400, an unreadable ledger is 503 (it is an outage, not a
    fact about the store), and a month with no rows is 200 carrying measured: false -
    an empty month is a real answer, distinct from a failure to read one.
    """
    parts = [p for p in rest.split("/") if p]
    if len(parts) != 3:
        return self._json({"error": "expected cc/sid/YYYY-MM"}, 400)
    cc, sid, month = parts
    if not re.fullmatch(r"\d{3,8}", cc) or not re.fullmatch(r"\d{1,6}", sid):
        return self._json({"error": "bad store key"}, 400)
    if not re.fullmatch(r"\d{4}-\d{2}", month):
        return self._json({"error": "bad month"}, 400)
    try:
        dt.date.fromisoformat(month + "-01")
    except ValueError:
        return self._json({"error": "bad month"}, 400)
    data = month_summary(cc, sid, month)
    if data.get("unavailable"):
        return self._json(data, 503)
    data["measured"] = bool(data.get("sales_days") or data.get("fuel_days"))
    return self._json(data)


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

# Stores the owner has excluded from collection (/opt/txstore/excluded-stores.txt, cc_sid per
# line). The collector and stores.json honour this list; the map query did not, so /map drew
# pins and links for 13 stores whose /store/<cc>_<sid>/ pages are never generated - 404s
# behind normal site chrome (measured 2026-11-28). Excluded stores have no page, so every
# surface that links to a store must apply the same list. Read once at import; a missing file
# yields an empty set, which is the old behaviour rather than a crash.
_EXCLUDED_STORES_PATH = "/opt/txstore/excluded-stores.txt"


def _load_excluded_keys() -> frozenset:
    try:
        with open(_EXCLUDED_STORES_PATH, encoding="utf-8") as fh:
            keys = {ln.strip().replace("_", ":", 1) for ln in fh if ln.strip() and not ln.startswith("#")}
        log(f"map: {len(keys)} excluded store(s) will not be drawn")
        return frozenset(keys)
    except OSError:
        log("map: exclusion list unavailable; drawing every store")
        return frozenset()


_EXCLUDED_MAP_KEYS = _load_excluded_keys()


def _excluded_sql() -> str:
    """SQL fragment excluding the owner-excluded stores, or '' when there are none.

    store_key is inlined rather than bound: MAP_SQL is passed to psql as a single argv with
    no parameter channel. The values come from a root-owned local file, not user input, and
    are quoted defensively anyway.
    """
    if not _EXCLUDED_MAP_KEYS:
        return ""
    keys = sorted(_EXCLUDED_MAP_KEYS)
    literals = ", ".join("'" + k.replace("'", "''") + "'" for k in keys)
    return " and store_key not in (" + literals + ")"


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
    + _excluded_sql()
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
    # the same netted YTD /stores ranks on (_ex_lottery_or_zero: v[10], no gross fallback;
    # the inclusive v[8]) so the map and the table can never quote different money for
    # the same counter. A store absent from the register join keeps rev 0, which reads
    # as "no reading" rather than as zero revenue.
    try:
        _rev_by_key = {r.get("key"): _ex_lottery_or_zero(r) for r in facts().get("stores", [])}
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
                # C1 (fleet 2026-11-19): the token hashed only map-init.js and
                # atlas-map-filters.js, while map.html loads FOUR scripts under it --
                # atlas-map.js (1.17 MB) and map-viewctl.js rode an unchanged ?v= across
                # edits, under /assets/ max-age=86400 immutable, so a fix to either never
                # reached a returning browser. All four are hashed here. Deliberately NOT
                # added to shellpage_v2._v(): that basket feeds every page's CSS ?v=, so a
                # map-script edit would rotate the shell hash site-wide for no reason.
                MAP_ASSET_V=_map_asset_v())
    return page("map.html", title="Atlas — map",
                description="Where the estate actually sits.",
                active="/map", body=body, state=register_state(),
                anchor=GEO_LAST_VERIFIED, handler=self)


def about_page(self):
    _dl = dept_lines()
    # The register total is supplied so the page can distinguish it from the
    # department-reporting count. They legitimately differ (2,528 vs 2,529 on
    # 2026-11-16): one is every counter in the register, the other is every counter
    # with any department row in any period. Printing both numbers without saying which
    # is which is what made /about look like it contradicted the rest of the site.
    try:
        _mapped = num(facts().get("mapped") or 0)
    except Exception:
        _mapped = "\u2014"
    # 2026-11-21: /about hard-coded "253 counties" for the land register while /parcels
    # computed 21 from the very same read and printed "21 counties". Two county counts on
    # one site, and the hard-coded one was wrong. Derive it the way parcels_page does
    # (len of counties carrying a non-zero parcel count) so the two pages cannot disagree.
    try:
        _geo = geo_stats()
        _geo_n = num(len([c for c in (_geo.get("counties") or []) if c.get("n")]))
    except Exception:
        _geo_n = "\u2014"
    body = fill(read("about.html"),
                **{"DEPT_LINES_ALL": num(_dl.get("all_lines") or 0),
                   "DEPT_LINES_ALL_STORES": num(_dl.get("all_stores") or 0),
                   "MAPPED": _mapped,
                   "GEO_COUNTIES": _geo_n,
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



# /export was the slowest route on the site: MEASURED 2026-11-16 at 354 ms median TTFB
# against 45-131 ms for every other route, while its own content is fixed between
# rebuilds. exports() re-reads dept_fleet.json, sku.json and the 40 MB
# dashboard.json four times per request (once per export, once more for the caveat
# notes), then CSV-reparses every body just to count rows.
#
# Cached here: the parsed, already-escaped export items and the fuel-coverage string.
# Both are user-independent. The shell around them is NOT cached - page() embeds the
# signed-in ACCOUNT_SLOT and the canonical URL, so caching a whole page would either
# leak one user's account slot to the next visitor or pin a stale slot for everyone.
# Clearing /internal/warm (called by the 06:00 rebuild job) also drops this, so a rebuild
# that lands new artifacts is visible on the next request rather than a TTL later.
_export_cache: dict = {"at": 0.0, "items": None, "fuel": ""}
_EXPORT_TTL = float(os.environ.get("ATLAS_EXPORT_TTL", "300"))


def export_index_page(self):
    now = time.time()
    with _lock:
        hit = _export_cache["items"]
        fresh = hit is not None and now - _export_cache["at"] < _EXPORT_TTL
        items, fuel = _export_cache["items"], _export_cache["fuel"]
    if not fresh:
        try:
            mod = _export_module()
            items = "".join(mod.export_page(esc))
            fuel = fuel_coverage()
        except Exception as e:
            log(f"export index failed: {e!r}")
            return not_found_page()
        with _lock:
            _export_cache.update(at=time.time(), items=items, fuel=fuel)
    body = fill(read("export.html"), export_items=items, FUEL_COVERAGE=fuel)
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
        # Counted so _fail() never prepends a second status line to a started response.
        self._headers_sent = getattr(self, "_headers_sent", 0) + 1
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
                         # Google Maps JS API hosts were removed 2026-12-01 with Street View.
                         # Nothing on the site loads them now: the basemap is self-hosted
                         # PMTiles and every map affordance is a plain outbound deep link
                         # (an <a href> is not governed by these directives). Workers only -
                         # script-src, connect-src and every other directive are unchanged.
                         "default-src 'none'; "
                         "script-src 'self'; "
                         "style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; font-src 'self' https://fonts.gstatic.com; "
                         "img-src 'self' data:; "
                         "connect-src 'self'; "
                         "worker-src 'self' blob:; "
                         # manifest-src: WebKit refuses the manifest under default-src
                         # 'none' and logs a CSP error on every page; Chromium and
                         # Firefox fetch it either way. Measured on WebKit 26.0.
                         "manifest-src 'self'; "
                         "form-action 'self'; frame-ancestors 'none'; base-uri 'none'")
        self.end_headers()

    def _html(self, doc: str, code: int = 200) -> None:
        # PERF (2026-11-16, audit HIGH 6): every HTML route shipped raw. MEASURED
        # /homes = 22,478 B with AND without Accept-Encoding: gzip and no
        # Content-Encoding -- while CSS on the same server already gzipped
        # (shell-v2.css 80,856 -> 24,071). Same rule as static(): only text/html,
        # only bodies over 1 KB, only when the client asked for gzip, and always
        # Vary: Accept-Encoding so no shared cache hands gzip to a client that
        # cannot decode it. Any failure falls through to the identity path.
        #
        # _json() is deliberately untouched: it serves /store-day and /suggest, which
        # are fetched from script (XHR), gain little from gzip at their size, and
        # whose error codes are already the fragile part of that surface.
        raw = doc.encode()
        if len(raw) >= 1024 and "gzip" in (self.headers.get("Accept-Encoding") or "").lower():
            try:
                packed = gzip.compress(raw, compresslevel=6)
                if len(packed) < len(raw):
                    self._headers(code, "text/html; charset=utf-8", len(packed),
                                  extra=(("Content-Encoding", "gzip"),
                                         ("Vary", "Accept-Encoding")))
                    self.wfile.write(packed)
                    return
            except Exception:
                pass  # fall through to identity; never break a working page
        self._headers(code, "text/html; charset=utf-8", len(raw),
                      extra=(("Vary", "Accept-Encoding"),))
        self.wfile.write(raw)

    def _json(self, payload: dict, code: int = 200) -> None:
        raw = json.dumps(payload).encode()
        self._headers(code, "application/json", len(raw))
        self.wfile.write(raw)

    def _redirect(self, location: str, code: int = 303) -> None:
        self._headers_sent = getattr(self, "_headers_sent", 0) + 1
        self.send_response(code)
        self.send_header("Location", location)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def log_message(self, format, *args):
        log(f'{self.address_string()} {format % args}')

    def do_GET(self, head: bool = False):
        # HIGH 4 (audit 2026-11-16): this method had no enclosing handler. Any exception
        # raised by a route escaped to http.server, which catches only TimeoutError and
        # closes the socket: the caller saw a dropped connection, not a 500, and no log
        # line named the request. One guard here covers every GET/HEAD route.
        try:
            return self._get(head=head)
        except Exception as exc:
            return self._fail(exc, "GET")

    def do_HEAD(self):
        # head=True already suppresses bodies via _get's `if head: return` paths.
        self._head_only = True
        try:
            return self.do_GET(head=True)
        finally:
            self._head_only = False

    def _fail(self, exc: Exception, method: str):
        """Log the full traceback and answer with 500, if the response is still startable.

        A route can raise after it has begun writing (large streaming bodies), in which
        case headers are already on the wire and a second status line would corrupt the
        response. Only when nothing has been written does the handler send a 500 body.
        """
        path = getattr(self, "path", "?")
        log("UNHANDLED %s %s -> 500: %s: %s\n%s" % (
            method, path, type(exc).__name__, exc, traceback.format_exc()))
        # send_response() only buffers the status line; the socket write happens at
        # end_headers(). Treat either as committed.
        wrote = (getattr(self, "_headers_buffer", None) not in (None, [])
                 or bool(getattr(self, "_headers_sent", 0)))
        if wrote:
            # Nothing can be fixed here; make the truncated response unambiguously broken
            # to the client rather than a valid document cut short.
            try:
                self.close_connection = True
            except Exception:
                pass
            return
        try:
            self.send_response(500)
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            body = b"Internal Server Error\n"
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.send_header("Connection", "close")
            self.end_headers()
            self.close_connection = True
            if not getattr(self, "_head_only", False):
                self.wfile.write(body)
        except Exception as exc2:
            log("500 response for %s %s could not be sent: %r" % (method, path, exc2))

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

    def _get(self, head: bool = False):
        parsed = urllib.parse.urlparse(self.path)
        doc, code = None, 200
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
                # EXISTENCE CHECK (2026-11-16, audit). _GLYPH_SUBSET_RANGES listed
                # 256-511 as subset-served, but glyphs-subset/ was only ever built with
                # 0-255.pbf per font. Every 256-511 request was therefore redirected to a
                # file that does not exist and returned 404, while the FULL tree has all
                # 64 ranges - so the "fall back instead of 404-ing into tofu" promise
                # above was defeated for exactly the range it named. Verified live:
                # glyphs/<font>/256-511.pbf exists (127,726 B) but answered 404.
                # Divert only when the subset file is really there; otherwise serve the
                # full tree. Costs one stat on a path that is already disk-bound.
                if os.path.exists(os.path.join(STATIC, "map/glyphs-subset", bare)):
                    return self.static("map/glyphs-subset/" + bare)
            return self.static(rel)
        if path.startswith("/assets/"):
            return self.static(path[len("/assets/"):])
        if path == "/api/suggest":
            # Proxied, not served directly: the suggestion index lives in the
            # txstore process on :8091, which is loopback-only. Cached for 5s so a
            # person typing "chevron" issues one upstream call, not six -- but short
            # enough that new counters appear quickly after a rebuild.
            qs = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query)
            q = (qs.get("q") or [""])[0]
            # The page size is forwarded: the client asks for a specific number and the
            # proxy must not silently narrow it, or a suggestion list is truncated by a
            # layer the caller cannot see.
            lim = (qs.get("limit") or ["8"])[0]
            try:
                lim_n = max(1, min(20, int(lim)))
            except Exception:
                lim_n = 8
            if len(q.strip()) < 2:
                return self._json({"query": q, "suggestions": []})
            try:
                data = upstream_json(
                    "/api/suggest?q=" + urllib.parse.quote(q) + "&limit=" + str(lim_n),
                    ttl=5.0)
            except Exception:
                data = {"query": q, "suggestions": []}
            return self._json(data)
        if path == "/api/sg-index":
            # Register snapshot for the in-page MiniSearch cache. One row per DISTINCT
            # value per kind, so the client can label a hit "City" or "County" instead of
            # guessing. Deliberately excludes department text: the FTS vocab carries
            # "household"/"householdbeauty", and suggesting a product category to
            # someone typing a city is wrong.
            #
            # Long-lived cache: the payload only changes on a register rebuild, and the
            # URL carries no hash, so a short TTL would mean re-downloading a few hundred
            # KB on every navigation. /internal/warm already flushes it after a rebuild.
            try:
                data = upstream_json("/api/sg-index", ttl=3600.0)
            except Exception:
                return self._json({"rows": []})
            # _json() only takes dicts, so an upstream list is wrapped rather than
            # returned bare; the client reads .rows either way.
            return self._json(data if isinstance(data, dict) else {"rows": data})
        if path == "/internal/warm":
            # Called by the 06:00 overview job after the register is rebuilt. Loopback only:
            # dropping the cache is cheap but it should never be reachable from the internet.
            if self.client_address[0] not in ("127.0.0.1", "::1"):
                return self.not_found()
            with _lock:
                _cache.clear()
                # HIGH 7: the export index is derived from the same rebuild inputs
                # (dashboard.json, sku.json, dept_fleet.json), so a rebuild must drop
                # it too - otherwise /export keeps advertising the previous build's
                # row counts and byte sizes for up to ATLAS_EXPORT_TTL.
                _export_cache.update(at=0.0, items=None, fuel="")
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
                                    (q.get("city") or [""])[0].strip(),
                                    (q.get("county") or [""])[0].strip())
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
        elif path.startswith("/store-month/"):
            # Same reason as /store-day: not under /api/*, which the auth service owns.
            return store_month(self, path[len("/store-month/"):])
        elif path == "/method":
            doc, code = method_page(self)
        elif path == "/coverage":
            doc, code = coverage_page(self)
        elif path == "/rankings":
            # /rankings had no view of its own: it aliased the cities page, so the nav
            # item and the footer label promised content that did not exist. Send it to
            # the register browser, which is what the word means on this site; a 308
            # keeps crawlers from indexing two URLs for one page.
            self._headers_sent = getattr(self, "_headers_sent", 0) + 1
            self.send_response(308)
            self.send_header("Location", PREFIX + "/stores")
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        elif path == "/cities":
            doc, code = cities_page(self)
        elif path == "/departments":
            doc, code = departments_page(self)
        # /items and /sku RETIRED 2026-11-19 (owner decision): the Items page is gone.
        # Both URLs now fall through to the site 404 (the /sku 301 to /items went with it).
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
            self._headers_sent = getattr(self, "_headers_sent", 0) + 1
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
        try:
            return self._post()
        except Exception as exc:
            return self._fail(exc, "POST")

    def _unsupported(self, verb: str):
        # BaseHTTPRequestHandler answers PUT/PATCH/DELETE with 501 but does NOT read the
        # request body. Those bytes stay in the socket, so the response is written while the
        # client is still sending and the connection resets before the status arrives - the
        # same "no answer" the malformed Content-Length produced. Discard a bounded body
        # first so the client gets the 501 it is owed rather than a reset.
        try:
            length = int(self.headers.get("Content-Length") or 0)
        except (TypeError, ValueError):
            length = 0
        if 0 < length <= 65536:
            self.rfile.read(length)
        return self._json({"error": "method not supported"}, 501)

    def do_PUT(self):
        return self._unsupported("PUT")

    def do_PATCH(self):
        return self._unsupported("PATCH")

    def do_DELETE(self):
        return self._unsupported("DELETE")

    def _post(self):
        parsed = urllib.parse.urlparse(self.path)
        target = parsed.path.rstrip("/")
        if PREFIX and target.startswith(PREFIX):
            target = target[len(PREFIX):] or "/"
        if target != "/contact":
            return self.not_found()
        # int() on a non-numeric header raises ValueError, and http.server only catches
        # TimeoutError around do_POST - so the exception escaped and the socket closed with
        # NO status line (confirmed: Content-Length: abc returned zero bytes). A proxy or
        # client reads that as a dead connection and retries, which turns one malformed
        # request into a retry storm against this single process. Answer 400 explicitly.
        try:
            length = int(self.headers.get("Content-Length") or 0)
        except (TypeError, ValueError):
            return self._json({"error": "bad Content-Length"}, 400)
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
                self._headers_sent = getattr(self, "_headers_sent", 0) + 1
                self.send_response(416)
                self.send_header("Content-Range", "bytes */%d" % size)
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            partial = True

        length = end - start + 1
        self._headers_sent = getattr(self, "_headers_sent", 0) + 1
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
                       "city_aliases": f.get("city_aliases"),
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
    threading.Thread(target=_geo_warmer, daemon=True).start()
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
