
"""Fills the locked dashboard shell (templates/base.html) from the live register.

Every number here is read from the register at request time. Nothing is hardcoded:
the design is frozen, the data is not.
"""
import json
import os
import time

HERE = os.path.dirname(os.path.abspath(__file__))


def _nice_dept_date(s):
    """ISO -> the page's house date style (22 October 2026). Never print a raw ISO date."""
    if not s:
        return "\u2014"
    try:
        return time.strftime("%d %B %Y", time.strptime(str(s)[:10], "%Y-%m-%d"))
    except (ValueError, TypeError):
        return str(s)


def _load_dept_fleet():
    try:
        with open(os.path.join(HERE, "dept_fleet.json"), encoding="utf-8") as fh:
            return json.load(fh)
    except Exception:
        return {}


def _spark(points, colour):
    """Inline sparkline svg, identical geometry to the locked design."""
    if not points:
        points = [0, 0, 0, 0, 0, 0, 0, 0]
    lo, hi = min(points), max(points)
    span = (hi - lo) or 1
    xs = 86 / max(len(points) - 1, 1)
    pts = " ".join(f"{round(i * xs, 1)},{round(31 - ((v - lo) / span) * 28, 1)}" for i, v in enumerate(points))
    return (f'<svg class="spark" width="86" height="34" viewBox="0 0 86 34" fill="none" aria-hidden="true">'
            f'<polyline points="{pts}" stroke="{colour}" stroke-width="2.2" '
            f'stroke-linecap="round" stroke-linejoin="round"/></svg>')


def _bar(name, pct, idx):
    # CSP: the site sets style-src 'self' with no 'unsafe-inline', so an inline style
    # attribute is dropped by the browser. The gradient is an enumerated token, so it
    # ships as a class in assets/atlas-utils.css instead.
    w = max(2, min(100, int(round(pct))))
    return (f'<div class="bar-row"><span class="name">{name}</span>'
            f'<div class="bar-track"><div class="bar-fill ufill-{(idx % 5)}" data-w="{w}"></div></div>'
            f'<span class="val">{pct:.0f}%</span></div>')


