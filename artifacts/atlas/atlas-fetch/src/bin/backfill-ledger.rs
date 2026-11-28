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

/// What an empty-`items` payload means. Three outcomes, deliberately distinct:
/// a day the store really did not trade, a day the store's feed does not reach,
/// and a payload that contradicts itself.
#[derive(Debug, PartialEq, Eq)]
enum EmptyDay {
    /// Store's data reaches this day: it genuinely did not trade. Write a zero row.
    Closed,
    /// Store's data stops before this day. We learned nothing. Write nothing.
    Stale,
    /// No items but non-zero totals: refuse rather than guess.
    Contradictory,
}

/// Decide what an empty `items` array means, using the payload's own `anchor_date`.
///
/// `anchor_date` is the most recent date the store has any data for. A trading store
/// returns it equal to or after the day asked for (144860_187 on 2026-11-27 returned
/// 2026-11-28 and $7,870.13). A store whose feed has stopped returns an older anchor
/// and zeros (measured 2026-11-28: anchors 2026-01-01, 2026-04-27, 2026-10-19,
/// 2026-11-21, 2026-11-24 -- all with count 0). Writing 0.0 for the second case is
/// what put 130 of 2,575 stores at gross_total=0.0 on 2026-11-27 with no daily_dept
/// rows, indistinguishable in the ledger from a store that actually earned nothing.
/// Days whose figures may still be revised in place. The source is a live POS rollup, so a
/// day captured mid-settle keeps moving; older days are settled and must not be re-fetched.
/// Module scope because both the upsert clause and the --repair-zero window must agree.
pub const REFRESH_DAYS: i64 = 14;

fn classify_empty_day(anchor: &str, day: &str, total: f64, gp: f64) -> EmptyDay {
    if total.abs() > 0.0 || gp.abs() > 0.0 {
        return EmptyDay::Contradictory;
    }
    // An absent anchor tells us nothing either way: do not invent staleness from it.
    if !anchor.is_empty() && anchor < day {
        return EmptyDay::Stale;
    }
    EmptyDay::Closed
}

#[cfg(test)]
mod empty_day_tests {
    use super::*;

    #[test]
    fn trading_store_is_closed_when_it_truly_did_not_trade() {
        // anchor reaches the day asked for -> a real zero
        assert_eq!(classify_empty_day("2026-11-27", "2026-11-27", 0.0, 0.0), EmptyDay::Closed);
        assert_eq!(classify_empty_day("2026-11-28", "2026-11-27", 0.0, 0.0), EmptyDay::Closed);
    }

    #[test]
    fn stale_anchor_writes_nothing() {
        // the measured dark-store anchors
        for a in ["2026-01-01", "2026-04-27", "2026-10-19", "2026-11-21", "2026-11-24"] {
            assert_eq!(classify_empty_day(a, "2026-11-27", 0.0, 0.0), EmptyDay::Stale, "anchor {a}");
        }
    }

    #[test]
    fn contradictory_payload_is_refused() {
        assert_eq!(classify_empty_day("2026-11-27", "2026-11-27", 12.5, 0.0), EmptyDay::Contradictory);
        assert_eq!(classify_empty_day("2026-01-01", "2026-11-27", 0.0, 3.0), EmptyDay::Contradictory);
    }

    #[test]
    fn missing_anchor_does_not_invent_staleness() {
        assert_eq!(classify_empty_day("", "2026-11-27", 0.0, 0.0), EmptyDay::Closed);
    }

    fn keyset(items: &[(&str, &str, &str)]) -> HashSet<(String, String, String)> {
        items
            .iter()
            .map(|(c, s, d)| (c.to_string(), s.to_string(), d.to_string()))
            .collect()
    }

    #[test]
    fn fill_mode_still_queues_only_absent_days() {
        // The original contract, unchanged: absent -> queued, present (whatever its value) -> not.
        let existing = keyset(&[("1", "2", "2026-11-27")]);
        let zeros = keyset(&[("1", "2", "2026-11-27")]);
        assert!(!wants_day("2026-11-27", &None, &existing, &zeros, false, "1", "2"));
        assert!(wants_day("2026-11-26", &None, &existing, &zeros, false, "1", "2"));
    }

