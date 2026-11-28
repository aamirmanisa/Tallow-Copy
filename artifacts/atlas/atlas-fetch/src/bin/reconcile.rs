//! reconcile — compare the two fleet totals the site can show: dashboard YTD vs ledger 2026.
//!
//! This is a REPORT, not a gate. It exists because the dashboard's year-to-date figure and
//! the ledger's 2026 total look like they contradict each other. They do not: they measure
//! different windows. Without something saying so, anyone comparing them "finds" a
//! multi-hundred-million-dollar error that is not there.
//!
//! The three quantities:
//!   api_ytd     dashboard stores[].v[YTD_IDX]. The live API's ytd at the dashboard anchor.
//!               INCLUDES lottery. Covers each store's own year-to-date, up to the anchor.
//!   api_wk2026  sum of the API's own 52-week series restricted to week_start >= 2026-01-01.
//!               Independent endpoint, same tenant - a sanity check on api_ytd.
//!   led_2026    ledger daily.gross_total, 2026-01-01..LAST DAY OF PREVIOUS MONTH. INCLUDES
//!               lottery. The upper bound is computed at run time (closed_window_end); an open
//!               window silently included the current partial month while the label claimed
//!               otherwise, so the figure moved every day and was not comparable to anything.
//!
//! CRITICAL: compare api_ytd against led_2026 using gross_total, NOT gross_ex_lottery.
//! gross_ex_lottery is the view the public page uses and is ~22% smaller because lottery is
//! roughly $594M of the year. Comparing ytd against the ex-lottery column is what produced a
//! 29.6% "gap" that was never a discrepancy.
//!
//! This port mirrors the Python original exactly, including its exit semantics: 0 unless
//! --fail-over is given and the difference exceeds it. A port that tightened that would turn
//! an observing step into a gate, which is the opposite of the intent.
//!
//!   reconcile [--json] [--fail-over PCT] [--dashboard PATH] [--ledger PATH]

use anyhow::{Context, Result};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

const DASH: &str = "/opt/txstore/data/dashboard.json";
// The one live ledger. It used to sit at /opt/atlas/frontend/data/daily_ledger.db, which
// was inside the deployed release directory: every deploy replaced it and the path was
// finally removed on 2026-11-28, so this binary died with "unable to open the database
// file" and reconcile reported failure against a ledger that was present the whole time.
// /opt/atlas/state is outside the release tree and is what app.py, build-dashboard and
// reconcile.py already read. Same constant, same value as backfill-ledger.rs.
const DB: &str = "/opt/atlas/state/daily_ledger.db";
/// Index of ytd inside each store's v[]. v[0..4] live/yesterday/last_week/last_month/ytd,
/// v[5..9] the same slots for the prior year. Same constant builders.rs uses; if one moves
/// and the other does not, the two artifacts describe different years.
const YTD_IDX: usize = 8;
const YEAR_START: &str = "2026-01-01";

