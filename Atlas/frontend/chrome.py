"""Locked chrome: one shell, one MAIN per route.

The visual design is LOCKED (Theme v2.6, "Warm Tactile Editorial"). This module
never restyles anything: it fills the placeholders the locked shell already
declares (see templates/shell.html, cut from the locked homepage) and drops the
route's own MAIN into {{BODY}}.

    render_locked(title=..., description=..., active="stores", body=..., f=facts())

The homepage is simply the route whose body is templates/dashboard.html, filled
by dashboard.py. Inner pages pass their own MAIN and leave extra alone, so the
page ships {"feed": [], "chart": []} — inert, valid JSON, no inline JS (CSP
script-src 'self').
"""
from __future__ import annotations

import hashlib
import os
import time

HERE = os.path.dirname(os.path.abspath(__file__))
TPL = os.path.join(HERE, "templates")
STATIC = os.path.join(HERE, "assets")

# Frozen rail, in locked order. Key -> placeholder suffix.
NAV = ("overview", "stores", "cities", "modisoft", "items", "coverage", "about")
ACTIVE = tuple(NAV)

ACT_ON = ' class="active" aria-current="page"'
ACT_OFF = ""

# Assets baked into the shell; the version is a hash over these bytes so a
# changed file is never served from a stale browser cache (max-age=86400).
ASSET_NAMES = ("locked.css", "atlas-utils.css", "locked.js")


def asset_version() -> str:
    """Cache-busting hash over the shell's assets."""
    h = hashlib.sha1()
    for name in ASSET_NAMES:
        try:
            with open(os.path.join(STATIC, name), "rb") as fh:
                h.update(fh.read())
        except OSError:
            h.update(b"-")
    return h.hexdigest()[:10]


def read(name: str) -> str:
    with open(os.path.join(TPL, name), encoding="utf-8") as fh:
        return fh.read()


def fill(template: str, ctx: dict) -> str:
    """Fill {{PLACEHOLDERS}}; BODY last, so inner-page placeholders ({{PREFIX}} in a
    dashboard.html link) still see the values already bound in this context."""
    body = ctx.get("BODY")
    out = template
    for k, v in ctx.items():
        if k != "BODY":
            out = out.replace("{{%s}}" % k, "" if v is None else str(v))
    if body is not None:
        out = out.replace("{{BODY}}", str(body))
    return out


def render_body(name: str, *, built: dict, f: dict | None, prefix: str) -> str:
    """Fill a MAIN template (dashboard.html, pages/*.html) with the full context.

    The MAIN template may reference chrome placeholders ({{PREFIX}}, {{ANCHOR}}) as
    well as its own numbers, so both are bound before the template is filled.
    """
    ctx = chrome_ctx(f, active="", prefix=prefix)
    ctx.update(built or {})
    return fill(read(name), ctx)


def _nice_date(s) -> str:
    """2026-10-30 -> 30 October 2026. Unparseable input is shown verbatim."""
    raw = "" if s is None else str(s)
    try:
        return time.strftime("%d %B %Y", time.strptime(raw[:10], "%Y-%m-%d")).lstrip("0")
    except Exception:
        return raw


def _has_reading(s: dict) -> bool:
    v = s.get("v") or []
    return len(v) >= 9


def _ticker(f: dict) -> str:
    """The locked ticker: a few city readings, then the network total."""
    stores = (f or {}).get("stores") or []
    totals = (f or {}).get("totals") or {}
    ytd_total = float((totals.get("ytd") or {}).get("sales") or 0)

    cities: dict[str, list] = {}
    for s in stores:
        city = " ".join((s.get("city") or "").split()).title()
        if not city or not _has_reading(s):
            continue
        # Closed is a trading-hour state, not a missing reading: never filter on it.
        a = cities.setdefault(city, [0.0, 0])
        a[0] += float((s.get("v") or [])[8] or 0)
        a[1] += 1
    rows = sorted(((c, x[0], x[1]) for c, x in cities.items()), key=lambda r: -r[1])

    items = [f'<div class="ticker-item"><i></i> {c} · {n:,} counters · <b>${v / 1e6:,.1f}M</b></div>'
             for c, v, n in rows[:4]]
    items.append('<div class="ticker-item"><i></i> Network YTD '
                 f'<b>${ytd_total / 1e9:,.2f}B</b></div>')
    return "".join(items)


def chrome_ctx(f: dict | None, *, active: str, prefix: str, period: str = "month") -> dict:
    """Every placeholder the shell owns. No homepage KPIs, no homepage chart."""
    if active not in ACTIVE:
        active = ""
    ctx = {
        "PREFIX": prefix,
        "BODY": "",
        "ANCHOR": _nice_date((f or {}).get("anchor") or ""),
        "TICKER": _ticker(f or {}),
        "YEAR": time.strftime("%Y"),
        "ASSET_V": asset_version(),
        # Range buttons. Only the homepage reads the query string; inner pages
        # mark the default so the rail looks identical.
        "P_MONTH": "on" if period == "month" else "",
        "P_YTD": "on" if period == "ytd" else "",
        # No page besides the dashboard publishes chart/feed data.
        "FEED_JSON": "[]",
        "CHART_SERIES": "[]",
    }
    for key in NAV:
        ctx["ACT_" + key.upper()] = ACT_ON if key == active else ACT_OFF
    return ctx


def render_locked(*, title: str, description: str, active: str, body: str,
                  f: dict | None, prefix: str, extra: dict | None = None) -> str:
    """Fill templates/shell.html around `body`.

    extra may supply FEED_JSON / CHART_SERIES (the homepage does); anything else
    defaults to an empty list so the JSON block stays valid on inner pages.
    """
    ctx = chrome_ctx(f, active=active, prefix=prefix)
    ctx["title"] = title
    ctx["description"] = description
    ctx["BODY"] = body
    if extra:
        for k, v in extra.items():
            if k in ("BODY", "title", "description"):
                continue
            ctx[k] = v
    return fill(read("shell.html"), ctx)
