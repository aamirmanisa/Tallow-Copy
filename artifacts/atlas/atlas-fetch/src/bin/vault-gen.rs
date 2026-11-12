// vault-gen — generate Obsidian notes from the Atlas ledger.
//
// The ledger is the source; the vault is a view. This binary READS daily_ledger.db and
// WRITES notes under the vault directory. It never reads notes back into data, so a
// hand-edit to a note can never corrupt a financial figure.
//
// Regeneration only replaces the block between the ATLAS markers, so prose written by a
// human outside them survives. That property is the whole reason for the markers: the
// vault is writable, and a generator that overwrote the file would make it read-only in
// practice.
//
// Replaces Atlas/tools/vault_generate.py (2026-11-12) per the owner's rule that all data
// munging is Rust, not Python.

use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const BEGIN: &str = "<!-- ATLAS:BEGIN -->";
const END: &str = "<!-- ATLAS:END -->";

struct Args {
    db: PathBuf,
    vault: PathBuf,
    limit: i64,
}

fn parse_args() -> Args {
    let a: Vec<String> = std::env::args().collect();
    let get = |flag: &str| -> Option<String> {
        a.iter()
            .position(|x| x == flag)
            .and_then(|i| a.get(i + 1))
            .cloned()
            .or_else(|| {
                a.iter()
                    .find_map(|x| x.strip_prefix(&format!("{flag}=")).map(|s| s.to_string()))
            })
    };
    Args {
        db: PathBuf::from(
            get("--db").unwrap_or_else(|| "/opt/atlas/state/daily_ledger.db".to_string()),
        ),
        vault: PathBuf::from(
            get("--vault").unwrap_or_else(|| "/mnt/Personal/Nixe/Atlas/vault".to_string()),
        ),
        limit: get("--days").and_then(|s| s.parse().ok()).unwrap_or(40),
    }
}

fn money(v: Option<f64>) -> String {
    match v {
        Some(x) => format!("${:.2}", x).replace_char_commas(),
        None => "—".to_string(),
    }
}

// Small helper so the money formatter reads once and applies everywhere.
trait Commas {
    fn replace_char_commas(&self) -> String;
}
impl Commas for String {
    fn replace_char_commas(&self) -> String {
        // The string arrives as "$-1,234,567.89" — money() writes the symbol first, then the
        // sign. Peeling '$' first and THEN '-' is what makes a negative format as
        // "$-1,234,567.89" instead of "$-,234,567.89".
        let (sym, rest) = if let Some(s) = self.strip_prefix('$') {
            ("$", s)
        } else {
            ("", self.as_str())
        };
        let (sign, rest) = if let Some(s) = rest.strip_prefix('-') {
            ("-", s)
        } else {
            ("", rest)
        };
        let (int_part, frac) = match rest.split_once('.') {
            Some((i, f)) => (i, Some(f)),
            None => (rest, None),
        };
        let mut out = String::new();
        let chars: Vec<char> = int_part.chars().collect();
        for (i, c) in chars.iter().enumerate() {
            if i > 0 && (chars.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(*c);
        }
        match frac {
            Some(f) => format!("{sym}{sign}{out}.{f}"),
            None => format!("{sym}{sign}{out}"),
        }
    }
}

fn now_utc() -> String {
    // No chrono dependency needed for a timestamp the reader only skims; SQLite gives UTC.
    let con = Connection::open_in_memory().ok();
    con.and_then(|c| {
        c.query_row("select strftime('%Y-%m-%d %H:%M UTC','now')", [], |r| {
            r.get::<_, String>(0)
        })
        .ok()
    })
    .unwrap_or_else(|| "unknown time".to_string())
}

/// Write a note, preserving human prose outside the ATLAS markers.
fn merge(path: &Path, generated: &str, front: &[(&str, String)], title: &str) -> Result<()> {
    let prose = if path.exists() {
        let old = fs::read_to_string(path).unwrap_or_default();
        match (old.find(BEGIN), old.find(END)) {
            (Some(b), Some(e)) if e > b => {
                let before = &old[..b];
                let after = &old[e + END.len()..];
                // Strip the YAML frontmatter and the H1 from the retained prefix: they are
                // regenerated, so keeping them would duplicate both on every run.
                let mut b2 = before;
                if let Some(rest) = b2.strip_prefix("---") {
                    if let Some(close) = rest.find("\n---") {
                        b2 = &rest[close + 4..];
                    }
                }
                let b2 = match b2.find("\n# ") {
                    Some(i) => &b2[i + 1..],
                    None => b2,
                };
                format!("{}\n{}", b2.trim(), after.trim())
                    .trim()
                    .to_string()
            }
            _ => String::new(),
        }
    } else {
        String::new()
    };

    let mut body = String::from("---\n");
    for (k, v) in front {
        body.push_str(&format!("{k}: {v}\n"));
    }
    body.push_str("---\n\n");
    body.push_str(&format!("# {title}\n\n"));
    if !prose.is_empty() {
        body.push_str(&prose);
        body.push_str("\n\n");
    }
    body.push_str(BEGIN);
    body.push('\n');
    body.push_str(generated);
    body.push('\n');
    body.push_str(END);
    body.push('\n');

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("mkdir {}", parent.display()))?;
    }
    fs::write(path, body).with_context(|| format!("write {}", path.display()))?;
    Ok(())
}

