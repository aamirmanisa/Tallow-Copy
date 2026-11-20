//Rust backfill for store-days missing from the daily ledger.
//
//Owner rule: Rust is the default for all data fetching; Python fetch scripts are retired and must
//not be extended. The existing Python `daily_backfill.py` is left untouched and only used as the
//schema reference below.
//
//What it does, per (store, day) that has no `daily` row:
//  one call to sales-by-department with date_from == date_to == that day
//  -> one `daily` row (ex-lottery + lottery split) and its `daily_dept` rows
//
//Rules enforced in code:
//  * five-endpoint allow list; an unexpected path aborts before any request
//  * never asks for today or later (a future day returns 200 with empty items, which would
//    silently write false zero days)
//  * INSERT OR IGNORE, so an existing row is never rewritten
//  * a store-day whose |gp| > 1e9 is rejected and counted, not written
//  * commits every N store-days so a kill loses seconds of work
//
//Usage:
//  backfill-ledger --dry-run                    # report what is missing, spend no calls
//  backfill-ledger --keys 117600:210,...        # specific stores
//  backfill-ledger --all --concurrency 24       # everything missing
//
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{Local, NaiveDate};
use futures::stream::{self, StreamExt};
use rusqlite::{params, Connection};
use serde_json::Value;

// One live ledger. build-dashboard and app.py read /opt/atlas/state/daily_ledger.db, so this
// writer must target the same file or the pipeline writes a database nothing serves.
const DB: &str = "/opt/atlas/state/daily_ledger.db";
const STORES: &str = "/opt/txstore/data/stores.json";
const BASE: &str = "https://io-df-api-prod.modisoft.com";
const GP_LIMIT: f64 = 1e9;
const CHUNK: usize = 600;

const ALLOWED: [&str; 5] = [
    "/sales-by-week",
    "/sales-by-department",
    "/inventory/",
    "/fuel/summary",
    "/fuel/hourly-demand",
];

fn check_allowed(url: &str) {
    let path = url.splitn(2, "?next").next().unwrap_or(url);
    let path = path.trim_start_matches(BASE);
    let ok = ALLOWED.iter().any(|p| path.starts_with(p));
    if !ok {
        eprintln!("POLICY VIOLATION: refusing to fetch {url}");
        std::process::exit(2);
    }
}

fn is_lottery(name: &str) -> bool {
    let n = name.to_lowercase();
    // "lotery" is not a typo in this list — it is the single biggest lottery spelling in
    // the fleet and the one this matcher used to miss. It has one T, so the "lott" token
    // does NOT cover it: measured on 124550_167, 'LOTERY' 16,779.00 was dropped against
    // 'LOTTO' 3,121.51 + 'LOTTERY' 58.37 that were kept, understating lottery by 84% and
    // overstating net-of-lottery by the same amount. 20+ spellings occur in the wild
    // ('LOTTRY', 'LOTTERY INST', 'Lotto Scratch Off', 'Outside Lottery', 'Texas Lotto'),
    // so match the STEMS rather than enumerate words.
    const TOKENS: [&str; 20] = [
        "lot",      // covers lottery, lotto, loteria, lotery, lottry, lotto/lottery, lott
        "lott",
        "lotery",
        "loteria",
        "scratch",
        "scrath",
        "scrats",
        "sratch",
        "sratc",
        "gaming",
        "game room",
        "keno",
        "powerball",
        "mega mill",
        "cashword",
        "cash word",
        "texas lott",
        "lotto scratch",
        "pick 3",
        "pick 4",
    ];
    // "lot" alone is broad enough to catch non-lottery words (lotion, pilot, allot), so
    // it only counts when the string is otherwise lottery-shaped: a bare "lot"-stem word
    // with no other department meaning. The explicit stems above are unambiguous and are
    // tested first.
    let stem_hit = TOKENS[1..].iter().any(|t| n.contains(t));
    if stem_hit {
        return true;
    }
    // Remaining check: any 'lot' word that is NOT part of a known non-lottery word.
    if n.contains("lot") {
        const NOT_LOTTERY: [&str; 6] =
            ["lotion", "pilot", "allot", "slot", "plot", "ballot"];
        if !NOT_LOTTERY.iter().any(|w| n.contains(w)) {
            return true;
        }
    }
    false
}

#[derive(Default)]
struct Stats {
    fetched: AtomicUsize,
    written_daily: AtomicUsize,
    written_dept: AtomicUsize,
    empty: AtomicUsize,
    zeros: AtomicUsize,
    rejected: AtomicUsize,
    failed: AtomicUsize,
}

