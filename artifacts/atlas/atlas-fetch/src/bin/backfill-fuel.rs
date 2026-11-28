// Weekly fuel backfill: fills `fuel_week` for every catalogue store that has no fuel rows.
//
// WHY THIS IS A SEPARATE BINARY FROM `backfill-ledger`: sales and fuel come from different
// endpoints. backfill-ledger fills `daily`/`daily_dept` from sales-by-department; a store can
// have a full year of sales and no fuel history at all (measured 2026-11-02: 27 catalogue
// stores, 11 of them open and pumping).
//
// Source: /fuel/summary with an explicit date_from/date_to window. It is a rolling window, not
// a daily series, so the finest honest granularity is one call per week. With no date params it
// returns a trailing 7-day window (today-6 .. today), which is NOT what this writes.
//
// Parity contract: the week grid, the column derivation and the insert mode must match
// /opt/atlas/ops/agents/fuel_backfill.py exactly, so rows written here are indistinguishable
// from rows the existing pipeline writes. Verified column by column (see FUEL-PARITY notes).
//
// Rules:
//   * five-endpoint allow list; anything else aborts before a socket opens
//   * never writes a zero for a failed call - only for an answered call reporting zero gallons
//   * a window with |revenue| > 1e9 is rejected and counted, not written

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{Datelike, NaiveDate, Weekday};
use futures::stream::{self, StreamExt};
use rusqlite::{params, Connection};
use serde_json::Value;

// The one live ledger. It used to sit at /opt/atlas/frontend/data/daily_ledger.db, which
// was inside the deployed release directory: every deploy replaced it and the path was
// finally removed on 2026-11-28, so this binary died with "unable to open the database
// file" and reconcile reported failure against a ledger that was present the whole time.
// /opt/atlas/state is outside the release tree and is what app.py, build-dashboard and
// reconcile.py already read. Same constant, same value as backfill-ledger.rs.
const DB: &str = "/opt/atlas/state/daily_ledger.db";
const STORES: &str = "/opt/txstore/data/stores.json";
const BASE: &str = "https://io-df-api-prod.modisoft.com";
const REV_LIMIT: f64 = 1e9;

const ALLOWED: [&str; 5] = [
    "/sales-by-week",
    "/sales-by-department",
    "/inventory/",
    "/fuel/summary",
    "/fuel/hourly-demand",
];

fn check_allowed(url: &str) {
    let path = url.trim_start_matches(BASE);
    if !ALLOWED.iter().any(|p| path.starts_with(p)) {
        eprintln!("POLICY VIOLATION: refusing to fetch {url}");
        std::process::exit(2);
    }
}

#[derive(Default)]
struct Stats {
    fetched: AtomicUsize,
    written: AtomicUsize,
    zero: AtomicUsize,
    nonzero: AtomicUsize,
    rejected: AtomicUsize,
    failed: AtomicUsize,
}

struct Job {
    cc: String,
    sid: String,
    start: String,
    end: String,
}

// Mirror of fuel_backfill.py weeks(): Monday-aligned 7-day windows covering START..END,
// clipped at both ends, last window truncated at END.
fn weeks(start: NaiveDate, end: NaiveDate) -> Vec<(NaiveDate, NaiveDate)> {
    let mut d = start - chrono::Duration::days(start.weekday().num_days_from_monday() as i64);
    let mut out = Vec::new();
    while d <= end {
        let e = (d + chrono::Duration::days(6)).min(end);
        out.push((d.max(start), e));
        d = e + chrono::Duration::days(1);
    }
    out
}

fn num(v: &Value, a: &str, b: &str) -> Option<f64> {
    v.get(a)?.get(b)?.as_f64()
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .pool_max_idle_per_host(32)
        .timeout(Duration::from_secs(60))
        .user_agent("atlas-fuel/1.0")
        .build()
        .expect("client")
}