fn store_note(con: &Connection, vault: &Path, cc: &str, sid: &str, limit: i64) -> Result<bool> {
    let mut stmt = con.prepare(
        "select date, gross_total, lottery_sales, gross_ex_lottery, gp_ex_lottery, n_departments
           from daily where cc=?1 and sid=?2 order by date desc limit ?3",
    )?;
    let rows: Vec<(String, Option<f64>, Option<f64>, Option<f64>, Option<f64>, Option<i64>)> = stmt
        .query_map(rusqlite::params![cc, sid, limit], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?
        .filter_map(|x| x.ok())
        .collect();
    if rows.is_empty() {
        return Ok(false);
    }

    let (ex, g, l, gp, n) = con
        .query_row(
            "select coalesce(sum(gross_ex_lottery),0), coalesce(sum(gross_total),0),
                    coalesce(sum(lottery_sales),0), coalesce(sum(gp_ex_lottery),0), count(*)
               from daily where cc=?1 and sid=?2 and date >= strftime('%Y','now') || '-01-01'",
            rusqlite::params![cc, sid],
            |r| {
                Ok((
                    r.get::<_, f64>(0)?,
                    r.get::<_, f64>(1)?,
                    r.get::<_, f64>(2)?,
                    r.get::<_, f64>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            },
        )
        .unwrap_or((0.0, 0.0, 0.0, 0.0, 0));

    let stamp = now_utc();
    let mut s = String::new();
    s.push_str(&format!(
        "Generated {stamp} from `daily_ledger.db`. Latest day: **{}**.\n\n",
        rows[0].0
    ));
    s.push_str(&format!("- Net of lottery (YTD): {}\n", money(Some(ex))));
    s.push_str(&format!("- Gross (YTD): {}\n", money(Some(g))));
    s.push_str(&format!("- Lottery (YTD): {}\n", money(Some(l))));
    s.push_str(&format!("- GP net of lottery (YTD): {}\n", money(Some(gp))));
    s.push_str(&format!("- Days recorded: {n}\n\n"));
    s.push_str("## Recent days\n\n");
    s.push_str("| Date | Net of lottery | Lottery | Gross | Depts |\n|---|---|---|---|---|\n");
    for (d, gt, ls, gx, _, nd) in rows.iter().take(20) {
        s.push_str(&format!(
            "| {d} | {} | {} | {} | {} |\n",
            money(*gx),
            money(*ls),
            money(*gt),
            nd.unwrap_or(0)
        ));
    }

    let path = vault.join("stores").join(format!("{cc}_{sid}.md"));
    merge(
        &path,
        &s,
        &[
            ("generated_by", "atlas-vault-generator".to_string()),
            ("cc", cc.to_string()),
            ("sid", sid.to_string()),
        ],
        &format!("Store {cc}_{sid}"),
    )?;
    Ok(true)
}

fn period_note(con: &Connection, vault: &Path, month: &str) -> Result<()> {
    let like = format!("{month}%");
    let (stores, g, l, ex) = con.query_row(
        "select count(distinct cc||'_'||sid), coalesce(sum(gross_total),0),
                coalesce(sum(lottery_sales),0), coalesce(sum(gross_ex_lottery),0)
           from daily where date like ?1",
        rusqlite::params![like],
        |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, f64>(1)?,
                r.get::<_, f64>(2)?,
                r.get::<_, f64>(3)?,
            ))
        },
    )?;

    let mut top = con.prepare(
        "select cc||'_'||sid, coalesce(sum(gross_ex_lottery),0) v from daily
          where date like ?1 group by cc,sid order by v desc limit 15",
    )?;
    let tops: Vec<(String, f64)> = top
        .query_map(rusqlite::params![like], |r| Ok((r.get(0)?, r.get(1)?)))?
        .filter_map(|x| x.ok())
        .collect();

    let mut lot = con.prepare(
        "select cc||'_'||sid, coalesce(sum(lottery_sales),0) v from daily
          where date like ?1 group by cc,sid order by v desc limit 10",
    )?;
    let lots: Vec<(String, f64)> = lot
        .query_map(rusqlite::params![like], |r| Ok((r.get(0)?, r.get(1)?)))?
        .filter_map(|x| x.ok())
        .collect();

    let mut s = String::new();
    s.push_str(&format!("Generated {}.\n\n", now_utc()));
    s.push_str(&format!("- Stores reporting: {stores}\n"));
    s.push_str(&format!("- Gross: {}\n", money(Some(g))));
    s.push_str(&format!("- Lottery: {}\n", money(Some(l))));
    s.push_str(&format!("- Net of lottery: {}\n\n", money(Some(ex))));
    s.push_str("## Top stores by net of lottery\n\n| Store | Net of lottery |\n|---|---|\n");
    for (k, v) in &tops {
        s.push_str(&format!("| [[{k}]] | {} |\n", money(Some(*v))));
    }
    s.push_str("\n## Highest lottery exposure\n\n| Store | Lottery |\n|---|---|\n");
    for (k, v) in &lots {
        s.push_str(&format!("| [[{k}]] | {} |\n", money(Some(*v))));
    }

    merge(
        &vault.join("periods").join(format!("{month}.md")),
        &s,
        &[
            ("generated_by", "atlas-vault-generator".to_string()),
            ("period", month.to_string()),
        ],
        &format!("Period {month}"),
    )
}