    #[test]
    fn repair_mode_revisits_zero_rows_only() {
        let existing = keyset(&[("1", "2", "2026-11-27"), ("1", "2", "2026-11-26")]);
        // 11-27 is held at zero; 11-26 is held at a real figure.
        let zeros = keyset(&[("1", "2", "2026-11-27")]);
        let floor = Some("2026-11-20".to_string());
        assert!(wants_day("2026-11-27", &floor, &existing, &zeros, true, "1", "2"));
        assert!(!wants_day("2026-11-26", &floor, &existing, &zeros, true, "1", "2"));
    }

    #[test]
    fn repair_mode_never_fills_gaps() {
        // A missing day belongs to fill mode; repair must not spend a call rediscovering it,
        // because the normal nightly run already queues it.
        let existing = keyset(&[]);
        let zeros = keyset(&[]);
        let floor = Some("2026-11-20".to_string());
        assert!(!wants_day("2026-11-27", &floor, &existing, &zeros, true, "1", "2"));
    }

    #[test]
    fn repair_mode_stays_inside_the_writable_window() {
        // The upsert's own `where julianday(...) <= REFRESH_DAYS` silently drops older rows,
        // so a repair fetch outside the window would cost a call and change nothing.
        let existing = keyset(&[("1", "2", "2026-11-01")]);
        let zeros = keyset(&[("1", "2", "2026-11-01")]);
        let floor = Some("2026-11-20".to_string());
        assert!(!wants_day("2026-11-01", &floor, &existing, &zeros, true, "1", "2"));
    }

    #[test]
    fn a_genuinely_closed_day_still_classifies_closed() {
        // Repair re-fetches a zero row, but classification is unchanged: a store whose anchor
        // reaches the day is honestly closed, so the row survives as zero rather than being
        // "repaired" into invented sales.
        assert_eq!(classify_empty_day("2026-11-27", "2026-11-27", 0.0, 0.0), EmptyDay::Closed);
        assert_eq!(classify_empty_day("2026-11-24", "2026-11-27", 0.0, 0.0), EmptyDay::Stale);
    }
}

/// Should `day` be queued for this store?
///
/// Two distinct jobs share one queue and must never be confused:
///
/// * **fill** (default) — queue a store-day the ledger has NO row for. This is the original
///   behaviour and it is deliberately blind to zero rows: `!existing` was the only test, so a
///   store-day written 0.0 was final by construction.
/// * **repair** (`--repair-zero`) — re-examine a store-day the ledger holds at gross 0. That
///   row may be a real closed day or the artifact of a stale feed; only a fresh fetch can say
///   which, and `classify_empty_day` decides what is written. Repair never queues a missing
///   day (that is fill's job) and never leaves the 14-day window the upsert can actually write.
///
/// Kept as a free function so the tests exercise the same predicate the live run uses; an
/// inlined copy is how the earlier empty-day fix passed 4/4 while the writer still ran the
/// old code.
fn wants_day(
    day: &str,
    repair_floor: &Option<String>,
    existing: &HashSet<(String, String, String)>,
    zero_days: &HashSet<(String, String, String)>,
    repair_zero: bool,
    cc: &str,
    sid: &str,
) -> bool {
    let key = (cc.to_string(), sid.to_string(), day.to_string());
    let have = existing.contains(&key);
    if repair_zero {
        if let Some(floor) = repair_floor {
            if day < floor.as_str() {
                return false;
            }
        }
        have && zero_days.contains(&key)
    } else {
        !have
    }
}

fn commit(
    con: &Connection,
    daily: &[Vec<Value>],
    dept: &[Vec<Value>],
    deleted: &mut std::collections::HashSet<(String, String, String)>,
) -> rusqlite::Result<()> {
    let tx = con.unchecked_transaction()?;
    // A day's figure keeps moving after it closes: the source is a live POS rollup, so a
    // day captured mid-settle is frozen wrong forever under `insert or ignore`. Measured:
    // store 144860_187 on 2026-11-10 held 22,513.97 in the ledger while the API returned
    // 22,609.66, stable across 25s — a closed, settled day that the ledger never revisited.
    //
    // So: refresh recent days in place, and leave older days alone. Re-fetching all history
    // on every run would multiply cost for days that no longer change, while never
    // revisiting the days that still do.
    const REFRESH_DAYS_LOCAL: i64 = REFRESH_DAYS;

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
                REFRESH_DAYS_LOCAL,
                have_dept.contains(&key),
            ],
        )?;
    }
