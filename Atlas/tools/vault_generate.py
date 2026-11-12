#!/usr/bin/env python3
"""Generate Obsidian notes from the Atlas ledger.

Direction of truth: the ledger is the source, the vault is a view. This script READS
daily_ledger.db and WRITES notes under vault/. It never reads notes back into data, so a
hand-edit to a note can never corrupt a financial figure.

Notes carry `generated_by:` frontmatter. Regeneration only overwrites blocks between the
ATLAS markers, so prose you add outside them survives.
"""
import sqlite3
import sys
from datetime import date, datetime, timezone
from pathlib import Path

VALT = Path("/mnt/Personal/Nixe/Atlas/vault")
DB = "/mnt/Personal/Nixe/Atlas/data/daily_ledger.db"
BEGIN = "<!-- ATLAS:BEGIN -->"
END = "<!-- ATLAS:END -->"


def conn():
    c = sqlite3.connect(f"file:{DB}?mode=ro", uri=True)
    c.row_factory = sqlite3.Row
    return c


def money(v):
    return f"${v:,.2f}" if v is not None else "—"


def merge(path: Path, generated: str, front: dict, title: str):
    """Write a note, preserving any hand-written prose outside the markers."""
    prose = ""
    if path.exists():
        old = path.read_text()
        if BEGIN in old and END in old:
            before = old.split(BEGIN)[0]
            after = old.split(END, 1)[1]
            # strip the frontmatter and H1 from before, keep only user prose
            before = before.split("\n", 1)[1] if before.startswith("---") else before
            if "---" in before:
                before = before.split("---", 1)[1]
            prose = (before + after).strip("\n")

    fm = "---\n" + "\n".join(f"{k}: {v}" for k, v in front.items()) + "\n---\n"
    body = f"{fm}\n# {title}\n\n"
    if prose:
        body += prose + "\n\n"
    body += f"{BEGIN}\n{generated}\n{END}\n"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(body)


def store_note(c, cc, sid):
    rows = c.execute("""
        select date, gross_total, lottery_sales, gross_ex_lottery, gp_ex_lottery, n_departments
          from daily where cc=? and sid=? order by date desc limit 40""",
        (cc, sid)).fetchall()
    if not rows:
        return None

    latest = rows[0]
    ytd = c.execute("""
        select sum(gross_ex_lottery) ex, sum(gross_total) g, sum(lottery_sales) l,
               sum(gp_ex_lottery) gp, count(*) n
          from daily where cc=? and sid=? and date >= ?""",
        (cc, sid, f"{date.today().year}-01-01")).fetchone()

    ym = datetime.now(timezone.utc).strftime("%Y-%m-%d %H:%M UTC")
    lines = [
        f"Generated {ym} from `daily_ledger.db`. Latest day: **{latest['date']}**.",
        "",
        f"- Net of lottery (YTD): {money(ytd['ex'])}",
        f"- Gross (YTD): {money(ytd['g'])}",
        f"- Lottery (YTD): {money(ytd['l'])}",
        f"- GP net of lottery (YTD): {money(ytd['gp'])}",
        f"- Days recorded: {ytd['n']}",
        "",
        "## Recent days",
        "",
        "| Date | Net of lottery | Lottery | Gross | Depts |",
        "|---|---|---|---|---|",
    ]
    for r in rows[:20]:
        lines.append(
            f"| {r['date']} | {money(r['gross_ex_lottery'])} | {money(r['lottery_sales'])} "
            f"| {money(r['gross_total'])} | {r['n_departments']} |")

    merge(
        VALT / "stores" / f"{cc}_{sid}.md",
        "\n".join(lines),
        {"generated_by": "atlas-vault-generator",
         "cc": cc, "sid": sid,
         "updated_at": datetime.now(timezone.utc).isoformat(timespec="seconds")},
        f"Store {cc}_{sid}",
    )
    return {"cc": cc, "sid": sid, "ex": ytd["ex"] or 0, "g": ytd["g"] or 0}


def period_note(c, month: str):
    t = c.execute("""
        select count(distinct cc||'_'||sid) stores, sum(gross_total) g,
               sum(lottery_sales) l, sum(gross_ex_lottery) ex
          from daily where date like ?""", (month + "%",)).fetchone()
    top = c.execute("""
        select cc||'_'||sid k, sum(gross_ex_lottery) ex from daily
         where date like ? group by cc,sid order by ex desc limit 15""", (month + "%",)).fetchall()
    movers = c.execute("""
        select cc||'_'||sid k, sum(lottery_sales) l from daily
         where date like ? group by cc,sid order by l desc limit 10""", (month + "%",)).fetchall()

    lines = [
        f"Generated {datetime.now(timezone.utc).strftime('%Y-%m-%d %H:%M UTC')}.",
        "",
        f"- Stores reporting: {t['stores']}",
        f"- Gross: {money(t['g'])}",
        f"- Lottery: {money(t['l'])}",
        f"- Net of lottery: {money(t['ex'])}",
        "",
        "## Top stores by net of lottery",
        "",
        "| Store | Net of lottery |",
        "|---|---|",
    ]
    for r in top:
        lines.append(f"| [[{r['k']}]] | {money(r['ex'])} |")
    lines += ["", "## Highest lottery exposure", "", "| Store | Lottery |", "|---|---|"]
    for r in movers:
        lines.append(f"| [[{r['k']}]] | {money(r['l'])} |")

    merge(
        VALT / "periods" / f"{month}.md",
        "\n".join(lines),
        {"generated_by": "atlas-vault-generator", "period": month,
         "updated_at": datetime.now(timezone.utc).isoformat(timespec="seconds")},
        f"Period {month}",
    )
    return t


def main():
    c = conn()
    stores = c.execute("select distinct cc, sid from daily order by cc, sid").fetchall()
    print(f"stores: {len(stores)}", flush=True)

    written = 0
    for s in stores:
        if store_note(c, s["cc"], s["sid"]):
            written += 1
        if written % 250 == 0:
            print(f"  {written}...", flush=True)
    print(f"store notes: {written}", flush=True)

    months = [r[0] for r in c.execute(
        "select distinct substr(date,1,7) m from daily order by m")]
    for m in months:
        period_note(c, m)
    print(f"period notes: {len(months)}", flush=True)

    # Index
    lines = [
        f"Generated {datetime.now(timezone.utc).strftime('%Y-%m-%d %H:%M UTC')}.",
        "",
        "## Periods", ""]
    for m in reversed(months):
        lines.append(f"- [[{m}]]")
    lines += ["", "## Notes", "", "Every store has a note under `stores/`.",
              "Add prose to any note outside the ATLAS markers; regeneration preserves it."]
    merge(VALT / "Atlas Generated Index.md", "\n".join(lines),
          {"generated_by": "atlas-vault-generator"}, "Atlas Generated Index")
    print("index written", flush=True)
    c.close()


if __name__ == "__main__":
    main()
