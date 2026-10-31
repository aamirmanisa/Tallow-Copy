"""Fills templates/dashboard.html — the homepage MAIN — from the live register.

Every number here is read from the register at request time. Nothing is
hardcoded: the design is frozen, the data is not.

build() returns the placeholder dict for dashboard.html plus the two payload
keys the shell's JSON block needs (FEED_JSON, CHART_SERIES).
"""
from __future__ import annotations

import json
import time

# Period totals, oldest -> newest, for the revenue chart.
CHART_ORDER = (("today", "live"), ("yesterday", "yesterday"), ("last_week", "last_week"),
               ("last_month", "last_month"), ("ytd", "ytd"))


def _spark(points, colour):
    """Inline sparkline svg, identical geometry to the locked design."""
    if not points:
        points = [0, 0, 0, 0, 0, 0, 0, 0]
    lo, hi = min(points), max(points)
    span = (hi - lo) or 1
    xs = 86 / max(len(points) - 1, 1)
    pts = " ".join(f"{round(i * xs, 1)},{round(31 - ((v - lo) / span) * 28, 1)}"
                   for i, v in enumerate(points))
    return (f'<svg class="spark" width="86" height="34" viewBox="0 0 86 34" fill="none" aria-hidden="true">'
            f'<polyline points="{pts}" stroke="{colour}" stroke-width="2.2" '
            f'stroke-linecap="round" stroke-linejoin="round"/></svg>')


def _bar(name, pct, idx):
    # CSP: style-src 'self' with no 'unsafe-inline' drops an inline style attribute,
    # so the fill width ships as data-w (set by locked.js) and the gradient as a class.
    w = max(2, min(100, int(round(pct))))
    return (f'<div class="bar-row"><span class="name">{name}</span>'
            f'<div class="bar-track"><div class="bar-fill ufill-{(idx % 5)}" data-w="{w}"></div></div>'
            f'<span class="val">{pct:.0f}%</span></div>')


def _city_aggregate(stores):
    """One city, one row. Returns [(city, ytd_sales, counters)] by sales desc."""
    cities = {}
    for s in stores:
        v = s.get("v") or []
        city = " ".join((s.get("city") or "").split()).title()
        # NOTE: do NOT filter on s["closed"]. Closing today is a trading-hour state,
        # not a missing reading — excluding it drops counters and billions in YTD.
        if not city or len(v) < 9:
            continue
        a = cities.setdefault(city, [0.0, 0])
        a[0] += float(v[8] or 0)
        a[1] += 1
    return sorted(((c, x[0], x[1]) for c, x in cities.items()), key=lambda r: -r[1])


def _family_rows(rows):
    """Department families, Lottery excluded, largest first."""
    fam = [r for r in (rows or []) if r.get("family") != "Lottery"]
    return sorted(fam, key=lambda r: -float(r.get("sales") or 0))[:5]


def glance(ctx: dict) -> dict:
    """The figures an inner page may quote, computed exactly as the homepage does.

    MAPPED / CITIES / OPEN come from the register payload, never a literal: a
    template that hardcodes 2,481 lies the moment the estate changes.
    """
    stores = ctx.get("stores") or []
    # An explicitly zero mapped is a real gap, not an invitation to infer from len().
    raw = ctx.get("mapped_raw")
    mapped = int(raw if raw is not None else (ctx.get("mapped") or 0))
    return {
        "MAPPED": f'{mapped:,}',
        "CITIES": f'{len(_city_aggregate(stores)):,}',
        "OPEN": f'{sum(1 for s in stores if not s.get("closed")):,}',
    }