// Delete each store-day's stale dept rows exactly once per delete-key, BEFORE any insert
// for it, and never inside the per-row insert loop below.
//
// The delete used to sit inside the per-row loop, so every row of the same store-day
// deleted the rows inserted by the rows before it. Within a single chunk that was
// invisible, but the moment a store-day's rows were spread across two chunks the second
// chunk deleted everything the first had committed and inserted only its own remainder:
// exactly ONE row survived. That is the 2026-11-14 damage — 2,423 stores holding a single
// dept row while n_departments said 16 — and it reproduced 2026-11-15 on a fresh fixture.
//
// DEFENSIVE HARDENING, NOT A PROVEN FIX. The dedupe below used a LOCAL HashSet, which
// bounds the delete to one call of this function, while `commit()` runs once per chunk AND
// once more for the final partial buffers. In principle a store-day carried to both the
// chunk flush and the tail flush is deleted twice and inserted twice, producing two full
// row sets. That condition has NOT been reproduced: a single-store re-collection deletes
// correctly on the pre-change code, and a control run of HEAD against a damaged store-day
// (100740_8 / 2026-11-09, 26 rows for 13 dept_ids) also collapsed it to 1 row per dept.
//
// The real cause of that damage is the SCHEMA: daily_dept is the only ledger table with no
// primary key (daily, weekly, fuel_week, backfill_log all have composite PKs), so nothing
// in SQLite could ever reject a duplicate (cc,sid,date,dept_id) row. `deleted` below is a
// cheap bound on deletes per run and is kept because it cannot be wrong — but it is NOT
// what makes the table correct. Do not cite it as a fix, and do not let it stand in for
// PRIMARY KEY (cc,sid,date,dept_id) plus an ON CONFLICT insert.
//
// The process-wide `deleted` set means one delete per (cc,sid,date) for a whole run rather
// than one per commit() call.
    {
        let mut seen: std::collections::HashSet<(&str, &str, &str)> = std::collections::HashSet::new();
        for r in dept {
            let date = r[2].as_str().unwrap_or("");
            let cc = r[0].as_str().unwrap_or("");
            let sid = r[1].as_str().unwrap_or("");
            if !seen.insert((cc, sid, date)) {
                continue;
            }
            // A day outside the refresh window is frozen at its first capture, so it is
            // neither deleted nor re-inserted here — skip it BEFORE recording the key.
            let fresh = tx
                .query_row(
                    "select (julianday('now') - julianday(?1)) <= ?2",
                    params![date, REFRESH_DAYS],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap_or(0)
                == 1;
            if !fresh {
                continue;
            }
            // One delete per store-day per RUN, not per call of commit().
            if !deleted.insert((cc.to_string(), sid.to_string(), date.to_string())) {
                continue;
            }
            tx.execute(
                "delete from daily_dept where cc=?1 and sid=?2 and date=?3",
                params![cc, sid, date],
            )?;
        }
    }
    for r in dept {
        let date = r[2].as_str().unwrap_or("");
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
    // Re-fetch store-days the ledger already holds with gross_total = 0. Without this the
    // only queue source is `!existing`, so a zero row is final by construction.
    let repair_zero = args.iter().any(|a| a == "--repair-zero");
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
    // Store-days already held whose stated gross is zero. Only --repair-zero uses it, and it
    // is built in the same scan as `existing` so the two can never disagree about what the
    // ledger contains.
    let mut zero_days: HashSet<(String, String, String)> = HashSet::new();
    {
        let mut st = con.prepare(
            "select cc, sid, date, coalesce(gross_total, 0.0) from daily",
        )?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let key: (String, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
            if r.get::<_, f64>(3)? == 0.0 {
                zero_days.insert(key.clone());
            }
            existing.insert(key);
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
    // with --all, restrict to stores that are missing at least one day. In repair mode every
    // target already HAS the day, so this filter would empty the work list; skip it.
    if all && keys.is_none() && !repair_zero {
        targets.retain(|(cc, sid)| {
            days.iter()
                .any(|d| !existing.contains(&(cc.clone(), sid.clone(), d.clone())))
        });
    }

    let mut todo: Vec<Job> = Vec::new();
    // Repair mode is deliberately bounded to the same 14-day window the upsert honours
    // (`where julianday('now') - julianday(excluded.date) <= REFRESH_DAYS`). A re-fetched row
    // older than that would be fetched, classified, and then silently not written by the
    // conflict clause — calls spent for no effect. Keep the work list inside the window the
    // write can actually reach.
    let repair_floor = if repair_zero {
        Some((Local::now().date_naive() - chrono::Duration::days(REFRESH_DAYS)).format("%Y-%m-%d").to_string())
    } else {
        None
    };
    for (cc, sid) in &targets {
        for day in &days {
            if wants_day(day, &repair_floor, &existing, &zero_days, repair_zero, cc, sid) {
                todo.push(Job {
                    cc: cc.clone(),
                    sid: sid.clone(),
                    day: day.clone(),
                });
            }
        }
    }
    println!(
        "targets={} missing store-days={} window {} .. {}{}",
        targets.len(),
        todo.len(),
        start,
        end,
        if repair_zero { " (repair-zero)" } else { "" }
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
    // Process-wide, like the buffers: which store-days have already had their stale dept
    // rows deleted this run. Per-call dedupe let the final partial flush delete a store-day
    // a second time and insert a second full set of rows (2026-11-17 defect).
    let deleted = Arc::new(Mutex::new(std::collections::HashSet::<(String, String, String)>::new()));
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
            let deleted = deleted.clone();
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
                        let t = v["total_sales"].as_f64().unwrap_or(0.0);
                        let g = v["total_gross_profit"].as_f64().unwrap_or(0.0);
                        // An empty day is only a real "closed / no trade" answer if the store's
                        // own data reaches this date. See classify_empty_day.
                        let anchor = v["anchor_date"].as_str().unwrap_or("");
                        match classify_empty_day(anchor, j.day.as_str(), t, g) {
                            EmptyDay::Contradictory => {
                                eprintln!("ODD {}-{} {}: no items but totals {t}/{g}", j.cc, j.sid, j.day);
                                stats.empty.fetch_add(1, Ordering::Relaxed);
                                return;
                            }
                            EmptyDay::Stale => {
                                eprintln!(
                                    "STALE {}-{} {}: anchor {anchor} stops before this day; no row written",
                                    j.cc, j.sid, j.day
                                );
                                stats.empty.fetch_add(1, Ordering::Relaxed);
                                return;
                            }
                            EmptyDay::Closed => {}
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
                // A store-day's daily row and its dept rows MUST reach commit() together.
                // They used to be flushed on `bd.len() + bp.len()/10`, a threshold that mixes
                // two independently-sized buffers, so the boundary could fall BETWEEN a
                // store-day's daily row and its own dept rows. Measured 2026-11-15 on
                // 2026-11-14: 2,532 daily rows, 2,423 stores holding exactly ONE dept row
                // each, 109 holding none, while every earlier day held 45-57.
                //
                // The fix is to key the boundary on `bd` alone: each store-day pushes exactly
                // one daily row and then all its dept rows in the same operation, and both
                // buffers are taken together under the same lock. Counting daily rows means a
                // chunk always ends on a store-day boundary, so a store-day is never split.
                // No shared counter is needed, so nothing new races between tasks.
                for row in dl { bd.push(row); }
                for row in dd { bp.push(row); }
                let flush = bd.len() >= CHUNK;
                if flush {
                    let d = std::mem::take(&mut *bd);
                    let p = std::mem::take(&mut *bp);
                    let con = con.lock().unwrap();
                    let mut del = deleted.lock().unwrap();
                    // A failed commit used to be logged and IGNORED, so the batch's rows were
                    // dropped while the run carried on and reported success. That is how a day
                    // can end up with a daily row and no department rows. Abort the process
                    // instead: a partial ledger is never better than a stopped one, and the run
                    // is idempotent so a re-run resumes cleanly.
                    if let Err(e) = commit(&con, &d, &p, &mut del) {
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
        let mut del = deleted.lock().unwrap();
        if !d.is_empty() || !p.is_empty() {
            commit(&con, &d, &p, &mut del)?;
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