async fn fetch(c: &reqwest::Client, j: &Job) -> Option<Value> {
    let url = format!(
        "{BASE}/fuel/summary?client_code={}&store_id={}&date_from={}&date_to={}",
        j.cc, j.sid, j.start, j.end
    );
    check_allowed(&url);
    for attempt in 0..3 {
        if let Ok(r) = c.get(&url).send().await {
            if r.status().is_success() {
                if let Ok(v) = r.json::<Value>().await {
                    return Some(v);
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(1200 * (attempt + 1) as u64)).await;
    }
    None
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let dry = args.iter().any(|a| a == "--dry-run");
    let conc: usize = args
        .iter()
        .position(|a| a == "--concurrency")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(16);
    let keys: Option<Vec<String>> = args
        .iter()
        .position(|a| a == "--keys")
        .and_then(|i| args.get(i + 1))
        .map(|v| v.split(',').map(|s| s.replace(':', "_")).collect());

    let con = Connection::open(DB)?;
    con.busy_timeout(Duration::from_secs(120))?;
    con.pragma_update(None, "journal_mode", "WAL").ok();

    let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
    let end = NaiveDate::from_ymd_opt(2026, 10, 31).unwrap();
    let wk = weeks(start, end);

    let have: HashSet<String> = {
        let mut st = con.prepare("select distinct cc||'_'||sid from fuel_week")?;
        let mut rows = st.query([])?;
        let mut s = HashSet::new();
        while let Some(r) = rows.next()? {
            s.insert(r.get::<_, String>(0)?);
        }
        s
    };

    let stores_json = std::fs::read_to_string(STORES)?;
    let stores: Value = serde_json::from_str(&stores_json)?;
    let mut targets: Vec<(String, String)> = Vec::new();
    for s in stores.as_array().unwrap_or(&vec![]) {
        let cc = s["cc"].as_str().unwrap_or("").to_string();
        let sid = s["sid"].as_str().unwrap_or("").to_string();
        if cc.is_empty() || sid.is_empty() {
            continue;
        }
        let k = format!("{cc}_{sid}");
        match &keys {
            Some(want) => {
                if !want.contains(&k) {
                    continue;
                }
            }
            None => {
                // default: only stores with NO fuel rows at all
                if have.contains(&k) {
                    continue;
                }
            }
        }
        targets.push((cc, sid));
    }

    let mut todo: Vec<Job> = Vec::new();
    for (cc, sid) in &targets {
        for (a, b) in &wk {
            todo.push(Job {
                cc: cc.clone(),
                sid: sid.clone(),
                start: a.format("%Y-%m-%d").to_string(),
                end: b.format("%Y-%m-%d").to_string(),
            });
        }
    }
    println!(
        "targets={} weeks={} calls={} window {} .. {}",
        targets.len(),
        wk.len(),
        todo.len(),
        start,
        end
    );
    if dry || todo.is_empty() {
        return Ok(());
    }

    let stats = Arc::new(Stats::default());
    let buf = Arc::new(Mutex::new(Vec::<Vec<Value>>::new()));
    let con = Arc::new(Mutex::new(con));
    let c = Arc::new(client());
    let t0 = Instant::now();

    stream::iter(todo)
        .map(|j| {
            let c = c.clone();
            let stats = stats.clone();
            let buf = buf.clone();
            let con = con.clone();
            async move {
                let v = match fetch(&c, &j).await {
                    Some(v) => v,
                    None => {
                        stats.failed.fetch_add(1, Ordering::Relaxed);
                        return;
                    }
                };
                stats.fetched.fetch_add(1, Ordering::Relaxed);

                // An answered call with no gallons object is not a zero - refuse it rather
                // than inventing a store-day that never traded.
                let gallons = match num(&v, "gallons", "total_gallons") {
                    Some(g) => g,
                    None => {
                        eprintln!("NO-GALLONS {}-{} {}..{}", j.cc, j.sid, j.start, j.end);
                        stats.failed.fetch_add(1, Ordering::Relaxed);
                        return;
                    }
                };
                let revenue = num(&v, "revenue", "total_revenue").unwrap_or(0.0);
                if revenue.abs() > REV_LIMIT || gallons.abs() > REV_LIMIT {
                    eprintln!(
                        "REJECTED IMPLAUSIBLE FUEL {}-{} {}..{}: gallons={gallons:.3e} revenue={revenue:.3e}",
                        j.cc, j.sid, j.start, j.end
                    );
                    stats.rejected.fetch_add(1, Ordering::Relaxed);
                    return;
                }
                let row = serde_json::json!([
                    j.cc, j.sid, j.start, j.end,
                    gallons,
                    num(&v, "gallons", "avg_per_day"),
                    revenue,
                    v.get("peak_hour").and_then(|p| p.get("peak_hour")).and_then(|x| x.as_i64()),
                    v.get("days").and_then(|x| x.as_i64()),
                    num(&v, "conversion", "conversion_pct"),
                    v.get("conversion").and_then(|c| c.get("fuel_tickets")).and_then(|x| x.as_i64()),
                    v.get("tank_status").and_then(|t| t.get("low_tank_count")).and_then(|x| x.as_i64()),
                    v.get("tank_status").and_then(|t| t.get("tanks_read")).and_then(|x| x.as_i64()),
                ]);
                if gallons > 0.0 {
                    stats.nonzero.fetch_add(1, Ordering::Relaxed);
                } else {
                    stats.zero.fetch_add(1, Ordering::Relaxed);
                }
                let mut b = buf.lock().unwrap();
                b.push(row.as_array().cloned().unwrap_or_default());
                stats.written.fetch_add(1, Ordering::Relaxed);
                if b.len() >= 500 {
                    let rows = std::mem::take(&mut *b);
                    let con = con.lock().unwrap();
                    let _ = write_rows(&con, rows);
                }
            }
        })
        .buffer_unordered(conc)
        .collect::<Vec<()>>()
        .await;

    {
        let rows = std::mem::take(&mut *buf.lock().unwrap());
        let con = con.lock().unwrap();
        let _ = write_rows(&con, rows);
    }

    let el = t0.elapsed().as_secs_f64();
    println!(
        "done {{\"written\": {}, \"nonzero\": {}, \"zero\": {}, \"fetched\": {}, \"rejected\": {}, \"failed\": {}, \"seconds\": {:.1}}}",
        stats.written.load(Ordering::Relaxed),
        stats.nonzero.load(Ordering::Relaxed),
        stats.zero.load(Ordering::Relaxed),
        stats.fetched.load(Ordering::Relaxed),
        stats.rejected.load(Ordering::Relaxed),
        stats.failed.load(Ordering::Relaxed),
        el
    );
    Ok(())
}

fn write_rows(con: &Connection, rows: Vec<Vec<Value>>) -> rusqlite::Result<()> {
    if rows.is_empty() {
        return Ok(());
    }
    let tx = con.unchecked_transaction()?;
    for r in rows {
        tx.execute(
            "insert or replace into fuel_week (cc, sid, week_start, week_end, gallons, \
             avg_per_day, revenue, peak_hour, days, conversion_pct, fuel_tickets, low_tanks, \
             tanks_read) values (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![
                r[0].as_str(),
                r[1].as_str(),
                r[2].as_str(),
                r[3].as_str(),
                r[4].as_f64(),
                r[5].as_f64(),
                r[6].as_f64(),
                r[7].as_i64(),
                r[8].as_i64(),
                r[9].as_f64(),
                r[10].as_i64(),
                r[11].as_i64(),
                r[12].as_i64()
            ],
        )?;
    }
    tx.commit()
}