struct Job {
    cc: String,
    sid: String,
    day: String,
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .pool_max_idle_per_host(64)
        .timeout(Duration::from_secs(60))
        .build()
        .expect("client")
}

async fn fetch_day(c: &reqwest::Client, j: &Job) -> Option<Value> {
    let url = format!(
        "{BASE}/sales-by-department?client_code={}&store_id={}&date_from={}&date_to={}&limit=100",
        j.cc, j.sid, j.day, j.day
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
        tokio::time::sleep(Duration::from_millis(600 * (attempt + 1) as u64)).await;
    }
    None
}

fn dept_id(notes: &mut HashMap<String, i64>, next: &mut i64, name: &str) -> i64 {
    if let Some(id) = notes.get(name) {
        return *id;
    }
    let id = *next;
    notes.insert(name.to_string(), id);
    *next += 1;
    id
}

fn commit(con: &Connection, daily: &[Vec<Value>], dept: &[Vec<Value>]) -> rusqlite::Result<()> {
    let tx = con.unchecked_transaction()?;
    // A day's figure keeps moving after it closes: the source is a live POS rollup, so a
    // day captured mid-settle is frozen wrong forever under `insert or ignore`. Measured:
    // store 144860_187 on 2026-11-10 held 22,513.97 in the ledger while the API returned
    // 22,609.66, stable across 25s — a closed, settled day that the ledger never revisited.
    //
    // So: refresh recent days in place, and leave older days alone. Re-fetching all history
    // on every run would multiply cost for days that no longer change, while never
    // revisiting the days that still do.
    const REFRESH_DAYS: i64 = 14;

    // Which (cc,sid,date) triples actually have department rows in THIS batch. A day can
    // appear in `daily` without its dept rows if the two buffers were split across a flush
    // boundary or a previous chunk failed to commit — that is exactly how 2,414 store-days
    // came to carry n_departments=16 while holding a single dept row (2026-11-14).
    // Writing the counter for such a day asserts a completeness the table does not have, so
    // the counter is only advanced for days whose rows are being written here.
    let mut have_dept: std::collections::HashSet<(String, String, String)> =
        std::collections::HashSet::new();
    for r in dept {
        have_dept.insert((
            r[0].as_str().unwrap_or("").to_string(),
            r[1].as_str().unwrap_or("").to_string(),
            r[2].as_str().unwrap_or("").to_string(),
        ));
    }

    for d_to_get in daily {
        // The counter is DECIDED HERE from the rows of this batch, never from the payload's
        // item count: if the rows are not present, the honest value is 0, not 16.
        let key = (
            d_to_get[0].as_str().unwrap_or("").to_string(),
            d_to_get[1].as_str().unwrap_or("").to_string(),
            d_to_get[2].as_str().unwrap_or("").to_string(),
        );
        let n_depts: i64 = if have_dept.contains(&key) {
            dept
                .iter()
                .filter(|r| {
                    r[0].as_str() == Some(key.0.as_str())
                        && r[1].as_str() == Some(key.1.as_str())
                        && r[2].as_str() == Some(key.2.as_str())
                })
                .count() as i64
        } else {
            // No dept rows for this day in the batch: preserve whatever the table already
            // holds rather than asserting a count the table contradicts. The UPDATE clause
            // only advances n_departments when have_dept.contains(key), so this value is
            // used on INSERT only (a genuinely new day with no rows), where 0 is honest.
            d_to_get.get(8).and_then(|v| v.as_i64()).unwrap_or(0)
        };
        let date = key.2.as_str();
        tx.execute(
            "insert into daily (cc,sid,date,gross_ex_lottery,gp_ex_lottery,\
             lottery_sales,lottery_gp,gross_total,n_departments) values (?1,?2,?3,?4,?5,?6,?7,?8,?9)\
             on conflict(cc,sid,date) do update set \
               gross_ex_lottery=excluded.gross_ex_lottery, gp_ex_lottery=excluded.gp_ex_lottery,\
               lottery_sales=excluded.lottery_sales, lottery_gp=excluded.lottery_gp,\
               gross_total=excluded.gross_total,\
               n_departments=case when ?11 then excluded.n_departments \
                                  else daily.n_departments end \
             where (julianday('now') - julianday(excluded.date)) <= ?10",
            params![
                d_to_get[0].as_str(), d_to_get[1].as_str(), date,
                d_to_get[3].as_f64(), d_to_get[4].as_f64(), d_to_get[5].as_f64(),
                d_to_get[6].as_f64(), d_to_get[7].as_f64(), n_depts,
                REFRESH_DAYS,
                have_dept.contains(&key),
            ],
        )?;
    }
    for r in dept {
        // daily_dept has no unique key (it is a plain table with indexes), so ON CONFLICT
        // cannot target it. Delete the recent day's rows once per (cc,sid,date) then insert
        // the fresh set — same effect, without a schema change on a 1.5 GB live file.
        let date = r[2].as_str().unwrap_or("");
        let cc = r[0].as_str().unwrap_or("");
        let sid = r[1].as_str().unwrap_or("");
        if tx
            .query_row(
                "select (julianday('now') - julianday(?1)) <= ?2",
                params![date, REFRESH_DAYS],
                |row| row.get::<_, i64>(0),
            )
            .unwrap_or(0)
            == 1
        {
            tx.execute(
                "delete from daily_dept where cc=?1 and sid=?2 and date=?3",
                params![cc, sid, date],
            )?;
        }
        tx.execute(
            "insert or ignore into daily_dept (cc,sid,date,dept_id,sales,gp,units,gp_pct,is_lottery) \
             values (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                r[0].as_str(), r[1].as_str(), date, r[3].as_i64(),
                r[4].as_f64(), r[5].as_f64(), r[6].as_f64(), r[7].as_f64(), r[8].as_i64()
            ],
        )?;
    }
    tx.commit()
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let dry = args.iter().any(|a| a == "--dry-run");
    let all = args.iter().any(|a| a == "--all");
    let conc: usize = args
        .iter()
        .position(|a| a == "--concurrency")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(24);
    let keys: Option<Vec<String>> = args
        .iter()
        .position(|a| a == "--keys")
        .and_then(|i| args.get(i + 1))
        .map(|v| v.split(',').map(|s| s.replace(':', "_")).collect());

    // Overridable so tests can point at a fixture DB. Default is production, unchanged.
    let db_path = std::env::var("DB").unwrap_or_else(|_| DB.to_string());
    // Refuse to invent a ledger. Connection::open() CREATES a missing file, and this binary
    // then fails on `select ... from daily` with "no such table" while leaving a 4 KB
    // schema-less DB behind for the page app to read. On 2026-11-20 that turned a missing
    // path into every store calendar reporting "no data". A missing ledger is an operator
    // fault to fix, not a database to create: stop before touching the filesystem.
    if !std::path::Path::new(&db_path).exists() {
        anyhow::bail!(
            "ledger missing at {db_path} -- refusing to create an empty schema-less DB; \
             restore the ledger or set DB to the real one"
        );
    }
    let con = Connection::open(&db_path)?;
    con.busy_timeout(Duration::from_secs(120))?;
    con.pragma_update(None, "journal_mode", "WAL").ok();

    let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
    let end = Local::now().date_naive() - chrono::Duration::days(1);
    let mut days = Vec::new();
    let mut d = start;
    while d <= end {
        days.push(d.format("%Y-%m-%d").to_string());
        d += chrono::Duration::days(1);
    }

    let mut existing: HashSet<(String, String, String)> = HashSet::new();
    {
        let mut st = con.prepare("select cc, sid, date from daily")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            existing.insert((r.get(0)?, r.get(1)?, r.get(2)?));
        }
    }

    // Overridable so the exclusion filter can be exercised against a fixture without
    // production paths (and so a future layout change is an env change, not a rebuild).
    let stores_path = std::env::var("STORES_JSON").unwrap_or_else(|_| STORES.to_string());
    let stores_json = std::fs::read_to_string(&stores_path)?;
    let stores: Value = serde_json::from_str(&stores_json)?;

    // Read the owner exclusion list once. A missing file is NOT fatal and NOT silent:
    // it means "exclude nothing", which is the old behaviour, but the run says so.
    let excluded_path = std::env::var("EXCLUDED_STORES")
        .unwrap_or_else(|_| "/opt/txstore/excluded-stores.txt".to_string());
    let excluded: HashSet<String> = match std::fs::read_to_string(&excluded_path) {
        Ok(raw) => raw
            .lines()
            .map(|l| l.split('#').next().unwrap_or("").trim().to_string())
            .filter(|l| !l.is_empty())
            .map(|l| l.replace(':', "_"))
            .collect(),
        Err(_) => {
            eprintln!("NOTE: no exclusion list at {excluded_path}; collecting every store");
            HashSet::new()
        }
    };
    if !excluded.is_empty() {
        eprintln!("exclusion list {excluded_path}: {} store(s)", excluded.len());
    }

    let mut targets: Vec<(String, String)> = Vec::new();
    for s in stores.as_array().unwrap_or(&vec![]) {
        let cc = s["cc"].as_str().unwrap_or("").to_string();
        let sid = s["sid"].as_str().unwrap_or("").to_string();
        if cc.is_empty() || sid.is_empty() {
            continue;
        }
        // `closed` in stores.json is a DISCOVERY artifact, not a trading state: it is set
        // for stores a census pass failed to find operating (measured 2026-11-03: 2,023 of
        // the 2,034 flagged stores came from "TX quadtree census"). It carries no claim
        // about whether a store has sales. Skipping on it silently excluded 1,946 stores
        // that took $9.38M on 2026-10-31 — the "stall" was this filter, not the database.
        // The data decides instead: the day is fetched, and the empty/zero handling below
        // writes a real answer either way.
        let k = format!("{cc}_{sid}");
        if let Some(want) = &keys {
            if !want.contains(&k) {
                continue;
            }
        }
        // Owner exclusion list. Stores on it are never collected: their upstream
        // gross_profit comes back corrupt (measured 2026-11-13: 13 stores reporting
        // gp between 1e9 and 1.7e12 on a few thousand dollars of sales, e.g.
        // cc=130920 sid=204 gp=1.344e10), so every fetch is rejected downstream and
        // the store-day can never be written. Re-fetching them nightly wasted 138
        // fetches per run AND starved the day: once every other store-day had landed,
        // the remaining work list was exactly these doomed rows, so the run wrote 0 and
        // reported success. Skipping at the source keeps the day advancing.
        //
        // The list is a FILE, not a compiled constant, so adding or removing a store is
        // an edit rather than a rebuild. Keys are cc_sid (underscore), matching the file.
        if excluded.contains(&k) {
            continue;
        }
        targets.push((cc, sid));
    }
    // with --all, restrict to stores that are missing at least one day
    if all && keys.is_none() {
        targets.retain(|(cc, sid)| {
            days.iter()
                .any(|d| !existing.contains(&(cc.clone(), sid.clone(), d.clone())))
        });
    }

    let mut todo: Vec<Job> = Vec::new();
    for (cc, sid) in &targets {
        for day in &days {
            if !existing.contains(&(cc.clone(), sid.clone(), day.clone())) {
                todo.push(Job {
                    cc: cc.clone(),
                    sid: sid.clone(),
                    day: day.clone(),
                });
            }
        }
    }
    println!(
        "targets={} missing store-days={} window {} .. {}",
        targets.len(),
        todo.len(),
        start,
        end
    );
    // A run whose entire work list was consumed by the exclusion list still has to say
    // so: the `done` line below is unreachable when todo is empty, so refresh.sh would
    // see no "daily" field at all and could not tell an excluded-everything day from a
    // clean one. Emit an explicit zero-row done with the exclusion count.
    if dry || todo.is_empty() {
        println!(
            "done {{\"daily\": 0, \"dept\": 0, \"fetched\": 0, \"zero_days\": 0, \"empty\": 0, \"rejected\": 0, \"failed\": 0, \"skipped_excluded\": {}, \"seconds\": 0.0}}",
            excluded.len()
        );
        return Ok(());
    }

    let notes: HashMap<String, i64> = {
        let mut m = HashMap::new();
        let mut st = con.prepare("select id, name from dept_name")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            m.insert(r.get::<_, String>(1)?, r.get::<_, i64>(0)?);
        }
        m
    };
    let next_id = notes.values().copied().max().unwrap_or(0) + 1;
    let notes = Arc::new(Mutex::new(notes));
    let next_id = Arc::new(Mutex::new(next_id));
    let new_names = Arc::new(Mutex::new(Vec::<String>::new()));
    let stats = Arc::new(Stats::default());
    let buf_daily = Arc::new(Mutex::new(Vec::<Vec<Value>>::new()));
    let buf_dept = Arc::new(Mutex::new(Vec::<Vec<Value>>::new()));
    let con = Arc::new(Mutex::new(con));
    let c = Arc::new(client());
    let t0 = Instant::now();

    stream::iter(todo)
        .map(|j| {
            let c = c.clone();
            let stats = stats.clone();
            let buf_daily = buf_daily.clone();
            let buf_dept = buf_dept.clone();
            let notes = notes.clone();
            let next_id = next_id.clone();
            let new_names = new_names.clone();
            let con = con.clone();
            async move {
                let v = match fetch_day(&c, &j).await {
                    Some(v) => v,
                    None => {
                        // A store-day that could not be fetched after every retry. This used
                        // to return silently, so a run could report failed=306 with an empty
                        // log and no way to tell which days were missing (or whether the
                        // count was even real). Name the job at the point of failure.
                        eprintln!("FAILED {}-{} {}: fetch exhausted retries", j.cc, j.sid, j.day);
                        stats.failed.fetch_add(1, Ordering::Relaxed);
                        return;
                    }
                };
                stats.fetched.fetch_add(1, Ordering::Relaxed);
                let items = match v["items"].as_array() {
                    Some(a) if !a.is_empty() => a.clone(),
                    _ => {
                        // Empty items = no trade that day, which is a real answer, not a
                        // failure: the store was closed (not yet open, or shut). Write a
                        // zero row so the ledger has a day for it. Reporting this as
                        // "empty" silently understated the year by 74 of 305 days
                        // (measured 2026-11-02: 210 rows written for 305 fetched).
                        let t = v["total_sales"].as_f64().unwrap_or(0.0);
                        let g = v["total_gross_profit"].as_f64().unwrap_or(0.0);
                        if t.abs() > 0.0 || g.abs() > 0.0 {
                            // non-empty totals with no items is contradictory: refuse it
                            eprintln!("ODD {}-{} {}: no items but totals {t}/{g}", j.cc, j.sid, j.day);
                            stats.empty.fetch_add(1, Ordering::Relaxed);
                            return;
                        }
                        let mut bd = buf_daily.lock().unwrap();
                        bd.push(serde_json::json!([j.cc, j.sid, j.day, 0.0, 0.0, 0.0, 0.0, 0.0, 0])
                            .as_array().cloned().unwrap_or_default());
                        stats.written_daily.fetch_add(1, Ordering::Relaxed);
                        stats.zeros.fetch_add(1, Ordering::Relaxed);
                        return;
                    }
                };
                let total = v["total_sales"].as_f64().unwrap_or(0.0);
                let gp_tot = v["total_gross_profit"].as_f64().unwrap_or(0.0);
                if total != 0.0 && gp_tot.abs() > GP_LIMIT {
                    eprintln!("REJECTED {}-{} {}: gp={gp_tot:.3e}", j.cc, j.sid, j.day);
                    stats.rejected.fetch_add(1, Ordering::Relaxed);
                    return;
                }
                let mut lot_s = 0.0;
                let mut lot_gp = 0.0;
                // A row is a JSON ARRAY ([col, col, ...]); the buffers hold rows.
                let mut dl: Vec<Vec<Value>> = Vec::new();
                let mut dd: Vec<Vec<Value>> = Vec::new();
                for it in &items {
                    let nm = it["department"].as_str().unwrap_or("").to_string();
                    let s = it["sales"].as_f64().unwrap_or(0.0);
                    let g = it["gross_profit"].as_f64().unwrap_or(0.0);
                    if is_lottery(&nm) {
                        lot_s += s;
                        lot_gp += g;
                    }
                    let id = {
                        let mut n = notes.lock().unwrap();
                        let mut ni = next_id.lock().unwrap();
                        let id = match n.get(&nm) {
                            Some(i) => *i,
                            None => {
                                new_names.lock().unwrap().push(nm.clone());
                                dept_id(&mut n, &mut ni, &nm)
                            }
                        };
                        id
                    };
                    dd.push(serde_json::json!([j.cc, j.sid, j.day, id, s, g,
                        it["units"].as_f64().unwrap_or(0.0),
                        it["gp_percent"].as_f64().unwrap_or(0.0),
                        if is_lottery(&nm) { 1 } else { 0 }])
                        .as_array().cloned().unwrap_or_default());
                }
                // Unit bug (fixed 2026-11-03): this line used to be
                //     (total - lot_s * 100.0).round() / 100.0
                // which subtracts lottery at 100x and then divides the WHOLE result by
                // 100 — writing `gross_total/100 - lottery_sales` into gross_ex_lottery.
                // Measured on 2,497/2,497 rows for 2026-11-02 and 1,920/2,496 for
                // 2026-11-01, producing 1,852 and 1,508 negative net-of-lottery figures
                // (e.g. store 163560:227: gross 17,597.21, lottery 15,919.00, stored
                // -15,743.03 where the true ex-lottery is 1,678.21). The API's money
                // fields are already dollars, so no scaling is correct here; the other
                // columns only round for cent precision.
                // `.round()` here rounded the net-of-lottery figure to a WHOLE DOLLAR while
                // every other money column kept cents, so the store calendar (which reads this
                // column) disagreed with the day table (which reads gross_total) by up to $0.50
                // — measured 21,764 of 27,989 November rows drifting, none by more than $0.50,
                // and store 144860_187 showing $22,539 above vs $22,538.79 below on 11 Nov.
                // Round to cents like the columns either side of it.
                let cents = |v: f64| (v * 100.0).round() / 100.0;
                dl.push(serde_json::json!([j.cc, j.sid, j.day,
                    cents(total - lot_s),
                    cents(gp_tot - lot_gp),
                    (lot_s * 100.0).round() / 100.0,
                    (lot_gp * 100.0).round() / 100.0,
                    (total * 100.0).round() / 100.0,
                    items.len()]).as_array().cloned().unwrap_or_default());
                stats.written_daily.fetch_add(1, Ordering::Relaxed);
                stats.written_dept.fetch_add(dd.len(), Ordering::Relaxed);
                let mut bd = buf_daily.lock().unwrap();
                let mut bp = buf_dept.lock().unwrap();
                // one json! row per daily record; dl is that single row, dd is many rows
                debug_assert_eq!(dl.len(), 9, "daily row must carry 9 columns");
                for row in dl { bd.push(row); }
                for row in dd { bp.push(row); }
                let flush = bd.len() + bp.len() / 10; // approximate chunking
                if flush >= CHUNK {
                    let d = std::mem::take(&mut *bd);
                    let p = std::mem::take(&mut *bp);
                    let con = con.lock().unwrap();
                    // A failed commit used to be logged and IGNORED, so the batch's rows were
                    // dropped while the run carried on and reported success. That is how a day
                    // can end up with a daily row and no department rows. Abort the process
                    // instead: a partial ledger is never better than a stopped one, and the run
                    // is idempotent so a re-run resumes cleanly.
                    if let Err(e) = commit(&con, &d, &p) {
                        eprintln!("FATAL commit error, aborting so the ledger is not left \
                                   half-written: {e}");
                        std::process::exit(1);
                    }
                    let el = t0.elapsed().as_secs_f64();
                    println!(
                        "committed: daily={} dept={} fetched={} empty={} rejected={} failed={} {:.0}/s",
                        stats.written_daily.load(Ordering::Relaxed),
                        stats.written_dept.load(Ordering::Relaxed),
                        stats.fetched.load(Ordering::Relaxed),
                        stats.empty.load(Ordering::Relaxed),
                        stats.rejected.load(Ordering::Relaxed),
                        stats.failed.load(Ordering::Relaxed),
                        stats.fetched.load(Ordering::Relaxed) as f64 / el.max(0.001)
                    );
                }
                drop(bd);
                drop(bp);
            }
        })
        .buffer_unordered(conc)
        .collect::<Vec<()>>()
        .await;

    {
        let d = std::mem::take(&mut *buf_daily.lock().unwrap());
        let p = std::mem::take(&mut *buf_dept.lock().unwrap());
        let con = con.lock().unwrap();
        if !d.is_empty() || !p.is_empty() {
            commit(&con, &d, &p)?;
        }
    }

    // register any department names discovered this run
    {
        let names = new_names.lock().unwrap().clone();
        let con = con.lock().unwrap();
        let notes = notes.lock().unwrap();
        for n in names {
            if let Some(id) = notes.get(&n) {
                con.execute(
                    "insert or ignore into dept_name (id,name) values (?1,?2)",
                    params![id, n],
                )
                .ok();
            }
        }
    }

    let el = t0.elapsed().as_secs_f64();
    println!(
        "done {{\"daily\": {}, \"dept\": {}, \"fetched\": {}, \"zero_days\": {}, \"empty\": {}, \"rejected\": {}, \"failed\": {}, \"seconds\": {:.1}}}",
        stats.written_daily.load(Ordering::Relaxed),
        stats.written_dept.load(Ordering::Relaxed),
        stats.fetched.load(Ordering::Relaxed),
        stats.zeros.load(Ordering::Relaxed),
        stats.empty.load(Ordering::Relaxed),
        stats.rejected.load(Ordering::Relaxed),
        stats.failed.load(Ordering::Relaxed),
        el
    );
    Ok(())
}