def build(ctx):
    """ctx keys are the {{PLACEHOLDERS}} in templates/base.html."""
    P = ctx.get("prefix", "")
    stores = ctx.get("stores") or []
    totals = ctx.get("totals") or {}
    period = ctx.get("period", "month")

    ytd = totals.get("ytd") or {}
    m30 = totals.get("last_month") or {}
    _KEY = {"today": "live", "week": "last_week", "month": "last_month", "ytd": "ytd"}
    # The label must describe the figure beside it, so it is derived from the same key that
    # selects the figure. Hardcoding "TODAY" here published last_month's $268.7M as today's
    # takings on the default page (caught 2026-11-01).
    _LABEL = {"today": "TODAY", "week": "LAST 7 DAYS", "month": "LAST 30 DAYS",
              "ytd": "YEAR TO DATE"}
    _pk = _KEY.get(period, "last_month")
    ch = totals.get(_pk) or {}

    # ── city aggregation (same rule as the rest of the site: one city, one row) ──
    cities = {}
    for s in stores:
        v = s.get("v") or []
        city = " ".join((s.get("city") or "").split()).title()
        # NOTE: do NOT filter on s["closed"]. Closing today is a trading-hour state, not a
        # missing reading — excluding it drops 1,895 counters and $2.13B, which made the
        # hero say 186 cities / Houston 5% instead of the true 585 / 14.5%.
        if not city or len(v) < 9:
            continue
        a = cities.setdefault(city, [0.0, 0])
        a[0] += float(v[8] or 0)
        a[1] += 1
    city_rows = sorted(((c, x[0], x[1]) for c, x in cities.items()), key=lambda r: -r[1])
    ytd_total = float(ytd.get("sales") or 0) or 1
    median_city = 0
    if city_rows:
        vals = sorted(r[1] for r in city_rows)
        median_city = vals[len(vals) // 2]

    top5 = city_rows[:4]
    city_list = "".join(
        f'<div><i class="ucity-{ci}"></i> {c2} <b>{p:.0f}%</b></div>'
        for ci, ((c2, v2, n2)) in enumerate(top5)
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

    # ── chart series: real period totals, oldest → newest ──
    # `label` is the raw payload key and is what the on-page x-axis renders
    # (assets/shell-v2.js reads s.label), so it stays exactly as it was. `display` is
    # the human form for the screen-reader table only -- Bug 3 (2026-11-01): the .vh
    # table was reading out "last_week" and "ytd" verbatim to assistive tech.
    _order = [("today", "live", "today"),
              ("yesterday", "yesterday", "yesterday"),
              ("last_week", "last_week", "last 7 days"),
              ("last_month", "last_month", "last 30 days"),
              ("ytd", "ytd", "year to date")]
    chart_series = []
    for label, key, display in _order:
        t = totals.get(key) or {}
        chart_series.append({"label": label, "display": display,
                             "value": float(t.get("sales") or 0)})

    # ── departments ──
    df = _load_dept_fleet()
    # The department panel carries its own read date and its own coverage. Borrowing the
    # register anchor dated it to a day its figures did not come from (caught 2026-11-01).
    _dept_anchor = df.get("anchor") or ""
    _dept_stores = int(df.get("stores_read") or 0)
    rows = df.get("rows") or []
    exlot = [r for r in rows if r.get("family") != "Lottery"]
    fam = sorted(exlot, key=lambda r: -float(r.get("sales") or 0))[:5]
    # The caption is "lottery excluded", so each bar is that family's share of the whole
    # non-lottery fleet — NOT of the five rows drawn (that would sum the bars to 100% and
    # claim beer is 31% of the network; it is 19.4%). dept_fleet.share_pct is over the full
    # base including lottery, which understated every bar.
    base = sum(float(r.get("sales") or 0) for r in exlot)
    dept_bars = "".join(_bar(r["family"], (100.0 * float(r.get("sales") or 0) / base) if base else 0.0, i)
                        for i, r in enumerate(fam))
    dept_cards = "".join(
        f'<article class="prod reveal"><div class="prod-art">'
        f'<div class="shape ushape-{i % 5}"></div>'
        f'<div class="big">{i + 1:02d}</div></div>'
        f'<div class="prod-body"><h3>{r["family"]}</h3>'
        f'<div class="cat">{int(r.get("stores") or 0):,} counters</div>'
        f'<div class="prod-foot"><div class="price">${float(r.get("sales") or 0) / 1e6:,.1f}M</div>'
        f'<div class="sold">{float(r.get("share_pct") or 0):.1f}%<br><b>YTD</b></div></div></div></article>'
        for i, (r, (g1, g2)) in enumerate(zip(fam, [("#E9A88F", "#C64B2C"), ("#7FA894", "#2E5E4E"),
                                                    ("#EFD28C", "#D9A441"), ("#A99883", "#4C4139"),
                                                    ("#D8C9B4", "#8B7B6A")])))

    # ── business types ──
    biz = {}
    for s in stores:
        b = (s.get("biz") or "Unclassified").strip() or "Unclassified"
        biz[b] = biz.get(b, 0) + 1
    biz_top = sorted(biz.items(), key=lambda kv: -kv[1])[:5]
    n_stores = len(stores) or 1
    biz_bars = "".join(_bar(k, 100.0 * v / n_stores, i)
                       for i, (k, v) in enumerate(biz_top))

    # ── store leaderboard ──
    ranked = []
    for s in stores:
        v = s.get("v") or []
        if len(v) < 9:
            continue
        ranked.append((s, float(v[8] or 0)))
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

    # ── feed (most recent counters with a reading) ──
    # NOTE: v[7] is last-month GROSS PROFIT, not a live sale. The old code stamped it
    # with the anchor date and called the panel "Live POS Feed", which misrepresented
    # the figure twice over. It is now labelled last-month gross profit, ranked by YTD.
    feed = [["LM", s.get("city") or "", s.get("name") or "",
             f'${float((s.get("v") or [0]*9)[7] or 0):,.0f}'] for s, _v in ranked[:8]]

    # ── ticker ──
    tk = [f'<div class="ticker-item"><i></i> {c} · {n:,} counters · <b>${v / 1e6:,.1f}M</b></div>'
          for c, v, n in city_rows[:4]]
    tk.append(f'<div class="ticker-item"><i></i> Network YTD <b>${ytd_total / 1e9:,.2f}B</b></div>')
    for r in fam[:3]:
        tk.append(f'<div class="ticker-item"><i></i> {r["family"]} <b>${float(r["sales"]) / 1e6:,.1f}M</b></div>')
    ticker = "".join(tk)

    gp_pct = 100.0 * float(ytd.get("gp") or 0) / ytd_total if ytd_total else 0
    top_dept = fam[0]["family"] if fam else "—"
    top_city = city_rows[0] if city_rows else ("—", 0, 0)
    shares = [100.0 * v / ytd_total for _c, v, _n in city_rows[:5]] or [0]

    out = dict(ctx)
    out.update(
        YEAR=time.strftime("%Y"),
        YTD=f'${ytd_total / 1e9:,.2f}B' if ytd_total > 1e9 else f'${ytd_total:,.0f}',
        YTD_RAW=f'{ytd_total / 1e9:.3f}',
        M30_RAW=f'{float(m30.get("sales") or 0) / 1e6:.2f}',
        GP_RAW=f'{float(ytd.get("gp") or 0) / 1e9:.3f}',
        MAPPED_RAW=int(ctx.get("mapped_raw") or ctx.get("mapped") or 0),
        READ=f'{int(ytd.get("n") or 0):,}',
        M30_COUNTERS=f'{int(m30.get("n") or 0):,}',
        GP_PCT=f'{gp_pct:.1f}',
        GP_NOTE=f'{int(ytd.get("n") or 0):,} counters · operator-reported',
        MEDIAN=f'${median_city / 1e6:,.2f}M' if median_city else "—",
        TOP_DEPT=top_dept,
        TOP_CITY_PCT=f'{shares[0]:.0f}%',
        CHART_TOTAL=f'${float(ch.get("sales") or 0) / 1e6:,.1f}M',
        # label for the figure above; single source with the key that chose the figure
        CHART_PERIOD=_LABEL.get(period, "LAST 30 DAYS"),
        # share of YEAR-TO-DATE sales held by the top city — not the chart's peak
        PEAK=f'{max(shares):.0f}%' if shares else "—",
        PEAK_DAY=top_city[0],
        SPARK_YTD=_spark([v for _c, v, _n in reversed(city_rows[:8])], "#C64B2C"),
        SPARK_M30=_spark([v for _c, v, _n in reversed(city_rows[:8])], "#2E5E4E"),
        SPARK_GP=_spark([v for _c, v, _n in reversed(city_rows[:8])], "#D9F45C"),
        SPARK_MAP=_spark([v for _c, v, _n in reversed(city_rows[:8])], "#D9A441"),
        YTD_RAW_TEXT=f'{ytd_total / 1e9:,.3f}B',
        M30_RAW_TEXT=f'{float(m30.get("sales") or 0) / 1e6:,.2f}M',
        GP_RAW_TEXT=f'{float(ytd.get("gp") or 0) / 1e9:,.3f}B',
        MAPPED_RAW_TEXT=f'{int(ctx.get("mapped_raw") or ctx.get("mapped") or 0):,}',
        # W3.1/W3.2 (2026-10-31): revChart is role="img" with a label, so assistive tech
        # gets the chart's title and none of the five values it plots. Emit the same series
        # as a visually-hidden table from this identical list, so they cannot disagree.
        # .vh already exists; no new type, colour, size or radius is introduced.
        CHART_TABLE=(
            '<table class="vh"><caption>Period totals plotted in the revenue chart</caption>'
            '<thead><tr><th scope="col">Period</th><th scope="col">Revenue</th></tr></thead>'
            '<tbody>'
            + "".join('<tr><td>%s</td><td class="num">%s</td></tr>'
                      % (p.get("display") or p["label"], "{:,.0f}".format(p["value"]))
                      for p in chart_series)
            + '</tbody></table>'
        ) if chart_series else "",
        CHART_SERIES=json.dumps(chart_series),
        YTD_DELTA="YTD",
        M30_DELTA="30D",
        DEPT_ANCHOR=_nice_dept_date(_dept_anchor),
        DEPT_STORES=f"{_dept_stores:,}",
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
                     f'{len(city_rows):,} cities — read {ctx.get("anchor", "")}.'),
    )
    return out