def build(ctx: dict) -> dict:
    """ctx: stores, totals, anchor, prefix, period, dept_rows (optional)."""
    stores = ctx.get("stores") or []
    totals = ctx.get("totals") or {}
    period = ctx.get("period", "month")
    anchor = ctx.get("anchor") or ""

    ytd = totals.get("ytd") or {}
    m30 = totals.get("last_month") or {}
    ch = totals.get({"today": "live", "week": "last_week", "month": "last_month",
                     "ytd": "ytd"}.get(period, "last_month")) or {}

    city_rows = _city_aggregate(stores)
    ytd_total = float(ytd.get("sales") or 0) or 1
    median_city = 0
    if city_rows:
        vals = sorted(r[1] for r in city_rows)
        median_city = vals[len(vals) // 2]

    top5 = city_rows[:4]
    city_list = "".join(
        f'<div><i class="ucity-{ci}"></i> {c2} <b>{p:.0f}%</b></div>'
        for ci, (c2, v2, n2) in enumerate(top5)
        for p in [100.0 * v2 / ytd_total])

    circ = 2 * 3.141592653589793 * 52
    arcs, off = [], 0.0
    for (c2, v2, n2), col in zip(top5, ["#D9F45C", "#E9A88F", "#7FA894", "rgba(246,240,230,.35)"]):
        share = 100.0 * v2 / ytd_total
        seg = circ * share / 100.0
        arcs.append(f'<circle class="arc" cx="66" cy="66" r="52" fill="none" stroke="{col}" '
                    f'stroke-width="15" stroke-linecap="round" stroke-dasharray="{seg:.1f} {circ - seg:.1f}" '
                    f'stroke-dashoffset="{-off:.1f}" transform="rotate(-90 66 66)"/>')
        off += seg

    chart_series = [{"label": label, "value": float((totals.get(key) or {}).get("sales") or 0)}
                    for label, key in CHART_ORDER]

    fam = _family_rows(ctx.get("dept_rows"))
    dept_bars = "".join(_bar(r["family"], float(r.get("share_pct") or 0), i)
                        for i, r in enumerate(fam))
    dept_cards = "".join(
        f'<article class="prod reveal"><div class="prod-art">'
        f'<div class="shape ushape-{i % 5}"></div>'
        f'<div class="big">{i + 1:02d}</div></div>'
        f'<div class="prod-body"><h3>{r["family"]}</h3>'
        f'<div class="cat">{int(r.get("stores") or 0):,} counters</div>'
        f'<div class="prod-foot"><div class="price">${float(r.get("sales") or 0) / 1e6:,.1f}M</div>'
        f'<div class="sold">{float(r.get("share_pct") or 0):.1f}%<br><b>YTD</b></div></div></div></article>'
        for i, r in enumerate(fam))

    biz = {}
    for s in stores:
        b = (s.get("biz") or "Unclassified").strip() or "Unclassified"
        biz[b] = biz.get(b, 0) + 1
    biz_top = sorted(biz.items(), key=lambda kv: -kv[1])[:5]
    n_stores = len(stores) or 1
    biz_bars = "".join(_bar(k, 100.0 * v / n_stores, i) for i, (k, v) in enumerate(biz_top))

    ranked = [(s, float((s.get("v") or [])[8] or 0)) for s in stores if len(s.get("v") or []) >= 9]
    ranked.sort(key=lambda t: -t[1])
    top_val = ranked[0][1] if ranked else 1
    rows = []
    for i, (s, val) in enumerate(ranked[:6]):
        w = int(100 * val / top_val) if top_val else 0
        cls = "store-row top" if i == 0 else "store-row"
        rows.append(
            f'<div class="{cls}"><div class="rank">{i + 1:02d}</div>'
            f'<div class="store-name"><b>{s.get("name") or "—"}</b>'
            f'<span>{s.get("city") or ""} · {s.get("zip") or ""}</span></div>'
            f'<div class="mini-track"><div class="mini-fill ufill-0" data-w="{w}"></div></div>'
            f'<div class="store-val">${val:,.0f}</div>'
            f'<div class="store-delta">YTD</div></div>')
    store_rows = "".join(rows)

    feed = [[(s.get("anchor") or "")[5:], s.get("city") or "", s.get("name") or "",
             f'${float((s.get("v") or [0] * 9)[7] or 0):,.0f}'] for s, _v in ranked[:8]]

    tk = [f'<div class="ticker-item"><i></i> {c} · {n:,} counters · <b>${v / 1e6:,.1f}M</b></div>'
          for c, v, n in city_rows[:4]]
    tk.append(f'<div class="ticker-item"><i></i> Network YTD <b>${ytd_total / 1e9:,.2f}B</b></div>')
    for r in fam[:3]:
        tk.append(f'<div class="ticker-item"><i></i> {r["family"]} '
                  f'<b>${float(r.get("sales") or 0) / 1e6:,.1f}M</b></div>')
    ticker = "".join(tk)

    gp_pct = 100.0 * float(ytd.get("gp") or 0) / ytd_total if ytd_total else 0
    top_dept = fam[0]["family"] if fam else "—"
    top_city = city_rows[0] if city_rows else ("—", 0, 0)
    shares = [100.0 * v / ytd_total for _c, v, _n in city_rows[:5]] or [0]
    sparks = [v for _c, v, _n in reversed(city_rows[:8])]
    mapped_raw = int(ctx.get("mapped_raw") or ctx.get("mapped") or 0)
    n_cities = len(city_rows)
    n_open = sum(1 for s in stores if not s.get("closed"))

    out = dict(ctx)
    out.update(
        YEAR=time.strftime("%Y"),
        ANCHOR=anchor,
        YTD=f'${ytd_total / 1e9:,.2f}B' if ytd_total > 1e9 else f'${ytd_total:,.0f}',
        YTD_RAW=f'{ytd_total / 1e9:.3f}',
        M30_RAW=f'{float(m30.get("sales") or 0) / 1e6:.2f}',
        GP_RAW=f'{float(ytd.get("gp") or 0) / 1e9:.3f}',
        MAPPED_RAW=mapped_raw,
        # Hero / KPI copy. Mapped comes from the register meta; cities and open are
        # counted from the store list (no filtering: closed is a trading state).
        MAPPED=f'{mapped_raw:,}',
        CITIES=f'{n_cities:,}',
        OPEN=f'{n_open:,}',
        READ=f'{int(ytd.get("n") or 0):,}',
        M30_COUNTERS=f'{int(m30.get("n") or 0):,}',
        GP_PCT=f'{gp_pct:.1f}',
        GP_NOTE=f'{int(ytd.get("n") or 0):,} counters · operator-reported',
        MEDIAN=f'${median_city / 1e6:,.2f}M' if median_city else "—",
        TOP_DEPT=top_dept,
        TOP_CITY_PCT=f'{shares[0]:.0f}%',
        CHART_TOTAL=f'${float(ch.get("sales") or 0) / 1e6:,.1f}M',
        PEAK=f'${max(shares):.0f}%' if shares else "—",
        PEAK_DAY=top_city[0],
        SPARK_YTD=_spark(sparks, "#C64B2C"),
        SPARK_M30=_spark(sparks, "#2E5E4E"),
        SPARK_GP=_spark(sparks, "#D9F45C"),
        SPARK_MAP=_spark(sparks, "#D9A441"),
        YTD_RAW_TEXT=f'{ytd_total / 1e9:,.3f}B',
        M30_RAW_TEXT=f'{float(m30.get("sales") or 0) / 1e6:,.2f}M',
        GP_RAW_TEXT=f'{float(ytd.get("gp") or 0) / 1e9:,.3f}B',
        MAPPED_RAW_TEXT=f'{mapped_raw:,}',
        CHART_SERIES=json.dumps(chart_series),
        YTD_DELTA="YTD",
        M30_DELTA="30D",
        DEPT_BARS=dept_bars,
        DEPT_CARDS=dept_cards,
        BIZ_BARS=biz_bars,
        STORE_ROWS=store_rows,
        CITY_ARCS="".join(arcs),
        CITY_LIST=city_list,
        TICKER=ticker,
        FEED_JSON=json.dumps(feed),
        SIGNAL_HEAD=f'{top_city[0]} holds {shares[0]:.0f}% of the estate.',
        SIGNAL_BODY=(f'{int(top_city[2]):,} counters in {top_city[0]} booked ${top_city[1] / 1e6:,.1f}M '
                     f'year to date. The fleet total is ${ytd_total / 1e9:,.2f}B across '
                     f'{len(city_rows):,} cities — read {anchor}.'),
    )
    return out