/// The ledger window must be CLOSED. Without an upper bound the query sums "everything since
/// 1 Jan", which silently includes the current, partial month — so the printed label
/// "Jan 1 - Oct 31" described a different interval than the SQL measured, and the figure grew
/// every day of November. A reconciliation whose two sides move independently is not a check.
///
/// The upper bound is the last day of the previous month at run time, computed rather than
/// hardcoded so the tool does not need editing on 1 December.
fn closed_window_end() -> String {
    // Current month from the system clock, then step back one day to land on the last day of
    // the prior month. Day 1 minus one day is the previous month's final day, whatever its
    // length, so no month-length table is needed.
    let now = now_utc_date();
    let (y, m, _) = parse_ymd(&now).unwrap_or((2026, 11, 1));
    let (py, pm) = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
    format!("{py:04}-{pm:02}-{}", days_in_month(py, pm))
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn now_utc_date() -> String {
    Connection::open_in_memory()
        .and_then(|c| {
            c.query_row("select strftime('%Y-%m-%d','now')", [], |r| r.get::<_, String>(0))
        })
        .unwrap_or_else(|_| "2026-11-12".to_string())
}

fn parse_ymd(s: &str) -> Option<(i32, u32, u32)> {
    let mut it = s.split('-');
    Some((
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
    ))
}

/// Round half away from zero, matching Python's round() over these magnitudes closely
/// enough for a report, and keeping the two implementations comparable to the cent.
fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

fn round3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

fn main() {
    if let Err(e) = run() {
        eprintln!("FAIL: {e:#}");
        std::process::exit(1);
    }
}

fn opt(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "reconcile — dashboard YTD vs ledger 2026 (report only)\n\n\
             USAGE:\n  reconcile [OPTIONS]\n\n\
             OPTIONS:\n\
             \x20 --json               emit machine-readable JSON instead of prose\n\
             \x20 --fail-over <PCT>    exit 1 if |difference| exceeds this percentage\n\
             \x20 --dashboard <path>   dashboard payload (default {DASH})\n\
             \x20 --ledger <path>      ledger database (default {DB})"
        );
        return Ok(());
    }

    let as_json = args.iter().any(|a| a == "--json");
    let fail_over: Option<f64> = match opt(&args, "--fail-over") {
        Some(s) => Some(
            s.parse()
                .with_context(|| format!("--fail-over wants a number, got {s:?}"))?,
        ),
        None => None,
    };
    let dash_path = PathBuf::from(opt(&args, "--dashboard").unwrap_or_else(|| DASH.to_string()));
    let ledger_path = PathBuf::from(opt(&args, "--ledger").unwrap_or_else(|| DB.to_string()));

    // ---- dashboard side -----------------------------------------------------
    let raw = fs::read_to_string(&dash_path)
        .with_context(|| format!("reading dashboard {}", dash_path.display()))?;
    let d: Value = serde_json::from_str(&raw).context("parsing dashboard JSON")?;

    let mut dash: BTreeMap<String, f64> = BTreeMap::new();
    let stores = d
        .get("stores")
        .and_then(Value::as_array)
        .context("dashboard has no stores[] array")?;
    for x in stores {
        let v = match x.get("v").and_then(Value::as_array) {
            Some(v) => v,
            None => continue,
        };
        if v.len() > YTD_IDX {
            if let Some(n) = v[YTD_IDX].as_f64() {
                if let Some(key) = x.get("key").and_then(Value::as_str) {
                    // The dashboard separates with ':', the ledger with '_'.
                    dash.insert(key.replace(':', "_"), n);
                }
            }
        }
    }

    // ---- ledger side --------------------------------------------------------
    // Read-only: this must never block or mutate the ledger while a refresh is writing it.
    let uri = format!("file:{}?mode=ro", ledger_path.display());
    let con = Connection::open_with_flags(
        &uri,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )
    .with_context(|| format!("opening ledger read-only: {}", ledger_path.display()))?;

    let mut stmt = con.prepare(
        "select cc, sid, sum(gross_total) from daily where date >= ?1 and date <= ?2 \
         group by cc, sid",
    )?;
    let window_end = closed_window_end();
    let rows = stmt.query_map([YEAR_START, window_end.as_str()], |r| {
        let cc: String = r.get(0)?;
        let sid: String = r.get(1)?;
        let s: Option<f64> = r.get(2)?;
        Ok((format!("{cc}_{sid}"), round2(s.unwrap_or(0.0))))
    })?;
    let mut led: BTreeMap<String, f64> = BTreeMap::new();
    for r in rows {
        let (k, s) = r?;
        led.insert(k, s);
    }

    // ---- compare on the intersection ---------------------------------------
    let dash_keys: BTreeSet<&String> = dash.keys().collect();
    let led_keys: BTreeSet<&String> = led.keys().collect();
    let common: Vec<&String> = dash_keys.intersection(&led_keys).copied().collect();

    let api: f64 = common.iter().map(|k| dash[*k]).sum();
    let ledger: f64 = common.iter().map(|k| led[*k]).sum();
    let diff = api - ledger;
    let pct = if ledger != 0.0 {
        100.0 * diff / ledger
    } else {
        0.0
    };

    let meta = d.get("meta").cloned().unwrap_or(Value::Null);
    let out = json!({
        "generated_at": meta.get("generated_at").cloned().unwrap_or(Value::Null),
        "anchor": meta.get("anchor_max").cloned().unwrap_or(Value::Null),
        "stores_dashboard": dash.len(),
        "stores_ledger": led.len(),
        "stores_compared": common.len(),
        "dashboard_only": dash_keys.difference(&led_keys).count(),
        "ledger_only": led_keys.difference(&dash_keys).count(),
        "api_ytd": round2(api),
        "ledger_2026": round2(ledger),
        "ledger_window": format!("{YEAR_START}..{window_end}"),
        "difference": round2(diff),
        "difference_pct": round3(pct),
    });

    if as_json {
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        let g = |k: &str| out[k].clone();
        println!(
            "store sets : dashboard {}, ledger {}, compared {} (dashboard-only {}, ledger-only {})",
            g("stores_dashboard"),
            g("stores_ledger"),
            g("stores_compared"),
            g("dashboard_only"),
            g("ledger_only")
        );
        // `anchor` is a JSON string; printing the Value raw would emit it with quotes.
        let anchor = match &out["anchor"] {
            Value::String(s) => s.clone(),
            Value::Null => "n/a".to_string(),
            other => other.to_string(),
        };
        println!(
            "api_ytd    : ${}  (includes lottery, anchor {})",
            money(api),
            anchor
        );
        println!(
            "ledger_2026: ${}  (includes lottery, {} .. {})",
            money(ledger),
            YEAR_START,
            window_end
        );
        println!("difference : ${}  ({:.3}%)", money(diff), pct);
        println!();
        println!(
            "Both figures INCLUDE lottery, on gross_total. The ex-lottery view is a different"
        );
        println!(
            "number on purpose; compare like with like or the gap looks like ~30%."
        );
        println!(
            "Windows differ by construction: api_ytd runs to each store's own anchor, the ledger"
        );
        println!(
            "side stops at {window_end}. A small residual is the days between those two bounds,"
        );
        println!("not an error.");
    }

    if let Some(limit) = fail_over {
        if pct.abs() > limit {
            println!("\nFAIL: difference {pct:.3}% exceeds {limit:.3}%");
            std::process::exit(1);
        }
    }
    Ok(())
}

/// Thousands-separated with two decimals, matching the Python original's output shape.
fn money(x: f64) -> String {
    let neg = x < 0.0;
    let s = format!("{:.2}", x.abs());
    let (int_part, frac) = s.split_once('.').unwrap_or((&s, "00"));
    let mut grouped = String::new();
    for (i, c) in int_part.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let int_fmt: String = grouped.chars().rev().collect();
    format!("{}{}.{}", if neg { "-" } else { "" }, int_fmt, frac)
}