fn main() -> Result<()> {
    let args = parse_args();
    let con = Connection::open_with_flags(
        &args.db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .with_context(|| format!("open ledger {}", args.db.display()))?;

    let mut stmt = con.prepare("select distinct cc, sid from daily order by cc, sid")?;
    let stores: Vec<(String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .filter_map(|x| x.ok())
        .collect();
    println!("stores: {}", stores.len());

    let mut written = 0usize;
    for (cc, sid) in &stores {
        if store_note(&con, &args.vault, cc, sid, args.limit).unwrap_or(false) {
            written += 1;
        }
        if written % 250 == 0 && written > 0 {
            println!("  {written}...");
        }
    }
    println!("store notes: {written}");

    let mut mstmt = con.prepare("select distinct substr(date,1,7) m from daily order by m")?;
    let months: Vec<String> = mstmt
        .query_map([], |r| r.get(0))?
        .filter_map(|x| x.ok())
        .collect();
    for m in &months {
        period_note(&con, &args.vault, m)?;
    }
    println!("period notes: {}", months.len());

    let mut idx = String::new();
    idx.push_str(&format!("Generated {}.\n\n## Periods\n\n", now_utc()));
    let mut set = BTreeSet::new();
    for m in &months {
        set.insert(m.clone());
    }
    for m in set.iter().rev() {
        idx.push_str(&format!("- [[{m}]]\n"));
    }
    idx.push_str(
        "\n## Notes\n\nEvery store has a note under `stores/`.\nAdd prose to any note outside \
         the ATLAS markers; regeneration preserves it.\n",
    );
    merge(
        &args.vault.join("Atlas Generated Index.md"),
        &idx,
        &[("generated_by", "atlas-vault-generator".to_string())],
        "Atlas Generated Index",
    )?;
    println!("index written");
    Ok(())
}
